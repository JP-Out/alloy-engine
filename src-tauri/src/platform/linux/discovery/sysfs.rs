use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
};

use alloy_core::{
    TransportAccess,
    inventory::{Observation, Scan},
};
use rustix::{
    fs::{Access, AtFlags, CWD, accessat},
    io::Errno,
};
use sha2::{Digest, Sha256};

use super::super::sysfs::UsbWitness;
use crate::inventory::catalog::{Candidate, Interface, classify};

struct Usb {
    candidate: Candidate,
    revision: Option<u16>,
    witness: Option<UsbWitness>,
    hid_incarnation: Option<String>,
    interfaces: Vec<Interface>,
    descriptor: Option<[u8; 32]>,
    raw: Option<PathBuf>,
    #[cfg(test)]
    hid_path: Option<PathBuf>,
    config_count: usize,
    ambiguous_hid: bool,
}

#[derive(Default)]
pub(super) struct Scanner {
    witnesses: BTreeMap<String, UsbWitness>,
    #[cfg(test)]
    pub(super) astro_bench_targets: Vec<(PathBuf, PathBuf, PathBuf)>,
}

impl Scanner {
    pub(super) fn enumerate(&mut self) -> std::io::Result<Scan> {
        #[cfg(test)]
        self.astro_bench_targets.clear();
        let mut scan = udev::Enumerator::new()?;
        scan.match_subsystem("usb")?;
        let mut candidates = BTreeMap::new();
        let mut interfaces = Vec::new();
        let mut present = BTreeSet::new();
        for node in scan.scan_devices()? {
            match node.devtype().and_then(|value| value.to_str()) {
                Some("usb_device") => {
                    let Some(key) = node.syspath().to_str() else {
                        continue;
                    };
                    present.insert(key.to_owned());
                    let Some(candidate) = hex(&node, "idVendor")
                        .zip(hex(&node, "idProduct"))
                        .and_then(|(vid, pid)| Candidate::from_usb(vid, pid))
                    else {
                        continue;
                    };
                    candidates.insert(
                        node.syspath().to_owned(),
                        Usb {
                            candidate,
                            revision: hex(&node, "bcdDevice"),
                            witness: UsbWitness::open(&node),
                            hid_incarnation: None,
                            interfaces: Vec::new(),
                            descriptor: None,
                            raw: None,
                            #[cfg(test)]
                            hid_path: None,
                            config_count: 0,
                            ambiguous_hid: false,
                        },
                    );
                }
                Some("usb_interface") => interfaces.push(node),
                _ => {}
            }
        }

        // An incomplete enumeration must not turn a still-present known USB path
        // into a confirmed removal. Keep its witness while metadata is inconclusive.
        present.extend(
            self.witnesses
                .keys()
                .filter(|key| Path::new(key).try_exists().unwrap_or(true))
                .cloned(),
        );
        if candidates.is_empty() {
            self.witnesses.retain(|key, _| present.contains(key));
            return Ok(Scan {
                observed: Vec::new(),
                present,
            });
        }
        for node in interfaces {
            let Some(device) = node
                .syspath()
                .parent()
                .and_then(|key| candidates.get_mut(key))
            else {
                continue;
            };
            if let (Some(number), Some(class), Some(subclass), Some(protocol)) = (
                byte(&node, "bInterfaceNumber"),
                byte(&node, "bInterfaceClass"),
                byte(&node, "bInterfaceSubClass"),
                byte(&node, "bInterfaceProtocol"),
            ) {
                device.interfaces.push(Interface {
                    number,
                    class,
                    subclass,
                    protocol,
                });
            }
        }

        let mut raw = udev::Enumerator::new()?;
        raw.match_subsystem("hidraw")?;
        let mut raw_by_hid: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for node in raw.scan_devices()? {
            if let (Some(parent), Some(path)) = (
                node.syspath().parent().and_then(Path::parent),
                node.devnode(),
            ) {
                raw_by_hid
                    .entry(parent.to_owned())
                    .or_default()
                    .push(path.to_owned());
            }
        }
        let mut hid = udev::Enumerator::new()?;
        hid.match_subsystem("hid")?;
        for node in hid.scan_devices()? {
            let Some(interface) = node.parent_with_subsystem_devtype("usb", "usb_interface")?
            else {
                continue;
            };
            let Some(device) = interface
                .syspath()
                .parent()
                .and_then(|key| candidates.get_mut(key))
            else {
                continue;
            };
            if byte(&interface, "bInterfaceNumber") != Some(device.candidate.config_interface()) {
                continue;
            }
            device.config_count += 1;
            if device.config_count > 1 {
                device.ambiguous_hid = true;
            }
            device.descriptor = descriptor_hash(node.syspath());
            #[cfg(test)]
            {
                device.hid_path = Some(node.syspath().to_owned());
            }
            if let Ok(metadata) = node.syspath().metadata() {
                device.hid_incarnation = Some(format!("{}:{}", metadata.dev(), metadata.ino()));
            }
            if let Some(paths) = raw_by_hid.remove(node.syspath()) {
                device.ambiguous_hid |= paths.len() != 1;
                device.raw = paths.into_iter().next();
                if let Some(metadata) = device
                    .raw
                    .as_ref()
                    .and_then(|path| fs::symlink_metadata(path).ok())
                    && let Some(hid) = &mut device.hid_incarnation
                {
                    hid.push_str(&format!(
                        ":{}:{}:{}",
                        metadata.ino(),
                        metadata.ctime(),
                        metadata.ctime_nsec()
                    ));
                }
            }
        }

        let observed = candidates
            .into_iter()
            .filter_map(|(path, usb)| {
                let key = path.to_str()?.to_owned();
                let descriptor = if usb.ambiguous_hid {
                    None
                } else {
                    usb.descriptor.as_ref()
                };
                let (model, recognition) =
                    classify(usb.candidate, usb.revision, &usb.interfaces, descriptor);
                let access = if recognition == alloy_core::Recognition::Recognized {
                    usb.raw
                        .as_deref()
                        .map(check_access)
                        .unwrap_or(TransportAccess::Missing)
                } else {
                    TransportAccess::Unknown
                };
                let incarnation = usb
                    .witness
                    .filter(|witness| witness.directory.matches(&path))
                    .map(|witness| {
                        let token = witness.token.clone();
                        self.witnesses.insert(key.clone(), witness);
                        token
                    });
                #[cfg(test)]
                if model == alloy_core::DeviceModel::AstroA50Gen4PcXbox
                    && recognition == alloy_core::Recognition::Recognized
                    && incarnation.is_some()
                    && usb.hid_incarnation.is_some()
                    && let (Some(hid), Some(raw)) = (usb.hid_path, usb.raw)
                {
                    self.astro_bench_targets.push((path, hid, raw));
                }
                Some(Observation {
                    key,
                    incarnation,
                    hid_incarnation: usb.hid_incarnation,
                    model,
                    recognition,
                    access,
                })
            })
            .collect();
        self.witnesses.retain(|key, _| present.contains(key));
        Ok(Scan { observed, present })
    }
}

fn hex(node: &udev::Device, field: &str) -> Option<u16> {
    u16::from_str_radix(node.attribute_value(field)?.to_str()?.trim(), 16).ok()
}

fn byte(node: &udev::Device, field: &str) -> Option<u8> {
    hex(node, field)?.try_into().ok()
}

pub(super) fn descriptor_hash(hid: &Path) -> Option<[u8; 32]> {
    let file = File::open(hid.join("report_descriptor")).ok()?;
    let mut data = Vec::new();
    file.take(4097).read_to_end(&mut data).ok()?;
    (1..=4096)
        .contains(&data.len())
        .then(|| Sha256::digest(data).into())
}

fn check_access(path: &Path) -> TransportAccess {
    if !fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_char_device()) {
        return TransportAccess::Missing;
    }
    match accessat(CWD, path, Access::READ_OK, AtFlags::EACCESS) {
        Ok(()) => TransportAccess::PermittedByMetadata,
        Err(Errno::ACCESS | Errno::PERM) => TransportAccess::PermissionDenied,
        Err(Errno::NOENT) => TransportAccess::Missing,
        Err(_) => TransportAccess::Unknown,
    }
}
