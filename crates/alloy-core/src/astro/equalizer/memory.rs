//! A50 slot banks and explicit memory mutations. No platform I/O.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::operations::OperationError;

use super::{
    EqBand, EqBands, factory_presets,
    save_preflight::{KnownNativeBanks, SaveBlock, SavePending},
};
use crate::astro::{
    HeadsetState,
    protocol::{Bank, Reply, Request},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqReport {
    ActiveSlot,
    Name(u8, Bank),
    Gains(u8),
    Band(u8, u8),
    Activate(u8),
    SetName(u8, [u8; 11]),
    SetGains(u8, [i8; 5]),
    SetBand(u8, EqBand),
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqReply {
    Slot(u8),
    Name {
        text: [u8; 11],
        unverified_payload: Option<[u8; EXTENDED_NAME_PAYLOAD]>,
    },
    Gains([i8; 5], [i8; 5]),
    Band {
        widths: [u16; 2],
        frequencies: [u16; 2],
    },
    Echo,
}

// Observed in a 52-byte GET body after the command and slot echoes.
const EXTENDED_NAME_PAYLOAD: usize = 50;

fn slot(value: u8) -> bool {
    (1..=3).contains(&value)
}

fn band(value: u8) -> bool {
    (1..=5).contains(&value)
}

impl EqReport {
    pub fn modifies(self) -> bool {
        matches!(
            self,
            Self::Activate(_)
                | Self::SetName(..)
                | Self::SetGains(..)
                | Self::SetBand(..)
                | Self::Save
        )
    }

    pub(crate) fn encode(self, report: &mut [u8]) -> Result<(), OperationError> {
        let (command, length, payload) = match self {
            Self::ActiveSlot => (0x6c, 0, [0; 14]),
            Self::Name(n, bank) if slot(n) => {
                let mut data = [0; 14];
                data[..2].copy_from_slice(&[n, u8::from(bank == Bank::Saved)]);
                (0x6e, 2, data)
            }
            Self::Gains(n) if slot(n) => {
                let mut data = [0; 14];
                data[0] = n;
                (0x69, 1, data)
            }
            Self::Band(n, b) if slot(n) && band(b) => {
                let mut data = [0; 14];
                data[..2].copy_from_slice(&[n, b]);
                (0x70, 2, data)
            }
            Self::Activate(n) if slot(n) => {
                let mut data = [0; 14];
                data[0] = n;
                (0x67, 1, data)
            }
            Self::SetName(n, name) if slot(n) => {
                let end = name.iter().position(|&byte| byte == 0).unwrap_or(11);
                if !name[..end].iter().all(|byte| (32..=126).contains(byte))
                    || name[end..].iter().any(|&byte| byte != 0)
                {
                    return Err(OperationError::Invalid);
                }
                let mut data = [0; 14];
                data[0] = n;
                data[1] = (end + 1) as u8;
                data[2..2 + end].copy_from_slice(&name[..end]);
                (0x6d, end + 3, data)
            }
            Self::SetGains(n, gains) if slot(n) && gains.iter().all(|g| (-7..=7).contains(g)) => {
                let mut data = [0; 14];
                data[0] = n;
                data[1..6].copy_from_slice(&gains.map(|gain| (gain + 12) as u8));
                (0x63, 6, data)
            }
            Self::SetBand(n, item) if slot(n) && band(item.index) && valid_band(item) => {
                let mut data = [0; 14];
                data[..2].copy_from_slice(&[n, item.index]);
                data[2..4].copy_from_slice(&item.bandwidth_raw.to_le_bytes());
                data[4..6].copy_from_slice(&item.frequency_hz.to_le_bytes());
                (0x6f, 6, data)
            }
            Self::Save => (0x61, 0, [0; 14]),
            _ => return Err(OperationError::Invalid),
        };
        report[..3].copy_from_slice(&[2, command, length as u8]);
        report[3..3 + length].copy_from_slice(&payload[..length]);
        Ok(())
    }

    pub(crate) fn decode(self, body: &[u8]) -> Result<EqReply, OperationError> {
        let malformed = OperationError::Malformed;
        match (self, body) {
            (Self::ActiveSlot, [n]) if slot(*n) => Ok(EqReply::Slot(*n)),
            (Self::Name(slot, _), [0x6e, n, data @ ..]) if *n == slot && !data.is_empty() => {
                let end = data
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(data.len());
                let bytes = &data[..end];
                if end > 11 || !bytes.iter().all(|byte| (32..=126).contains(byte)) {
                    return Err(malformed);
                }
                let unverified_payload = if data[end..].iter().any(|&byte| byte != 0) {
                    // Keep the complete payload for comparisons and recovery.
                    // SET_NAME has no established way to restore these bytes.
                    Some(data.try_into().map_err(|_| malformed)?)
                } else {
                    None
                };
                let mut text = [0; 11];
                text[..end].copy_from_slice(bytes);
                Ok(EqReply::Name {
                    text,
                    unverified_payload,
                })
            }
            (Self::Gains(slot), [0x69, n, data @ ..]) if *n == slot && data.len() == 10 => {
                if !data.iter().all(|byte| (5..=19).contains(byte)) {
                    return Err(malformed);
                }
                let [a, b, c, d, e, f, g, h, i, j] = <[u8; 10]>::try_from(data)
                    .map_err(|_| malformed)?
                    .map(|v| v as i8 - 12);
                Ok(EqReply::Gains([a, b, c, d, e], [f, g, h, i, j]))
            }
            (Self::Band(slot, band), [0x70, n, b, a, c, d, e, f, g, h, i])
                if *n == slot && *b == band =>
            {
                Ok(EqReply::Band {
                    widths: [u16::from_le_bytes([*a, *c]), u16::from_le_bytes([*d, *e])],
                    frequencies: [u16::from_le_bytes([*f, *g]), u16::from_le_bytes([*h, *i])],
                })
            }
            (Self::Activate(slot), [0x67, n, ..]) if *n == slot => Ok(EqReply::Echo),
            (Self::SetName(slot, _), [0x6d, n, ..]) if *n == slot => Ok(EqReply::Echo),
            (Self::SetGains(slot, _), [0x63, n, ..]) if *n == slot => Ok(EqReply::Echo),
            (Self::SetBand(slot, item), [0x6f, n, b, 0, ..]) if *n == slot && *b == item.index => {
                Ok(EqReply::Echo)
            }
            (Self::Save, [0x61, 0, ..]) => Ok(EqReply::Echo),
            _ => Err(malformed),
        }
    }
}

fn valid_band(item: EqBand) -> bool {
    (80..=15000).contains(&item.frequency_hz)
        && if matches!(item.index, 1 | 5) {
            item.bandwidth_raw == 0
        } else {
            (409..=12288).contains(&item.bandwidth_raw)
        }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EqSlotValues {
    pub name: String,
    pub bands: EqBands,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct EqSlotBanks {
    pub active: EqSlotValues,
    pub saved: EqSlotValues,
    #[serde(skip)]
    #[ts(skip)]
    unverified_name_payloads: [Option<[u8; EXTENDED_NAME_PAYLOAD]>; 2],
}

impl EqSlotBanks {
    pub fn can_rename(&self) -> bool {
        self.unverified_name_payloads.iter().all(Option::is_none) && valid_name(&self.active.name)
    }

    /// Opaque name bytes are compared, never written. A save must leave them as they are.
    pub fn opaque_names_match(&self) -> bool {
        self.unverified_name_payloads[0] == self.unverified_name_payloads[1]
    }

    /// Whether another reading kept the opaque name bytes of both banks.
    pub fn opaque_names_equal(&self, other: &Self) -> bool {
        self.unverified_name_payloads == other.unverified_name_payloads
    }

    pub fn active_matches_saved(&self) -> bool {
        self.active == self.saved
            && self.unverified_name_payloads[0] == self.unverified_name_payloads[1]
    }

    /// Used by the private bench backup. Raw name payloads are excluded from IPC.
    pub fn unverified_name_payload(&self, bank: Bank) -> Option<&[u8]> {
        let index = usize::from(bank == Bank::Saved);
        self.unverified_name_payloads[index]
            .as_ref()
            .map(<[_; EXTENDED_NAME_PAYLOAD]>::as_slice)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EqMemory {
    pub active_slot: u8,
    pub slots: [EqSlotBanks; 3],
}

fn powered(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
) -> Result<(), OperationError> {
    match query(Request::Status)? {
        Reply::Status(HeadsetState::On | HeadsetState::Docked) => Ok(()),
        Reply::Status(_) => Err(OperationError::NotAuthorized),
        _ => Err(OperationError::Malformed),
    }
}
fn eq(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
    op: EqReport,
) -> Result<EqReply, OperationError> {
    match query(Request::Equalizer(op))? {
        Reply::Equalizer(reply) => Ok(reply),
        _ => Err(OperationError::Malformed),
    }
}
pub fn read_active_slot(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
) -> Result<u8, OperationError> {
    powered(query)?;
    match eq(query, EqReport::ActiveSlot)? {
        EqReply::Slot(slot) => Ok(slot),
        _ => Err(OperationError::Malformed),
    }
}

pub fn read_memory(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
) -> Result<EqMemory, OperationError> {
    let active_slot = read_active_slot(query)?;
    let mut slots = Vec::with_capacity(3);
    for slot in 1..=3 {
        let mut names = Vec::with_capacity(2);
        let mut unverified_name_payloads = [None; 2];
        for (index, bank) in [Bank::Active, Bank::Saved].into_iter().enumerate() {
            let EqReply::Name {
                text,
                unverified_payload,
            } = eq(query, EqReport::Name(slot, bank))?
            else {
                return Err(OperationError::Malformed);
            };
            unverified_name_payloads[index] = unverified_payload;
            let name = String::from_utf8(text.to_vec()).map_err(|_| OperationError::Malformed)?;
            names.push(name.trim_end_matches('\0').to_owned());
        }
        let EqReply::Gains(active, saved) = eq(query, EqReport::Gains(slot))? else {
            return Err(OperationError::Malformed);
        };
        let mut bands = [Vec::with_capacity(5), Vec::with_capacity(5)];
        for index in 1..=5 {
            let EqReply::Band {
                widths,
                frequencies,
            } = eq(query, EqReport::Band(slot, index))?
            else {
                return Err(OperationError::Malformed);
            };
            for bank in 0..2 {
                bands[bank].push(EqBand {
                    index,
                    kind: EqBand::kind_at(index),
                    gain_db: [active, saved][bank][usize::from(index - 1)],
                    frequency_hz: frequencies[bank],
                    bandwidth_raw: widths[bank],
                });
            }
        }
        let make = |name, bands: Vec<EqBand>| {
            let array: [EqBand; 5] = bands.try_into().map_err(|_| OperationError::Malformed)?;
            Ok(EqSlotValues {
                name,
                bands: EqBands::try_from(array).map_err(|_| OperationError::Malformed)?,
            })
        };
        let [a, b] = bands;
        let [active_name, saved_name] = names.try_into().map_err(|_| OperationError::Malformed)?;
        slots.push(EqSlotBanks {
            active: make(active_name, a)?,
            saved: make(saved_name, b)?,
            unverified_name_payloads,
        });
    }
    if read_active_slot(query)? != active_slot {
        return Err(OperationError::Stale);
    }
    Ok(EqMemory {
        active_slot,
        slots: slots.try_into().map_err(|_| OperationError::Malformed)?,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EqMemoryIntent {
    Activate {
        slot: u8,
    },
    Apply {
        slot: u8,
        values: EqSlotValues,
    },
    Save {
        slot: u8,
        #[serde(default)]
        accepted: SavePending,
    },
    PowerCycle,
    Preview {
        slot: u8,
        bands: EqBands,
        preset: String,
    },
    EndPreview,
    KeepPreview,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EqPhysicalIntent {
    Activate {
        slot: u8,
    },
    ApplyBands {
        slot: u8,
        bands: EqBands,
    },
    Restore,
    /// One SAVE_VALUES to persist this slot, in use or not. It is only sent when
    /// `accepted` is exactly what else the readings before it show as pending.
    Save {
        slot: u8,
        #[serde(default)]
        accepted: SavePending,
    },
    /// REF-060: plays a preset in the slot in use, without saving. The first one
    /// keeps the bands the slot had, on disk, before any write.
    Preview {
        slot: u8,
        bands: EqBands,
        preset: String,
    },
    /// Gives the slot back the bands it had before the preview. An interrupted
    /// preview is left as it is. The backend owns the values.
    EndPreview,
    /// The user asked for the bands of an interrupted preview, over whatever the
    /// slot has now.
    RestorePreview,
    /// Leaves the previewed bands in the slot, as an edit not yet saved.
    KeepPreview,
}

impl EqPhysicalIntent {
    pub fn volatile_intent(&self, memory: &EqMemory) -> Result<EqMemoryIntent, OperationError> {
        let (slot, bands) = match self {
            Self::Activate { slot } => return Ok(EqMemoryIntent::Activate { slot: *slot }),
            Self::ApplyBands { slot, bands } => (*slot, *bands),
            Self::Restore
            | Self::Save { .. }
            | Self::Preview { .. }
            | Self::EndPreview
            | Self::RestorePreview
            | Self::KeepPreview => return Err(OperationError::Invalid),
        };
        if !self::slot(slot) {
            return Err(OperationError::Invalid);
        }
        let mut values = memory.slots[usize::from(slot - 1)].active.clone();
        values.bands = bands;
        Ok(EqMemoryIntent::Apply { slot, values })
    }
}

fn valid_name(name: &str) -> bool {
    name.len() <= 11 && name.bytes().all(|byte| (32..=126).contains(&byte))
}

pub fn demo_memory() -> EqMemory {
    let [a, mut b, mut c, ..] = factory_presets();
    b.name = "REFERENCE+".to_owned();
    b.bands = super::fixture(
        [7, 2, 1, 3, 2],
        [80, 122, 4048, 5489, 8696],
        [0, 5734, 7372, 10649, 0],
    );
    c.name.clear();
    let banks = |preset: super::EqPreset| {
        let active = EqSlotValues {
            name: preset.name,
            bands: preset.bands,
        };
        EqSlotBanks {
            active: active.clone(),
            saved: active,
            unverified_name_payloads: [None; 2],
        }
    };
    EqMemory {
        active_slot: 2,
        slots: [banks(a), banks(b), banks(c)],
    }
}

/// Orders the band writes to change the sound as few times as possible. A band at
/// 0 dB does not filter, by the calculated response: its frequency and width change
/// before its gain rises, or after it reaches 0 dB. With more than two audible writes
/// left, the bands go through 0 dB in one write and take their gains in another. A
/// live edit of a single band never needs that, so it is not interrupted.
fn plan_bands(slot: u8, active: &EqBands, target: &EqBands, ops: &mut Vec<EqReport>) {
    let gains = |bands: &EqBands| bands.as_array().map(|band| band.gain_db);
    let (from, to) = (gains(active), gains(target));
    let moved: Vec<EqBand> = active
        .as_array()
        .iter()
        .zip(target.as_array())
        .filter(|(before, after)| {
            before.frequency_hz != after.frequency_hz || before.bandwidth_raw != after.bandwidth_raw
        })
        .map(|(_, after)| *after)
        .collect();
    let index = |band: &EqBand| usize::from(band.index - 1);
    let (silent, sounding): (Vec<_>, Vec<_>) =
        moved.into_iter().partition(|band| from[index(band)] == 0);
    let audible: Vec<_> = sounding
        .iter()
        .map(index)
        .filter(|&band| to[band] != 0)
        .collect();
    let mut first = to;
    if audible.len() + usize::from(from != to) > 2 {
        for band in audible {
            first[band] = 0;
        }
    }
    let set = |band| EqReport::SetBand(slot, band);
    ops.extend(silent.into_iter().map(set));
    if first != from {
        ops.push(EqReport::SetGains(slot, first));
    }
    ops.extend(sounding.into_iter().map(set));
    if to != first {
        ops.push(EqReport::SetGains(slot, to));
    }
}

pub fn plan_volatile(
    memory: &EqMemory,
    intent: &EqMemoryIntent,
) -> Result<Vec<EqReport>, OperationError> {
    Ok(match intent {
        EqMemoryIntent::Activate { slot: n } if slot(*n) => {
            if *n == memory.active_slot {
                Vec::new()
            } else {
                vec![EqReport::Activate(*n)]
            }
        }
        EqMemoryIntent::Apply { slot: n, values } if slot(*n) => {
            let slot = &memory.slots[usize::from(*n - 1)];
            let active = &slot.active;
            let mut ops = Vec::new();
            if values.name != active.name {
                if !slot.can_rename() {
                    return Err(OperationError::NotAuthorized);
                }
                let bytes = values.name.as_bytes();
                if !valid_name(&values.name) {
                    return Err(OperationError::Invalid);
                }
                let mut name = [0; 11];
                name[..bytes.len()].copy_from_slice(bytes);
                ops.push(EqReport::SetName(*n, name));
            }
            plan_bands(*n, &active.bands, &values.bands, &mut ops);
            ops
        }
        _ => return Err(OperationError::Invalid),
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EqMemorySnapshot {
    pub availability: crate::Availability,
    pub memory: Option<EqMemory>,
    pub revision: Option<u32>,
    pub writable: bool,
    // SAVE_VALUES is enabled for this process and the observed firmware was validated.
    pub savable: bool,
    // Why the last requested save was refused before any transmission.
    pub save_block: Option<SaveBlock>,
    // What the global save would also persist, with `ConfirmationRequired`.
    pub save_pending: Option<SavePending>,
    pub recovery: Option<EqRecovery>,
    // A preset playing in a slot, or a preview that ended without giving it back.
    pub preview: Option<EqPreview>,
    // A private recovery record could not be written to disk.
    pub record_failure: Option<EqRecordFailure>,
    // A write the release grants was refused, or is unavailable, because the
    // firmware read on this instance is not the validated pair.
    pub firmware_unvalidated: bool,
    // The shared safety state of this process when it refused the operation.
    pub physical_safety: crate::safety::PhysicalSafety,
}

/// Which durable recovery record failed. Neither is retried automatically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EqRecordFailure {
    /// The backup or the pending record before a write. Nothing was sent.
    Backup,
    /// The confirmed or indeterminate outcome after SAVE_VALUES was sent. The
    /// pending record stays on disk without its outcome.
    Outcome,
    /// The aborted outcome of a save that was never sent. The device is
    /// unchanged, but the pending record stays on disk without its outcome.
    Abort,
    /// The per-boot USB blocks could not be read or stored. Physical writes stay
    /// refused and unreadable blocks quarantine every connection.
    UsbBlock,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EqRecovery {
    pub can_restore: bool,
    pub interrupted: bool,
    pub confirmed_writes: u32,
    pub pending_write: bool,
    // The interrupted operation was SAVE_VALUES. Its effect on flash is unknown.
    pub persistent: bool,
}

/// REF-060: a preset heard through the slot in use, over the bands it had.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct EqPreview {
    pub slot: u8,
    /// Name of the preset, for the notice of an interrupted preview.
    pub preset: String,
    /// The bands of the slot before the preview.
    pub original: EqBands,
    /// False when the preview was interrupted: the slot may still have the bands
    /// of the preset, and only an explicit request writes to it.
    pub live: bool,
}

impl EqMemorySnapshot {
    pub fn unavailable(availability: crate::Availability) -> Self {
        Self {
            availability,
            memory: None,
            revision: None,
            writable: false,
            savable: false,
            save_block: None,
            save_pending: None,
            recovery: None,
            preview: None,
            record_failure: None,
            firmware_unvalidated: false,
            physical_safety: Default::default(),
        }
    }
}

pub struct EqSimulation {
    pub memory: EqMemory,
    pub revision: u32,
    pub other_changes: bool,
    pub preview: Option<EqPreview>,
    /// The headset settings, in the same memory that a save persists.
    pub native: KnownNativeBanks,
}

impl Default for EqSimulation {
    fn default() -> Self {
        Self {
            memory: demo_memory(),
            revision: 0,
            other_changes: false,
            preview: None,
            native: super::save_preflight::simulated_native(),
        }
    }
}

impl EqSimulation {
    pub fn snapshot(&self) -> EqMemorySnapshot {
        EqMemorySnapshot {
            availability: crate::Availability::Available,
            memory: Some(self.memory.clone()),
            revision: Some(self.revision),
            writable: false,
            savable: true,
            save_block: None,
            save_pending: None,
            recovery: None,
            preview: self.preview.clone(),
            record_failure: None,
            firmware_unvalidated: false,
            physical_safety: Default::default(),
        }
    }

    pub fn operate(
        &mut self,
        expected: u32,
        intent: EqMemoryIntent,
    ) -> Result<EqMemorySnapshot, OperationError> {
        if expected != self.revision && intent != EqMemoryIntent::EndPreview {
            return Err(OperationError::Stale);
        }
        let intent = match intent {
            EqMemoryIntent::Preview {
                slot: target,
                bands,
                preset,
            } => return self.play(target, bands, preset),
            EqMemoryIntent::EndPreview => {
                let Some(preview) = self.preview.take() else {
                    return Ok(self.snapshot());
                };
                let mut values = self.memory.slots[usize::from(preview.slot - 1)]
                    .active
                    .clone();
                values.bands = preview.original;
                EqMemoryIntent::Apply {
                    slot: preview.slot,
                    values,
                }
            }
            EqMemoryIntent::KeepPreview => {
                self.preview.take().ok_or(OperationError::NotAuthorized)?;
                return Ok(self.snapshot());
            }
            // As in the headset: only the end of the preview reaches the memory.
            _ if self.preview.is_some() => return Err(OperationError::NotAuthorized),
            intent => intent,
        };
        let mut next = self.memory.clone();
        match intent {
            EqMemoryIntent::Save {
                slot: destination,
                accepted,
            } => {
                if self.other_changes {
                    return Err(OperationError::NotAuthorized);
                }
                // Same readiness rules as the physical save.
                let observation = super::save_preflight::SaveObservation {
                    eq: self.memory.clone(),
                    native: Some(self.native.clone()),
                };
                let blocked = match super::save_preflight::check_save(
                    [&observation, &observation],
                    destination,
                ) {
                    Ok(pending) if pending == accepted => None,
                    Ok(pending) => Some((SaveBlock::ConfirmationRequired, Some(pending))),
                    Err(block) => Some((block, None)),
                };
                if let Some((block, pending)) = blocked {
                    let mut snapshot = self.snapshot();
                    snapshot.save_block = Some(block);
                    snapshot.save_pending = pending;
                    return Ok(snapshot);
                }
                Request::Equalizer(EqReport::Save).encode()?;
                // Global, as measured on the bench: the accepted settings and the
                // other pending slots are persisted with the destination.
                next = self.persist();
            }
            EqMemoryIntent::PowerCycle => {
                for banks in &mut next.slots {
                    banks.active = banks.saved.clone();
                }
                self.native.revert();
                // Slot selection is independent. This model makes no claim about its retention by firmware.
            }
            intent => {
                let work = std::cell::RefCell::new(next);
                let observe = || Ok(work.borrow().clone());
                let transmit = |report| {
                    Request::Equalizer(report).encode()?;
                    update_volatile(&mut work.borrow_mut(), report)
                };
                next = verify_volatile(&self.memory, &intent, observe, transmit)
                    .map_err(|failure| failure.cause())?;
            }
        }
        if next != self.memory {
            self.revision = self.revision.checked_add(1).ok_or(OperationError::Stale)?;
            self.memory = next;
        }
        Ok(self.snapshot())
    }
}

impl EqSimulation {
    /// SAVE_VALUES: everything active becomes the saved configuration.
    fn persist(&mut self) -> EqMemory {
        self.native = self.native.saved();
        (1..=3).fold(self.memory.clone(), |memory, slot| {
            super::save_preflight::saved_slot(&memory, slot)
        })
    }

    /// Saves the headset settings alone, with the rules of the physical save (REF-058).
    pub fn save_settings(
        &mut self,
        accepted: &[super::save_preflight::PendingNative],
    ) -> Result<(), super::save_preflight::SettingsRefusal> {
        if self.preview.is_some() {
            return Err(super::save_preflight::SettingsRefusal::OtherPending);
        }
        let observation = super::save_preflight::SaveObservation {
            eq: self.memory.clone(),
            native: Some(self.native.clone()),
        };
        super::save_preflight::check_settings_save([&observation, &observation], accepted)?;
        self.memory = self.persist();
        Ok(())
    }

    fn play(
        &mut self,
        target: u8,
        bands: EqBands,
        preset: String,
    ) -> Result<EqMemorySnapshot, OperationError> {
        if target != self.memory.active_slot {
            return Err(OperationError::Stale);
        }
        let mut values = self.memory.slots[usize::from(target - 1)].active.clone();
        let previous = self.preview.take();
        let original = previous
            .as_ref()
            .map_or(values.bands, |preview| preview.original);
        values.bands = bands;
        let applied = self.operate(
            self.revision,
            EqMemoryIntent::Apply {
                slot: target,
                values,
            },
        );
        self.preview = if applied.is_ok() {
            Some(EqPreview {
                slot: target,
                preset,
                original,
                live: true,
            })
        } else {
            previous
        };
        applied.map(|_| self.snapshot())
    }
}

fn update_volatile(memory: &mut EqMemory, report: EqReport) -> Result<(), OperationError> {
    let slot = match report {
        EqReport::Activate(slot) => {
            memory.active_slot = slot;
            return Ok(());
        }
        EqReport::SetName(slot, _) | EqReport::SetGains(slot, _) | EqReport::SetBand(slot, _) => {
            slot
        }
        _ => return Err(OperationError::Invalid),
    };
    let active = &mut memory.slots[usize::from(slot - 1)].active;
    let mut bands = *active.bands.as_array();
    match report {
        EqReport::SetName(_, name) => {
            active.name = std::str::from_utf8(&name)
                .map_err(|_| OperationError::Invalid)?
                .trim_end_matches('\0')
                .to_owned();
        }
        EqReport::SetGains(_, gains) => {
            for (band, gain) in bands.iter_mut().zip(gains) {
                band.gain_db = gain;
            }
        }
        EqReport::SetBand(_, band) => {
            let target = &mut bands[usize::from(band.index - 1)];
            target.frequency_hz = band.frequency_hz;
            target.bandwidth_raw = band.bandwidth_raw;
        }
        _ => unreachable!(),
    }
    active.bands = EqBands::try_from(bands).map_err(|_| OperationError::Invalid)?;
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum VolatileFailure {
    BeforeWrite(OperationError),
    Interrupted {
        cause: OperationError,
        last_confirmed: Box<EqMemory>,
        confirmed_writes: usize,
        pending_write: bool,
    },
}

impl VolatileFailure {
    pub fn cause(&self) -> OperationError {
        match self {
            Self::BeforeWrite(error) | Self::Interrupted { cause: error, .. } => *error,
        }
    }
}

/// After an activation echo, wait for two observations of the requested slot
/// before reading the complete memory. Seeing a third slot or a reversal
/// after reaching the target is a conflict, not a reason to retry the SET.
pub fn await_active_slot(
    previous: u8,
    target: u8,
    mut observe: impl FnMut() -> Result<u8, OperationError>,
    mut pause: impl FnMut(),
) -> Result<(), OperationError> {
    let mut reached_target = false;
    for attempt in 0..8 {
        match observe()? {
            slot if slot == target => {
                if reached_target {
                    return Ok(());
                }
                reached_target = true;
            }
            slot if slot == previous && !reached_target => {}
            _ => return Err(OperationError::Stale),
        }
        if attempt < 7 {
            pause();
        }
    }
    Err(OperationError::Timeout)
}

/// Verify each intermediate state. No operation is retried on uncertain results.
/// The memory is observed twice before the first write and once after each write:
/// that readback also authorizes the next one.
pub fn verify_volatile(
    expected: &EqMemory,
    intent: &EqMemoryIntent,
    mut observe: impl FnMut() -> Result<EqMemory, OperationError>,
    transmit: impl FnMut(EqReport) -> Result<(), OperationError>,
) -> Result<EqMemory, VolatileFailure> {
    let confirmed = observe().map_err(VolatileFailure::BeforeWrite)?;
    if &confirmed != expected {
        return Err(VolatileFailure::BeforeWrite(OperationError::Stale));
    }
    let reports = plan_volatile(&confirmed, intent).map_err(VolatileFailure::BeforeWrite)?;
    verify_reports(confirmed, reports, observe, transmit)
}

pub fn verify_rollback(
    original: &EqMemory,
    confirmed: &EqMemory,
    mut observe: impl FnMut() -> Result<EqMemory, OperationError>,
    transmit: impl FnMut(EqReport) -> Result<(), OperationError>,
) -> Result<EqMemory, VolatileFailure> {
    let observed = observe().map_err(VolatileFailure::BeforeWrite)?;
    let reports = plan_owned_rollback(original, confirmed, &observed)
        .map_err(VolatileFailure::BeforeWrite)?;
    verify_reports(observed, reports, observe, transmit)
}

fn verify_reports(
    mut confirmed: EqMemory,
    reports: Vec<EqReport>,
    mut observe: impl FnMut() -> Result<EqMemory, OperationError>,
    mut transmit: impl FnMut(EqReport) -> Result<(), OperationError>,
) -> Result<EqMemory, VolatileFailure> {
    for (confirmed_writes, report) in reports.into_iter().enumerate() {
        let failure = |cause, pending_write: bool| {
            if confirmed_writes == 0 && !pending_write {
                return VolatileFailure::BeforeWrite(cause);
            }
            VolatileFailure::Interrupted {
                cause,
                last_confirmed: Box::new(confirmed.clone()),
                confirmed_writes,
                pending_write,
            }
        };
        let mut desired = confirmed.clone();
        update_volatile(&mut desired, report).map_err(|error| failure(error, false))?;
        // Later writes follow the readback of the previous one immediately. Reading
        // everything again would only make the intermediate sound last longer.
        if confirmed_writes == 0 && observe().map_err(VolatileFailure::BeforeWrite)? != confirmed {
            return Err(VolatileFailure::BeforeWrite(OperationError::Stale));
        }
        transmit(report).map_err(|error| {
            // The adapter only returns these three after a proven pre-send rejection.
            let pending = !matches!(
                error,
                OperationError::NotAuthorized
                    | OperationError::PermissionDenied
                    | OperationError::Stale
            );
            failure(error, pending)
        })?;
        let readback = observe().map_err(|error| failure(error, true))?;
        if readback != desired {
            return Err(failure(OperationError::Partial, true));
        }
        confirmed = readback;
    }
    Ok(confirmed)
}

/// Plan a separate rollback only from a complete readback matching every
/// confirmed intermediate value. A missing or contested observation needs
/// inspection, not another SET.
pub fn plan_owned_rollback(
    original: &EqMemory,
    confirmed: &EqMemory,
    observed: &EqMemory,
) -> Result<Vec<EqReport>, OperationError> {
    if observed != confirmed
        || original
            .slots
            .iter()
            .zip(&confirmed.slots)
            .any(|(before, after)| {
                before.saved != after.saved
                    || before.unverified_name_payloads != after.unverified_name_payloads
            })
    {
        return Err(OperationError::Stale);
    }
    let mut commands = Vec::new();
    for (index, before) in original.slots.iter().enumerate() {
        commands.extend(plan_volatile(
            observed,
            &EqMemoryIntent::Apply {
                slot: (index + 1) as u8,
                values: before.active.clone(),
            },
        )?);
    }
    commands.extend(plan_volatile(
        observed,
        &EqMemoryIntent::Activate {
            slot: original.active_slot,
        },
    )?);
    Ok(commands)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astro::transport::Gates;

    #[test]
    fn the_simulation_plays_ends_and_keeps_a_preview_without_saving() {
        let mut simulation = EqSimulation::default();
        let before = simulation.memory.clone();
        let play = |simulation: &mut EqSimulation, slot, index: usize| {
            let preset = &factory_presets()[index];
            simulation.operate(
                simulation.revision,
                EqMemoryIntent::Preview {
                    slot,
                    bands: preset.bands,
                    preset: preset.name.clone(),
                },
            )
        };
        assert_eq!(play(&mut simulation, 1, 1), Err(OperationError::Stale));
        play(&mut simulation, 2, 1).unwrap();
        let playing = play(&mut simulation, 2, 2).unwrap();
        let preview = playing.preview.unwrap();
        assert_eq!(preview.original, before.slots[1].active.bands);
        assert_eq!(
            simulation.memory.slots[1].active.bands,
            factory_presets()[2].bands
        );
        let revision = simulation.revision;
        for intent in [
            EqMemoryIntent::Activate { slot: 1 },
            EqMemoryIntent::Save {
                slot: 2,
                accepted: SavePending::default(),
            },
        ] {
            assert_eq!(
                simulation.operate(revision, intent),
                Err(OperationError::NotAuthorized)
            );
        }
        let ended = simulation.operate(0, EqMemoryIntent::EndPreview).unwrap();
        assert_eq!((ended.preview, &simulation.memory), (None, &before));

        play(&mut simulation, 2, 1).unwrap();
        let revision = simulation.revision;
        let kept = simulation
            .operate(revision, EqMemoryIntent::KeepPreview)
            .unwrap();
        assert_eq!(kept.preview, None);
        assert_eq!(
            simulation.memory.slots[1].active.bands,
            factory_presets()[1].bands
        );
        assert_eq!(simulation.memory.slots[1].saved, before.slots[1].saved);
    }

    #[test]
    fn wire_vectors_and_permissions_cover_all_eq_operations() {
        let memory = demo_memory();
        let items = [
            (EqReport::ActiveSlot, vec![2, 0x6c, 0]),
            (EqReport::Name(3, Bank::Saved), vec![2, 0x6e, 2, 3, 1]),
            (EqReport::Gains(1), vec![2, 0x69, 1, 1]),
            (EqReport::Band(2, 5), vec![2, 0x70, 2, 2, 5]),
            (EqReport::Activate(2), vec![2, 0x67, 1, 2]),
            (
                EqReport::SetName(2, [b'A', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                vec![2, 0x6d, 4, 2, 2, 65, 0],
            ),
            (
                EqReport::SetGains(3, [-7, -1, 0, 1, 7]),
                vec![2, 0x63, 6, 3, 5, 11, 12, 13, 19],
            ),
            (
                EqReport::SetBand(3, memory.slots[0].active.bands.as_array()[1]),
                vec![2, 0x6f, 6, 3, 2, 0, 32, 150, 1],
            ),
            (EqReport::Save, vec![2, 0x61, 0]),
        ];
        let gates = Gates {
            sidetone: true,
            noise_gate: true,
            alerts: true,
            ..Gates::READ_ONLY
        };
        for (op, prefix) in items {
            assert_eq!(
                &Request::Equalizer(op).encode().unwrap()[..prefix.len()],
                prefix
            );
            assert_eq!(gates.allows(Request::Equalizer(op)), !op.modifies());
        }
        assert!(
            EqReport::Gains(1)
                .decode(&[0x69, 2, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12])
                .is_err()
        );
        assert!(
            EqReport::Band(1, 2)
                .decode(&[0x70, 1, 2, 1, 0, 1, 0, 80, 0, 90])
                .is_err()
        );
    }

    #[test]
    fn bench_gates_are_independent_and_neither_can_save() {
        let activate = Gates {
            eq_activate_bench: true,
            ..Gates::READ_ONLY
        };
        let volatile = Gates {
            eq_volatile_bench: true,
            ..Gates::READ_ONLY
        };
        for (gate, activation, writing) in [(activate, true, false), (volatile, false, true)] {
            assert_eq!(
                gate.allows(Request::Equalizer(EqReport::Activate(1))),
                activation
            );
            assert_eq!(
                gate.allows(Request::Equalizer(EqReport::SetGains(1, [0; 5]))),
                writing
            );
            assert!(!gate.allows(Request::Equalizer(EqReport::Save)));
        }
    }

    fn memory_reader(memory: &EqMemory, request: Request) -> Reply {
        let get = |slot: u8| &memory.slots[usize::from(slot - 1)];
        Reply::Equalizer(match request {
            Request::Status => return Reply::Status(HeadsetState::On),
            Request::Equalizer(EqReport::ActiveSlot) => EqReply::Slot(memory.active_slot),
            Request::Equalizer(EqReport::Name(slot, bank)) => {
                let value = if bank == Bank::Active {
                    &get(slot).active
                } else {
                    &get(slot).saved
                };
                let mut bytes = [0; 11];
                bytes[..value.name.len()].copy_from_slice(value.name.as_bytes());
                EqReply::Name {
                    text: bytes,
                    unverified_payload: memory.slots[usize::from(slot - 1)]
                        .unverified_name_payloads[usize::from(bank == Bank::Saved)],
                }
            }
            Request::Equalizer(EqReport::Gains(slot)) => EqReply::Gains(
                get(slot).active.bands.as_array().map(|b| b.gain_db),
                get(slot).saved.bands.as_array().map(|b| b.gain_db),
            ),
            Request::Equalizer(EqReport::Band(slot, index)) => {
                let [a, b] = [&get(slot).active, &get(slot).saved]
                    .map(|values| values.bands.as_array()[usize::from(index - 1)]);
                EqReply::Band {
                    widths: [a.bandwidth_raw, b.bandwidth_raw],
                    frequencies: [a.frequency_hz, b.frequency_hz],
                }
            }
            _ => panic!("read issued a modifying command"),
        })
    }

    #[test]
    fn complete_reads_distinguish_banks_and_fail_closed_on_loss_or_change() {
        let mut snapshot = demo_memory();
        snapshot.slots[0].saved.name.clear();
        snapshot.slots[2].active = snapshot.slots[1].active.clone();
        assert_eq!(
            read_memory(&mut |req| Ok(memory_reader(&snapshot, req))).unwrap(),
            snapshot
        );
        for failure in [
            OperationError::Timeout,
            OperationError::PermissionDenied,
            OperationError::Disconnected,
            OperationError::Malformed,
        ] {
            assert_eq!(
                read_memory(&mut |req| {
                    if req == Request::Equalizer(EqReport::Band(3, 4)) {
                        Err(failure)
                    } else {
                        Ok(memory_reader(&snapshot, req))
                    }
                }),
                Err(failure)
            );
        }
        let mut first_slot = true;
        assert_eq!(
            read_memory(&mut |req| {
                if req == Request::Equalizer(EqReport::ActiveSlot)
                    && !std::mem::replace(&mut first_slot, false)
                {
                    return Ok(Reply::Equalizer(EqReply::Slot(3)));
                }
                Ok(memory_reader(&snapshot, req))
            }),
            Err(OperationError::Stale)
        );
    }

    #[test]
    fn explicit_simulated_application_save_and_power_cycle_preserve_banks() {
        let mut demo = EqSimulation::default();
        let original = demo.memory.clone();
        let values = original.slots[1].active.clone();
        demo.operate(
            0,
            EqMemoryIntent::Apply {
                slot: 3,
                values: values.clone(),
            },
        )
        .unwrap();
        assert_eq!(demo.memory.active_slot, original.active_slot);
        assert_eq!(demo.memory.slots[2].saved, original.slots[2].saved);
        let save = |slot| EqMemoryIntent::Save {
            slot,
            accepted: SavePending::default(),
        };
        assert_eq!(demo.operate(0, save(3)), Err(OperationError::Stale));
        assert_eq!(
            demo.operate(1, save(2)).unwrap().save_block,
            Some(SaveBlock::NothingToSave)
        );
        assert_eq!(demo.revision, 1);
        demo.other_changes = true;
        assert_eq!(demo.operate(1, save(3)), Err(OperationError::NotAuthorized));
        demo.other_changes = false;
        demo.operate(1, save(3)).unwrap();
        demo.operate(2, EqMemoryIntent::Activate { slot: 1 })
            .unwrap();
        demo.operate(3, EqMemoryIntent::PowerCycle).unwrap();
        assert_eq!(demo.memory.slots[2].saved, values);
        assert_eq!(demo.memory.slots[2].active, values);
        assert_eq!(demo.memory.active_slot, 1);
    }

    #[test]
    fn a_simulated_save_reaches_the_slot_in_use_and_asks_about_other_slots() {
        let mut demo = EqSimulation::default();
        let in_use = demo.memory.active_slot;
        let edit = |demo: &mut EqSimulation, slot: u8| {
            let mut values = demo.memory.slots[usize::from(slot - 1)].active.clone();
            let mut bands = *values.bands.as_array();
            bands[2].gain_db -= 1;
            values.bands = EqBands::try_from(bands).unwrap();
            demo.operate(demo.revision, EqMemoryIntent::Apply { slot, values })
                .unwrap();
        };
        edit(&mut demo, in_use);
        edit(&mut demo, 3);
        let save = |accepted| EqMemoryIntent::Save {
            slot: in_use,
            accepted,
        };
        let asked = demo
            .operate(demo.revision, save(SavePending::default()))
            .unwrap();
        assert_eq!(asked.save_block, Some(SaveBlock::ConfirmationRequired));
        let pending = asked.save_pending.unwrap();
        assert_eq!(pending.slots, [3]);
        assert!(!demo.memory.slots[1].active_matches_saved());

        let saved = demo.operate(demo.revision, save(pending)).unwrap();
        assert_eq!((saved.save_block, saved.save_pending), (None, None));
        assert!(demo.memory.slots[1].active_matches_saved());
        assert!(demo.memory.slots[2].active_matches_saved());
    }

    #[test]
    fn volatile_batch_never_retries_an_unconfirmed_command_or_writes_after_conflict() {
        let baseline = demo_memory();
        let intent = EqMemoryIntent::Activate { slot: 1 };
        let mut writes = 0;
        assert_eq!(
            verify_volatile(
                &baseline,
                &intent,
                || Ok(baseline.clone()),
                |_| {
                    writes += 1;
                    Err(OperationError::Timeout)
                }
            ),
            Err(VolatileFailure::Interrupted {
                cause: OperationError::Timeout,
                last_confirmed: Box::new(baseline.clone()),
                confirmed_writes: 0,
                pending_write: true,
            })
        );
        assert_eq!(writes, 1);

        let mut reads = 0;
        assert_eq!(
            verify_volatile(
                &baseline,
                &intent,
                || {
                    reads += 1;
                    let mut current = baseline.clone();
                    if reads > 1 {
                        current.slots[2].active.name = "External".into();
                    }
                    Ok(current)
                },
                |_| panic!("write after external edit")
            ),
            Err(VolatileFailure::BeforeWrite(OperationError::Stale))
        );
    }

    #[test]
    fn physical_names_keep_ascii_spaces_and_reject_unknown_padding() {
        let request = EqReport::Name(2, Bank::Active);
        let mut snapshot = demo_memory();
        snapshot.slots[1].active.name = "TEST ".to_owned();
        let values = read_memory(&mut |request| Ok(memory_reader(&snapshot, request))).unwrap();
        assert_eq!(values.slots[1].active.name, "TEST ");
        let observed = request.decode(&[0x6e, 2, b'T', b' ', 0, 0]).unwrap();
        let EqReply::Name {
            text: bytes,
            unverified_payload: None,
        } = observed
        else {
            unreachable!()
        };
        let write = Request::Equalizer(EqReport::SetName(2, bytes))
            .encode()
            .unwrap();
        assert_eq!(&write[3..8], &[2, 3, b'T', b' ', 0]);
        assert!(request.decode(&[0x6e, 2, b'T', 0, 7]).is_err());
    }

    #[test]
    fn physical_parameter_application_keeps_protected_names_and_can_be_restored() {
        let mut original = demo_memory();
        original.slots[0].unverified_name_payloads[1] = Some([1; EXTENDED_NAME_PAYLOAD]);
        let mut bands = *original.slots[0].active.bands.as_array();
        bands[2].gain_db += 1;
        bands[2].frequency_hz += 1;
        bands[2].bandwidth_raw += 1;
        let bands = EqBands::try_from(bands).unwrap();
        let apply = EqPhysicalIntent::ApplyBands { slot: 1, bands };
        // The slot in use is edited live like the others; unknown slots are not.
        assert!(matches!(
            EqPhysicalIntent::ApplyBands { slot: 2, bands }.volatile_intent(&original),
            Ok(EqMemoryIntent::Apply { slot: 2, values }) if values.bands == bands
        ));
        assert_eq!(
            EqPhysicalIntent::ApplyBands { slot: 4, bands }.volatile_intent(&original),
            Err(OperationError::Invalid)
        );

        let intent = apply.volatile_intent(&original).unwrap();
        let state = std::cell::RefCell::new(original.clone());
        let observe = || Ok(state.borrow().clone());
        let send = |report| {
            assert!(matches!(
                report,
                EqReport::SetGains(1, _) | EqReport::SetBand(1, _)
            ));
            update_volatile(&mut state.borrow_mut(), report)
        };
        let changed = verify_volatile(&original, &intent, observe, send).unwrap();
        assert_eq!(changed.slots[0].active.bands, bands);
        assert_eq!(changed.slots[0].saved, original.slots[0].saved);
        assert_eq!(
            verify_rollback(&original, &changed, observe, send),
            Ok(original)
        );
    }

    #[test]
    fn waits_for_slot_transition_without_retrying_or_accepting_external_changes() {
        let cases: &[(&[Result<u8, OperationError>], _)] = &[
            (&[Ok(3), Ok(3), Ok(2), Ok(2)], Ok(())),
            (&[Ok(3), Ok(1)], Err(OperationError::Stale)),
            (&[Ok(3), Ok(2), Ok(3)], Err(OperationError::Stale)),
            (&[Ok(3); 8], Err(OperationError::Timeout)),
            (
                &[Ok(3), Err(OperationError::PermissionDenied)],
                Err(OperationError::PermissionDenied),
            ),
        ];
        for (observations, expected) in cases {
            let mut observations = observations.iter().copied();
            assert_eq!(
                await_active_slot(3, 2, || observations.next().unwrap(), || {}),
                *expected
            );
            assert!(observations.next().is_none());
        }
    }

    #[test]
    fn extended_name_reply_preserves_opaque_bytes_in_each_bank_without_allowing_rename() {
        let baseline = demo_memory();
        let mut simulated_reply = [0; 52];
        simulated_reply[..2].copy_from_slice(&[0x6e, 1]);
        simulated_reply[2..13].copy_from_slice(b"TRIAL \0 XYZ");
        let sample = read_memory(&mut |request| {
            if request == Request::Equalizer(EqReport::Name(1, Bank::Active)) {
                return EqReport::Name(1, Bank::Active)
                    .decode(&simulated_reply)
                    .map(Reply::Equalizer);
            }
            Ok(memory_reader(&baseline, request))
        })
        .unwrap();
        let banks = &sample.slots[0];
        assert_eq!(banks.active.name, "TRIAL ");
        assert_eq!(
            banks.unverified_name_payload(Bank::Active),
            Some(&simulated_reply[2..])
        );
        assert_eq!(banks.unverified_name_payload(Bank::Saved), None);
        let mut equal_text = banks.clone();
        equal_text.saved = equal_text.active.clone();
        assert!(!equal_text.active_matches_saved());
        let observe = |memory: &EqMemory| super::super::save_preflight::SaveObservation {
            eq: memory.clone(),
            native: Some(super::super::save_preflight::simulated_native()),
        };
        let mut protected = sample.clone();
        protected.slots[0] = equal_text.clone();
        protected.active_slot = 3;
        let read = observe(&protected);
        assert_eq!(
            super::super::save_preflight::check_save([&read, &read], 1),
            Err(super::super::save_preflight::SaveBlock::ProtectedName)
        );
        equal_text.unverified_name_payloads[1] = equal_text.unverified_name_payloads[0];
        assert!(equal_text.active_matches_saved());
        // Same opaque bytes in both banks still forbid persisting a new name.
        protected.slots[0] = equal_text.clone();
        protected.slots[0].active.name = "OTHER".into();
        let read = observe(&protected);
        assert_eq!(
            super::super::save_preflight::check_save([&read, &read], 1),
            Err(super::super::save_preflight::SaveBlock::ProtectedName)
        );
        assert!(
            EqReport::Name(2, Bank::Active)
                .decode(&simulated_reply)
                .is_err()
        );
        let mut renamed = banks.active.clone();
        renamed.name = "RENAMED".into();
        assert_eq!(
            plan_volatile(
                &sample,
                &EqMemoryIntent::Apply {
                    slot: 1,
                    values: renamed
                }
            ),
            Err(OperationError::NotAuthorized)
        );
        assert!(
            plan_volatile(
                &sample,
                &EqMemoryIntent::Apply {
                    slot: 1,
                    values: banks.active.clone()
                }
            )
            .unwrap()
            .is_empty()
        );
        assert!(
            serde_json::to_string(banks)
                .unwrap()
                .find("unverified")
                .is_none()
        );
        let mut changed = sample.clone();
        changed.slots[0].unverified_name_payloads[0]
            .as_mut()
            .unwrap()[9] ^= 1;
        assert_ne!(
            sample, changed,
            "a comparação integral não pode perder bytes"
        );
    }

    #[test]
    fn interruption_before_second_write_preserves_own_confirmed_snapshot() {
        let backup = demo_memory();
        let mut draft = backup.slots[0].active.clone();
        draft.name = "TRIAL ".into();
        let mut bands = *draft.bands.as_array();
        bands[1].gain_db = 3;
        draft.bands = EqBands::try_from(bands).unwrap();
        let intent = EqMemoryIntent::Apply {
            slot: 1,
            values: draft,
        };
        let own = std::cell::RefCell::new(backup.clone());
        let mut writes = 0;
        let failure = verify_volatile(
            &backup,
            &intent,
            || Ok(own.borrow().clone()),
            |report| {
                // Proven pre-send rejection of the second write.
                if writes == 1 {
                    return Err(OperationError::PermissionDenied);
                }
                writes += 1;
                update_volatile(&mut own.borrow_mut(), report)
            },
        )
        .unwrap_err();
        assert_eq!(writes, 1);
        assert_eq!(own.borrow().slots[0].active.name, "TRIAL ");
        assert_eq!(
            failure,
            VolatileFailure::Interrupted {
                cause: OperationError::PermissionDenied,
                last_confirmed: Box::new(own.into_inner()),
                confirmed_writes: 1,
                pending_write: false,
            }
        );
    }

    fn edited(memory: &EqMemory, change: impl FnOnce(&mut [EqBand; 5])) -> EqMemoryIntent {
        let mut values = memory.slots[1].active.clone();
        let mut bands = *values.bands.as_array();
        change(&mut bands);
        values.bands = EqBands::try_from(bands).unwrap();
        EqMemoryIntent::Apply { slot: 2, values }
    }

    #[test]
    fn a_preset_changes_the_sound_at_most_twice_and_ends_with_its_bands() {
        let mut library: Vec<_> = factory_presets()
            .iter()
            .map(|preset| preset.bands)
            .collect();
        library.push(demo_memory().slots[1].active.bands);
        for from in &library {
            for to in &library {
                let mut memory = demo_memory();
                memory.slots[1].active.bands = *from;
                let intent = edited(&memory, |bands| *bands = *to.as_array());
                let mut audible = 0;
                for report in plan_volatile(&memory, &intent).unwrap() {
                    let before = *memory.slots[1].active.bands.as_array();
                    audible += usize::from(match report {
                        EqReport::SetGains(..) => true,
                        EqReport::SetBand(_, band) => {
                            before[usize::from(band.index - 1)].gain_db != 0
                        }
                        report => panic!("{report:?}"),
                    });
                    update_volatile(&mut memory, report).unwrap();
                }
                assert_eq!(memory.slots[1].active.bands, *to);
                assert!(
                    audible <= 2,
                    "{audible} mudanças audíveis: {from:?} → {to:?}"
                );
            }
        }
    }

    #[test]
    fn a_live_edit_of_one_band_never_mutes_it() {
        let memory = demo_memory();
        let plan = |change: fn(&mut [EqBand; 5])| {
            plan_volatile(&memory, &edited(&memory, change)).unwrap()
        };
        assert!(matches!(
            plan(|bands| bands[1].gain_db = 5)[..],
            [EqReport::SetGains(2, [7, 5, 1, 3, 2])]
        ));
        assert!(matches!(
            plan(|bands| bands[1].frequency_hz = 300)[..],
            [EqReport::SetBand(2, EqBand { index: 2, .. })]
        ));
        // Dragging a point changes both.
        assert!(matches!(
            plan(|bands| {
                bands[1].gain_db = 5;
                bands[1].frequency_hz = 300;
            })[..],
            [
                EqReport::SetGains(2, [7, 5, 1, 3, 2]),
                EqReport::SetBand(2, EqBand { index: 2, .. })
            ]
        ));
    }

    #[test]
    fn a_band_at_zero_moves_before_it_sounds() {
        let mut memory = demo_memory();
        let flat = edited(&memory, |bands| bands[2].gain_db = 0);
        for report in plan_volatile(&memory, &flat).unwrap() {
            update_volatile(&mut memory, report).unwrap();
        }
        let raise = edited(&memory, |bands| {
            bands[2].gain_db = 4;
            bands[2].frequency_hz = 1000;
        });
        assert!(matches!(
            plan_volatile(&memory, &raise).unwrap()[..],
            [
                EqReport::SetBand(2, EqBand { index: 3, .. }),
                EqReport::SetGains(..)
            ]
        ));
    }

    #[test]
    fn each_write_is_confirmed_by_one_readback_that_also_precedes_the_next() {
        use std::cell::{Cell, RefCell};

        let backup = demo_memory();
        let intent = edited(&backup, |bands| {
            *bands = *factory_presets()[4].bands.as_array()
        });
        let writes = plan_volatile(&backup, &intent).unwrap().len();
        assert!(writes > 2);
        // An external change after a readback is never confirmed as our own.
        for external in [None, Some(2)] {
            let hardware = RefCell::new(backup.clone());
            let (reads, sent) = (Cell::new(0), Cell::new(0));
            let result = verify_volatile(
                &backup,
                &intent,
                || {
                    reads.set(reads.get() + 1);
                    assert!(reads.get() <= 2 + sent.get());
                    Ok(hardware.borrow().clone())
                },
                |report| {
                    assert_eq!(reads.get(), 2 + sent.get());
                    sent.set(sent.get() + 1);
                    if external == Some(sent.get()) {
                        hardware.borrow_mut().active_slot = 3;
                    }
                    update_volatile(&mut hardware.borrow_mut(), report)
                },
            );
            if external.is_none() {
                assert_eq!(result, Ok(hardware.into_inner()));
                assert_eq!((sent.get(), reads.get()), (writes, 2 + writes));
            } else {
                assert!(matches!(
                    result,
                    Err(VolatileFailure::Interrupted {
                        cause: OperationError::Partial,
                        confirmed_writes: 1,
                        pending_write: true,
                        ..
                    })
                ));
                assert_eq!(sent.get(), 2);
            }
        }
    }

    #[test]
    fn external_saved_change_after_second_echo_keeps_last_own_state_and_backup() {
        use std::cell::RefCell;

        let backup = demo_memory();
        let mut values = backup.slots[0].active.clone();
        let mut bands = *values.bands.as_array();
        bands[1].gain_db += 1;
        bands[1].frequency_hz += 1;
        values.bands = EqBands::try_from(bands).unwrap();
        let intent = EqMemoryIntent::Apply { slot: 1, values };
        let reports = plan_volatile(&backup, &intent).unwrap();
        assert_eq!(reports.len(), 2);
        let mut first_confirmed = backup.clone();
        update_volatile(&mut first_confirmed, reports[0]).unwrap();
        let hardware = RefCell::new(backup.clone());
        let mut sent = Vec::new();
        let result = verify_volatile(
            &backup,
            &intent,
            || Ok(hardware.borrow().clone()),
            |report| {
                sent.push(report);
                let mut memory = hardware.borrow_mut();
                update_volatile(&mut memory, report)?;
                if sent.len() == 2 {
                    let saved = &mut memory.slots[2].saved;
                    let mut bands = *saved.bands.as_array();
                    bands[1].gain_db += 1;
                    saved.bands = EqBands::try_from(bands).unwrap();
                }
                Ok(())
            },
        );
        assert_eq!(sent, reports);
        assert_eq!(
            result,
            Err(VolatileFailure::Interrupted {
                cause: OperationError::Partial,
                last_confirmed: Box::new(first_confirmed.clone()),
                confirmed_writes: 1,
                pending_write: true,
            })
        );
        assert_eq!(backup, demo_memory());
        assert_eq!(
            plan_owned_rollback(&backup, &first_confirmed, &hardware.borrow()),
            Err(OperationError::Stale)
        );
    }

    #[test]
    fn rollback_rejects_opaque_backup_differences_even_when_readback_matches() {
        let mut backup = demo_memory();
        for bank in &mut backup.slots[1].unverified_name_payloads {
            let mut payload = [0; EXTENDED_NAME_PAYLOAD];
            payload[12] = 7;
            *bank = Some(payload);
        }
        let mut own = backup.clone();
        own.active_slot = 3;
        assert_eq!(
            plan_owned_rollback(&backup, &own, &own),
            Ok(vec![EqReport::Activate(2)])
        );
        for bank in 0..2 {
            let mut changed = own.clone();
            changed.slots[1].unverified_name_payloads[bank]
                .as_mut()
                .unwrap()[12] ^= 1;
            assert_eq!(
                plan_owned_rollback(&backup, &changed, &changed),
                Err(OperationError::Stale)
            );
        }
    }

    #[test]
    fn restore_plan_is_volatile_and_requires_an_unchanged_readback() {
        let mut demo = EqSimulation::default();
        let original = demo.memory.clone();
        demo.operate(0, EqMemoryIntent::Activate { slot: 3 })
            .unwrap();
        let confirmed = demo.memory.clone();
        assert_eq!(
            plan_owned_rollback(&original, &confirmed, &confirmed).unwrap(),
            [EqReport::Activate(2)]
        );
        demo.memory.slots[2].active.name = "External".to_owned();
        assert_eq!(
            plan_owned_rollback(&original, &confirmed, &demo.memory),
            Err(OperationError::Stale)
        );
    }
}
