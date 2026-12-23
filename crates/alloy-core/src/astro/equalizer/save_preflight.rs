//! Known-field comparisons around SAVE_VALUES. No transport access.

use super::{EqBands, memory::EqMemory};
use crate::astro::{NativeNoiseGate, NativePercent};
use serde::{Deserialize, Serialize};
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

    /// Active and saved values inside the domains this module can describe.
    fn valid(&self) -> bool {
        self.sliders
            .iter()
            .chain([&self.sidetone, &self.alerts])
            .all(|pair| pair.active <= 100 && pair.saved <= 100)
            && self.mic_eq.iter().all(|preset| *preset <= 2)
    }

    fn pairs(&self) -> [(NativeSetting, [u8; 2]); 10] {
        use NativeSetting::*;
        let percent = |pair: &NativePercent| [pair.active, pair.saved];
        let [mic, chat, game, aux, gain] = &self.sliders;
        [
            (Sidetone, percent(&self.sidetone)),
            (Alerts, percent(&self.alerts)),
            (
                NoiseGate,
                [self.noise_gate.active as u8, self.noise_gate.saved as u8],
            ),
            (MicEq, self.mic_eq),
            (DefaultBalance, self.default_balance),
            (MicLevel, percent(mic)),
            (ChatLevel, percent(chat)),
            (GameLevel, percent(game)),
            (AuxLevel, percent(aux)),
            (MicGain, percent(gain)),
        ]
    }

    /// The same banks after a save that persisted every known setting.
    pub fn saved(&self) -> Self {
        let percent = |pair: NativePercent| NativePercent {
            saved: pair.active,
            ..pair
        };
        Self {
            sliders: self.sliders.map(percent),
            sidetone: percent(self.sidetone),
            alerts: percent(self.alerts),
            noise_gate: NativeNoiseGate {
                saved: self.noise_gate.active,
                ..self.noise_gate
            },
            mic_eq: [self.mic_eq[0]; 2],
            default_balance: [self.default_balance[0]; 2],
        }
    }

    /// The same banks after a power cycle: only the saved values remain.
    pub fn revert(&mut self) {
        for pair in self
            .sliders
            .iter_mut()
            .chain([&mut self.sidetone, &mut self.alerts])
        {
            pair.active = pair.saved;
        }
        self.noise_gate.active = self.noise_gate.saved;
        self.mic_eq[0] = self.mic_eq[1];
        self.default_balance[0] = self.default_balance[1];
    }

    /// Known settings whose active value the global save would also persist.
    pub fn pending(&self) -> Vec<PendingNative> {
        self.pairs()
            .into_iter()
            .filter(|(_, [active, saved])| active != saved)
            .map(|(setting, [active, saved])| PendingNative {
                setting,
                active,
                saved,
            })
            .collect()
    }
}

/// Native settings read around SAVE_VALUES.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NativeSetting {
    Sidetone,
    Alerts,
    NoiseGate,
    MicEq,
    DefaultBalance,
    MicLevel,
    ChatLevel,
    GameLevel,
    AuxLevel,
    MicGain,
}

/// One known setting changed without being saved, in the raw wire values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PendingNative {
    pub setting: NativeSetting,
    pub active: u8,
    pub saved: u8,
}

/// Everything known to be pending besides the destination. SAVE_VALUES is
/// global, so the interface lists it and the user accepts exactly this content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SavePending {
    pub native: Vec<PendingNative>,
    /// Other slots whose active bank differs from the saved one. The global
    /// save persisted one of them on the bench of 2026-12-22.
    pub slots: Vec<u8>,
}

impl SavePending {
    pub fn is_empty(&self) -> bool {
        self.native.is_empty() && self.slots.is_empty()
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
    fn save_check_accepts_any_pending_slot_and_lists_everything_else() {
        use SaveBlock::*;
        let clean = clean();
        let in_use = clean.eq.active_slot;
        for slot in 1..=3 {
            assert_eq!(check_save([&clean, &clean], slot), Err(NothingToSave));
            let mut candidate = clean.clone();
            pending_gain(&mut candidate, usize::from(slot - 1), -1);
            // The slot in use is a destination like any other.
            assert_eq!(
                check_save([&candidate, &candidate], slot),
                Ok(SavePending::default()),
                "slot {slot}, in use {in_use}"
            );
            assert_eq!(check_save([&clean, &candidate], slot), Err(UnstableRead));
        }
        for slot in [0, 4] {
            assert_eq!(check_save([&clean, &clean], slot), Err(InvalidTarget));
        }

        let mut candidate = clean.clone();
        pending_gain(&mut candidate, 0, 1);
        pending_gain(&mut candidate, 2, 1);
        let native = candidate.native.as_mut().unwrap();
        native.sidetone.active = 100;
        native.noise_gate.active = NoiseGate::Night;
        native.sliders[4].active = 21;
        let pending = |setting, active, saved| PendingNative {
            setting,
            active,
            saved,
        };
        assert_eq!(
            check_save([&candidate, &candidate], 1),
            Ok(SavePending {
                native: vec![
                    pending(NativeSetting::Sidetone, 100, 20),
                    pending(NativeSetting::NoiseGate, 1, 2),
                    pending(NativeSetting::MicGain, 21, 20),
                ],
                slots: vec![3],
            })
        );
        assert_eq!(
            check_save([&candidate, &candidate], 2),
            Err(NothingToSave),
            "another pending slot never stands in for the destination"
        );

        let mut invalid = candidate.clone();
        invalid.native.as_mut().unwrap().sliders[0].active = 101;
        assert_eq!(check_save([&invalid, &invalid], 1), Err(NativeUnread));
        invalid.native = None;
        assert_eq!(check_save([&invalid, &invalid], 1), Err(NativeUnread));
    }

    #[test]
    fn the_reading_after_a_save_confirms_the_destination_and_nothing_unexpected() {
        let mut before = clean();
        pending_gain(&mut before, 1, -1);
        pending_gain(&mut before, 2, 1);
        before.native.as_mut().unwrap().alerts.active = 30;
        assert!(!save_confirmed(&before, &before, 2));

        let mut after = before.clone();
        after.eq = saved_slot(&after.eq, 2);
        // Another pending slot and native pair, persisted or not.
        assert!(save_confirmed(&before, &after, 2));
        assert!(!save_confirmed(&before, &after, 3));
        after.eq = saved_slot(&after.eq, 3);
        after.native.as_mut().unwrap().alerts.saved = 30;
        assert!(save_confirmed(&before, &after, 2));

        let changes: [fn(&mut SaveObservation); 6] = [
            |o| o.eq.active_slot = 1,
            |o| o.eq.slots[0].saved.name.push('X'),
            |o| pending_gain(o, 1, 1),
            |o| o.native.as_mut().unwrap().alerts.saved = 31,
            |o| o.native.as_mut().unwrap().mic_eq = [1, 1],
            |o| o.native = None,
        ];
        for change in changes {
            let mut other = after.clone();
            change(&mut other);
            assert!(!save_confirmed(&before, &other, 2));
        }
    }

    #[test]
    fn settings_are_saved_alone_only_with_every_slot_saved_and_the_exact_list() {
        use SettingsRefusal::*;
        let mut before = clean();
        before.native.as_mut().unwrap().sidetone.active = 35;
        let accepted = before.native.as_ref().unwrap().pending();
        let check =
            |observed: &SaveObservation| check_settings_save([observed, observed], &accepted);
        assert_eq!(check(&before), Ok(()));
        assert_eq!(check(&clean()), Err(OtherPending));
        assert_eq!(
            check_settings_save([&clean(), &clean()], &[]),
            Err(OtherPending)
        );
        assert_eq!(
            check_settings_save([&before, &clean()], &accepted),
            Err(UnstableRead)
        );
        for slot in 0..3 {
            let mut edited = before.clone();
            pending_gain(&mut edited, slot, 1);
            assert_eq!(check(&edited), Err(OtherPending));
            assert_eq!(pending_slots(&edited.eq), [slot as u8 + 1]);
        }
        let changes: [fn(&mut KnownNativeBanks); 3] = [
            |native| native.sidetone.active = 36,
            |native| native.alerts.active = 30,
            |native| native.sliders[2].active = 21,
        ];
        for change in changes {
            let mut other = before.clone();
            change(other.native.as_mut().unwrap());
            assert_eq!(check(&other), Err(OtherPending));
        }
        let mut unread = before.clone();
        unread.native = None;
        assert_eq!(check(&unread), Err(NativeUnread));

        let mut after = before.clone();
        after.native = after.native.map(|native| native.saved());
        assert!(settings_save_confirmed(&before, &after));
        assert!(!settings_save_confirmed(&before, &before));
        let mut other = after.clone();
        pending_gain(&mut other, 1, 1);
        assert!(!settings_save_confirmed(&before, &other));
        other = after.clone();
        other.native.as_mut().unwrap().alerts.saved = 21;
        assert!(!settings_save_confirmed(&before, &other));
        after.native = None;
        assert!(!settings_save_confirmed(&before, &after));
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
    /// A known native pair is out of range or unread.
    NativeUnread,
    /// The destination does not exist.
    InvalidTarget,
    /// Other settings are pending and the user has not accepted this exact list.
    /// The snapshot carries it in `save_pending`.
    ConfirmationRequired,
    /// Opaque name bytes differ between banks, or a protected name would change.
    ProtectedName,
    /// The destination already matches its saved bank.
    NothingToSave,
    /// The shared safety root holds a pending save of this boot without an
    /// outcome, written by this or another process or channel.
    PendingRecord,
    /// SAVE_VALUES was acknowledged, but two identical readings show the same
    /// state as before it. The changes are still pending.
    NotPersisted,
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

/// Decide whether a single SAVE_VALUES may persist `slot`, in use or not. Both
/// complete observations must be identical. Returns what else is known to be
/// pending: the caller only transmits once the user accepted exactly that.
pub fn check_save(
    [first, second]: [&SaveObservation; 2],
    slot: u8,
) -> Result<SavePending, SaveBlock> {
    use SaveBlock::*;
    if first != second {
        return Err(UnstableRead);
    }
    let Some(native) = first.native.as_ref().filter(|native| native.valid()) else {
        return Err(NativeUnread);
    };
    if !(1..=3).contains(&slot) {
        return Err(InvalidTarget);
    }
    let pending = || {
        (1..=3u8)
            .zip(&first.eq.slots)
            .filter(|(_, banks)| !banks.active_matches_saved())
    };
    // The global save may reach every pending slot, so names are protected in all.
    if pending().any(|(_, banks)| {
        !banks.opaque_names_match()
            || (banks.active.name != banks.saved.name && !banks.can_rename())
    }) {
        return Err(ProtectedName);
    }
    if !pending().any(|(other, _)| other == slot) {
        return Err(NothingToSave);
    }
    Ok(SavePending {
        native: native.pending(),
        slots: pending()
            .map(|(other, _)| other)
            .filter(|other| *other != slot)
            .collect(),
    })
}

/// Why a save of the headset settings alone was refused before any transmission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsRefusal {
    UnstableRead,
    NativeUnread,
    ProtectedName,
    /// A slot has an unsaved edit, or the pending settings are not the list
    /// that was accepted.
    OtherPending,
}

/// Slots whose active values differ from the saved ones.
pub fn pending_slots(memory: &EqMemory) -> Vec<u8> {
    (1..=3u8)
        .zip(&memory.slots)
        .filter(|(_, banks)| banks.active != banks.saved)
        .map(|(slot, _)| slot)
        .collect()
}

/// Decide whether a single SAVE_VALUES may persist headset settings and no slot
/// (REF-058). It is global, so both identical observations must show every slot
/// saved and exactly the `accepted` settings pending.
pub fn check_settings_save(
    [first, second]: [&SaveObservation; 2],
    accepted: &[PendingNative],
) -> Result<(), SettingsRefusal> {
    use SettingsRefusal::*;
    if first != second {
        return Err(UnstableRead);
    }
    let Some(native) = first.native.as_ref().filter(|native| native.valid()) else {
        return Err(NativeUnread);
    };
    if !pending_slots(&first.eq).is_empty() {
        return Err(OtherPending);
    }
    if first
        .eq
        .slots
        .iter()
        .any(|banks| !banks.opaque_names_match())
    {
        return Err(ProtectedName);
    }
    let pending = native.pending();
    let same =
        pending.len() == accepted.len() && pending.iter().all(|item| accepted.contains(item));
    if pending.is_empty() || !same {
        return Err(OtherPending);
    }
    Ok(())
}

/// Whether the reading after that save shows every setting persisted and the
/// slots exactly as they were.
pub fn settings_save_confirmed(before: &SaveObservation, after: &SaveObservation) -> bool {
    before.eq == after.eq && before.native.as_ref().map(KnownNativeBanks::saved) == after.native
}

/// The memory with the destination persisted and nothing else changed.
pub fn saved_slot(memory: &EqMemory, slot: u8) -> EqMemory {
    let mut expected = memory.clone();
    if let Some(banks) = expected.slots.get_mut(usize::from(slot).wrapping_sub(1)) {
        banks.saved = banks.active.clone();
    }
    expected
}

/// Whether the reading after SAVE_VALUES confirms the destination. Active banks,
/// the slot in use and everything that was not pending must be intact. Each other
/// pending value may have been persisted or not: its effect was not measured for
/// every field, and the interface shows whatever the reading returned.
pub fn save_confirmed(before: &SaveObservation, after: &SaveObservation, slot: u8) -> bool {
    let (Some(native), Some(native_after)) = (&before.native, &after.native) else {
        return false;
    };
    let index = usize::from(slot).wrapping_sub(1);
    before.eq.active_slot == after.eq.active_slot
        && before.eq.slots.iter().zip(&after.eq.slots).enumerate().all(
            |(other, (before, after))| {
                before.active == after.active
                    && before.opaque_names_equal(after)
                    && (after.saved == before.active
                        || other != index && after.saved == before.saved)
            },
        )
        && native.pairs().into_iter().zip(native_after.pairs()).all(
            |((_, [active, saved]), (_, [active_after, saved_after]))| {
                active_after == active && (saved_after == active || saved_after == saved)
            },
        )
}
