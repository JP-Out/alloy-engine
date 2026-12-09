//! Local five-band ASTRO A50 Gen 4 presets. No device access.

mod exchange;
pub mod memory;
mod response;
pub mod save_preflight;

pub use exchange::{ASTROEQ_MAX_BYTES, export_astroeq, parse_astroeq};
pub use response::{EqResponsePoint, calculate_response};

use crate::{CommandError, settings::validated_name};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const PRESET_SCHEMA_VERSION: u32 = 1;
pub const Q12_SCALE: u16 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EqFilterKind {
    LowShelf,
    Peaking,
    HighShelf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqBand {
    pub index: u8,
    pub kind: EqFilterKind,
    pub gain_db: i8,
    pub frequency_hz: u16,
    pub bandwidth_raw: u16,
}

impl EqBand {
    pub const fn kind_at(index: u8) -> EqFilterKind {
        match index {
            1 => EqFilterKind::LowShelf,
            5 => EqFilterKind::HighShelf,
            _ => EqFilterKind::Peaking,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
pub struct EqBands([EqBand; 5]);

impl<'de> Deserialize<'de> for EqBands {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(<[EqBand; 5]>::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<[EqBand; 5]> for EqBands {
    type Error = &'static str;

    fn try_from(bands: [EqBand; 5]) -> Result<Self, Self::Error> {
        for (position, band) in bands.iter().enumerate() {
            let index = (position + 1) as u8;
            if band.index != index
                || band.kind != EqBand::kind_at(index)
                || !(-7..=7).contains(&band.gain_db)
                || !(80..=15_000).contains(&band.frequency_hz)
                || !match band.kind {
                    EqFilterKind::Peaking => (409..=12_288).contains(&band.bandwidth_raw),
                    _ => band.bandwidth_raw == 0,
                }
            {
                return Err("invalid ASTRO A50 Gen 4 band");
            }
        }
        Ok(Self(bands))
    }
}

impl EqBands {
    pub fn as_array(&self) -> &[EqBand; 5] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EqPresetOrigin {
    Factory,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EqPreset {
    pub id: String,
    pub origin: EqPresetOrigin,
    pub name: String,
    pub schema_version: u32,
    pub revision: u32,
    pub bands: EqBands,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqPresetDraft {
    pub name: String,
    pub bands: EqBands,
}

impl EqPresetDraft {
    pub fn validated(self) -> Result<Self, CommandError> {
        Ok(Self {
            name: validated_name(&self.name)?,
            bands: self.bands,
        })
    }
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EqImportPreview {
    pub text: String,
    pub draft: EqPresetDraft,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqPresetKey {
    pub id: String,
    pub expected_revision: u32,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqPresetEdit {
    pub preset: EqPresetKey,
    pub bands: EqBands,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqPresetNamedAction {
    pub preset: EqPresetKey,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqResponseRequest {
    pub bands: EqBands,
    pub sample_count: u16,
}

const fn fixture(gains: [i8; 5], frequencies: [u16; 5], widths: [u16; 5]) -> EqBands {
    let mut bands = [EqBand {
        index: 1,
        kind: EqFilterKind::LowShelf,
        gain_db: 0,
        frequency_hz: 80,
        bandwidth_raw: 0,
    }; 5];
    let mut position = 0;
    while position < bands.len() {
        let index = (position + 1) as u8;
        bands[position] = EqBand {
            index,
            kind: EqBand::kind_at(index),
            gain_db: gains[position],
            frequency_hz: frequencies[position],
            bandwidth_raw: widths[position],
        };
        position += 1;
    }
    EqBands(bands)
}

// Raw values transcribed from the documented Command Center captures.
const FACTORY_PRESETS: [(&str, &str, EqBands); 5] = [
    (
        "factory-astro",
        "ASTRO",
        fixture(
            [6, -5, 0, 7, 7],
            [90, 406, 783, 4001, 7001],
            [0, 8192, 8192, 8192, 0],
        ),
    ),
    (
        "factory-pro",
        "PRO",
        fixture(
            [5, -2, 1, 7, 1],
            [95, 406, 783, 3901, 6339],
            [0, 8192, 8192, 2048, 0],
        ),
    ),
    (
        "factory-media",
        "MEDIA",
        fixture(
            [0, -3, 0, 2, 4],
            [95, 406, 783, 3901, 6339],
            [0, 8192, 8192, 6963, 0],
        ),
    ),
    (
        "factory-studio",
        "STUDIO",
        fixture(
            [0, 0, 0, 5, 7],
            [95, 419, 783, 3499, 6100],
            [0, 4096, 8192, 4096, 0],
        ),
    ),
    (
        "factory-a50-mod-kit",
        "A50 MOD KIT",
        fixture(
            [-5, -7, 5, -7, 5],
            [200, 325, 2753, 6691, 11002],
            [0, 6963, 8192, 2048, 0],
        ),
    ),
];

pub fn factory_presets() -> [EqPreset; 5] {
    FACTORY_PRESETS.map(|(id, name, bands)| EqPreset {
        id: id.to_owned(),
        origin: EqPresetOrigin::Factory,
        name: name.to_owned(),
        schema_version: PRESET_SCHEMA_VERSION,
        revision: 0,
        bands,
    })
}

#[cfg(test)]
mod tests;
