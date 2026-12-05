use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
};

use alloy_core::{TransportAccess, inventory::Observation};
use rustix::{
    fs::{Access, AtFlags, CWD, accessat},
    io::Errno,
};
use sha2::{Digest, Sha256};

use crate::inventory::catalog::{Candidate, Interface, classify};

struct Usb {
    candidate: Candidate,
    revision: Option<u16>,
    incarnation: String,
    interfaces: Vec<Interface>,
    descriptor: Option<[u8; 32]>,
    raw: Option<PathBuf>,
    config_count: usize,
    ambiguous_hid: bool,
}

pub(super) fn enumerate() -> std::io::Result<Vec<Observation>> {
    let mut scan = udev::Enumerator::new()?;
    scan.match_subsystem("usb")?;
    let mut candidates = BTreeMap::new();
    let mut interfaces = Vec::new();
    for node in scan.scan_devices()? {
        match node.devtype().and_then(|value| value.to_str()) {
            Some("usb_device") => {
                let Some(candidate) = hex(&node, "idVendor")
                    .zip(hex(&node, "idProduct"))
                    .and_then(|(vid, pid)| Candidate::from_usb(vid, pid))
                else {
                    continue;
                };
                // Device address and sysfs inode only detect a changing live context.
                let (Some(bus), Some(address), Ok(metadata)) = (
                    node.attribute_value("busnum"),
                    node.attribute_value("devnum"),
                    node.syspath().metadata(),
                ) else {
                    continue;
                };
                let incarnation = format!(
                    "{}:{}:{}",
                    bus.to_string_lossy(),
                    address.to_string_lossy(),
                    metadata.ino()
                );
                candidates.insert(
                    node.syspath().to_owned(),
                    Usb {
                        candidate,
                        revision: hex(&node, "bcdDevice"),
                        incarnation,
                        interfaces: Vec::new(),
                        descriptor: None,
                        raw: None,
                        config_count: 0,
                        ambiguous_hid: false,
                    },
                );
            }
            Some("usb_interface") => interfaces.push(node),
            _ => {}
        }
    }

    if candidates.is_empty() {
        return Ok(Vec::new());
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
        let Some(interface) = node.parent_with_subsystem_devtype("usb", "usb_interface")? else {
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
        if let Ok(metadata) = node.syspath().metadata() {
            device
                .incarnation
                .push_str(&format!(":hid:{}", metadata.ino()));
        }
        if let Some(paths) = raw_by_hid.remove(node.syspath()) {
            device.ambiguous_hid |= paths.len() != 1;
            device.raw = paths.into_iter().next();
            if let Some(metadata) = device
                .raw
                .as_ref()
                .and_then(|path| fs::symlink_metadata(path).ok())
            {
                device
                    .incarnation
                    .push_str(&format!(":node:{}", metadata.ino()));
            }
        }
    }

    Ok(candidates
        .into_iter()
        .filter_map(|(key, usb)| {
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
            Some(Observation {
                key: key.to_str()?.to_owned(),
                incarnation: usb.incarnation,
                model,
                recognition,
                access,
            })
        })
        .collect())
}

fn hex(node: &udev::Device, field: &str) -> Option<u16> {
    u16::from_str_radix(node.attribute_value(field)?.to_str()?.trim(), 16).ok()
}

fn byte(node: &udev::Device, field: &str) -> Option<u8> {
    hex(node, field)?.try_into().ok()
}

fn descriptor_hash(hid: &Path) -> Option<[u8; 32]> {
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
