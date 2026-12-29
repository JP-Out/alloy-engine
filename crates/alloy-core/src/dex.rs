//! Logitech G PRO X SUPERLIGHT 2 DEX: DPI levels, LOD and report rate (REF-050).
//!
//! An adjustment is live at once and never touches the memory of the mouse.
//! The profile sector is written only by `Session::save`, on an explicit
//! request, and only at the points proven on the bench (`LOGITECH_DEX.md`).

pub mod fixture;
pub mod hidpp;
pub mod profile;
pub mod session;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{DeviceId, InventorySource, astro::AstroBattery};

pub const LEVELS: usize = 5;

/// LOD codes confirmed on the bench. Their unit is unknown.
pub const LODS: [u8; 2] = [1, 2];

/// How the current reading of the mouse arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DexLink {
    Cable,
    Receiver,
}

/// USB identity of each end that the bench validated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbIdentity {
    pub vendor: u16,
    pub product: u16,
    pub revision: u16,
}

/// Control interface, the same on the mouse and on the receiver. Movement and
/// buttons travel on the others, which are never opened.
pub const CONTROL_INTERFACE: u8 = 2;

/// SHA-256 of the report descriptor of the control interface, on both ends.
pub const DESCRIPTOR_SHA256: [u8; 32] = [
    0xd0, 0xee, 0xed, 0x76, 0xea, 0x11, 0xef, 0x95, 0x8a, 0x19, 0x92, 0x63, 0xe9, 0xbe, 0x1a, 0x53,
    0x99, 0xe7, 0x36, 0x5c, 0x45, 0xd5, 0xc2, 0x72, 0x6d, 0x1e, 0x67, 0x78, 0x14, 0x09, 0x12, 0xee,
];

impl DexLink {
    pub const fn usb(self) -> UsbIdentity {
        let (product, revision) = match self {
            Self::Cable => (0xc0a0, 0x3703),
            Self::Receiver => (0xc54d, 0x1404),
        };
        UsbIdentity {
            vendor: 0x046d,
            product,
            revision,
        }
    }

    /// Indices of the report rates announced on this link.
    fn rate_count(self) -> u8 {
        match self {
            Self::Cable => 4,
            Self::Receiver => 7,
        }
    }

    pub fn rates(self) -> Vec<u32> {
        (0..self.rate_count()).map(rate_hz).collect()
    }

    pub fn rate_index(self, hz: u32) -> Option<u8> {
        (0..self.rate_count()).find(|index| rate_hz(*index) == hz)
    }
}

/// Index 0 is 125 Hz and each next one doubles it.
pub fn rate_hz(index: u8) -> u32 {
    125 << index
}

/// DPI values from `from` to `to`, both included, in steps of `step`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DpiRange {
    pub from: u16,
    pub to: u16,
    pub step: u16,
}

const fn range(from: u16, to: u16, step: u16) -> DpiRange {
    DpiRange { from, to, step }
}

/// Announced by both axes, on both links. Neighbouring ranges share an end.
pub const DPI: [DpiRange; 9] = [
    range(100, 200, 1),
    range(200, 500, 2),
    range(500, 1_000, 5),
    range(1_000, 2_000, 10),
    range(2_000, 5_000, 20),
    range(5_000, 10_000, 50),
    range(10_000, 20_000, 100),
    range(20_000, 32_000, 125),
    range(32_000, 44_000, 200),
];

pub fn dpi_allowed(value: u16) -> bool {
    DPI.iter()
        .any(|r| (r.from..=r.to).contains(&value) && (value - r.from).is_multiple_of(r.step))
}

/// One DPI level of the profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub x: u16,
    pub y: u16,
    pub lod: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DexLevel {
    pub x: u16,
    pub y: u16,
    pub lod: u8,
    /// Differs from the memory of the mouse.
    pub pending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DexSettings {
    pub levels: Vec<DexLevel>,
    /// Index of the level in use, open for editing.
    pub selected: u8,
    /// Report rate of the current link, in Hz.
    pub rate: u32,
    pub rate_pending: bool,
    pub rates: Vec<u32>,
    /// Something pending can be saved. False with a pending value only where
    /// the save is not proven on the bench yet, or after an unconfirmed one.
    pub savable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DexSave {
    Idle,
    Saving,
    /// The memory was reread and still holds the previous values.
    Failed,
    /// Not enough charge to write. Nothing was sent to the memory.
    LowBattery,
    /// The result is unknown. Nothing else is written on this connection.
    Unconfirmed,
}

/// What identifies the unit in use. The serial number never enters here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DexIdentity {
    /// Of what is plugged into the computer: the receiver or the mouse.
    pub link: DexLink,
    pub usb_id: String,
    pub usb_revision: String,
    /// `None` while the mouse does not answer.
    pub application: Option<String>,
    pub bootloader: Option<String>,
    /// `None` by cable: the receiver is not the one in use.
    pub receiver: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DexSnapshot {
    pub source: InventorySource,
    pub id: DeviceId,
    pub generation: u32,
    pub revision: u32,
    /// `None` while the mouse does not answer.
    pub link: Option<DexLink>,
    pub battery: Option<AstroBattery>,
    /// `None` with nothing plugged in.
    pub identity: Option<DexIdentity>,
    pub dpi: Vec<DpiRange>,
    pub lods: Vec<u8>,
    /// Only from the current reading, never the last known values.
    pub settings: Option<DexSettings>,
    pub save: DexSave,
    /// Whether this mouse takes adjustments. The real one is only read.
    pub adjustable: bool,
    /// The last adjustment was not confirmed by the mouse.
    pub change_failed: bool,
}

/// One finished gesture. `level` is the one shown when it was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DexIntent {
    SelectLevel { level: u8 },
    Dpi { level: u8, x: u16, y: u16 },
    Lod { level: u8, lod: u8 },
    Rate { hz: u32 },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_domain_has_the_957_values_the_mouse_announces() {
        let values = (0..=u16::MAX).filter(|value| dpi_allowed(*value)).count();
        assert_eq!(values, 957);
        assert!(dpi_allowed(100) && dpi_allowed(805) && dpi_allowed(44_000));
        assert!(!dpi_allowed(99) && !dpi_allowed(801) && !dpi_allowed(1_205));
        assert!(DPI.windows(2).all(|pair| pair[0].to == pair[1].from));
    }

    #[test]
    fn each_link_offers_only_its_own_rates() {
        assert_eq!(DexLink::Cable.rates(), [125, 250, 500, 1_000]);
        assert_eq!(DexLink::Receiver.rates().last(), Some(&8_000));
        assert_eq!(DexLink::Cable.rate_index(1_000), Some(3));
        assert_eq!(DexLink::Receiver.rate_index(8_000), Some(6));
        assert_eq!(DexLink::Cable.rate_index(2_000), None);
    }
}
