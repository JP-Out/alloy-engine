//! REF-058: when the headset settings changed in the Alloy are saved without a
//! button. `SAVE_VALUES` is global, so the wait only runs while everything known
//! to be pending was changed here. Time and readings are inputs: no clock, no
//! transport and no authority to send anything.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    NativeNoiseGate, NativePercent,
    equalizer::save_preflight::{KnownNativeBanks, NativeSetting, PendingNative},
};

/// Counted from the last change. A proposal, not a measurement (REF-058).
pub const SETTINGS_SAVE_DELAY: Duration = Duration::from_secs(5);
/// How long the confirmation stays visible, as in the slots.
pub const SAVED_NOTICE: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SettingsSaveState {
    /// Changed in the Alloy and counting down to the save.
    Waiting,
    Saving,
    /// The readings after the save confirmed it.
    Saved,
    /// Slots in `slots` have unsaved edits, which the save would also persist.
    SlotsPending,
    /// A preset preview still owes the bands of the slot in `slots`.
    PreviewPending,
    /// Nothing was saved. Only the user or a new change tries again.
    Failed,
    /// The command was sent, but its effect is unknown.
    Unconfirmed,
    /// The headset went back to the saved values before the save.
    Reverted,
    /// Pending without a change made here on this connection. Only the user saves it.
    Found,
    /// This process may not save.
    Disabled,
    /// The save was not validated on this firmware.
    FirmwareUnvalidated,
}

/// What the interface says about settings not saved yet. Absent when there is
/// nothing to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSave {
    pub state: SettingsSaveState,
    /// The settings concerned. In `Reverted`, `active` is the value that was lost.
    pub settings: Vec<PendingNative>,
    pub slots: Vec<u8>,
}

/// Whether this process and this firmware may save at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SaveAccess {
    #[default]
    Disabled,
    FirmwareUnvalidated,
    Allowed,
}

/// How one attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAttempt {
    Saved,
    /// The readings showed something else pending. Nothing was sent.
    Refused,
    /// Nothing was sent, or two readings proved that nothing was saved.
    Failed,
    /// The headset did not answer before anything was sent.
    Unreachable,
    /// The firmware read right before the save is not the validated pair.
    FirmwareUnvalidated,
    Unconfirmed,
}

/// The three settings with a control in the Alloy, as last read.
pub type SettingsReading = [PendingNative; 3];

pub fn settings_reading(
    sidetone: NativePercent,
    noise_gate: NativeNoiseGate,
    alerts: NativePercent,
) -> SettingsReading {
    let pair = |setting, active, saved| PendingNative {
        setting,
        active,
        saved,
    };
    [
        pair(NativeSetting::Sidetone, sidetone.active, sidetone.saved),
        pair(
            NativeSetting::NoiseGate,
            noise_gate.active.wire(),
            noise_gate.saved.wire(),
        ),
        pair(NativeSetting::Alerts, alerts.active, alerts.saved),
    ]
}

#[derive(Debug, Default)]
enum Phase {
    #[default]
    Idle,
    Saving(Vec<PendingNative>),
    Saved(Instant, Vec<PendingNative>),
    Failed,
    Unconfirmed(Vec<PendingNative>),
    Reverted(Vec<PendingNative>),
}

/// The settings of one connection. A new connection starts from nothing, so
/// what it finds pending is never saved without a request.
#[derive(Debug, Default)]
pub struct SettingsSaver {
    access: SaveAccess,
    reading: Option<SettingsReading>,
    /// Pending settings without a control here, from the last complete reading.
    others: Vec<PendingNative>,
    /// Changed in the Alloy, confirmed by the headset and not saved yet.
    owned: Vec<(NativeSetting, u8)>,
    slots: Vec<u8>,
    preview: Option<u8>,
    /// The headset stopped answering after a failure: what it still has pending
    /// when it returns waits for the user, as the failure did.
    abandoned: bool,
    /// The last attempt did not reach the headset. A second one in a row, without
    /// a change in between, is not followed by a third.
    unreached: bool,
    deadline: Option<Instant>,
    phase: Phase,
}

fn is_pending(item: &PendingNative) -> bool {
    item.active != item.saved
}

impl SettingsSaver {
    /// Everything a save would persist, as far as the readings tell.
    pub fn pending(&self) -> Vec<PendingNative> {
        self.reading
            .iter()
            .flatten()
            .filter(|item| is_pending(item))
            .chain(&self.others)
            .copied()
            .collect()
    }

    fn owns(&self, item: &PendingNative) -> bool {
        self.owned.contains(&(item.setting, item.active))
    }

    /// Runs or cancels the wait. A count in progress keeps its deadline.
    fn settle(&mut self, now: Instant) {
        let pending = self.pending();
        if pending.is_empty() && matches!(self.phase, Phase::Failed) {
            self.phase = Phase::Idle;
        }
        let counts = self.access == SaveAccess::Allowed
            && self.preview.is_none()
            && self.slots.is_empty()
            && !matches!(
                self.phase,
                Phase::Saving(_) | Phase::Failed | Phase::Unconfirmed(_)
            )
            && !pending.is_empty()
            && pending.iter().all(|item| self.owns(item));
        self.deadline = counts.then(|| self.deadline.unwrap_or(now + SETTINGS_SAVE_DELAY));
    }

    pub fn set_access(&mut self, access: SaveAccess, now: Instant) {
        self.access = access;
        self.settle(now);
    }

    /// One change made in the Alloy and confirmed by the headset. It restarts
    /// the count; going back to the saved value leaves nothing to save.
    pub fn changed(&mut self, change: PendingNative, now: Instant) {
        if let Some(item) = self
            .reading
            .iter_mut()
            .flatten()
            .find(|item| item.setting == change.setting)
        {
            *item = change;
        }
        self.owned.retain(|(setting, _)| *setting != change.setting);
        if is_pending(&change) {
            self.owned.push((change.setting, change.active));
        }
        // The next complete reading finds the others again if they are still there.
        self.others.clear();
        if !matches!(self.phase, Phase::Saving(_) | Phase::Unconfirmed(_)) {
            self.phase = Phase::Idle;
        }
        self.deadline = None;
        self.unreached = false;
        self.settle(now);
    }

    /// The settings as the headset reports them, or `None` while it does not answer.
    /// A headset that returns with the value set here still pending starts a full
    /// wait. Its slots are unknown by then: the readings before the save decide.
    pub fn observe(&mut self, reading: Option<SettingsReading>, now: Instant) {
        let Some(reading) = reading else {
            self.abandoned |= matches!(self.phase, Phase::Failed);
            self.reading = None;
            self.others.clear();
            self.slots.clear();
            if matches!(self.phase, Phase::Saved(..) | Phase::Failed) {
                self.phase = Phase::Idle;
            }
            self.settle(now);
            return;
        };
        let mut saved = Vec::new();
        let mut reverted = Vec::new();
        for (index, item) in reading.iter().enumerate() {
            let owned = self
                .owned
                .iter()
                .find(|(setting, _)| *setting == item.setting)
                .map(|(_, value)| *value);
            let before = self.reading.map(|reading| reading[index]);
            if is_pending(item) {
                continue;
            }
            if owned.is_some_and(|value| value != item.active) {
                reverted.push(PendingNative {
                    active: owned.unwrap_or_default(),
                    ..*item
                });
            } else if owned.is_some()
                || before.is_some_and(|before| is_pending(&before) && before.active == item.active)
            {
                saved.push(PendingNative {
                    saved: before.map_or(item.saved, |before| before.saved),
                    ..*item
                });
            }
        }
        let abandoned = std::mem::take(&mut self.abandoned);
        self.owned.retain(|owned| {
            !abandoned
                && reading
                    .iter()
                    .any(|item| is_pending(item) && *owned == (item.setting, item.active))
        });
        self.reading = Some(reading);
        // A failure stays while anything is pending, even if part of it was solved
        // elsewhere: a notice in its place would let the rest be tried again.
        let failed = matches!(self.phase, Phase::Failed) && !self.pending().is_empty();
        if !failed && !matches!(self.phase, Phase::Saving(_) | Phase::Unconfirmed(_)) {
            if !reverted.is_empty() {
                self.phase = Phase::Reverted(reverted);
            } else if !saved.is_empty() {
                // Also a save asked for in the Equalizer: it takes the settings along.
                self.phase = Phase::Saved(now + SAVED_NOTICE, saved);
            }
        }
        self.settle(now);
    }

    /// The complete reading made around a save.
    pub fn observe_native(&mut self, native: &KnownNativeBanks, now: Instant) {
        let reading = settings_reading(native.sidetone, native.noise_gate, native.alerts);
        self.others = native
            .pending()
            .into_iter()
            .filter(|item| reading.iter().all(|own| own.setting != item.setting))
            .collect();
        self.observe(Some(reading), now);
    }

    /// Slots with unsaved edits, `None` without a current reading, and the slot a
    /// preview still owes, which is known even after a lost exchange.
    pub fn observe_slots(&mut self, slots: Option<Vec<u8>>, preview: Option<u8>, now: Instant) {
        if let Some(slots) = slots {
            self.slots = slots;
        }
        self.preview = preview;
        self.settle(now);
    }

    /// The user is adjusting a setting: the count starts again.
    pub fn postpone(&mut self, now: Instant) {
        if self.deadline.is_some() {
            self.deadline = Some(now + SETTINGS_SAVE_DELAY);
        }
    }

    pub fn due(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|deadline| now >= deadline)
    }

    /// Whether the user may save exactly this list now.
    pub fn accepts(&self, accepted: &[PendingNative]) -> bool {
        self.access == SaveAccess::Allowed
            && self.preview.is_none()
            && self.slots.is_empty()
            && !matches!(self.phase, Phase::Saving(_) | Phase::Unconfirmed(_))
            && !accepted.is_empty()
            && self.pending() == accepted
    }

    pub fn start(&mut self) {
        self.phase = Phase::Saving(self.pending());
        self.deadline = None;
    }

    /// Ends the attempt, after its readings were observed. It never leaves the
    /// attempt due again: a repetition needs at least another full wait.
    pub fn finish(&mut self, attempt: SettingsAttempt, now: Instant) {
        let items = match std::mem::take(&mut self.phase) {
            Phase::Saving(items) => items,
            _ => self.pending(),
        };
        self.deadline = None;
        match attempt {
            SettingsAttempt::Saved => {
                self.owned.clear();
                self.unreached = false;
                self.phase = Phase::Saved(now + SAVED_NOTICE, items);
            }
            SettingsAttempt::Refused => {}
            SettingsAttempt::Failed => self.phase = Phase::Failed,
            SettingsAttempt::Unreachable => {
                self.observe(None, now);
                self.abandoned |= std::mem::replace(&mut self.unreached, true);
            }
            SettingsAttempt::FirmwareUnvalidated => self.access = SaveAccess::FirmwareUnvalidated,
            SettingsAttempt::Unconfirmed => self.phase = Phase::Unconfirmed(items),
        }
        self.settle(now);
    }

    /// Leaving the view that showed them ends the notices that ask for nothing.
    pub fn dismiss(&mut self) {
        if matches!(self.phase, Phase::Reverted(_)) {
            self.phase = Phase::Idle;
        }
    }

    /// Ends the confirmation once its time is over.
    pub fn tick(&mut self, now: Instant) {
        if matches!(&self.phase, Phase::Saved(until, _) if now >= *until) {
            self.phase = Phase::Idle;
        }
    }

    /// The next instant at which this changes by itself.
    pub fn next(&self) -> Option<Instant> {
        let notice = match &self.phase {
            Phase::Saved(until, _) => Some(*until),
            _ => None,
        };
        self.deadline.into_iter().chain(notice).min()
    }

    /// No setting may change until the save is confirmed or the base reconnected.
    pub fn locks_settings(&self) -> bool {
        matches!(self.phase, Phase::Saving(_) | Phase::Unconfirmed(_))
    }

    pub fn view(&self) -> Option<SettingsSave> {
        use SettingsSaveState::*;
        let show = |state, settings: &[PendingNative], slots: &[u8]| {
            Some(SettingsSave {
                state,
                settings: settings.to_vec(),
                slots: slots.to_vec(),
            })
        };
        match &self.phase {
            Phase::Saving(items) => return show(Saving, items, &[]),
            Phase::Unconfirmed(items) => return show(Unconfirmed, items, &[]),
            _ => {}
        }
        let pending = self.pending();
        if pending.is_empty() {
            return match &self.phase {
                Phase::Saved(_, items) => show(Saved, items, &[]),
                Phase::Reverted(items) => show(Reverted, items, &[]),
                _ => None,
            };
        }
        match self.access {
            SaveAccess::Disabled => return show(Disabled, &pending, &[]),
            SaveAccess::FirmwareUnvalidated => return show(FirmwareUnvalidated, &pending, &[]),
            SaveAccess::Allowed => {}
        }
        if let Some(slot) = self.preview {
            show(PreviewPending, &pending, &[slot])
        } else if !self.slots.is_empty() {
            show(SlotsPending, &pending, &self.slots)
        } else if matches!(self.phase, Phase::Failed) {
            show(Failed, &pending, &[])
        } else if self.deadline.is_some() {
            show(Waiting, &pending, &[])
        } else {
            show(Found, &pending, &[])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SettingsSaveState::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn item(setting: NativeSetting, active: u8, saved: u8) -> PendingNative {
        PendingNative {
            setting,
            active,
            saved,
        }
    }

    fn reading(sidetone: [u8; 2], gate: [u8; 2], alerts: [u8; 2]) -> SettingsReading {
        [
            item(NativeSetting::Sidetone, sidetone[0], sidetone[1]),
            item(NativeSetting::NoiseGate, gate[0], gate[1]),
            item(NativeSetting::Alerts, alerts[0], alerts[1]),
        ]
    }

    const CLEAN: [[u8; 2]; 3] = [[0, 0], [2, 2], [40, 40]];

    fn read(sidetone: [u8; 2]) -> Option<SettingsReading> {
        Some(reading(sidetone, CLEAN[1], CLEAN[2]))
    }

    fn saver(now: Instant) -> SettingsSaver {
        let mut saver = SettingsSaver::default();
        saver.set_access(SaveAccess::Allowed, now);
        saver.observe(read([0, 0]), now);
        saver
    }

    fn state(saver: &SettingsSaver) -> Option<SettingsSaveState> {
        saver.view().map(|view| view.state)
    }

    fn sidetone(active: u8) -> PendingNative {
        item(NativeSetting::Sidetone, active, 0)
    }

    #[test]
    fn the_count_starts_again_with_each_change_and_ends_at_the_saved_value() {
        let start = Instant::now();
        let mut saver = saver(start);
        assert_eq!((saver.view(), saver.next()), (None, None));
        saver.changed(sidetone(20), start);
        assert_eq!(state(&saver), Some(Waiting));
        saver.changed(item(NativeSetting::Alerts, 60, 40), start + 4 * SECOND);
        // A reading in between does not move the deadline.
        saver.observe(Some(reading([20, 0], [2, 2], [60, 40])), start + 6 * SECOND);
        assert!(!saver.due(start + 8 * SECOND));
        assert!(saver.due(start + 9 * SECOND));
        assert_eq!(saver.pending().len(), 2);
        // An adjustment in progress postpones it.
        saver.postpone(start + 8 * SECOND);
        assert!(!saver.due(start + 12 * SECOND));

        saver.changed(sidetone(0), start + 9 * SECOND);
        saver.changed(item(NativeSetting::Alerts, 40, 40), start + 9 * SECOND);
        assert_eq!((saver.view(), saver.next()), (None, None));
        saver.postpone(start + 10 * SECOND);
        assert_eq!(saver.next(), None);
    }

    #[test]
    fn a_confirmed_save_is_shown_for_four_seconds() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.start();
        assert_eq!(state(&saver), Some(Saving));
        assert!(saver.locks_settings() && !saver.due(start + 60 * SECOND));
        saver.observe(read([35, 35]), start + 7 * SECOND);
        assert_eq!(state(&saver), Some(Saving));
        saver.finish(SettingsAttempt::Saved, start + 7 * SECOND);
        assert_eq!(saver.view().unwrap().settings, [sidetone(35)]);
        assert_eq!(state(&saver), Some(Saved));
        saver.tick(start + 10 * SECOND);
        assert_eq!(state(&saver), Some(Saved));
        assert_eq!(saver.next(), Some(start + 11 * SECOND));
        saver.tick(start + 11 * SECOND);
        assert_eq!((saver.view(), saver.next()), (None, None));
    }

    #[test]
    fn a_pending_slot_or_preview_holds_the_save_until_it_is_solved() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.observe_slots(Some(vec![1, 3]), None, start + SECOND);
        assert_eq!(state(&saver), Some(SlotsPending));
        assert_eq!(saver.view().unwrap().slots, [1, 3]);
        // Not even another change starts a count, nor a request saves.
        saver.changed(sidetone(36), start + 2 * SECOND);
        assert!(!saver.due(start + 60 * SECOND));
        assert!(!saver.accepts(&[sidetone(36)]));

        saver.observe_slots(Some(Vec::new()), Some(2), start + 20 * SECOND);
        assert_eq!(state(&saver), Some(PreviewPending));
        assert!(!saver.due(start + 60 * SECOND) && !saver.accepts(&[sidetone(36)]));

        // A full wait starts when the slot is solved.
        saver.observe_slots(Some(Vec::new()), None, start + 30 * SECOND);
        assert_eq!(state(&saver), Some(Waiting));
        assert!(!saver.due(start + 34 * SECOND) && saver.due(start + 35 * SECOND));
    }

    #[test]
    fn what_was_not_changed_here_is_only_saved_on_request() {
        let start = Instant::now();
        let mut found = SettingsSaver::default();
        found.set_access(SaveAccess::Allowed, start);
        found.observe(read([35, 0]), start);
        assert_eq!((state(&found), found.next()), (Some(Found), None));
        // Solving a slot does not start the count either.
        found.observe_slots(Some(vec![1]), None, start);
        assert_eq!(state(&found), Some(SlotsPending));
        found.observe_slots(Some(Vec::new()), None, start);
        assert_eq!((state(&found), found.next()), (Some(Found), None));
        assert!(found.accepts(&[sidetone(35)]));
        assert!(!found.accepts(&[sidetone(34)]) && !found.accepts(&[]));
        // Another setting changed here would take the found one along.
        found.changed(item(NativeSetting::Alerts, 60, 40), start);
        assert_eq!((state(&found), found.next()), (Some(Found), None));
        assert_eq!(found.view().unwrap().settings.len(), 2);
        // Changing it here makes it ours.
        found.changed(sidetone(36), start);
        assert_eq!(state(&found), Some(Waiting));

        // A value changed by another program while the count runs.
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.observe(read([50, 0]), start + SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(Found), None));
    }

    #[test]
    fn a_setting_without_a_control_here_is_found_by_the_complete_reading() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        let mut native = crate::astro::equalizer::save_preflight::simulated_native();
        native.sidetone = NativePercent {
            active: 35,
            saved: 0,
        };
        native.sliders[2].active = 51;
        saver.start();
        saver.observe_native(&native, start + 5 * SECOND);
        saver.finish(SettingsAttempt::Refused, start + 5 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(Found), None));
        let pending = saver.view().unwrap().settings;
        assert_eq!(pending[1], item(NativeSetting::GameLevel, 51, 50));
        assert!(saver.accepts(&pending) && !saver.accepts(&pending[..1]));
    }

    #[test]
    fn a_failure_waits_for_the_user_or_a_new_change() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.start();
        saver.finish(SettingsAttempt::Failed, start + 5 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(Failed), None));
        saver.observe(read([35, 0]), start + 20 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(Failed), None));
        assert!(saver.accepts(&[sidetone(35)]) && !saver.locks_settings());
        saver.changed(sidetone(36), start + 21 * SECOND);
        assert_eq!(state(&saver), Some(Waiting));
        // Back at the saved value, the failure has nothing left to say.
        saver.start();
        saver.finish(SettingsAttempt::Failed, start + 30 * SECOND);
        saver.changed(sidetone(0), start + 31 * SECOND);
        assert_eq!(saver.view(), None);
    }

    #[test]
    fn an_unconfirmed_save_stays_locked_for_the_connection() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.start();
        saver.finish(SettingsAttempt::Unconfirmed, start);
        saver.observe(None, start);
        saver.observe(read([35, 0]), start);
        saver.changed(sidetone(36), start);
        assert_eq!((state(&saver), saver.next()), (Some(Unconfirmed), None));
        assert_eq!(saver.view().unwrap().settings, [sidetone(35)]);
        assert!(saver.locks_settings() && !saver.accepts(&saver.pending()));
    }

    #[test]
    fn a_headset_turned_off_cancels_the_count_and_tells_what_was_lost() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.observe(None, start + SECOND);
        assert_eq!((saver.view(), saver.next()), (None, None));
        saver.observe(read([0, 0]), start + 9 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(Reverted), None));
        assert_eq!(saver.view().unwrap().settings, [sidetone(35)]);
        // Later readings keep the notice; leaving the view or a change ends it.
        saver.observe(read([0, 0]), start + 20 * SECOND);
        assert_eq!(state(&saver), Some(Reverted));
        saver.dismiss();
        assert_eq!(saver.view(), None);
    }

    #[test]
    fn a_headset_that_returns_with_the_value_pending_starts_a_full_wait() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.observe(None, start + 4 * SECOND);
        saver.observe(None, start + 9 * SECOND);
        assert_eq!((saver.view(), saver.next()), (None, None));
        saver.observe(read([35, 0]), start + 20 * SECOND);
        assert_eq!(state(&saver), Some(Waiting));
        assert!(!saver.due(start + 24 * SECOND) && saver.due(start + 25 * SECOND));

        // Turned off again, nothing is due; the next return waits in full again.
        saver.observe(None, start + 23 * SECOND);
        assert!(!saver.due(start + 60 * SECOND));
        saver.observe(read([35, 0]), start + 60 * SECOND);
        assert!(!saver.due(start + 64 * SECOND) && saver.due(start + 65 * SECOND));

        // A slot found pending by the readings of the attempt holds it.
        saver.start();
        saver.observe_slots(Some(vec![1]), None, start + 66 * SECOND);
        saver.finish(SettingsAttempt::Refused, start + 66 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(SlotsPending), None));
    }

    #[test]
    fn a_headset_that_returns_with_anything_else_pending_waits_for_the_user() {
        let start = Instant::now();
        for returned in [
            // Another value of the same setting, and another setting besides it.
            read([50, 0]),
            Some(reading([35, 0], [2, 2], [60, 40])),
        ] {
            let mut saver = saver(start);
            saver.changed(sidetone(35), start);
            saver.observe(None, start + SECOND);
            saver.observe(returned, start + 9 * SECOND);
            assert_eq!((state(&saver), saver.next()), (Some(Found), None));
        }
        // A preview that still owes the slot is known while the headset is off.
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.observe_slots(Some(Vec::new()), Some(2), start);
        saver.observe(None, start + SECOND);
        saver.observe(read([35, 0]), start + 9 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(PreviewPending), None));
        // Found before, so never ours: turning the headset off does not change that.
        let mut found = SettingsSaver::default();
        found.set_access(SaveAccess::Allowed, start);
        found.observe(read([35, 0]), start);
        found.observe(None, start + SECOND);
        found.observe(read([35, 0]), start + 9 * SECOND);
        assert_eq!((state(&found), found.next()), (Some(Found), None));
    }

    #[test]
    fn a_failure_stays_while_part_of_it_is_solved_outside_the_alloy() {
        let start = Instant::now();
        // One of the two goes back to the saved value, or is saved, elsewhere.
        for (alerts, notice) in [([40, 40], Reverted), ([60, 60], Saved)] {
            let mut saver = saver(start);
            saver.changed(sidetone(35), start);
            saver.changed(item(NativeSetting::Alerts, 60, 40), start);
            saver.start();
            saver.finish(SettingsAttempt::Failed, start + 5 * SECOND);
            for seconds in [10, 20] {
                let rest = reading([35, 0], [2, 2], alerts);
                saver.observe(Some(rest), start + seconds * SECOND);
                assert_eq!((state(&saver), saver.next()), (Some(Failed), None));
            }
            assert!(saver.accepts(&[sidetone(35)]));
            // With nothing left pending, the notice is shown as before.
            let mut solved = saver;
            let sidetone = if notice == Saved { [35, 35] } else { [0, 0] };
            let rest = reading(sidetone, [2, 2], alerts);
            solved.observe(Some(rest), start + 30 * SECOND);
            assert_eq!(state(&solved), Some(notice));
            assert_eq!(solved.pending(), []);
        }
    }

    #[test]
    fn a_new_change_after_a_partly_solved_failure_starts_the_wait() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.changed(item(NativeSetting::Alerts, 60, 40), start);
        saver.start();
        saver.finish(SettingsAttempt::Failed, start + 5 * SECOND);
        saver.observe(read([35, 0]), start + 10 * SECOND);
        saver.changed(sidetone(36), start + 11 * SECOND);
        assert_eq!(state(&saver), Some(Waiting));
        assert!(!saver.due(start + 15 * SECOND) && saver.due(start + 16 * SECOND));
    }

    #[test]
    fn a_failed_save_is_not_tried_again_because_the_headset_returned() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.start();
        saver.finish(SettingsAttempt::Failed, start + 5 * SECOND);
        saver.observe(None, start + 6 * SECOND);
        saver.observe(None, start + 7 * SECOND);
        saver.observe(read([35, 0]), start + 9 * SECOND);
        assert_eq!((state(&saver), saver.next()), (Some(Found), None));
    }

    #[test]
    fn attempts_that_never_reach_the_headset_stop_at_the_second() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        for (seconds, expected) in [(5, Waiting), (15, Found)] {
            saver.start();
            saver.finish(SettingsAttempt::Unreachable, start + seconds * SECOND);
            saver.observe(read([35, 0]), start + (seconds + 1) * SECOND);
            assert_eq!(state(&saver), Some(expected));
        }
        assert_eq!(saver.next(), None);
        saver.changed(sidetone(36), start + 20 * SECOND);
        saver.start();
        saver.finish(SettingsAttempt::Unreachable, start + 25 * SECOND);
        saver.observe(read([36, 0]), start + 26 * SECOND);
        assert_eq!(state(&saver), Some(Waiting));
    }

    #[test]
    fn a_headset_found_off_at_the_attempt_behaves_as_turned_off() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.start();
        saver.finish(SettingsAttempt::Unreachable, start + 5 * SECOND);
        assert_eq!((saver.view(), saver.next()), (None, None));
        saver.observe(read([0, 0]), start + 9 * SECOND);
        assert_eq!(state(&saver), Some(Reverted));
    }

    #[test]
    fn a_slot_save_that_took_the_setting_along_shows_it_as_saved() {
        let start = Instant::now();
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.observe_slots(Some(vec![1]), None, start);
        saver.observe(read([35, 35]), start + SECOND);
        saver.observe_slots(Some(Vec::new()), None, start + SECOND);
        assert_eq!(
            (state(&saver), saver.due(start + 60 * SECOND)),
            (Some(Saved), false)
        );
        assert_eq!(saver.view().unwrap().settings, [sidetone(35)]);
    }

    #[test]
    fn without_permission_or_firmware_nothing_counts_and_the_reason_is_shown() {
        let start = Instant::now();
        for (access, shown) in [
            (SaveAccess::Disabled, Disabled),
            (SaveAccess::FirmwareUnvalidated, FirmwareUnvalidated),
        ] {
            let mut saver = saver(start);
            saver.set_access(access, start);
            assert_eq!(saver.view(), None);
            saver.changed(sidetone(35), start);
            assert_eq!((state(&saver), saver.next()), (Some(shown), None));
            assert!(!saver.accepts(&[sidetone(35)]));
        }
        let mut saver = saver(start);
        saver.changed(sidetone(35), start);
        saver.start();
        saver.finish(SettingsAttempt::FirmwareUnvalidated, start);
        assert_eq!(state(&saver), Some(FirmwareUnvalidated));
    }
}
