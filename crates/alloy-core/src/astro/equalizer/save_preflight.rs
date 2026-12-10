//! Known-field comparisons around SAVE_VALUES. No transport access.

use super::{EqBands, memory::EqMemory};
use crate::astro::{NativeNoiseGate, NativePercent};
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnownNativeBanks {
    /// HID sliders 0–3, in mic/chat/game/aux order, followed by slider 4 (mic gain).
    pub sliders: [NativePercent; 5],
    pub sidetone: NativePercent,
    pub alerts: NativePercent,
    pub noise_gate: NativeNoiseGate,
    pub mic_eq: [u8; 2],
    pub default_balance: [u8; 2],
}

impl KnownNativeBanks {
    fn valid_and_clean(&self) -> bool {
        self.sliders
            .iter()
            .chain([&self.sidetone, &self.alerts])
            .all(|pair| pair.active == pair.saved && pair.active <= 100)
            && self.noise_gate.active == self.noise_gate.saved
            && self.mic_eq[0] == self.mic_eq[1]
            && self.mic_eq[0] <= 2
            && self.default_balance[0] == self.default_balance[1]
    }
}

/// Judge only whether the observed native banks are stable and clean.
/// An exact match leaves the firmware scope unverified.
pub fn check_native_baseline([first, second]: [&KnownNativeBanks; 2]) -> KnownScopeCheck {
    if first != second {
        KnownScopeCheck::UnstableRead
    } else if !first.valid_and_clean() {
        KnownScopeCheck::DirtyBaseline
    } else {
        KnownScopeCheck::ScopeUnverified
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveObservation {
    pub eq: EqMemory,
    pub native: Option<KnownNativeBanks>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum KnownScopeCheck {
    IncompleteNativeRead,
    UnstableRead,
    DirtyBaseline,
    InvalidGainChange,
    UnexpectedChange,
    ScopeUnverified,
}

/// Checks two complete baseline reads and two immediately preceding candidate reads.
/// Even an exact match carries no authority to send a report: the firmware's
/// full set of persistent fields has not been established.
pub fn check_known_gain_trial(
    [baseline, baseline_again]: [&SaveObservation; 2],
    [candidate, candidate_again]: [&SaveObservation; 2],
    slot: u8,
    band: u8,
    gain_db: i8,
) -> KnownScopeCheck {
    use KnownScopeCheck::*;

    let (Some(native), Some(other_native), Some(current_native), Some(_)) = (
        &baseline.native,
        &baseline_again.native,
        &candidate.native,
        &candidate_again.native,
    ) else {
        return IncompleteNativeRead;
    };
    if baseline != baseline_again || candidate != candidate_again {
        return UnstableRead;
    }
    if check_native_baseline([native, other_native]) == DirtyBaseline
        || !baseline
            .eq
            .slots
            .iter()
            .all(|banks| banks.active_matches_saved())
    {
        return DirtyBaseline;
    }
    if !(1..=3).contains(&baseline.eq.active_slot)
        || !(1..=3).contains(&slot)
        || slot == baseline.eq.active_slot
        || !(1..=5).contains(&band)
    {
        return InvalidGainChange;
    }
    let mut expected = baseline.eq.clone();
    let target = &mut expected.slots[usize::from(slot - 1)].active.bands;
    let mut bands = *target.as_array();
    let gain = &mut bands[usize::from(band - 1)].gain_db;
    if gain.abs_diff(gain_db) != 1 {
        return InvalidGainChange;
    }
    *gain = gain_db;
    let Ok(bands) = EqBands::try_from(bands) else {
        return InvalidGainChange;
    };
    *target = bands;

    if candidate.eq != expected || current_native != native {
        return UnexpectedChange;
    }
    ScopeUnverified
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astro::{NoiseGate, equalizer::memory::demo_memory};

    fn clean() -> SaveObservation {
        let pair = NativePercent {
            active: 20,
            saved: 20,
        };
        SaveObservation {
            eq: demo_memory(),
            native: Some(KnownNativeBanks {
                sliders: [pair; 5],
                sidetone: pair,
                alerts: pair,
                noise_gate: NativeNoiseGate {
                    active: NoiseGate::Home,
                    saved: NoiseGate::Home,
                },
                mic_eq: [2, 2],
                default_balance: [126, 126],
            }),
        }
    }

    fn pending_gain(observation: &mut SaveObservation, slot: usize, delta: i8) {
        let mut bands = *observation.eq.slots[slot].active.bands.as_array();
        bands[2].gain_db += delta;
        observation.eq.slots[slot].active.bands = EqBands::try_from(bands).unwrap();
    }

    #[test]
    fn save_check_allows_only_the_pending_inactive_destination() {
        use SaveBlock::*;
        let clean = clean();
        assert_eq!(
            check_save([&clean, &clean], 1, clean.eq.active_slot),
            Err(NothingToSave)
        );
        assert_eq!(
            check_save([&clean, &clean], 2, clean.eq.active_slot),
            Err(InvalidTarget)
        );
        assert_eq!(
            check_save([&clean, &clean], 4, clean.eq.active_slot),
            Err(InvalidTarget)
        );

        let mut candidate = clean.clone();
        pending_gain(&mut candidate, 0, 1);
        let expected = check_save([&candidate, &candidate], 1, candidate.eq.active_slot).unwrap();
        assert_eq!(expected.slots[0].saved, candidate.eq.slots[0].active);
        assert_eq!(expected.slots[1..], candidate.eq.slots[1..]);
        assert_eq!(
            check_save([&clean, &candidate], 1, clean.eq.active_slot),
            Err(UnstableRead)
        );
        assert_eq!(
            check_save([&candidate, &candidate], 3, candidate.eq.active_slot),
            Err(PendingOutsideTarget)
        );

        let mut native = candidate.clone();
        native.native.as_mut().unwrap().default_balance[0] = 120;
        assert_eq!(
            check_save([&native, &native], 1, native.eq.active_slot),
            Err(NativePending)
        );
        native.native = None;
        assert_eq!(
            check_save([&native, &native], 1, native.eq.active_slot),
            Err(NativePending)
        );

        let mut renamed = candidate.clone();
        renamed.eq.slots[0].active.name = "ALLOY".into();
        assert!(check_save([&renamed, &renamed], 1, renamed.eq.active_slot).is_ok());
    }

    #[test]
    fn only_the_approved_volatile_gain_matches_and_scope_stays_blocked() {
        use KnownScopeCheck::*;
        let mut baseline = clean();
        let mut candidate = clean();
        let mut bands = *candidate.eq.slots[0].active.bands.as_array();
        let gain = bands[2].gain_db + 1;
        bands[2].gain_db = gain;
        candidate.eq.slots[0].active.bands = EqBands::try_from(bands).unwrap();
        let compare = |base: &SaveObservation, next: &SaveObservation| {
            check_known_gain_trial([base, base], [next, next], 1, 3, gain)
        };
        assert_eq!(compare(&baseline, &candidate), ScopeUnverified);
        assert_eq!(
            check_known_gain_trial([&baseline, &baseline], [&candidate, &baseline], 1, 3, gain),
            UnstableRead
        );

        candidate.eq.slots[1].saved.name.push('X');
        assert_eq!(compare(&baseline, &candidate), UnexpectedChange);
        candidate.eq.slots[1].saved.name.pop();
        candidate.native.as_mut().unwrap().sliders[3].active += 1;
        assert_eq!(compare(&baseline, &candidate), UnexpectedChange);
        baseline.native.as_mut().unwrap().mic_eq[0] = 1;
        assert_eq!(compare(&baseline, &candidate), DirtyBaseline);
        baseline.native = None;
        assert_eq!(compare(&baseline, &candidate), IncompleteNativeRead);
    }
}

/// Firmware pair exercised by the Gate 6B.2 persistence trial (A50 Gen 4 PC/Xbox).
/// Any other combination keeps SAVE_VALUES disabled.
pub const VALIDATED_BASE_FIRMWARE: (u32, u8) = (40372, 43);
pub const VALIDATED_HEADSET_FIRMWARE: (u32, u8) = (39964, 43);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SaveBlock {
    /// The two reads before the save were not identical.
    UnstableRead,
    /// A known native pair is pending, out of range or unread.
    NativePending,
    /// The destination is missing or currently in use.
    InvalidTarget,
    /// Another slot holds active values that the global save would persist.
    PendingOutsideTarget,
    /// Opaque name bytes differ between banks, or a protected name would change.
    ProtectedName,
    /// The destination already matches its saved bank.
    NothingToSave,
    /// The slot in use differs from the authorized reference: an activation is
    /// unresolved. SAVE_VALUES is global and its effect on the selection is unproven.
    ActiveSlotChanged,
    /// The shared safety root holds a pending save of this boot without an
    /// outcome, written by this or another process or channel.
    PendingRecord,
}

/// Clean native banks for the explicitly simulated inventory only.
pub fn simulated_native() -> KnownNativeBanks {
    let pair = NativePercent {
        active: 50,
        saved: 50,
    };
    KnownNativeBanks {
        sliders: [pair; 5],
        sidetone: pair,
        alerts: pair,
        noise_gate: NativeNoiseGate {
            active: crate::astro::NoiseGate::Home,
            saved: crate::astro::NoiseGate::Home,
        },
        mic_eq: [2, 2],
        default_balance: [126, 126],
    }
}

/// Decide whether a single SAVE_VALUES may persist only `slot`. Both complete
/// observations must be identical. Returns the memory expected after the save:
/// the destination's saved bank equals its active bank and nothing else changes.
/// `reference_slot` is the slot in use in the authorized reference (the backup
/// of an unresolved operation, otherwise the confirmed observation).
pub fn check_save(
    [first, second]: [&SaveObservation; 2],
    slot: u8,
    reference_slot: u8,
) -> Result<EqMemory, SaveBlock> {
    use SaveBlock::*;
    if first != second {
        return Err(UnstableRead);
    }
    if !first
        .native
        .as_ref()
        .is_some_and(KnownNativeBanks::valid_and_clean)
    {
        return Err(NativePending);
    }
    let memory = &first.eq;
    if memory.active_slot != reference_slot {
        return Err(ActiveSlotChanged);
    }
    if !(1..=3).contains(&slot) || slot == memory.active_slot {
        return Err(InvalidTarget);
    }
    let index = usize::from(slot - 1);
    if memory
        .slots
        .iter()
        .enumerate()
        .any(|(other, banks)| other != index && !banks.active_matches_saved())
    {
        return Err(PendingOutsideTarget);
    }
    let target = &memory.slots[index];
    if !target.opaque_names_match()
        || (target.active.name != target.saved.name && !target.can_rename())
    {
        return Err(ProtectedName);
    }
    if target.active_matches_saved() {
        return Err(NothingToSave);
    }
    let mut expected = memory.clone();
    expected.slots[index].saved = target.active.clone();
    Ok(expected)
}
