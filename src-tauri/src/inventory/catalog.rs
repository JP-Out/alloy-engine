use alloy_core::{
    DeviceModel, Recognition,
    dex::{self, DexLink},
    vata::identity::{self, IdentityVerdict},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Candidate {
    Astro,
    Vata,
    /// The mouse on the cable, or the receiver it is paired with.
    Dex(DexLink),
}

/// ID USB (fabricante, produto) que identifica cada candidato.
const ASTRO_USB: (u16, u16) = (0x9886, 0x002c);
const VATA_USB: (u16, u16) = (identity::VENDOR_ID, identity::PRODUCT_ID);

impl Candidate {
    pub fn from_usb(vendor: u16, product: u16) -> Option<Self> {
        match (vendor, product) {
            ASTRO_USB => Some(Self::Astro),
            VATA_USB => Some(Self::Vata),
            _ => [DexLink::Cable, DexLink::Receiver]
                .into_iter()
                .find(|link| (link.usb().vendor, link.usb().product) == (vendor, product))
                .map(Self::Dex),
        }
    }

    /// ID USB exibido na Identificação (`vvvv:pppp`), o mesmo da detecção.
    pub fn usb_id(self) -> String {
        let (vendor, product) = match self {
            Self::Astro => ASTRO_USB,
            Self::Vata => VATA_USB,
            Self::Dex(link) => (link.usb().vendor, link.usb().product),
        };
        format!("{vendor:04x}:{product:04x}")
    }

    pub fn config_interface(self) -> u8 {
        match self {
            Self::Astro => 6,
            Self::Vata => 1,
            Self::Dex(_) => dex::CONTROL_INTERFACE,
        }
    }
}

pub type Interface = identity::UsbInterface;

pub const ASTRO_DESCRIPTOR: [u8; 32] = [
    0x6e, 0x8f, 0x1e, 0x3e, 0x59, 0xbd, 0xf9, 0x9d, 0x60, 0x41, 0xca, 0x22, 0x85, 0xd4, 0x06, 0xad,
    0x52, 0x38, 0x5a, 0x4c, 0xd3, 0x1f, 0x10, 0x0d, 0x20, 0x84, 0xfc, 0xb5, 0x40, 0x52, 0xee, 0xfa,
];

pub fn classify(
    candidate: Candidate,
    revision: Option<u16>,
    interfaces: &[Interface],
    descriptor: Option<&[u8; 32]>,
) -> (DeviceModel, Recognition) {
    debug_assert!(candidate == Candidate::Astro, "o VATA usa classify_vata");
    if revision.is_some_and(|revision| revision != 0) {
        return (DeviceModel::Unknown, Recognition::Unsupported);
    }
    let Some(descriptor) = descriptor.filter(|_| revision.is_some()) else {
        return (DeviceModel::Unknown, Recognition::Inconclusive);
    };
    if *descriptor != ASTRO_DESCRIPTOR {
        return (DeviceModel::Unknown, Recognition::Unsupported);
    }
    let hid = interfaces
        .iter()
        .any(|i| i.number == candidate.config_interface() && i.class == 3);
    let composite = [(0, 1), (1, 2), (2, 2), (3, 1), (4, 2), (5, 2)]
        .into_iter()
        .all(|(number, subclass)| {
            interfaces
                .iter()
                .any(|i| i.number == number && i.class == 1 && i.subclass == subclass)
        });
    if !hid || !composite {
        return (DeviceModel::Unknown, Recognition::Inconclusive);
    }
    (DeviceModel::AstroA50Gen4PcXbox, Recognition::Recognized)
}

/// O VATA segue o veredito de identidade do núcleo (07.3): revisão, as duas
/// interfaces, o fingerprint do descritor da interface 01 e a coleção
/// `ff1c:0092`. VID/PID isolado nunca reconhece a unidade.
pub fn classify_vata(evidence: &identity::Evidence) -> (DeviceModel, Recognition, IdentityVerdict) {
    let verdict = identity::evaluate(evidence);
    let (model, recognition) = match verdict {
        IdentityVerdict::Compatible => (DeviceModel::RedragonVataProAbnt2, Recognition::Recognized),
        IdentityVerdict::Inconclusive => (DeviceModel::Unknown, Recognition::Inconclusive),
        _ => (DeviceModel::Unknown, Recognition::Unsupported),
    };
    (model, recognition, verdict)
}

/// The two ends share the descriptor, and the receiver is sold with other mice:
/// it is recognized only after it says that it is paired with a DEX.
pub fn classify_dex(
    link: DexLink,
    revision: Option<u16>,
    interfaces: &[Interface],
    descriptor: Option<&[u8; 32]>,
    paired: Option<bool>,
) -> (DeviceModel, Recognition) {
    if revision.is_some_and(|revision| revision != link.usb().revision)
        || descriptor.is_some_and(|descriptor| *descriptor != dex::DESCRIPTOR_SHA256)
        || paired == Some(false)
    {
        return (DeviceModel::Unknown, Recognition::Unsupported);
    }
    let complete = revision.is_some()
        && descriptor.is_some()
        && interfaces
            .iter()
            .any(|i| i.number == dex::CONTROL_INTERFACE && i.class == 3);
    if complete && (link == DexLink::Cable || paired == Some(true)) {
        (DeviceModel::LogitechSuperlight2Dex, Recognition::Recognized)
    } else {
        (DeviceModel::Unknown, Recognition::Inconclusive)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use identity::{ConfigNode, DescriptorEvidence, Evidence};

    fn interfaces() -> Vec<Interface> {
        vec![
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
        ]
    }

    fn vendor() -> Option<Vec<identity::Collection>> {
        Some(vec![identity::Collection {
            usage_page: 0xff1c,
            usage: 0x0092,
            report_ids: vec![4],
            input: true,
            output: true,
        }])
    }

    #[test]
    fn the_displayed_usb_id_is_the_one_that_recognized_the_candidate() {
        // REF-044: a Identificação mostra o ID da detecção, não um texto da tela.
        for candidate in [
            Candidate::Astro,
            Candidate::Vata,
            Candidate::Dex(DexLink::Cable),
            Candidate::Dex(DexLink::Receiver),
        ] {
            let id = candidate.usb_id();
            let (vendor, product) = id.split_once(':').unwrap();
            let vendor = u16::from_str_radix(vendor, 16).unwrap();
            let product = u16::from_str_radix(product, 16).unwrap();
            assert!(Candidate::from_usb(vendor, product) == Some(candidate));
        }
        assert_eq!(Candidate::Astro.usb_id(), "9886:002c");
        assert_eq!(Candidate::Vata.usb_id(), "0c45:5004");
    }

    #[test]
    fn a_receiver_is_the_mouse_only_after_it_names_the_dex() {
        use DexLink::{Cable, Receiver};
        use Recognition::{Inconclusive, Recognized, Unsupported};
        let control = [Interface {
            number: 2,
            class: 3,
            subclass: 0,
            protocol: 0,
        }];
        let known = Some(&dex::DESCRIPTOR_SHA256);
        for (link, revision, descriptor, paired, expected) in [
            (Cable, Some(0x3703), known, None, Recognized),
            (Cable, Some(0x3704), known, None, Unsupported),
            (Cable, Some(0x3703), None, None, Inconclusive),
            (
                Cable,
                Some(0x3703),
                Some(&ASTRO_DESCRIPTOR),
                None,
                Unsupported,
            ),
            (Receiver, Some(0x1404), known, None, Inconclusive),
            (Receiver, Some(0x1404), known, Some(false), Unsupported),
            (Receiver, Some(0x1404), known, Some(true), Recognized),
            (Receiver, Some(0x3703), known, Some(true), Unsupported),
        ] {
            let (model, recognition) = classify_dex(link, revision, &control, descriptor, paired);
            assert_eq!(recognition, expected);
            assert_eq!(
                model == DeviceModel::LogitechSuperlight2Dex,
                expected == Recognized
            );
        }
        let (_, partial) = classify_dex(Cable, Some(0x3703), &[], known, None);
        assert_eq!(partial, Inconclusive);
    }

    #[test]
    fn shared_usb_id_never_identifies_a_vata_without_matching_fingerprint() {
        assert!(Candidate::from_usb(0x0c45, 0x5004) == Some(Candidate::Vata));
        let unit = |revision, sha256| Evidence {
            revision,
            interfaces: interfaces(),
            config: ConfigNode::Found(Some(DescriptorEvidence {
                sha256,
                collections: vendor(),
            })),
        };
        for (evidence, expected) in [
            (
                Evidence {
                    revision: Some(0x0105),
                    interfaces: interfaces(),
                    config: ConfigNode::Found(None),
                },
                Recognition::Inconclusive,
            ),
            (
                unit(Some(0x0107), identity::DESCRIPTOR_SHA256),
                Recognition::Unsupported,
            ),
            (
                unit(Some(0x0105), ASTRO_DESCRIPTOR),
                Recognition::Unsupported,
            ),
            (
                unit(Some(0x0105), identity::DESCRIPTOR_SHA256),
                Recognition::Recognized,
            ),
        ] {
            let (model, recognition, _) = classify_vata(&evidence);
            assert_eq!(recognition, expected);
            assert_eq!(
                model == DeviceModel::RedragonVataProAbnt2,
                expected == Recognition::Recognized
            );
        }
        let mut partial = unit(Some(0x0105), identity::DESCRIPTOR_SHA256);
        partial.interfaces.remove(0);
        assert_eq!(classify_vata(&partial).1, Recognition::Inconclusive);
    }
}
