use alloy_core::{DeviceModel, Recognition};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Candidate {
    Astro,
    Vata,
}

impl Candidate {
    pub fn from_usb(vendor: u16, product: u16) -> Option<Self> {
        match (vendor, product) {
            (0x9886, 0x002c) => Some(Self::Astro),
            (0x0c45, 0x5004) => Some(Self::Vata),
            _ => None,
        }
    }

    pub fn config_interface(self) -> u8 {
        match self {
            Self::Astro => 6,
            Self::Vata => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Interface {
    pub number: u8,
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
}

pub const ASTRO_DESCRIPTOR: [u8; 32] = [
    0x6e, 0x8f, 0x1e, 0x3e, 0x59, 0xbd, 0xf9, 0x9d, 0x60, 0x41, 0xca, 0x22, 0x85, 0xd4, 0x06, 0xad,
    0x52, 0x38, 0x5a, 0x4c, 0xd3, 0x1f, 0x10, 0x0d, 0x20, 0x84, 0xfc, 0xb5, 0x40, 0x52, 0xee, 0xfa,
];
pub const VATA_DESCRIPTOR: [u8; 32] = [
    0xea, 0x2e, 0x20, 0x4f, 0xc9, 0x46, 0xeb, 0x7e, 0x43, 0x84, 0x60, 0xda, 0x1c, 0x34, 0x05, 0x76,
    0x8f, 0xe9, 0xcf, 0x83, 0xf9, 0x4c, 0xc0, 0x59, 0x2b, 0xb6, 0xdc, 0x6e, 0x84, 0x3b, 0x07, 0x62,
];

pub fn classify(
    candidate: Candidate,
    revision: Option<u16>,
    interfaces: &[Interface],
    descriptor: Option<&[u8; 32]>,
) -> (DeviceModel, Recognition) {
    use Candidate::*;
    let expected_revision = if candidate == Astro { 0 } else { 0x0105 };
    if revision.is_some_and(|revision| revision != expected_revision) {
        return (DeviceModel::Unknown, Recognition::Unsupported);
    }
    let Some(descriptor) = descriptor.filter(|_| revision.is_some()) else {
        return (DeviceModel::Unknown, Recognition::Inconclusive);
    };
    let expected = if candidate == Astro {
        ASTRO_DESCRIPTOR
    } else {
        VATA_DESCRIPTOR
    };
    if *descriptor != expected {
        return (DeviceModel::Unknown, Recognition::Unsupported);
    }
    let hid = interfaces
        .iter()
        .any(|i| i.number == candidate.config_interface() && i.class == 3);
    let composite = match candidate {
        Astro => [(0, 1), (1, 2), (2, 2), (3, 1), (4, 2), (5, 2)]
            .into_iter()
            .all(|(number, subclass)| {
                interfaces
                    .iter()
                    .any(|i| i.number == number && i.class == 1 && i.subclass == subclass)
            }),
        Vata => interfaces.iter().any(|i| {
            *i == Interface {
                number: 0,
                class: 3,
                subclass: 1,
                protocol: 1,
            }
        }),
    };
    if !hid || !composite {
        return (DeviceModel::Unknown, Recognition::Inconclusive);
    }
    let model = match candidate {
        Astro => DeviceModel::AstroA50Gen4PcXbox,
        Vata => DeviceModel::RedragonVataProAbnt2,
    };
    (model, Recognition::Recognized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_usb_id_never_identifies_a_vata_without_matching_fingerprint() {
        let interfaces = [
            Interface {
                number: 0,
                class: 3,
                subclass: 1,
                protocol: 1,
            },
            Interface {
                number: 1,
                class: 3,
                subclass: 1,
                protocol: 2,
            },
        ];
        let candidate = Candidate::from_usb(0x0c45, 0x5004).unwrap();
        for (revision, hash, expected) in [
            (Some(0x0105), None, Recognition::Inconclusive),
            (
                Some(0x0107),
                Some(&VATA_DESCRIPTOR),
                Recognition::Unsupported,
            ),
            (
                Some(0x0105),
                Some(&ASTRO_DESCRIPTOR),
                Recognition::Unsupported,
            ),
            (
                Some(0x0105),
                Some(&VATA_DESCRIPTOR),
                Recognition::Recognized,
            ),
        ] {
            assert_eq!(classify(candidate, revision, &interfaces, hash).1, expected);
        }
        assert_eq!(
            classify(
                candidate,
                Some(0x0105),
                &interfaces[1..],
                Some(&VATA_DESCRIPTOR)
            )
            .1,
            Recognition::Inconclusive
        );
    }
}
