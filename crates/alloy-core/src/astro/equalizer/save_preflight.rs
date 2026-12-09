//! Offline comparison of the known fields for a future single-gain persistence trial.

use super::{EqBands, memory::EqMemory};
use crate::astro::{NativeNoiseGate, NativePercent};

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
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

#[derive(Debug, PartialEq, Eq)]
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
