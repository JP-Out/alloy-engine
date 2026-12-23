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

use super::{
    super::sysfs::UsbWitness,
    a50_hid::NodePath,
    dex::{DexUnit, Pairings},
    vata::VataUnit,
};
use crate::inventory::catalog::{Candidate, Interface, classify, classify_dex, classify_vata};
use alloy_core::dex::DexLink;
use alloy_core::vata::identity::{self, ConfigNode, DescriptorEvidence};

struct Usb {
    candidate: Candidate,
    revision: Option<u16>,
    witness: Option<UsbWitness>,
    hid_incarnation: Option<String>,
    interfaces: Vec<Interface>,
    descriptor: Option<[u8; 32]>,
    /// Bytes do descritor da interface de configuração (coleções do VATA).
    descriptor_bytes: Option<Vec<u8>>,
    /// `ID_PATH` do udev para o dispositivo USB: caminho físico, sem barramento.
    port: Option<String>,
    raw: Option<PathBuf>,
    hid_path: Option<PathBuf>,
    config_count: usize,
    ambiguous_hid: bool,
}

#[derive(Default)]
pub(super) struct Scanner {
    witnesses: BTreeMap<String, UsbWitness>,
    pub(super) astro_targets: Vec<NodePath>,
    pub(super) vata_units: Vec<VataUnit>,
    /// Ends of the DEX that the reader may open: the mouse on the cable and the
    /// receivers, also the ones that have not said which mouse they have.
    pub(super) dex_units: Vec<DexUnit>,
    /// Without a reader the DEX is not looked for.
    dex_pairings: Option<Pairings>,
}

impl Scanner {
    pub(super) fn new(dex_pairings: Option<Pairings>) -> Self {
        Self {
            dex_pairings,
            ..Self::default()
        }
    }

    pub(super) fn enumerate(&mut self) -> std::io::Result<Scan> {
        self.astro_targets.clear();
        self.vata_units.clear();
        self.dex_units.clear();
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
                        .filter(|candidate| {
                            !matches!(candidate, Candidate::Dex(_)) || self.dex_pairings.is_some()
                        })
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
                            descriptor_bytes: None,
                            port: node
                                .property_value("ID_PATH")
                                .and_then(|value| value.to_str())
                                .filter(|value| !value.is_empty())
                                .map(str::to_owned),
                            raw: None,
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
            // The receiver driver of the kernel adds one HID node per paired
            // mouse under the interface. Only the node of the interface counts.
            if matches!(device.candidate, Candidate::Dex(_))
                && node.syspath().parent() != Some(interface.syspath())
            {
                continue;
            }
            device.config_count += 1;
            if device.config_count > 1 {
                device.ambiguous_hid = true;
            }
            device.descriptor_bytes = descriptor_bytes(node.syspath());
            device.descriptor = device
                .descriptor_bytes
                .as_deref()
                .map(|bytes| Sha256::digest(bytes).into());
            device.hid_path = Some(node.syspath().to_owned());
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

        let pairings = self
            .dex_pairings
            .as_ref()
            .map(|pairings| pairings.lock().unwrap().clone())
            .unwrap_or_default();
        let mut receivers = BTreeSet::new();
        let mut on_cable = false;
        let mut observed: Vec<_> = candidates
            .into_iter()
            .filter_map(|(path, usb)| {
                let key = path.to_str()?.to_owned();
                let descriptor = if usb.ambiguous_hid {
                    None
                } else {
                    usb.descriptor.as_ref()
                };
                let vata = (usb.candidate == Candidate::Vata).then(|| identity::Evidence {
                    revision: usb.revision,
                    interfaces: usb.interfaces.clone(),
                    config: match (usb.config_count, usb.ambiguous_hid, &usb.descriptor) {
                        (0, _, _) => ConfigNode::Missing,
                        (_, true, _) => ConfigNode::Ambiguous,
                        (_, false, None) => ConfigNode::Found(None),
                        (_, false, Some(sha256)) => ConfigNode::Found(Some(DescriptorEvidence {
                            sha256: *sha256,
                            collections: usb
                                .descriptor_bytes
                                .as_deref()
                                .and_then(identity::top_level_collections),
                        })),
                    },
                });
                let (model, recognition, verdict) = match &vata {
                    Some(evidence) => {
                        let (model, recognition, verdict) = classify_vata(evidence);
                        (model, recognition, Some(verdict))
                    }
                    None => {
                        let (model, recognition) = match usb.candidate {
                            Candidate::Dex(link) => {
                                let paired = usb
                                    .hid_incarnation
                                    .as_ref()
                                    .and_then(|token| pairings.get(token).copied());
                                classify_dex(
                                    link,
                                    usb.revision,
                                    &usb.interfaces,
                                    descriptor,
                                    paired,
                                )
                            }
                            candidate => {
                                classify(candidate, usb.revision, &usb.interfaces, descriptor)
                            }
                        };
                        (model, recognition, None)
                    }
                };
                // Os nós do VATA e do DEX recebem GET como relatório de saída:
                // leitura e escrita no nó são necessárias mesmo para consultas.
                let access = if recognition == alloy_core::Recognition::Recognized {
                    usb.raw
                        .as_deref()
                        .map(|raw| {
                            let output = usb.candidate != Candidate::Astro;
                            let direct = check_access(raw, output);
                            if vata.is_some() {
                                vata_access(crate::capabilities::process().vata_read, direct)
                            } else {
                                direct
                            }
                        })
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
                if model == alloy_core::DeviceModel::AstroA50Gen4PcXbox
                    && recognition == alloy_core::Recognition::Recognized
                    && incarnation.is_some()
                    && let (Some(hid), Some(raw), Some(hid_token)) = (
                        usb.hid_path.clone(),
                        usb.raw.clone(),
                        usb.hid_incarnation.as_ref(),
                    )
                {
                    self.astro_targets.push(NodePath {
                        usb: path.clone(),
                        hid,
                        raw,
                        hid_token: hid_token.clone(),
                    });
                }
                match usb.candidate {
                    Candidate::Dex(DexLink::Receiver) => {
                        receivers.insert(key.clone());
                    }
                    Candidate::Dex(DexLink::Cable) => {
                        on_cable |= recognition == alloy_core::Recognition::Recognized;
                    }
                    _ => {}
                }
                if let Candidate::Dex(link) = usb.candidate
                    && usb.revision == Some(link.usb().revision)
                    && descriptor == Some(&alloy_core::dex::DESCRIPTOR_SHA256)
                    && let (Some(usb_token), Some(hid), Some(raw), Some(hid_token)) = (
                        incarnation.clone(),
                        usb.hid_path.clone(),
                        usb.raw.clone(),
                        usb.hid_incarnation.clone(),
                    )
                    && check_access(&raw, true) == TransportAccess::PermittedByMetadata
                {
                    self.dex_units.push(DexUnit {
                        key: key.clone(),
                        link,
                        path: NodePath {
                            usb: path.clone(),
                            hid,
                            raw,
                            hid_token,
                        },
                        usb_token,
                    });
                }
                if let (Some(evidence), Some(verdict)) = (&vata, verdict) {
                    let descriptor = match &evidence.config {
                        ConfigNode::Found(Some(descriptor)) => Some(descriptor),
                        _ => None,
                    };
                    self.vata_units.push(VataUnit {
                        key: key.clone(),
                        verdict,
                        revision: usb.revision,
                        interface: (usb.config_count > 0).then_some(identity::CONFIG_INTERFACE),
                        collection: descriptor.is_some_and(DescriptorEvidence::vendor_collection),
                        fingerprint: descriptor.is_some_and(|descriptor| {
                            descriptor.sha256 == identity::DESCRIPTOR_SHA256
                        }),
                        port: usb.port.clone(),
                        accessible: access == TransportAccess::PermittedByMetadata,
                        path: (verdict == identity::IdentityVerdict::Compatible
                            && incarnation.is_some())
                        .then(|| {
                            Some(NodePath {
                                usb: path.clone(),
                                hid: usb.hid_path.clone()?,
                                raw: usb.raw.clone()?,
                                hid_token: usb.hid_incarnation.clone()?,
                            })
                        })
                        .flatten(),
                    });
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
        // The mouse uses the cable while it is there. The receiver left behind
        // is the other end of the same mouse, not a second one.
        if on_cable {
            observed.retain(|item| !receivers.contains(&item.key));
            self.dex_units.retain(|unit| unit.link == DexLink::Cable);
            present.retain(|key| !receivers.contains(key));
        }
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
    descriptor_bytes(hid).map(|data| Sha256::digest(data).into())
}

/// Descritor de relatório do nó HID, lido do sysfs (nenhum nó de dispositivo).
pub(super) fn descriptor_bytes(hid: &Path) -> Option<Vec<u8>> {
    let file = File::open(hid.join("report_descriptor")).ok()?;
    let mut data = Vec::new();
    file.take(4097).read_to_end(&mut data).ok()?;
    (1..=4096).contains(&data.len()).then_some(data)
}

/// Acesso publicado para o VATA. O nó é do root e o usuário nunca o abre, salvo
/// na leitura direta do Dev: fora dela, a recusa do nó é o estado esperado e não
/// indica falta de permissão. Quem lê é o auxiliar, e a falha dele aparece em
/// Iluminação.
fn vata_access(mode: crate::inventory::vata::ReadMode, direct: TransportAccess) -> TransportAccess {
    use crate::inventory::vata::ReadMode;
    match (mode, direct) {
        (ReadMode::Device, _) | (_, TransportAccess::Missing) => direct,
        _ => TransportAccess::Unknown,
    }
}

fn check_access(path: &Path, write: bool) -> TransportAccess {
    if !fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_char_device()) {
        return TransportAccess::Missing;
    }
    let mode = if write {
        Access::READ_OK | Access::WRITE_OK
    } else {
        Access::READ_OK
    };
    match accessat(CWD, path, mode, AtFlags::EACCESS) {
        Ok(()) => TransportAccess::PermittedByMetadata,
        Err(Errno::ACCESS | Errno::PERM) => TransportAccess::PermissionDenied,
        Err(Errno::NOENT) => TransportAccess::Missing,
        Err(_) => TransportAccess::Unknown,
    }
}

#[cfg(test)]
mod access_tests {
    use super::*;
    use crate::inventory::vata::ReadMode;

    /// O nó do VATA é `root` com o auxiliar instalado: a Home não pode anunciar
    /// "Sem permissão" enquanto Iluminação lê o teclado.
    #[test]
    fn the_node_of_the_vata_only_matters_when_the_app_opens_it() {
        use TransportAccess::{Missing, PermissionDenied, PermittedByMetadata, Unknown};
        for mode in [ReadMode::Helper, ReadMode::Disabled, ReadMode::BenchFixture] {
            assert_eq!(vata_access(mode, PermissionDenied), Unknown);
            assert_eq!(vata_access(mode, Missing), Missing);
        }
        for direct in [PermissionDenied, PermittedByMetadata, Missing] {
            assert_eq!(vata_access(ReadMode::Device, direct), direct);
        }
    }
}
