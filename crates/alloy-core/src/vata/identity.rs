//! Identidade verificável do VATA PRO (Etapa 07.3).
//!
//! Avalia somente metadados passivos (sysfs/udev): VID/PID, revisão USB,
//! interfaces, o descritor HID da interface 01 e as suas coleções. Nenhum nó
//! de dispositivo é aberto aqui. VID/PID isolado nunca torna a unidade
//! compatível: o par `0c45:5004` é compartilhado por outros teclados SONiX.
//!
//! Número de barramento, endereço USB e nome `hidraw` são efêmeros e não fazem
//! parte da identidade. A unidade compatível é a combinação documentada em
//! `diagnosticos/redragon/PROTOCOL.md#unidade-e-pacote`.

use serde::Serialize;
use ts_rs::TS;

pub const VENDOR_ID: u16 = 0x0c45;
pub const PRODUCT_ID: u16 = 0x5004;
/// `bcdDevice` da unidade ensaiada, exibido como revisão `1.05`.
pub const REVISION: u16 = 0x0105;
/// Interface do protocolo EVision (teclado NKRO, multimídia e fabricante).
pub const CONFIG_INTERFACE: u8 = 1;
/// Coleção de fabricante que transporta o report `04`.
pub const VENDOR_USAGE_PAGE: u16 = 0xff1c;
pub const VENDOR_USAGE: u16 = 0x0092;
pub const REPORT_ID: u8 = 0x04;
/// SHA-256 do descritor HID da interface 01 documentado.
pub const DESCRIPTOR_SHA256: [u8; 32] = [
    0xea, 0x2e, 0x20, 0x4f, 0xc9, 0x46, 0xeb, 0x7e, 0x43, 0x84, 0x60, 0xda, 0x1c, 0x34, 0x05, 0x76,
    0x8f, 0xe9, 0xcf, 0x83, 0xf9, 0x4c, 0xc0, 0x59, 0x2b, 0xb6, 0xdc, 0x6e, 0x84, 0x3b, 0x07, 0x62,
];

/// Interface USB como o sysfs a descreve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbInterface {
    pub number: u8,
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
}

/// Interface 00: teclado boot. Interface 01: HID boot com protocolo 2, onde
/// ficam o teclado NKRO, a coleção multimídia e a coleção de fabricante.
const EXPECTED_INTERFACES: [UsbInterface; 2] = [
    UsbInterface {
        number: 0,
        class: 3,
        subclass: 1,
        protocol: 1,
    },
    UsbInterface {
        number: CONFIG_INTERFACE,
        class: 3,
        subclass: 1,
        protocol: 2,
    },
];

/// Coleção de nível superior de um descritor de relatório HID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub usage_page: u16,
    pub usage: u16,
    pub report_ids: Vec<u8>,
    pub input: bool,
    pub output: bool,
}

/// Coleções de nível superior de um descritor HID, somente com itens curtos.
/// Um descritor malformado, com item longo ou coleção desequilibrada é `None`.
pub fn top_level_collections(descriptor: &[u8]) -> Option<Vec<Collection>> {
    let mut collections: Vec<Collection> = Vec::new();
    let mut page: u32 = 0;
    let mut report_id: Option<u8> = None;
    let mut stack: Vec<(u32, Option<u8>)> = Vec::new();
    let mut usage: Option<u32> = None;
    let mut depth = 0usize;
    let mut index = 0;
    while index < descriptor.len() {
        let prefix = descriptor[index];
        if prefix == 0xfe {
            return None;
        }
        let size = match prefix & 0x03 {
            3 => 4,
            size => size as usize,
        };
        let data = descriptor.get(index + 1..index + 1 + size)?;
        let value = data
            .iter()
            .rev()
            .fold(0u32, |value, byte| (value << 8) | u32::from(*byte));
        let tag = prefix >> 4;
        match (prefix >> 2) & 0x03 {
            // Main
            0 => {
                match tag {
                    0x0a => {
                        if depth == 0 {
                            let usage = usage?;
                            let (usage_page, usage) = if size == 4 {
                                ((usage >> 16) as u16, usage as u16)
                            } else {
                                (page as u16, usage as u16)
                            };
                            collections.push(Collection {
                                usage_page,
                                usage,
                                report_ids: Vec::new(),
                                input: false,
                                output: false,
                            });
                        }
                        depth += 1;
                    }
                    0x0c => depth = depth.checked_sub(1)?,
                    0x08 | 0x09 | 0x0b => {
                        let current = collections.last_mut().filter(|_| depth > 0)?;
                        if let Some(id) = report_id
                            && !current.report_ids.contains(&id)
                        {
                            current.report_ids.push(id);
                        }
                        match tag {
                            0x08 => current.input = true,
                            0x09 => current.output = true,
                            _ => {}
                        }
                    }
                    _ => return None,
                }
                usage = None;
            }
            // Global
            1 => match tag {
                0x0 => page = value,
                0x8 => report_id = Some(u8::try_from(value).ok().filter(|id| *id != 0)?),
                0xa => stack.push((page, report_id)),
                0xb => (page, report_id) = stack.pop()?,
                _ => {}
            },
            // Local
            2 => {
                if tag == 0x0 && usage.is_none() {
                    usage = Some(if size == 4 { value } else { value & 0xffff });
                }
            }
            _ => return None,
        }
        index += 1 + size;
    }
    (depth == 0).then_some(collections)
}

/// Descritor HID observado na interface 01, já resumido pela plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptorEvidence {
    pub sha256: [u8; 32],
    /// `None` quando o descritor não pôde ser interpretado.
    pub collections: Option<Vec<Collection>>,
}

impl DescriptorEvidence {
    /// A coleção de fabricante com report `04` de entrada e saída.
    pub fn vendor_collection(&self) -> bool {
        self.collections.as_ref().is_some_and(|collections| {
            collections.iter().any(|collection| {
                collection.usage_page == VENDOR_USAGE_PAGE
                    && collection.usage == VENDOR_USAGE
                    && collection.report_ids == [REPORT_ID]
                    && collection.input
                    && collection.output
            })
        })
    }
}

/// Nó HID encontrado na interface 01 durante a enumeração.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigNode {
    /// Ainda não há nó HID (driver em ligação ou enumeração parcial).
    Missing,
    /// Mais de um nó HID ou `hidraw`: não é possível escolher um.
    Ambiguous,
    Found(Option<DescriptorEvidence>),
}

/// Metadados passivos de uma unidade USB `0c45:5004`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub revision: Option<u16>,
    pub interfaces: Vec<UsbInterface>,
    pub config: ConfigNode,
}

/// Veredito de identidade, do mais específico para a interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataIdentityVerdict")]
pub enum IdentityVerdict {
    /// Revisão, interfaces, descritor e coleção conferem com a unidade ensaiada.
    Compatible,
    /// Metadados incompletos: não afirma nem nega a compatibilidade.
    Inconclusive,
    IncompatibleRevision,
    IncompatibleInterface,
    IncompatibleDescriptor,
    /// A unidade identificada não está conectada.
    Disconnected,
    /// Compatível, mas o nó de controle não está acessível a este usuário.
    AccessUnavailable,
    /// Mais de uma unidade compatível conectada, sem atributo que as distinga.
    Ambiguous,
}

impl IdentityVerdict {
    /// Somente a unidade compatível, conectada, única e acessível permite
    /// comunicação com o protocolo.
    pub fn permits_protocol(self) -> bool {
        self == Self::Compatible
    }
}

/// Veredito da unidade, independente das demais unidades e do acesso.
pub fn evaluate(evidence: &Evidence) -> IdentityVerdict {
    use IdentityVerdict::*;
    let Some(revision) = evidence.revision else {
        return Inconclusive;
    };
    if revision != REVISION {
        return IncompatibleRevision;
    }
    for expected in EXPECTED_INTERFACES {
        match evidence
            .interfaces
            .iter()
            .find(|interface| interface.number == expected.number)
        {
            None => return Inconclusive,
            Some(found) if *found != expected => return IncompatibleInterface,
            Some(_) => {}
        }
    }
    let descriptor = match &evidence.config {
        ConfigNode::Missing | ConfigNode::Ambiguous | ConfigNode::Found(None) => {
            return Inconclusive;
        }
        ConfigNode::Found(Some(descriptor)) => descriptor,
    };
    if descriptor.sha256 != DESCRIPTOR_SHA256 || !descriptor.vendor_collection() {
        return IncompatibleDescriptor;
    }
    Compatible
}

/// Veredito no contexto do inventário: conexão, quantidade de unidades
/// compatíveis conectadas e acesso ao nó de controle.
pub fn resolve(
    unit: IdentityVerdict,
    connected: bool,
    compatible_units: usize,
    accessible: bool,
) -> IdentityVerdict {
    use IdentityVerdict::*;
    match unit {
        _ if !connected => Disconnected,
        Compatible if compatible_units > 1 => Ambiguous,
        Compatible if !accessible => AccessUnavailable,
        other => other,
    }
}

/// `bcdDevice` formatado como revisão (`0x0105` → `1.05`).
pub fn format_revision(bcd: u16) -> String {
    format!("{:x}.{:02x}", bcd >> 8, bcd & 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Descritor da interface 01 lido do sysfs da unidade ensaiada (113 bytes,
    /// SHA-256 igual a `DESCRIPTOR_SHA256`, conferido na inspeção passiva).
    pub(crate) const DESCRIPTOR: [u8; 113] = [
        0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x85, 0x01, 0x05, 0x07, 0x19, 0x04, 0x29, 0x70, 0x15,
        0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x78, 0x81, 0x02, 0xc0, 0x05, 0x01, 0x09, 0x80, 0xa1,
        0x01, 0x85, 0x02, 0x05, 0x01, 0x19, 0x81, 0x29, 0x83, 0x15, 0x00, 0x25, 0x01, 0x95, 0x03,
        0x75, 0x01, 0x81, 0x02, 0x95, 0x01, 0x75, 0x05, 0x81, 0x01, 0xc0, 0x05, 0x0c, 0x09, 0x01,
        0xa1, 0x01, 0x85, 0x03, 0x15, 0x00, 0x26, 0xff, 0x1f, 0x19, 0x00, 0x2a, 0xff, 0x1f, 0x75,
        0x10, 0x95, 0x01, 0x81, 0x00, 0xc0, 0x06, 0x1c, 0xff, 0x09, 0x92, 0xa1, 0x01, 0x85, 0x04,
        0x19, 0x00, 0x2a, 0xff, 0x00, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x3f, 0x91,
        0x00, 0x19, 0x00, 0x29, 0xff, 0x81, 0x00, 0xc0,
    ];

    fn interfaces() -> Vec<UsbInterface> {
        EXPECTED_INTERFACES.to_vec()
    }

    fn evidence(sha256: [u8; 32], descriptor: &[u8]) -> Evidence {
        Evidence {
            revision: Some(REVISION),
            interfaces: interfaces(),
            config: ConfigNode::Found(Some(DescriptorEvidence {
                sha256,
                collections: top_level_collections(descriptor),
            })),
        }
    }

    #[test]
    fn the_documented_descriptor_exposes_keyboard_and_vendor_collections_together() {
        let collections = top_level_collections(&DESCRIPTOR).unwrap();
        let summary: Vec<_> = collections
            .iter()
            .map(|c| (c.usage_page, c.usage, c.report_ids.clone()))
            .collect();
        assert_eq!(
            summary,
            [
                (0x0001, 0x0006, vec![1]),
                (0x0001, 0x0080, vec![2]),
                (0x000c, 0x0001, vec![3]),
                (0xff1c, 0x0092, vec![4]),
            ]
        );
        // O teclado NKRO (report 1) divide o mesmo nó com o report 4: quem lê
        // o `hidraw` da interface 01 recebe as teclas digitadas.
        assert!(collections[0].input && !collections[0].output);
        assert!(collections[3].input && collections[3].output);
    }

    #[test]
    fn malformed_descriptors_have_no_collections() {
        assert_eq!(top_level_collections(&DESCRIPTOR[..112]), None);
        assert_eq!(top_level_collections(&[0xc0]), None);
        assert_eq!(top_level_collections(&[0xfe, 0x00, 0x00]), None);
        assert_eq!(top_level_collections(&[0x05]), None);
        // Coleção sem uso declarado.
        assert_eq!(top_level_collections(&[0xa1, 0x01, 0xc0]), None);
        assert_eq!(top_level_collections(&[]), Some(Vec::new()));
    }

    #[test]
    fn only_the_documented_unit_is_compatible() {
        assert_eq!(
            evaluate(&evidence(DESCRIPTOR_SHA256, &DESCRIPTOR)),
            IdentityVerdict::Compatible
        );
    }

    #[test]
    fn a_divergent_fingerprint_or_missing_vendor_collection_is_incompatible() {
        let mut other = DESCRIPTOR_SHA256;
        other[0] ^= 1;
        assert_eq!(
            evaluate(&evidence(other, &DESCRIPTOR)),
            IdentityVerdict::IncompatibleDescriptor
        );
        // Mesmo hash, coleção sem o report 04: recusado (falha fechada).
        let mut changed = DESCRIPTOR;
        changed[89] = 0x05;
        assert_eq!(
            evaluate(&evidence(DESCRIPTOR_SHA256, &changed)),
            IdentityVerdict::IncompatibleDescriptor
        );
        assert_eq!(
            evaluate(&evidence(DESCRIPTOR_SHA256, &DESCRIPTOR[..20])),
            IdentityVerdict::IncompatibleDescriptor
        );
    }

    #[test]
    fn revision_and_interfaces_are_checked_before_the_descriptor() {
        let mut unit = evidence(DESCRIPTOR_SHA256, &DESCRIPTOR);
        unit.revision = Some(0x0107);
        assert_eq!(evaluate(&unit), IdentityVerdict::IncompatibleRevision);
        unit.revision = None;
        assert_eq!(evaluate(&unit), IdentityVerdict::Inconclusive);

        let mut wrong = evidence(DESCRIPTOR_SHA256, &DESCRIPTOR);
        wrong.interfaces[1].protocol = 1;
        assert_eq!(evaluate(&wrong), IdentityVerdict::IncompatibleInterface);
        wrong.interfaces[1].class = 0xff;
        assert_eq!(evaluate(&wrong), IdentityVerdict::IncompatibleInterface);

        let mut partial = evidence(DESCRIPTOR_SHA256, &DESCRIPTOR);
        partial.interfaces.remove(0);
        assert_eq!(evaluate(&partial), IdentityVerdict::Inconclusive);
    }

    #[test]
    fn a_missing_or_ambiguous_control_node_is_inconclusive() {
        for config in [
            ConfigNode::Missing,
            ConfigNode::Ambiguous,
            ConfigNode::Found(None),
        ] {
            let unit = Evidence {
                revision: Some(REVISION),
                interfaces: interfaces(),
                config,
            };
            assert_eq!(evaluate(&unit), IdentityVerdict::Inconclusive);
        }
    }

    #[test]
    fn context_distinguishes_disconnection_ambiguity_and_access() {
        use IdentityVerdict::*;
        assert_eq!(resolve(Compatible, true, 1, true), Compatible);
        assert_eq!(resolve(Compatible, false, 1, true), Disconnected);
        assert_eq!(resolve(Compatible, true, 2, true), Ambiguous);
        assert_eq!(resolve(Compatible, true, 2, false), Ambiguous);
        assert_eq!(resolve(Compatible, true, 1, false), AccessUnavailable);
        assert_eq!(
            resolve(IncompatibleRevision, true, 1, true),
            IncompatibleRevision
        );
        assert_eq!(resolve(Inconclusive, true, 0, false), Inconclusive);
        for verdict in [
            Inconclusive,
            IncompatibleRevision,
            IncompatibleInterface,
            IncompatibleDescriptor,
            Disconnected,
            AccessUnavailable,
            Ambiguous,
        ] {
            assert!(!verdict.permits_protocol(), "{verdict:?}");
        }
        assert!(Compatible.permits_protocol());
    }

    #[test]
    fn revision_is_displayed_from_bcd() {
        assert_eq!(format_revision(0x0105), "1.05");
        assert_eq!(format_revision(0x1210), "12.10");
    }
}
