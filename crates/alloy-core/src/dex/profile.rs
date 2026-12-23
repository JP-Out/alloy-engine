//! The 255-byte sector of an onboard profile, format 7 (`PERFIL.md`).
//!
//! Only the report rates, the five levels and the checksum are ever changed.
//! Every other byte is copied from the image that was read.

use super::{DexLink, LEVELS, Level};

pub const SECTOR: usize = 255;
pub type Sector = [u8; SECTOR];

const RECEIVER_RATE: usize = 0;
const CABLE_RATE: usize = 1;
const FIRST_LEVEL: usize = 4;
const LEVEL_SIZE: usize = 5;
const CHECKSUM: usize = 253;

/// The part of a profile that Alloy edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub levels: [Level; LEVELS],
    receiver_rate: u8,
    cable_rate: u8,
}

impl Profile {
    /// `None` if the checksum or a value is not one the bench confirmed.
    pub fn read(sector: &Sector) -> Option<Self> {
        if sector[CHECKSUM..] != checksum(sector) {
            return None;
        }
        let levels = std::array::from_fn(|index| {
            let at = FIRST_LEVEL + index * LEVEL_SIZE;
            Level {
                x: u16::from_le_bytes([sector[at], sector[at + 1]]),
                y: u16::from_le_bytes([sector[at + 2], sector[at + 3]]),
                lod: sector[at + 4],
            }
        });
        let profile = Self {
            levels,
            receiver_rate: sector[RECEIVER_RATE],
            cable_rate: sector[CABLE_RATE],
        };
        let known = profile.receiver_rate < DexLink::Receiver.rate_count()
            && profile.cable_rate < DexLink::Cable.rate_count()
            && levels
                .iter()
                .all(|level| super::dpi_allowed(level.x) && super::dpi_allowed(level.y));
        known.then_some(profile)
    }

    /// `base` with the values of this profile and a new checksum.
    pub fn write(&self, base: &Sector) -> Sector {
        let mut sector = *base;
        sector[RECEIVER_RATE] = self.receiver_rate;
        sector[CABLE_RATE] = self.cable_rate;
        for (index, level) in self.levels.iter().enumerate() {
            let at = FIRST_LEVEL + index * LEVEL_SIZE;
            sector[at..at + 2].copy_from_slice(&level.x.to_le_bytes());
            sector[at + 2..at + 4].copy_from_slice(&level.y.to_le_bytes());
            sector[at + 4] = level.lod;
        }
        let sum = checksum(&sector);
        sector[CHECKSUM..].copy_from_slice(&sum);
        sector
    }

    pub fn rate(&self, link: DexLink) -> u8 {
        match link {
            DexLink::Cable => self.cable_rate,
            DexLink::Receiver => self.receiver_rate,
        }
    }

    pub fn set_rate(&mut self, link: DexLink, index: u8) {
        match link {
            DexLink::Cable => self.cable_rate = index,
            DexLink::Receiver => self.receiver_rate = index,
        }
    }
}

/// CRC-16/IBM-3740 of the bytes before the checksum, big-endian.
fn checksum(sector: &Sector) -> [u8; 2] {
    crc(&sector[..CHECKSUM]).to_be_bytes()
}

fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xffff, |sum, byte| {
        (0..8).fold(sum ^ u16::from(*byte) << 8, |sum, _| {
            if sum & 0x8000 == 0 {
                sum << 1
            } else {
                sum << 1 ^ 0x1021
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dex::fixture::factory_sector;

    #[test]
    fn checksum_matches_the_reference_vector() {
        assert_eq!(crc(b"123456789"), 0x29b1);
    }

    #[test]
    fn a_profile_changes_only_its_fields_and_the_checksum() {
        let base = factory_sector();
        let mut profile = Profile::read(&base).unwrap();
        assert_eq!(profile.write(&base), base);
        profile.levels[1].x = 1_210;
        profile.set_rate(DexLink::Cable, 2);
        let next = profile.write(&base);
        let changed: Vec<_> = (0..SECTOR).filter(|i| base[*i] != next[*i]).collect();
        assert!(changed.iter().all(|i| [1, 9, 10, 253, 254].contains(i)));
        assert_eq!(&next[9..11], &[0xba, 0x04]);
        assert_eq!(Profile::read(&next), Some(profile));
    }

    #[test]
    fn a_damaged_or_unknown_sector_is_not_a_profile() {
        let mut damaged = factory_sector();
        damaged[4] ^= 1;
        assert_eq!(Profile::read(&damaged), None);
        let mut unknown = factory_sector();
        unknown[4..6].copy_from_slice(&801_u16.to_le_bytes());
        let sum = checksum(&unknown);
        unknown[CHECKSUM..].copy_from_slice(&sum);
        assert_eq!(Profile::read(&unknown), None);
    }
}
