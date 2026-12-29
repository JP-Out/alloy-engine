use std::{
    cell::{Cell, RefCell},
    thread,
    time::Duration,
};

use super::{
    a50_backup::{self, SaveIntent, SaveOutcome},
    a50_preview::Preview,
};
use crate::platform::linux::safety::{RecordDir, block_log::BlockedOperation};

use alloy_core::{
    Availability,
    astro::{
        equalizer::{
            EqBands,
            memory::{
                EqMemory, EqMemorySnapshot, EqPhysicalIntent, EqRecordFailure, EqRecovery, EqReply,
                EqReport, VolatileFailure, await_active_slot, plan_volatile, read_active_slot,
                read_memory, verify_rollback, verify_volatile,
            },
            save_preflight::{
                KnownNativeBanks, PendingNative, SaveBlock, SaveObservation, SavePending,
                SettingsRefusal, VALIDATED_BASE_FIRMWARE, VALIDATED_HEADSET_FIRMWARE, check_save,
                check_settings_save, pending_slots, save_confirmed, saved_slot,
                settings_save_confirmed,
            },
        },
        protocol::{Reply, Request},
        settings_save::SettingsAttempt,
        transport::{Context, Gates, NativeState, read_known_native, read_native_backup},
    },
    operations::OperationError,
};

pub(crate) enum MemoryRequest {
    Read,
    Observe,
    Change {
        revision: u32,
        intent: EqPhysicalIntent,
    },
    /// REF-058: persists the headset settings alone, only while they are all that
    /// is pending. Never comes from the Equalizer.
    SaveSettings {
        accepted: Vec<PendingNative>,
    },
}

impl MemoryRequest {
    /// Asks for a write, so it needs the armed block of the connection.
    pub(super) fn changes(&self) -> bool {
        matches!(self, Self::Change { .. } | Self::SaveSettings { .. })
    }

    /// How the records name this operation if it blocks the connection (REF-068).
    pub(super) fn operation(&self) -> BlockedOperation {
        if self.saves() {
            BlockedOperation::MemorySave
        } else if self.changes() {
            BlockedOperation::MemoryChange
        } else {
            BlockedOperation::MemoryRead
        }
    }

    /// Asks for SAVE_VALUES.
    pub(super) fn saves(&self) -> bool {
        matches!(
            self,
            Self::Change {
                intent: EqPhysicalIntent::Save { .. },
                ..
            } | Self::SaveSettings { .. }
        )
    }
}

/// What one SAVE_VALUES is meant to persist.
#[derive(Clone, Copy)]
enum SaveTarget<'a> {
    Slot(u8, &'a SavePending),
    Settings(&'a [PendingNative]),
}

impl SaveTarget<'_> {
    fn slot(self) -> Option<u8> {
        match self {
            Self::Slot(slot, _) => Some(slot),
            Self::Settings(_) => None,
        }
    }

    fn confirmed(self, before: &SaveObservation, after: &SaveObservation) -> bool {
        match self {
            Self::Slot(slot, _) => save_confirmed(before, after, slot),
            Self::Settings(_) => settings_save_confirmed(before, after),
        }
    }
}

pub(super) fn writable(gates: Gates) -> bool {
    gates.eq_activate_bench && gates.eq_volatile_bench
}

/// SAVE_VALUES also needs the process opt-in on top of the volatile gates.
pub(super) fn savable(gates: Gates) -> bool {
    writable(gates) && gates.eq_save
}

pub(super) fn permits_query(request: Request) -> bool {
    matches!(
        request,
        Request::Status
            | Request::Sidetone
            | Request::NoiseGate
            | Request::AlertVolume(_)
            | Request::Slider(_)
            | Request::DefaultBalance(_)
            | Request::MicEq(_)
            | Request::BaseMajor
            | Request::BaseMinor
            | Request::HeadsetMajor
            | Request::HeadsetMinor
    ) || matches!(request, Request::Equalizer(report) if !report.modifies())
}

/// Whether volatile writes also need the validated firmware pair (Stable, D7).
/// Taken from the release grants when the session is created.
pub(super) struct FirmwareLock(pub(super) bool);

impl Default for FirmwareLock {
    fn default() -> Self {
        Self(crate::capabilities::process().firmware_locked())
    }
}

#[derive(Default)]
pub(super) struct MemorySession {
    revision: u32,
    observed: Option<EqMemory>,
    fresh: bool,
    backup: Option<Backup>,
    /// Base and headset firmware read with the current memory reading. It
    /// authorizes nothing by itself: `invalidate` drops it, every full read
    /// takes it again and, under the Stable lock, every volatile write and
    /// every save rereads it just before transmitting.
    firmware: Option<[(u32, u8); 2]>,
    /// The last firmware read refused a write that the release grants.
    /// Like `save_block`, it explains the last refusal and survives `invalidate`.
    firmware_unvalidated: bool,
    save_block: Option<SaveBlock>,
    /// The list that `ConfirmationRequired` asks the user to accept.
    save_pending: Option<SavePending>,
    /// A durable record failed. `Outcome` blocks every physical write on this
    /// USB/HID instance, since the pending record on disk has no resolution.
    record_failure: Option<EqRecordFailure>,
    pub(super) firmware_lock: FirmwareLock,
    /// REF-060: the preset playing in the slot in use, or an interrupted preview.
    preview: Option<Preview>,
    /// Finished previews whose record could not be removed yet.
    finished: Vec<Preview>,
    /// How the last save of the settings alone ended.
    attempt: Option<SettingsAttempt>,
    /// The settings in the last reading made around a save, not taken yet.
    native: Option<KnownNativeBanks>,
}

/// What the headset button may do while the bands are written. The slot of each
/// report is explicit, so a preview tolerates it: stopping halfway would leave a
/// mix of two equalizations. Any other difference still interrupts the writes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonPress {
    /// Any change of the slot in use is a conflict.
    Refused,
    /// A preview only starts in the slot in use, and then completes.
    AfterFirstWrite,
    /// The return of the bands does not depend on the slot in use.
    Accepted,
}

/// What one memory operation may use.
#[derive(Clone, Copy)]
struct MemoryLink<'a> {
    gates: Gates,
    data_dir: Option<&'a RecordDir>,
    context: &'a Context,
    query: &'a dyn Fn(Request) -> Result<Reply, OperationError>,
    button: ButtonPress,
}

struct Backup {
    original: EqMemory,
    native: [NativeState; 3],
    last_confirmed: EqMemory,
    interrupted: Option<(u32, bool)>,
    persistent: bool,
}

pub(super) fn validated(firmware: [(u32, u8); 2]) -> bool {
    firmware == [VALIDATED_BASE_FIRMWARE, VALIDATED_HEADSET_FIRMWARE]
}

/// The headset only answers its firmware GETs while it is reachable. Like the
/// telemetry, check its state first: an unanswered GET would quarantine the USB.
pub(super) fn read_firmware(
    query: &impl Fn(Request) -> Result<Reply, OperationError>,
) -> Result<[(u32, u8); 2], OperationError> {
    match query(Request::Status)? {
        Reply::Status(headset) if headset.permits_battery() => {}
        Reply::Status(_) => return Err(OperationError::NotAuthorized),
        _ => return Err(OperationError::Malformed),
    }
    let version = |major, minor| match (query(major)?, query(minor)?) {
        (Reply::FirmwareMajor(major), Reply::FirmwareMinor(minor)) => Ok((major, minor)),
        _ => Err(OperationError::Malformed),
    };
    Ok([
        version(Request::BaseMajor, Request::BaseMinor)?,
        version(Request::HeadsetMajor, Request::HeadsetMinor)?,
    ])
}

fn observe_save(
    query: &impl Fn(Request) -> Result<Reply, OperationError>,
) -> Result<SaveObservation, OperationError> {
    Ok(SaveObservation {
        eq: read_memory(&mut |request| query(request))?,
        native: Some(read_known_native(&mut |request| query(request))?),
    })
}

fn native_backup(native: &KnownNativeBanks) -> [NativeState; 3] {
    [
        NativeState::Sidetone(native.sidetone),
        NativeState::NoiseGate(native.noise_gate),
        NativeState::Alerts(native.alerts),
    ]
}

impl MemorySession {
    pub(super) fn snapshot(&self, status: Availability, gates: Gates) -> EqMemorySnapshot {
        let mut snapshot = EqMemorySnapshot::unavailable(status);
        if status == Availability::Available
            && let Some(memory) = self.observed.as_ref()
        {
            snapshot.memory = Some(memory.clone());
            snapshot.revision = Some(self.revision);
            snapshot.writable =
                writable(gates) && !self.outcome_unrecorded() && self.firmware_permits_writes();
            snapshot.savable =
                snapshot.writable && savable(gates) && self.firmware.is_some_and(validated);
            snapshot.save_block = self.save_block;
            snapshot.save_pending = self.save_pending.clone();
        }
        if let Some(backup) = &self.backup {
            let (confirmed_writes, pending_write) = backup.interrupted.unwrap_or_default();
            snapshot.recovery = Some(EqRecovery {
                can_restore: snapshot.writable
                    && !backup.persistent
                    && self.observed.as_ref() == Some(&backup.last_confirmed)
                    && backup.original != backup.last_confirmed,
                interrupted: backup.interrupted.is_some(),
                confirmed_writes,
                pending_write,
                persistent: backup.persistent,
            });
        }
        snapshot.preview = self.preview.as_ref().map(|preview| preview.state.clone());
        snapshot.record_failure = self.record_failure;
        snapshot.firmware_unvalidated = self.firmware_unvalidated;
        snapshot
    }

    /// The Stable profile keeps every volatile write to the firmware of the
    /// evidence, read on this USB/HID instance. SAVE_VALUES rereads it anyway.
    fn firmware_permits_writes(&self) -> bool {
        !self.firmware_lock.0 || self.firmware.is_some_and(validated)
    }

    /// Takes the firmware again. `NotAuthorized` (headset unreachable) leaves it
    /// unknown; a pair outside the evidence is kept as the refusal reason when
    /// `granted` writes depend on it.
    fn reread_firmware(
        &mut self,
        query: &impl Fn(Request) -> Result<Reply, OperationError>,
        granted: bool,
    ) -> Result<(), OperationError> {
        self.firmware = None;
        self.firmware_unvalidated = false;
        match read_firmware(query) {
            Ok(firmware) => {
                self.firmware = Some(firmware);
                self.firmware_unvalidated = granted && !validated(firmware);
                Ok(())
            }
            Err(OperationError::NotAuthorized) => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn outcome_unrecorded(&self) -> bool {
        self.record_failure == Some(EqRecordFailure::Outcome)
    }

    fn publish(&mut self, memory: EqMemory) -> Result<(), OperationError> {
        if self.observed.as_ref() != Some(&memory) {
            self.revision = self.revision.checked_add(1).ok_or(OperationError::Stale)?;
            self.observed = Some(memory);
        }
        self.fresh = true;
        Ok(())
    }

    pub(super) fn run(
        &mut self,
        action: MemoryRequest,
        gates: Gates,
        data_dir: Option<&RecordDir>,
        context: &Context,
        query: impl FnMut(Request) -> Result<Reply, OperationError>,
    ) -> Result<(), OperationError> {
        let query = RefCell::new(query);
        let query = |request| (query.borrow_mut())(request);
        let link = MemoryLink {
            gates,
            data_dir,
            context,
            query: &query,
            button: ButtonPress::Refused,
        };
        if let Some(root) = data_dir {
            self.finished
                .retain(|preview| preview.discard(root).is_err());
        }
        let result = match action {
            MemoryRequest::Change {
                revision,
                intent:
                    EqPhysicalIntent::Preview {
                        slot,
                        bands,
                        preset,
                    },
            } => self.play(revision, slot, (bands, &preset), link),
            MemoryRequest::Change {
                intent: EqPhysicalIntent::EndPreview,
                ..
            } => self.end_preview(false, link),
            MemoryRequest::Change {
                intent: EqPhysicalIntent::RestorePreview,
                ..
            } => self.end_preview(true, link),
            MemoryRequest::Change {
                intent: EqPhysicalIntent::KeepPreview,
                ..
            } => {
                if !self.preview_live() || !self.fresh {
                    return Err(OperationError::Stale);
                }
                self.finish_preview(data_dir);
                Ok(())
            }
            request @ MemoryRequest::SaveSettings { .. } => {
                // Known before any reading; one found on disk is judged after it.
                if self.preview_slot().is_some() {
                    self.attempt = Some(SettingsAttempt::Refused);
                    return Err(OperationError::NotAuthorized);
                }
                self.attempt = None;
                self.operate(request, link)
            }
            MemoryRequest::Change { revision, intent } => {
                // Only the preview itself writes while it plays, and a save would
                // also persist the bands of an interrupted one.
                let saving = matches!(intent, EqPhysicalIntent::Save { .. });
                if self.preview_live() || saving && self.preview_slot().is_some() {
                    return Err(OperationError::NotAuthorized);
                }
                let edited = match intent {
                    EqPhysicalIntent::ApplyBands { slot, .. } => Some(slot),
                    _ => None,
                };
                let result = self.operate(MemoryRequest::Change { revision, intent }, link);
                // The user chose new bands for the slot of an interrupted preview.
                if result.is_ok()
                    && self
                        .preview
                        .as_ref()
                        .is_some_and(|preview| Some(preview.state.slot) == edited)
                {
                    self.finish_preview(data_dir);
                }
                result
            }
            reading => {
                let result = self.operate(reading, link);
                if result.is_ok() {
                    self.review_preview(data_dir);
                }
                result
            }
        };
        // A lost exchange ends the preview: nothing is written again on its own.
        if result.is_err_and(|error| {
            !matches!(
                error,
                OperationError::Stale | OperationError::NotAuthorized | OperationError::Full
            )
        }) {
            self.interrupt_preview();
        }
        result
    }

    /// The slot that still owes its bands: a preset plays in it, or a preview was
    /// interrupted, also one found on disk by the first reading. Nothing may be
    /// saved meanwhile, since `SAVE_VALUES` is global.
    pub(super) fn preview_slot(&self) -> Option<u8> {
        self.preview.as_ref().map(|preview| preview.state.slot)
    }

    pub(super) fn preview_live(&self) -> bool {
        self.preview
            .as_ref()
            .is_some_and(|preview| preview.state.live)
    }

    /// The slot may still have the bands of the preset. The record stays on disk
    /// and only an explicit restore writes to the slot.
    pub(super) fn interrupt_preview(&mut self) {
        if let Some(preview) = self.preview.as_mut() {
            preview.state.live = false;
        }
    }

    fn finish_preview(&mut self, data_dir: Option<&RecordDir>) {
        if let Some(preview) = self.preview.take()
            && data_dir.is_none_or(|root| preview.discard(root).is_err())
        {
            self.finished.push(preview);
        }
    }

    fn active_bands(&self, slot: u8) -> Option<EqBands> {
        let memory = self.observed.as_ref()?;
        let banks = memory.slots.get(usize::from(slot).wrapping_sub(1))?;
        Some(banks.active.bands)
    }

    /// Compares a confirmed reading with the preview, after finding on disk one
    /// that an earlier connection or execution left.
    fn review_preview(&mut self, data_dir: Option<&RecordDir>) {
        if self.preview.is_none()
            && let (Some(root), Some(memory)) = (data_dir, self.observed.as_ref())
        {
            self.preview = Preview::find(root, memory);
        }
        let Some(preview) = self.preview.as_ref() else {
            return;
        };
        let active = self.active_bands(preview.state.slot);
        if preview.state.live {
            if preview.last != active {
                self.interrupt_preview();
            }
        } else if active == Some(preview.state.original) {
            self.finish_preview(data_dir);
        }
    }

    fn interrupted(&self) -> bool {
        self.backup
            .as_ref()
            .is_some_and(|backup| backup.interrupted.is_some())
    }

    /// Plays a preset in the slot in use. The bands the slot had are on disk
    /// before the first write.
    fn play(
        &mut self,
        revision: u32,
        slot: u8,
        (bands, preset): (EqBands, &str),
        link: MemoryLink<'_>,
    ) -> Result<(), OperationError> {
        let MemoryLink {
            gates, data_dir, ..
        } = link;
        if !writable(gates) || self.outcome_unrecorded() || self.interrupted() {
            return Err(OperationError::NotAuthorized);
        }
        let memory = self.observed.as_ref().ok_or(OperationError::Stale)?;
        if !self.fresh || revision != self.revision || slot != memory.active_slot {
            return Err(OperationError::Stale);
        }
        let previous = self.preview.clone();
        let mut next = match &previous {
            // An interrupted preview waits for the decision of the user.
            Some(preview) if !preview.state.live => return Err(OperationError::NotAuthorized),
            Some(preview) if preview.state.slot != slot => return Err(OperationError::Stale),
            Some(preview) => preview.rename(preset),
            None => {
                let original = self.active_bands(slot).ok_or(OperationError::Invalid)?;
                Preview::new(slot, preset, original)
            }
        };
        let root = data_dir.ok_or(OperationError::NotAuthorized)?;
        if previous.as_ref().map(|preview| &preview.state) != Some(&next.state)
            && next.store(root, memory).is_err()
        {
            // The rename may have happened before the failure.
            if previous.is_none() && next.discard(root).is_err() {
                self.finished.push(next);
            }
            self.record_failure = Some(EqRecordFailure::Backup);
            return Err(OperationError::NotAuthorized);
        }
        let result = self.operate(
            MemoryRequest::Change {
                revision,
                intent: EqPhysicalIntent::ApplyBands { slot, bands },
            },
            MemoryLink {
                button: ButtonPress::AfterFirstWrite,
                ..link
            },
        );
        match result {
            Ok(()) => next.last = self.active_bands(slot),
            // Part of the bands may have reached the headset.
            Err(_) if self.interrupted() => next.state.live = false,
            Err(_) if previous.is_none() => {
                self.preview = Some(next);
                self.finish_preview(data_dir);
                return result;
            }
            // Nothing was sent: the earlier preset keeps playing.
            Err(_) => {
                self.preview = previous;
                return result;
            }
        }
        self.preview = Some(next);
        result
    }

    /// Gives the slot its bands back, in use or not. It reads the memory again
    /// when needed, once. Only a restore `requested` by the user writes over an
    /// interrupted preview, where the slot may have a change made by something else.
    fn end_preview(&mut self, requested: bool, link: MemoryLink<'_>) -> Result<(), OperationError> {
        // An interruption found only now was not what the user saw and answered.
        let restoring = requested && !self.preview_live();
        let mut result = Ok(());
        for reread in [false, true] {
            if reread || !self.fresh || self.preview.is_none() {
                result = self.operate(MemoryRequest::Read, link);
                if result.is_err() {
                    break;
                }
                self.review_preview(link.data_dir);
            }
            let Some(preview) = self.preview.as_ref() else {
                return Ok(());
            };
            let (slot, bands) = (preview.state.slot, preview.state.original);
            // The slot may have bands that the preview did not write.
            if !preview.state.live && !restoring {
                return Ok(());
            }
            result = self.operate(
                MemoryRequest::Change {
                    revision: self.revision,
                    intent: EqPhysicalIntent::ApplyBands { slot, bands },
                },
                MemoryLink {
                    button: ButtonPress::Accepted,
                    ..link
                },
            );
            match result {
                Ok(()) => {
                    self.finish_preview(link.data_dir);
                    return Ok(());
                }
                Err(OperationError::Stale) if !self.interrupted() => {}
                Err(_) => break,
            }
        }
        self.interrupt_preview();
        result
    }

    fn operate(
        &mut self,
        action: MemoryRequest,
        link: MemoryLink<'_>,
    ) -> Result<(), OperationError> {
        let MemoryLink {
            gates,
            data_dir,
            context,
            query,
            button,
        } = link;
        if matches!(action, MemoryRequest::Observe)
            && self.fresh
            && let Some(memory) = self.observed.as_ref()
            && read_active_slot(&mut |request| query(request))? == memory.active_slot
        {
            return Ok(());
        }
        if matches!(action, MemoryRequest::SaveSettings { .. }) {
            if self.outcome_unrecorded() {
                return Err(OperationError::NotAuthorized);
            }
            self.record_failure = None;
        }
        if matches!(action, MemoryRequest::Change { .. }) {
            if self.outcome_unrecorded() {
                return Err(OperationError::NotAuthorized);
            }
            if !self.fresh {
                let activating = matches!(
                    action,
                    MemoryRequest::Change {
                        intent: EqPhysicalIntent::Activate { .. },
                        ..
                    }
                );
                if !activating || self.observed.is_none() {
                    return Err(OperationError::Stale);
                }
                // REF-016: a handle reopened after the window was hidden ends the
                // authority of the reading, but proves no change. Read again: an equal
                // memory keeps its revision and the activation proceeds, and any
                // difference advances it, which `change` refuses as a conflict.
                self.operate(MemoryRequest::Read, link)?;
            }
            // Stable: the firmware of the memory reading may belong to a headset
            // that has since been replaced on the same base. Read it again before
            // any write; SAVE_VALUES does the same in `save`.
            if self.firmware_lock.0
                && !matches!(
                    action,
                    MemoryRequest::Change {
                        intent: EqPhysicalIntent::Save { .. },
                        ..
                    }
                )
            {
                self.reread_firmware(&query, writable(gates))?;
                if !self.firmware_permits_writes() {
                    return Err(OperationError::NotAuthorized);
                }
            }
            self.record_failure = None;
        }
        self.fresh = false;
        match action {
            MemoryRequest::Read | MemoryRequest::Observe => {
                self.save_block = None;
                self.save_pending = None;
                let read = || read_memory(&mut |request| query(request));
                let first = read()?;
                let second = read()?;
                if first != second {
                    return Err(OperationError::Stale);
                }
                // Only after a powered memory read, so a sleeping headset never gets a
                // firmware GET. Taken again with every reading: an earlier one may
                // belong to another headset. If the headset went away after the
                // read, writes stay unavailable and the snapshot is kept.
                let firmware_needed = savable(gates) || self.firmware_lock.0 && writable(gates);
                if firmware_needed {
                    self.reread_firmware(&query, true)?;
                } else {
                    self.firmware = None;
                    self.firmware_unvalidated = false;
                }
                self.publish(second)
            }
            MemoryRequest::Change {
                revision,
                intent: EqPhysicalIntent::Save { slot, accepted },
            } => {
                if !savable(gates) {
                    return Err(OperationError::NotAuthorized);
                }
                let data_dir = data_dir.ok_or(OperationError::NotAuthorized)?;
                let intent = |firmware| SaveIntent {
                    context,
                    revision,
                    slot: Some(slot),
                    firmware,
                };
                self.save(
                    revision,
                    SaveTarget::Slot(slot, &accepted),
                    &query,
                    intent,
                    data_dir,
                )
            }
            MemoryRequest::SaveSettings { accepted } => {
                if !savable(gates) {
                    return Err(OperationError::NotAuthorized);
                }
                let data_dir = data_dir.ok_or(OperationError::NotAuthorized)?;
                let revision = self.revision;
                let intent = |firmware| SaveIntent {
                    context,
                    revision,
                    slot: None,
                    firmware,
                };
                self.save(
                    revision,
                    SaveTarget::Settings(&accepted),
                    &query,
                    intent,
                    data_dir,
                )
            }
            MemoryRequest::Change { revision, intent } => {
                // The last refusal described the memory before this change.
                self.save_block = None;
                self.save_pending = None;
                let unrecorded = Cell::new(false);
                let result = self.change(
                    revision,
                    intent,
                    button,
                    query,
                    |original, expected, native| {
                        a50_backup::save(
                            data_dir.ok_or(OperationError::NotAuthorized)?,
                            context,
                            revision,
                            original,
                            expected,
                            native,
                        )
                        .map_err(|_| {
                            unrecorded.set(true);
                            OperationError::NotAuthorized
                        })
                    },
                );
                if unrecorded.get() {
                    self.record_failure = Some(EqRecordFailure::Backup);
                }
                result
            }
        }
    }

    fn change(
        &mut self,
        revision: u32,
        intent: EqPhysicalIntent,
        button: ButtonPress,
        query: impl Fn(Request) -> Result<Reply, OperationError>,
        save_backup: impl FnOnce(&EqMemory, &EqMemory, &[NativeState; 3]) -> Result<(), OperationError>,
    ) -> Result<(), OperationError> {
        let expected = self.observed.clone().ok_or(OperationError::Stale)?;
        if revision != self.revision || self.revision == u32::MAX {
            return Err(OperationError::Stale);
        }

        let restoring = intent == EqPhysicalIntent::Restore;
        let previous = self.backup.as_ref();
        let (original, native, planned) = if restoring {
            let backup = previous.ok_or(OperationError::NotAuthorized)?;
            if backup.persistent {
                return Err(OperationError::NotAuthorized);
            }
            if expected != backup.last_confirmed || expected == backup.original {
                return Err(OperationError::Stale);
            }
            (backup.original.clone(), backup.native, None)
        } else {
            if previous.is_some_and(|backup| backup.interrupted.is_some()) {
                return Err(OperationError::NotAuthorized);
            }
            let planned = intent.volatile_intent(&expected)?;
            let native = read_native_backup(&mut |request| query(request))?;
            // An unresolved volatile backup keeps its original across later changes,
            // so the saved reference (and its active slot) is never replaced.
            let original =
                previous.map_or_else(|| expected.clone(), |backup| backup.original.clone());
            (original, native, Some(planned))
        };
        // Live editing writes many times over one unresolved original, which the
        // first write already stored durably. Only a restore records it again.
        let needs_backup = match &planned {
            Some(intent) => self.backup.is_none() && !plan_volatile(&expected, intent)?.is_empty(),
            None => true,
        };
        let mut save_backup = needs_backup.then_some(save_backup);
        let transmitted = Cell::new(false);
        let slot_in_use = Cell::new(expected.active_slot);
        let observe = || {
            let mut memory = read_memory(&mut |request| query(request))?;
            if button == ButtonPress::Accepted
                || button == ButtonPress::AfterFirstWrite && transmitted.get()
            {
                slot_in_use.set(memory.active_slot);
                memory.active_slot = expected.active_slot;
            }
            if read_native_backup(&mut |request| query(request))? != native {
                return Err(OperationError::Stale);
            }
            // Record the verified state before the verifier's final pre-send reread.
            if memory == expected
                && let Some(save_backup) = save_backup.take()
            {
                save_backup(&original, &expected, &native)?;
            }
            Ok(memory)
        };
        let transmit = |report| {
            transmitted.set(true);
            if query(Request::Equalizer(report))? != Reply::Equalizer(EqReply::Echo) {
                return Err(OperationError::Malformed);
            }
            if let EqReport::Activate(target) = report {
                await_active_slot(
                    expected.active_slot,
                    target,
                    || read_active_slot(&mut |request| query(request)),
                    || thread::sleep(Duration::from_millis(100)),
                )
                .map_err(|_| OperationError::Partial)?;
            }
            Ok(())
        };
        let result = match planned {
            Some(intent) => verify_volatile(&expected, &intent, observe, transmit),
            None => verify_rollback(&original, &expected, observe, transmit),
        };
        match result {
            Ok(mut memory) => {
                if button != ButtonPress::Refused {
                    memory.active_slot = slot_in_use.get();
                }
                if restoring {
                    self.backup = None;
                } else if memory != expected {
                    // Back at the original state: nothing remains to restore.
                    self.backup = (memory != original).then(|| Backup {
                        original,
                        native,
                        last_confirmed: memory.clone(),
                        interrupted: None,
                        persistent: false,
                    });
                }
                self.publish(memory)
            }
            Err(VolatileFailure::BeforeWrite(cause)) => Err(cause),
            Err(VolatileFailure::Interrupted {
                cause,
                last_confirmed,
                confirmed_writes,
                pending_write,
            }) => {
                self.backup = Some(Backup {
                    original,
                    native,
                    last_confirmed: *last_confirmed,
                    interrupted: Some((confirmed_writes as u32, pending_write)),
                    persistent: false,
                });
                Err(cause)
            }
        }
    }

    /// One SAVE_VALUES for one slot, in use or not, or for the settings alone. It
    /// is global: anything else known to be pending needs the user's acceptance of
    /// that exact list. Every
    /// refusal happens before the transmission. After it, any doubt leaves the
    /// session interrupted without a retry, except when two identical readings
    /// prove that nothing changed: then the user may ask for another save.
    fn save<'a>(
        &mut self,
        revision: u32,
        target: SaveTarget<'_>,
        query: &impl Fn(Request) -> Result<Reply, OperationError>,
        intent: impl FnOnce([(u32, u8); 2]) -> SaveIntent<'a>,
        data_dir: &RecordDir,
    ) -> Result<(), OperationError> {
        // The settings do not depend on an earlier reading of the slots.
        let expected = match target {
            SaveTarget::Slot(..) => Some(self.observed.clone().ok_or(OperationError::Stale)?),
            SaveTarget::Settings(_) => None,
        };
        if revision != self.revision || self.revision == u32::MAX || self.interrupted() {
            return Err(OperationError::Stale);
        }
        if expected.is_some() {
            self.save_block = None;
            self.save_pending = None;
        }
        // Contemporaneous identity of the validated firmware pair on this instance.
        let firmware = read_firmware(query).inspect_err(|error| self.note_unreachable(*error))?;
        self.firmware = Some(firmware);
        self.firmware_unvalidated = !validated(firmware);
        if !validated(firmware) {
            self.attempt = Some(SettingsAttempt::FirmwareUnvalidated);
            return Err(OperationError::NotAuthorized);
        }
        let mut observe = || observe_save(query).inspect_err(|error| self.note_unreachable(*error));
        let first = observe()?;
        let second = observe()?;
        if expected.is_some_and(|expected| first.eq != expected) {
            return Err(OperationError::Stale);
        }
        self.native.clone_from(&second.native);
        if let SaveTarget::Settings(accepted) = target {
            let check = check_settings_save([&first, &second], accepted);
            // An unstable reading is no reference for the Equalizer either.
            if check == Err(SettingsRefusal::UnstableRead) {
                self.attempt = Some(SettingsAttempt::Failed);
                return Err(OperationError::Stale);
            }
            self.publish(second.eq.clone())?;
            // Also finds on disk a preview that an earlier execution left.
            self.review_preview(Some(data_dir));
            if check.is_err() || self.preview.is_some() {
                self.attempt = Some(match check {
                    Err(SettingsRefusal::NativeUnread | SettingsRefusal::ProtectedName) => {
                        SettingsAttempt::Failed
                    }
                    _ => SettingsAttempt::Refused,
                });
                return Ok(());
            }
        }
        // The slot in use is the one of the confirmed observation, including an
        // activation the user asked for in the Alloy: `first.eq` just matched it.
        let refused = match target {
            SaveTarget::Settings(_) => None,
            SaveTarget::Slot(slot, accepted) => match check_save([&first, &second], slot) {
                Ok(pending) if pending == *accepted => None,
                Ok(pending) => Some((SaveBlock::ConfirmationRequired, Some(pending))),
                Err(block) => Some((block, None)),
            },
        };
        if let Some((block, pending)) = refused {
            self.save_block = Some(block);
            self.save_pending = pending;
            return self.publish(second.eq);
        }
        let after = target
            .slot()
            .map_or_else(|| second.eq.clone(), |slot| saved_slot(&second.eq, slot));
        let native = second.native.clone().ok_or(OperationError::Malformed)?;
        let intent = intent(firmware);
        let Ok(id) = intent.pending(data_dir, (&second.eq, &native), &after) else {
            self.record_failure = Some(EqRecordFailure::Backup);
            return Err(OperationError::NotAuthorized);
        };
        // Every pending record gets an outcome. A failure to store it reaches the
        // interface. After a transmission it also blocks writes on this instance.
        let record = |session: &mut Self, outcome| {
            let aborted = matches!(outcome, SaveOutcome::Aborted(..));
            if intent.outcome(data_dir, &id, outcome).is_err() {
                session.record_failure = Some(if aborted {
                    EqRecordFailure::Abort
                } else {
                    EqRecordFailure::Outcome
                });
            }
        };
        // Final pre-send reread after the record is durable. Nothing was sent yet.
        let last = observe_save(query);
        match &last {
            Ok(observed) if *observed == second => {}
            Ok(observed) => {
                let current = observed.native.as_ref().unwrap_or(&native);
                self.native = Some(current.clone());
                self.attempt = Some(SettingsAttempt::Refused);
                record(
                    self,
                    SaveOutcome::Aborted("final_reread_changed", Some((&observed.eq, current))),
                );
                return Err(OperationError::Stale);
            }
            Err(cause) => {
                self.note_unreachable(*cause);
                record(self, SaveOutcome::Aborted("final_reread_failed", None));
                return Err(*cause);
            }
        }
        let interrupted = |session: &mut Self, cause: OperationError, pending: bool| {
            let original = session
                .backup
                .take()
                .map_or_else(|| second.eq.clone(), |backup| backup.original);
            session.attempt = Some(SettingsAttempt::Unconfirmed);
            session.backup = Some(Backup {
                original,
                native: native_backup(&native),
                last_confirmed: second.eq.clone(),
                interrupted: Some((0, pending)),
                persistent: true,
            });
            cause
        };
        let sent = query(Request::Equalizer(EqReport::Save)).and_then(|reply| {
            (reply == Reply::Equalizer(EqReply::Echo))
                .then_some(())
                .ok_or(OperationError::Malformed)
        });
        if let Err(cause) = sent {
            // The adapter returns these three only for a proven pre-send rejection:
            // the report never left the process, so the result is not indeterminate.
            if matches!(
                cause,
                OperationError::NotAuthorized
                    | OperationError::PermissionDenied
                    | OperationError::Stale
            ) {
                record(self, SaveOutcome::Aborted("rejected_before_send", None));
                return Err(cause);
            }
            record(self, SaveOutcome::Indeterminate("transmission", None));
            return Err(interrupted(self, cause, true));
        }
        let readback = observe_save(query).and_then(|first| {
            (observe_save(query)? == first)
                .then_some(first)
                .ok_or(OperationError::Stale)
        });
        match readback {
            Ok(observed) if target.confirmed(&second, &observed) => {
                let current = observed.native.as_ref().unwrap_or(&native);
                record(self, SaveOutcome::Confirmed(&observed.eq, current));
                self.native = Some(current.clone());
                // Unrecorded, it also blocks the connection until it is replaced.
                self.attempt = Some(if self.outcome_unrecorded() {
                    SettingsAttempt::Unconfirmed
                } else {
                    SettingsAttempt::Saved
                });
                // The saved state is the new original: no volatile backup remains.
                self.backup = None;
                self.publish(observed.eq)
            }
            Ok(observed) if observed == second => {
                record(
                    self,
                    SaveOutcome::Indeterminate("not_persisted", Some((&observed.eq, &native))),
                );
                self.attempt = Some(SettingsAttempt::Failed);
                if target.slot().is_some() {
                    self.save_block = Some(SaveBlock::NotPersisted);
                }
                self.publish(observed.eq)
            }
            Ok(observed) => {
                let current = observed.native.as_ref().unwrap_or(&native);
                record(
                    self,
                    SaveOutcome::Indeterminate(
                        "unexpected_readback",
                        Some((&observed.eq, current)),
                    ),
                );
                Err(interrupted(self, OperationError::Partial, true))
            }
            Err(cause) => {
                record(self, SaveOutcome::Indeterminate("readback", None));
                Err(interrupted(self, cause, true))
            }
        }
    }

    /// The headset left before anything was sent. The save can wait for it.
    fn note_unreachable(&mut self, error: OperationError) {
        if error == OperationError::NotAuthorized {
            self.attempt = Some(SettingsAttempt::Unreachable);
        }
    }

    /// How the last save of the settings alone ended. Without a result, it was
    /// refused before any transmission.
    pub(super) fn take_attempt(&mut self) -> SettingsAttempt {
        self.attempt.take().unwrap_or(SettingsAttempt::Failed)
    }

    /// The last save attempt refused the firmware it read.
    pub(super) fn refused_firmware(&self) -> bool {
        self.firmware_unvalidated
    }

    pub(super) fn take_native(&mut self) -> Option<KnownNativeBanks> {
        self.native.take()
    }

    /// Slots with unsaved edits in the last reading, while it is current.
    pub(super) fn pending_slots(&self) -> Option<Vec<u8>> {
        self.observed
            .as_ref()
            .filter(|_| self.fresh)
            .map(pending_slots)
    }

    /// Loss of communication, a reopened handle or an unreachable headset: the
    /// reading and its firmware no longer authorize writes. The backup, the
    /// recovery state, the record failures and the last reading (with its
    /// revision) are kept, so recovery stays possible after a new reading.
    pub(super) fn invalidate(&mut self) {
        self.fresh = false;
        self.firmware = None;
    }

    /// An attempt that ended this way, as the save leaves it for the worker.
    #[cfg(test)]
    pub(super) fn assume_attempt(&mut self, attempt: SettingsAttempt) {
        self.attempt = Some(attempt);
        self.firmware_unvalidated = attempt == SettingsAttempt::FirmwareUnvalidated;
    }

    /// A fresh reading with the validated firmware, as after a confirmed read.
    #[cfg(test)]
    pub(super) fn assume_validated_reading(&mut self) {
        self.fresh = true;
        self.firmware = Some([VALIDATED_BASE_FIRMWARE, VALIDATED_HEADSET_FIRMWARE]);
    }

    #[cfg(test)]
    pub(super) fn assume_preview(&mut self) {
        let bands = alloy_core::astro::equalizer::memory::demo_memory().slots[0]
            .active
            .bands;
        self.preview = Some(Preview::new(1, "PRO", bands));
    }

    /// Whether anything from an earlier reading could still authorize a write.
    #[cfg(test)]
    pub(super) fn holds_write_authority(&self) -> bool {
        self.fresh || self.firmware.is_some()
    }
}

/// Simulated A50 behind the real session logic. No HID access.
#[cfg(test)]
pub(super) mod save_tests {
    use super::*;
    use alloy_core::{
        DeviceId,
        astro::{
            HeadsetState, NativeNoiseGate, NativePercent, NoiseGate,
            equalizer::{EqBands, memory::demo_memory, save_preflight::simulated_native},
            protocol::{Bank, REPORT_SIZE},
            transport::{HidSession, Progress, ReportIo},
        },
    };
    use std::cell::RefCell;
    use std::path::Path;
    use std::time::Instant;

    struct Device {
        memory: EqMemory,
        native: KnownNativeBanks,
        firmware: [(u32, u8); 2],
        saves: usize,
        records_at_save: Option<usize>,
        save_result: Result<(), OperationError>,
        /// SAVE_VALUES answers, but nothing reaches the saved banks.
        save_ignored: bool,
        side_effect: bool,
        headset: HeadsetState,
        headset_firmware_queries: usize,
        modifying_reports: usize,
        /// Every request that reached the simulated wire, in order.
        requests: Vec<Request>,
        /// Makes the recovery directory read-only once SAVE_VALUES arrives.
        lock_records_at_save: bool,
        /// Once the pending record exists: change slot 02, optionally locking the directory.
        change_after_pending: bool,
        lock_after_pending: bool,
        /// The n-th modifying report takes effect, but its answer never arrives.
        lose_answer_at: Option<usize>,
        /// An edit of slot 02 made outside, before the n-th request is answered.
        edit_at_request: Option<usize>,
        /// Runs when the n-th modifying report arrives, before its effect.
        on_write: Option<(usize, OnWrite)>,
    }

    type OnWrite = fn(&mut Device) -> Result<(), OperationError>;

    fn device() -> Device {
        let mut memory = demo_memory();
        memory.active_slot = 3;
        Device {
            memory,
            native: simulated_native(),
            firmware: [VALIDATED_BASE_FIRMWARE, VALIDATED_HEADSET_FIRMWARE],
            saves: 0,
            records_at_save: None,
            save_result: Ok(()),
            save_ignored: false,
            side_effect: false,
            headset: HeadsetState::On,
            headset_firmware_queries: 0,
            modifying_reports: 0,
            requests: Vec::new(),
            lock_records_at_save: false,
            change_after_pending: false,
            lock_after_pending: false,
            lose_answer_at: None,
            edit_at_request: None,
            on_write: None,
        }
    }

    /// The simulated headset alone, for a bench that has its own logic.
    pub(in super::super) struct SimulatedHeadset(RefCell<Device>);

    pub(in super::super) fn simulated_headset() -> SimulatedHeadset {
        SimulatedHeadset(RefCell::new(device()))
    }

    impl SimulatedHeadset {
        pub(in super::super) fn answer(&self, request: Request) -> Result<Reply, OperationError> {
            reply(&mut self.0.borrow_mut(), Path::new(""), request)
        }

        pub(in super::super) fn state(&self) -> (EqMemory, KnownNativeBanks) {
            let device = self.0.borrow();
            (device.memory.clone(), device.native.clone())
        }
    }

    fn gain(memory: &mut EqMemory, slot: usize, delta: i8) {
        let mut bands = *memory.slots[slot].active.bands.as_array();
        bands[2].gain_db += delta;
        memory.slots[slot].active.bands = EqBands::try_from(bands).unwrap();
    }

    fn records(dir: &Path) -> usize {
        std::fs::read_dir(dir.join("astro-eq-recovery")).map_or(0, Iterator::count)
    }

    fn reply(device: &mut Device, dir: &Path, request: Request) -> Result<Reply, OperationError> {
        if device.edit_at_request == Some(device.requests.len()) {
            gain(&mut device.memory, 1, 1);
        }
        device.requests.push(request);
        if let Request::Equalizer(report) = request
            && report.modifies()
            && device.lose_answer_at == Some(device.modifying_reports + 1)
        {
            device.lose_answer_at = None;
            reply(device, dir, request)?;
            return Err(OperationError::Timeout);
        }
        let by_bank = |values: [u8; 2], bank: Bank| values[usize::from(bank == Bank::Saved)];
        if device.change_after_pending && records(dir) == 1 {
            device.change_after_pending = false;
            gain(&mut device.memory, 1, 1);
            if device.lock_after_pending {
                set_mode(&dir.join("astro-eq-recovery"), 0o500);
            }
        }
        Ok(match request {
            Request::Status => Reply::Status(device.headset),
            Request::BaseMajor => Reply::FirmwareMajor(device.firmware[0].0),
            Request::BaseMinor => Reply::FirmwareMinor(device.firmware[0].1),
            Request::HeadsetMajor | Request::HeadsetMinor if !device.headset.permits_battery() => {
                // An unreachable headset leaves the GET unanswered.
                device.headset_firmware_queries += 1;
                return Err(OperationError::Timeout);
            }
            Request::HeadsetMajor => Reply::FirmwareMajor(device.firmware[1].0),
            Request::HeadsetMinor => Reply::FirmwareMinor(device.firmware[1].1),
            Request::Slider(index) => Reply::Slider {
                index,
                value: device.native.sliders[usize::from(index)],
            },
            Request::Sidetone => Reply::Sidetone(device.native.sidetone),
            Request::NoiseGate => Reply::NoiseGate(device.native.noise_gate),
            Request::AlertVolume(bank) => Reply::AlertVolume {
                bank,
                percent: if bank == Bank::Active {
                    device.native.alerts.active
                } else {
                    device.native.alerts.saved
                },
            },
            Request::DefaultBalance(bank) => Reply::DefaultBalance {
                bank,
                value: by_bank(device.native.default_balance, bank),
            },
            Request::MicEq(bank) => Reply::MicEq {
                bank,
                value: by_bank(device.native.mic_eq, bank),
            },
            Request::Equalizer(report) => {
                if report.modifies() {
                    device.modifying_reports += 1;
                    if let Some((at, act)) = device.on_write
                        && at == device.modifying_reports
                    {
                        act(device)?;
                    }
                }
                let banks = |slot: u8| &device.memory.slots[usize::from(slot - 1)];
                Reply::Equalizer(match report {
                    EqReport::ActiveSlot => EqReply::Slot(device.memory.active_slot),
                    EqReport::Activate(slot) => {
                        device.memory.active_slot = slot;
                        EqReply::Echo
                    }
                    EqReport::SetGains(slot, gains) => {
                        let active = &mut device.memory.slots[usize::from(slot - 1)].active;
                        let mut bands = *active.bands.as_array();
                        for (band, gain) in bands.iter_mut().zip(gains) {
                            band.gain_db = gain;
                        }
                        active.bands = EqBands::try_from(bands).unwrap();
                        EqReply::Echo
                    }
                    EqReport::SetBand(slot, band) => {
                        let active = &mut device.memory.slots[usize::from(slot - 1)].active;
                        let mut bands = *active.bands.as_array();
                        let target = &mut bands[usize::from(band.index - 1)];
                        target.frequency_hz = band.frequency_hz;
                        target.bandwidth_raw = band.bandwidth_raw;
                        active.bands = EqBands::try_from(bands).unwrap();
                        EqReply::Echo
                    }
                    EqReport::Name(slot, bank) => {
                        let values = if bank == Bank::Active {
                            &banks(slot).active
                        } else {
                            &banks(slot).saved
                        };
                        let mut text = [0; 11];
                        text[..values.name.len()].copy_from_slice(values.name.as_bytes());
                        EqReply::Name {
                            text,
                            unverified_payload: None,
                        }
                    }
                    EqReport::Gains(slot) => {
                        let gains = |bands: &EqBands| bands.as_array().map(|band| band.gain_db);
                        EqReply::Gains(
                            gains(&banks(slot).active.bands),
                            gains(&banks(slot).saved.bands),
                        )
                    }
                    EqReport::Band(slot, index) => {
                        let [active, saved] = [&banks(slot).active, &banks(slot).saved]
                            .map(|values| values.bands.as_array()[usize::from(index - 1)]);
                        EqReply::Band {
                            widths: [active.bandwidth_raw, saved.bandwidth_raw],
                            frequencies: [active.frequency_hz, saved.frequency_hz],
                        }
                    }
                    EqReport::Save => {
                        device.saves += 1;
                        device.records_at_save = Some(records(dir));
                        if device.lock_records_at_save {
                            set_mode(&dir.join("astro-eq-recovery"), 0o500);
                        }
                        device.save_result?;
                        if device.save_ignored {
                            return Ok(Reply::Equalizer(EqReply::Echo));
                        }
                        for banks in &mut device.memory.slots {
                            banks.saved = banks.active.clone();
                        }
                        let native = &mut device.native;
                        native.sidetone.saved = native.sidetone.active;
                        native.alerts.saved = native.alerts.active;
                        if device.side_effect {
                            device.native.sidetone.saved = device.native.sidetone.active + 1;
                        }
                        EqReply::Echo
                    }
                    _ => return Err(OperationError::Invalid),
                })
            }
            _ => return Err(OperationError::Invalid),
        })
    }

    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    struct Bench {
        device: RefCell<Device>,
        dir: tempfile::TempDir,
        session: MemorySession,
        context: Context,
        gates: Gates,
        /// What the user accepted in the dialog, sent with every save.
        accepted: SavePending,
    }

    impl Bench {
        fn new(device: Device) -> Self {
            Self {
                device: RefCell::new(device),
                dir: tempfile::tempdir().unwrap(),
                session: MemorySession::default(),
                context: Context {
                    device: DeviceId::from_verified_key("bench").unwrap(),
                    usb_generation: 1,
                    hid_generation: 1,
                },
                gates: Gates {
                    read: true,
                    eq_activate_bench: true,
                    eq_volatile_bench: true,
                    eq_save: true,
                    ..Gates::default()
                },
                accepted: SavePending::default(),
            }
        }

        fn run(&mut self, action: MemoryRequest) -> Result<EqMemorySnapshot, OperationError> {
            let (device, dir, gates) = (&self.device, self.dir.path(), self.gates);
            let result = self.session.run(
                action,
                gates,
                Some(&a50_backup::test_dir(dir)),
                &self.context,
                |request| {
                    // The real transport refuses every report outside the gates.
                    if !gates.allows(request) || !(permits_query(request) || request.modifies()) {
                        return Err(OperationError::NotAuthorized);
                    }
                    reply(&mut device.borrow_mut(), dir, request)
                },
            );
            if result.is_err() {
                self.session.invalidate();
            }
            result.map(|()| self.session.snapshot(Availability::Available, gates))
        }

        fn activate(
            &mut self,
            revision: u32,
            slot: u8,
        ) -> Result<EqMemorySnapshot, OperationError> {
            self.run(MemoryRequest::Change {
                revision,
                intent: EqPhysicalIntent::Activate { slot },
            })
        }

        fn save(&mut self, slot: u8) -> Result<EqMemorySnapshot, OperationError> {
            let revision = self.run(MemoryRequest::Read)?.revision.unwrap();
            self.run(MemoryRequest::Change {
                revision,
                intent: EqPhysicalIntent::Save {
                    slot,
                    accepted: self.accepted.clone(),
                },
            })
        }

        fn read_records(&self) -> Vec<serde_json::Value> {
            let Ok(entries) = std::fs::read_dir(self.dir.path().join("astro-eq-recovery")) else {
                return Vec::new();
            };
            let mut records = entries
                .map(|entry| {
                    let file = std::fs::File::open(entry.unwrap().path()).unwrap();
                    serde_json::from_reader::<_, serde_json::Value>(file).unwrap()
                })
                .collect::<Vec<_>>();
            // Pending first, then the outcome that refers to it.
            records.sort_by_key(|record| record["state"] != "pending");
            records
        }
    }

    fn preset(index: usize) -> (String, EqBands) {
        let preset = &alloy_core::astro::equalizer::factory_presets()[index];
        (preset.name.clone(), preset.bands)
    }

    impl Bench {
        fn change(&mut self, intent: EqPhysicalIntent) -> Result<EqMemorySnapshot, OperationError> {
            let revision = self.session.revision;
            self.run(MemoryRequest::Change { revision, intent })
        }

        /// Plays a factory preset in the slot in use.
        fn play(&mut self, index: usize) -> Result<EqMemorySnapshot, OperationError> {
            let (preset, bands) = preset(index);
            let slot = self.session.observed.as_ref().unwrap().active_slot;
            self.change(EqPhysicalIntent::Preview {
                slot,
                bands,
                preset,
            })
        }

        fn end(&mut self) -> Result<EqMemorySnapshot, OperationError> {
            self.change(EqPhysicalIntent::EndPreview)
        }

        fn restore(&mut self) -> Result<EqMemorySnapshot, OperationError> {
            self.change(EqPhysicalIntent::RestorePreview)
        }

        fn bands(&self, slot: usize) -> EqBands {
            self.device.borrow().memory.slots[slot - 1].active.bands
        }

        fn previews(&self) -> usize {
            std::fs::read_dir(self.dir.path().join("astro-eq-preview")).map_or(0, Iterator::count)
        }

        fn state(&self) -> Option<alloy_core::astro::equalizer::memory::EqPreview> {
            self.session
                .snapshot(Availability::Available, self.gates)
                .preview
        }

        /// The process ended or the connection was replaced: only the headset
        /// and the disk remain.
        fn restart(&mut self) {
            self.session = MemorySession::default();
        }
    }

    /// Slot 03 in use, with an edit that was never saved.
    fn preview_bench() -> (Bench, EqMemory) {
        let mut device = device();
        gain(&mut device.memory, 2, 2);
        let before = device.memory.clone();
        let mut bench = Bench::new(device);
        bench.run(MemoryRequest::Read).unwrap();
        (bench, before)
    }

    #[test]
    fn a_preview_plays_in_the_slot_in_use_and_ends_with_the_unsaved_edit_back() {
        let (mut bench, before) = preview_bench();
        for index in [1, 2, 1] {
            let state = bench.play(index).unwrap().preview.unwrap();
            assert_eq!(bench.bands(3), preset(index).1);
            assert_eq!((state.slot, state.live), (3, true));
            assert_eq!(state.preset, preset(index).0);
            assert_eq!(state.original, before.slots[2].active.bands);
            assert_eq!(bench.previews(), 1);
        }
        let ended = bench.end().unwrap();
        assert_eq!(ended.preview, None);
        assert_eq!(ended.memory.as_ref(), Some(&before));
        assert_eq!(bench.device.borrow().memory, before);
        assert_eq!((bench.previews(), bench.device.borrow().saves), (0, 0));
        assert_eq!(ended.recovery, None);
    }

    #[test]
    fn a_kept_preview_stays_as_an_unsaved_edit() {
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        let sent = bench.device.borrow().modifying_reports;
        let kept = bench.change(EqPhysicalIntent::KeepPreview).unwrap();
        assert_eq!(kept.preview, None);
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        assert_eq!(bench.bands(3), preset(1).1);
        assert_eq!(
            bench.device.borrow().memory.slots[2].saved,
            before.slots[2].saved
        );
        assert_eq!(bench.previews(), 0);
        // From here it is a common edit: it can be undone and saved.
        let bands = before.slots[2].active.bands;
        bench
            .change(EqPhysicalIntent::ApplyBands { slot: 3, bands })
            .unwrap();
        assert_eq!(bench.device.borrow().memory, before);
    }

    #[test]
    fn nothing_else_writes_or_saves_while_a_preview_plays() {
        let (mut bench, _) = preview_bench();
        bench.play(1).unwrap();
        let sent = bench.device.borrow().modifying_reports;
        for intent in [
            EqPhysicalIntent::Save {
                slot: 3,
                accepted: SavePending::default(),
            },
            EqPhysicalIntent::Activate { slot: 1 },
            EqPhysicalIntent::ApplyBands {
                slot: 3,
                bands: preset(2).1,
            },
            EqPhysicalIntent::Restore,
        ] {
            assert_eq!(bench.change(intent), Err(OperationError::NotAuthorized));
            bench.run(MemoryRequest::Read).unwrap();
            assert!(bench.state().unwrap().live);
        }
        let device = bench.device.borrow();
        assert_eq!((device.modifying_reports, device.saves), (sent, 0));
    }

    #[test]
    fn a_preview_without_its_record_on_disk_sends_nothing() {
        let (mut bench, before) = preview_bench();
        let records = bench.dir.path().join("astro-eq-preview");
        std::fs::create_dir(&records).unwrap();
        set_mode(&records, 0o750);
        assert_eq!(bench.play(1), Err(OperationError::NotAuthorized));
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::Backup));
        assert_eq!(snapshot.preview, None);
        assert_eq!(bench.device.borrow().modifying_reports, 0);
        assert_eq!(bench.device.borrow().memory, before);
    }

    #[test]
    fn the_headset_button_ends_the_preview_in_the_slot_that_left() {
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        bench.device.borrow_mut().memory.active_slot = 1;
        // The preset never follows to another slot.
        assert_eq!(bench.play(2), Err(OperationError::Stale));
        assert!(bench.state().unwrap().live);
        let ended = bench.end().unwrap();
        assert_eq!(ended.preview, None);
        let device = bench.device.borrow();
        assert_eq!(device.memory.slots, before.slots);
        assert_eq!(device.memory.active_slot, 1, "a troca do usuário fica");
    }

    #[test]
    fn a_button_press_during_the_return_is_read_again_and_finished() {
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        // The button is pressed before the return, still unknown to the session.
        bench.device.borrow_mut().memory.active_slot = 2;
        assert_eq!(bench.end().unwrap().preview, None);
        assert_eq!(bench.device.borrow().memory.slots, before.slots);
        assert_eq!(bench.previews(), 0);
    }

    #[test]
    fn a_forced_exit_is_found_in_the_next_reading_and_only_restored_on_request() {
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        bench.restart();
        let sent = bench.device.borrow().modifying_reports;
        let read = bench.run(MemoryRequest::Read).unwrap();
        let state = read.preview.unwrap();
        assert_eq!((state.slot, state.live), (3, false));
        assert_eq!(state.preset, preset(1).0);
        assert_eq!(state.original, before.slots[2].active.bands);
        // Neither a new preview nor a save goes over it.
        assert_eq!(bench.play(2), Err(OperationError::NotAuthorized));
        assert_eq!(bench.save(3), Err(OperationError::NotAuthorized));
        bench.run(MemoryRequest::Observe).unwrap();
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        assert_eq!(bench.restore().unwrap().preview, None);
        assert_eq!(bench.device.borrow().memory, before);
        assert_eq!(bench.previews(), 0);
        bench.play(2).unwrap();
    }

    #[test]
    fn an_interrupted_preview_ends_alone_when_the_slot_has_its_bands_or_a_new_edit() {
        // Back to the original by other means: no notice, no record.
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        bench.restart();
        bench.device.borrow_mut().memory = before.clone();
        assert_eq!(bench.run(MemoryRequest::Read).unwrap().preview, None);
        assert_eq!(bench.previews(), 0);

        // An edit in another slot keeps the notice; in this slot, it replaces it.
        bench.play(1).unwrap();
        bench.restart();
        bench.run(MemoryRequest::Read).unwrap();
        for (slot, kept) in [(1, true), (3, false)] {
            let bands = preset(4).1;
            let next = bench
                .change(EqPhysicalIntent::ApplyBands { slot, bands })
                .unwrap();
            assert_eq!(next.preview.is_some(), kept, "slot {slot}");
        }
        assert_eq!(bench.previews(), 0);
    }

    #[test]
    fn a_record_of_another_headset_is_not_offered_nor_removed() {
        let (mut bench, _) = preview_bench();
        bench.play(1).unwrap();
        bench.restart();
        let own = bench.device.borrow().memory.clone();
        bench.device.borrow_mut().memory.slots[0].saved.bands = preset(4).1;
        assert_eq!(bench.run(MemoryRequest::Read).unwrap().preview, None);
        assert_eq!(bench.previews(), 1);
        bench.device.borrow_mut().memory = own;
        assert!(bench.run(MemoryRequest::Read).unwrap().preview.is_some());
        // An unreadable record is ignored and kept.
        let records = bench.dir.path().join("astro-eq-preview");
        std::fs::write(records.join("x.json"), b"{").unwrap();
        bench.restart();
        assert!(bench.run(MemoryRequest::Read).unwrap().preview.is_some());
        assert_eq!(bench.previews(), 2);
    }

    #[test]
    fn a_change_made_outside_the_alloy_is_never_overwritten_by_the_return() {
        let (mut bench, _) = preview_bench();
        bench.play(1).unwrap();
        bench.device.borrow_mut().memory.slots[2].active.bands = preset(4).1;
        let sent = bench.device.borrow().modifying_reports;
        assert!(!bench.end().unwrap().preview.unwrap().live);
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        assert_eq!(bench.bands(3), preset(4).1);
        // The explicit restore still works.
        assert_eq!(bench.restore().unwrap().preview, None);
    }

    #[test]
    fn an_automatic_return_never_writes_over_an_interrupted_preview() {
        // Another program changes the slot, and the next click finds it out.
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        bench.device.borrow_mut().memory.slots[2].active.bands = preset(4).1;
        let sent = bench.device.borrow().modifying_reports;
        assert_eq!(bench.play(2), Err(OperationError::Stale));
        bench.run(MemoryRequest::Read).unwrap();
        assert_eq!(bench.play(2), Err(OperationError::NotAuthorized));
        for _ in 0..2 {
            assert!(!bench.end().unwrap().preview.unwrap().live);
        }
        // Nor after a restart, with the preview only on disk.
        bench.restart();
        assert!(!bench.end().unwrap().preview.unwrap().live);
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        assert_eq!(bench.bands(3), preset(4).1);
        assert_eq!(bench.restore().unwrap().preview, None);
        assert_eq!(bench.device.borrow().memory, before);
    }

    #[test]
    fn a_restore_does_not_answer_an_interruption_found_only_by_it() {
        let (mut bench, _) = preview_bench();
        bench.play(1).unwrap();
        bench.device.borrow_mut().memory.slots[2].active.bands = preset(4).1;
        assert!(!bench.restore().unwrap().preview.unwrap().live);
        assert_eq!(bench.bands(3), preset(4).1);
    }

    #[test]
    fn a_headset_turned_off_keeps_the_record_and_receives_nothing() {
        let (mut bench, before) = preview_bench();
        bench.play(1).unwrap();
        let sent = bench.device.borrow().modifying_reports;
        bench.device.borrow_mut().headset = HeadsetState::Off;
        bench.session.invalidate();
        assert_eq!(bench.end(), Err(OperationError::NotAuthorized));
        assert!(!bench.state().unwrap().live);
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        bench.device.borrow_mut().headset = HeadsetState::On;
        assert!(
            !bench
                .run(MemoryRequest::Read)
                .unwrap()
                .preview
                .unwrap()
                .live
        );
        assert_eq!(bench.restore().unwrap().preview, None);
        assert_eq!(bench.device.borrow().memory, before);
    }

    #[test]
    fn a_button_press_at_any_write_never_leaves_a_mixed_equalization() {
        fn press(device: &mut Device) -> Result<(), OperationError> {
            device.memory.active_slot = 1;
            Ok(())
        }
        let started = {
            let (mut bench, _) = preview_bench();
            bench.play(1).unwrap();
            bench.device.borrow().modifying_reports
        };
        for at in 1..=2 * started {
            let (mut bench, before) = preview_bench();
            bench.device.borrow_mut().on_write = Some((at, press));
            let playing = bench.play(1).unwrap();
            assert_eq!(bench.bands(3), preset(1).1, "escrita {at}");
            assert!(playing.preview.unwrap().live);
            if at <= started {
                assert_eq!(playing.memory.unwrap().active_slot, 1);
            }
            let ended = bench.end().unwrap();
            assert_eq!(ended.preview, None);
            assert!(ended.recovery.is_none_or(|recovery| !recovery.interrupted));
            assert_eq!(ended.memory.unwrap().active_slot, 1);
            let device = bench.device.borrow();
            assert_eq!(device.memory.slots, before.slots, "escrita {at}");
            assert_eq!(device.memory.active_slot, 1);
        }
    }

    /// Every write of a start, of a swap of presets and of a return may be the
    /// one that loses the connection.
    type Step = fn(&mut Bench) -> Result<EqMemorySnapshot, OperationError>;

    #[test]
    fn a_connection_lost_at_any_write_leaves_the_original_bands_recoverable() {
        fn lost(device: &mut Device) -> Result<(), OperationError> {
            assert!(device.modifying_reports > 0);
            Err(OperationError::Timeout)
        }
        let steps: [Step; 4] = [
            |bench| bench.play(1),
            |bench| bench.play(4),
            |bench| bench.play(2),
            |bench| bench.end(),
        ];
        let writes = {
            let (mut bench, _) = preview_bench();
            for step in steps {
                step(&mut bench).unwrap();
            }
            bench.device.borrow().modifying_reports
        };
        assert!(writes > 10);
        for (at, arrived) in (1..=writes).flat_map(|at| [(at, false), (at, true)]) {
            let (mut bench, before) = preview_bench();
            if arrived {
                bench.device.borrow_mut().lose_answer_at = Some(at);
            } else {
                bench.device.borrow_mut().on_write = Some((at, lost));
            }
            let failed = steps.iter().find_map(|step| step(&mut bench).err());
            assert_eq!(failed, Some(OperationError::Timeout), "escrita {at}");
            assert!(!bench.state().unwrap().live);
            assert_eq!(bench.device.borrow().modifying_reports, at, "sem repetir");
            // A new connection: the notice, then the restore.
            bench.restart();
            let read = bench.run(MemoryRequest::Read).unwrap();
            if bench.device.borrow().memory == before {
                assert_eq!(read.preview, None);
            } else {
                assert!(!read.preview.unwrap().live);
                assert_eq!(bench.restore().unwrap().preview, None);
            }
            assert_eq!(bench.device.borrow().memory, before, "escrita {at}");
            assert_eq!((bench.previews(), bench.device.borrow().saves), (0, 0));
        }
    }

    impl Bench {
        /// The automatic save of the settings, without any reading before it.
        fn save_settings(&mut self, sidetone: u8) -> (SettingsAttempt, Result<(), OperationError>) {
            let accepted = vec![PendingNative {
                setting: alloy_core::astro::equalizer::save_preflight::NativeSetting::Sidetone,
                active: sidetone,
                saved: 50,
            }];
            let result = self.run(MemoryRequest::SaveSettings { accepted }).map(drop);
            (self.session.take_attempt(), result)
        }
    }

    fn settings_bench(sidetone: u8) -> Bench {
        let mut device = device();
        device.native.sidetone.active = sidetone;
        Bench::new(device)
    }

    #[test]
    fn the_settings_are_saved_alone_with_every_slot_as_it_was() {
        let mut bench = settings_bench(35);
        let before = bench.device.borrow().memory.clone();
        assert_eq!(bench.save_settings(35), (SettingsAttempt::Saved, Ok(())));
        let device = bench.device.borrow();
        assert_eq!((device.saves, device.modifying_reports), (1, 1));
        assert_eq!(device.records_at_save, Some(1));
        assert_eq!(device.native.sidetone.saved, 35);
        assert_eq!(device.memory, before);
        drop(device);
        assert_eq!(bench.session.take_native().unwrap().sidetone.saved, 35);
        assert_eq!(bench.session.pending_slots(), Some(Vec::new()));
        let records = bench.read_records();
        assert_eq!(records[0]["slot"], serde_json::Value::Null);
        assert_eq!(records[1]["state"], "confirmed");
        // Nothing is left to save, so the same list is refused.
        let again = bench.save_settings(35);
        assert_eq!(again, (SettingsAttempt::Refused, Ok(())));
        assert_eq!(bench.device.borrow().saves, 1);
    }

    #[test]
    fn a_slot_pending_before_or_right_at_the_save_never_goes_along() {
        for slot in 0..3 {
            let mut bench = settings_bench(35);
            gain(&mut bench.device.borrow_mut().memory, slot, 1);
            assert_eq!(bench.save_settings(35), (SettingsAttempt::Refused, Ok(())));
            assert_eq!(bench.session.pending_slots(), Some(vec![slot as u8 + 1]));
            assert_eq!(bench.device.borrow().modifying_reports, 0);
            assert!(bench.read_records().is_empty());
        }
        // The edit appears after the durable record, right before the transmission.
        let mut bench = settings_bench(35);
        bench.device.borrow_mut().change_after_pending = true;
        let (attempt, result) = bench.save_settings(35);
        assert_eq!(attempt, SettingsAttempt::Refused);
        assert_eq!(result, Err(OperationError::Stale));
        let device = bench.device.borrow();
        assert_eq!((device.saves, device.modifying_reports), (0, 0));
        assert!(!device.memory.slots[1].active_matches_saved());
        assert_eq!(device.native.sidetone.saved, 50);
        drop(device);
        assert_eq!(bench.read_records()[1]["cause"], "final_reread_changed");
    }

    /// The edit appears at each request of the attempt, one run per request.
    /// The worker never runs an edit of the Alloy during it: this one is external.
    #[test]
    fn an_edit_at_any_moment_up_to_the_last_reading_of_its_slot_is_never_persisted() {
        let (total, last_seen) = {
            let mut bench = settings_bench(35);
            assert_eq!(bench.save_settings(35).0, SettingsAttempt::Saved);
            let device = bench.device.borrow();
            let save = Request::Equalizer(EqReport::Save);
            let total = device.requests.iter().position(|r| *r == save).unwrap();
            let gains = |request: &Request| *request == Request::Equalizer(EqReport::Gains(2));
            (
                total,
                device.requests[..total].iter().rposition(gains).unwrap(),
            )
        };
        assert!(total > 100);
        for at in 0..total {
            let mut bench = settings_bench(35);
            bench.device.borrow_mut().edit_at_request = Some(at);
            let (attempt, _) = bench.save_settings(35);
            let device = bench.device.borrow();
            if at <= last_seen {
                assert_eq!(device.saves, 0, "pedido {at}");
                assert_ne!(attempt, SettingsAttempt::Saved);
                assert!(!device.memory.slots[1].active_matches_saved());
            } else {
                // Made by another program after the last reading of the slot: the
                // readings after the save find it, and it is never called saved.
                assert_eq!(attempt, SettingsAttempt::Unconfirmed, "pedido {at}");
            }
        }
    }

    #[test]
    fn a_preview_playing_interrupted_or_found_on_disk_holds_the_settings() {
        let mut device = device();
        device.native.sidetone.active = 35;
        // The preset sounds like what the slot has saved: during the preview every
        // slot looks clean, but the edit that was there is only in the record.
        let slot = usize::from(device.memory.active_slot - 1);
        device.memory.slots[slot].saved.bands = preset(1).1;
        let mut bench = Bench::new(device);
        bench.run(MemoryRequest::Read).unwrap();
        bench.play(1).unwrap();
        assert_eq!(
            bench.save_settings(35),
            (SettingsAttempt::Refused, Err(OperationError::NotAuthorized))
        );
        bench.session.interrupt_preview();
        assert_eq!(bench.save_settings(35).0, SettingsAttempt::Refused);
        bench.restart();
        assert_eq!(bench.save_settings(35), (SettingsAttempt::Refused, Ok(())));
        assert_eq!(bench.session.pending_slots(), Some(Vec::new()));
        assert_eq!(bench.session.preview_slot(), Some(slot as u8 + 1));
        assert_eq!(bench.device.borrow().saves, 0);
        // The slot has its bands back, so it is a pending slot like any other.
        bench.restore().unwrap();
        assert_eq!(bench.save_settings(35).0, SettingsAttempt::Refused);
        assert_eq!(bench.session.pending_slots().unwrap().len(), 1);
        assert_eq!(bench.device.borrow().saves, 0);
    }

    #[test]
    fn a_slot_given_back_by_a_preview_is_judged_by_what_it_had_before() {
        for restored in [false, true] {
            for edited in [false, true] {
                let mut device = device();
                device.native.sidetone.active = 35;
                let slot = usize::from(device.memory.active_slot - 1);
                if edited {
                    gain(&mut device.memory, slot, 2);
                }
                let mut bench = Bench::new(device);
                bench.run(MemoryRequest::Read).unwrap();
                bench.play(1).unwrap();
                if restored {
                    bench.session.interrupt_preview();
                    bench.restore().unwrap();
                } else {
                    bench.end().unwrap();
                }
                let pending = if edited { vec![slot as u8 + 1] } else { vec![] };
                assert_eq!(bench.session.preview_slot(), None);
                assert_eq!(bench.session.pending_slots(), Some(pending));
                let (attempt, _) = bench.save_settings(35);
                let expected = if edited {
                    SettingsAttempt::Refused
                } else {
                    SettingsAttempt::Saved
                };
                assert_eq!(attempt, expected);
            }
        }
    }

    #[test]
    fn a_save_of_the_settings_reports_each_way_it_can_fail() {
        let run = |change: fn(&mut Device)| {
            let mut bench = settings_bench(35);
            change(&mut bench.device.borrow_mut());
            let (attempt, _) = bench.save_settings(35);
            let saves = bench.device.borrow().saves;
            (attempt, saves)
        };
        use SettingsAttempt::*;
        assert_eq!(run(|d| d.headset = HeadsetState::Off), (Unreachable, 0));
        assert_eq!(run(|d| d.firmware[1].1 = 44), (FirmwareUnvalidated, 0));
        assert_eq!(run(|d| d.native.sidetone.active = 36), (Refused, 0));
        assert_eq!(run(|d| d.native.alerts.active = 30), (Refused, 0));
        assert_eq!(run(|d| d.native.sliders[0].active = 101), (Failed, 0));
        assert_eq!(
            run(|d| d.save_result = Err(OperationError::NotAuthorized)),
            (Failed, 1)
        );
        assert_eq!(run(|d| d.save_ignored = true), (Failed, 1));
        assert_eq!(
            run(|d| d.save_result = Err(OperationError::Timeout)),
            (Unconfirmed, 1)
        );
        assert_eq!(run(|d| d.side_effect = true), (Unconfirmed, 1));
        assert_eq!(run(|d| d.lock_records_at_save = true), (Unconfirmed, 1));

        let mut bench = settings_bench(35);
        bench.gates.eq_save = false;
        assert_eq!(bench.save_settings(35).0, Failed);
        assert_eq!(bench.device.borrow().requests.len(), 0);
    }

    #[test]
    fn one_save_persists_only_the_pending_inactive_slot_after_a_durable_intent() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        let mut bench = Bench::new(device);
        assert!(bench.run(MemoryRequest::Read).unwrap().savable);
        let snapshot = bench.save(1).unwrap();

        let device = bench.device.borrow();
        assert_eq!(device.saves, 1);
        // The pending record was on disk before the report left the session.
        assert_eq!(device.records_at_save, Some(1));
        drop(device);
        let memory = snapshot.memory.unwrap();
        assert_eq!(memory.slots[0].saved, memory.slots[0].active);
        assert_eq!(memory.active_slot, 3);
        assert_eq!(snapshot.save_block, None);
        assert_eq!(snapshot.recovery, None);
        let records = bench.read_records();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["state"], "pending");
        assert_eq!(records[0]["operation"], "save_values");
        assert_eq!(records[0]["slot"], 1);
        assert_eq!(
            records[0]["expectedAfter"]["values"]["slots"][0]["saved"],
            records[1]["observed"]["eq"]["values"]["slots"][0]["saved"]
        );
        assert_eq!(records[0]["before"]["native"]["default_balance"][1], 126);
        assert_eq!(records[1]["state"], "confirmed");
    }

    #[test]
    fn readiness_failures_publish_a_reason_without_any_transmission_or_record() {
        type Case = (fn(&mut Device), u8, SaveBlock);
        let cases: [Case; 6] = [
            (|d| gain(&mut d.memory, 0, 1), 4, SaveBlock::InvalidTarget),
            (|_| {}, 1, SaveBlock::NothingToSave),
            (|d| gain(&mut d.memory, 0, 1), 3, SaveBlock::NothingToSave),
            (
                |d| {
                    gain(&mut d.memory, 0, 1);
                    gain(&mut d.memory, 1, 1);
                },
                1,
                SaveBlock::ConfirmationRequired,
            ),
            (
                |d| {
                    gain(&mut d.memory, 0, 1);
                    d.native.mic_eq[0] = 1;
                },
                1,
                SaveBlock::ConfirmationRequired,
            ),
            (
                |d| {
                    gain(&mut d.memory, 0, 1);
                    d.native.noise_gate = NativeNoiseGate {
                        active: NoiseGate::Night,
                        saved: NoiseGate::Home,
                    };
                },
                1,
                SaveBlock::ConfirmationRequired,
            ),
        ];
        for (prepare, slot, block) in cases {
            let mut device = device();
            prepare(&mut device);
            let mut bench = Bench::new(device);
            assert_eq!(bench.save(slot).unwrap().save_block, Some(block));
            assert_eq!(bench.device.borrow().saves, 0);
            assert!(bench.read_records().is_empty());
        }
    }

    #[test]
    fn unvalidated_firmware_or_missing_opt_in_never_transmits() {
        let mut changed = device();
        gain(&mut changed.memory, 0, 1);
        changed.firmware[1].1 = 44;
        let mut other = Bench::new(changed);
        assert!(!other.run(MemoryRequest::Read).unwrap().savable);
        assert_eq!(other.save(1), Err(OperationError::NotAuthorized));

        let mut pending = device();
        gain(&mut pending.memory, 0, 1);
        let mut closed = Bench::new(pending);
        closed.gates.eq_save = false;
        assert!(!closed.run(MemoryRequest::Read).unwrap().savable);
        assert_eq!(closed.save(1), Err(OperationError::NotAuthorized));
        for bench in [other, closed] {
            assert_eq!(bench.device.borrow().saves, 0);
            assert!(bench.read_records().is_empty());
        }
    }

    #[test]
    fn a_save_timeout_stays_indeterminate_and_is_never_repeated() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        device.save_result = Err(OperationError::Timeout);
        let mut bench = Bench::new(device);
        assert_eq!(bench.save(1), Err(OperationError::Timeout));
        let recovery = bench
            .session
            .snapshot(Availability::CommunicationFailure, bench.gates)
            .recovery
            .unwrap();
        assert!(recovery.interrupted && recovery.pending_write && recovery.persistent);
        assert!(!recovery.can_restore);

        // A fresh read unlocks neither another save nor a volatile restore.
        bench.device.borrow_mut().save_result = Ok(());
        for intent in [
            EqPhysicalIntent::Save {
                slot: 1,
                accepted: SavePending::default(),
            },
            EqPhysicalIntent::Restore,
        ] {
            let revision = bench.run(MemoryRequest::Read).unwrap().revision.unwrap();
            assert!(
                bench
                    .run(MemoryRequest::Change { revision, intent })
                    .is_err()
            );
        }
        assert_eq!(bench.device.borrow().saves, 1);
        let records = bench.read_records();
        assert_eq!(records.len(), 2);
        assert_eq!(records[1]["state"], "indeterminate");
        assert_eq!(records[1]["cause"], "transmission");
    }

    #[test]
    fn a_powered_off_headset_never_receives_a_firmware_query() {
        let mut device = device();
        device.headset = HeadsetState::Off;
        let mut bench = Bench::new(device);
        // Same refusal as before the save gate existed: no ambiguous exchange.
        assert_eq!(
            bench.run(MemoryRequest::Read),
            Err(OperationError::NotAuthorized)
        );
        bench.device.borrow_mut().headset = HeadsetState::On;
        assert!(bench.run(MemoryRequest::Read).unwrap().savable);
        assert_eq!(bench.device.borrow().headset_firmware_queries, 0);
    }

    #[test]
    fn an_unexpected_persisted_side_effect_interrupts_after_the_single_save() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        device.native.sidetone = NativePercent {
            active: 10,
            saved: 10,
        };
        device.side_effect = true;
        let mut bench = Bench::new(device);
        assert_eq!(bench.save(1), Err(OperationError::Partial));
        assert_eq!(bench.device.borrow().saves, 1);
        let recovery = bench
            .session
            .snapshot(Availability::Available, bench.gates)
            .recovery
            .unwrap();
        assert!(recovery.persistent && recovery.pending_write);
        let records = bench.read_records();
        assert_eq!(records[1]["cause"], "unexpected_readback");
        assert_eq!(records[1]["observed"]["native"]["sidetone"]["saved"], 11);
    }

    #[test]
    fn an_unwritable_pending_record_blocks_the_save_and_is_reported() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        let mut bench = Bench::new(device);
        let records = bench.dir.path().join("astro-eq-recovery");
        std::fs::create_dir(&records).unwrap();
        // Group-readable directories are refused before any record is written.
        set_mode(&records, 0o750);
        assert_eq!(bench.save(1), Err(OperationError::NotAuthorized));
        assert_eq!(bench.device.borrow().saves, 0);
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::Backup));
        assert_eq!(snapshot.recovery, None);

        // Nothing was sent, so a later attempt with a usable directory proceeds.
        set_mode(&records, 0o700);
        assert_eq!(bench.save(1).unwrap().record_failure, None);
        assert_eq!(bench.device.borrow().saves, 1);
    }

    #[test]
    fn the_stable_lock_keeps_volatile_writes_to_the_validated_firmware() {
        for (headset_minor, accepted) in [(43, true), (44, false)] {
            let mut device = device();
            device.firmware[1].1 = headset_minor;
            let mut bench = Bench::new(device);
            bench.session.firmware_lock = FirmwareLock(true);
            bench.gates.eq_save = false;
            let snapshot = bench.run(MemoryRequest::Read).unwrap();
            assert_eq!(snapshot.writable, accepted);
            let result = bench.run(MemoryRequest::Change {
                revision: snapshot.revision.unwrap(),
                intent: EqPhysicalIntent::Activate { slot: 2 },
            });
            assert_eq!(result.is_ok(), accepted);
            if !accepted {
                assert_eq!(result, Err(OperationError::NotAuthorized));
                assert_eq!(bench.device.borrow().modifying_reports, 0);
                assert!(bench.read_records().is_empty());
            }
        }
        // Development keeps the earlier rule: firmware only gates SAVE_VALUES.
        let mut device = device();
        device.firmware[1].1 = 44;
        let mut bench = Bench::new(device);
        bench.session.firmware_lock = FirmwareLock(false);
        bench.gates.eq_save = false;
        assert!(bench.run(MemoryRequest::Read).unwrap().writable);
        assert_eq!(bench.device.borrow().headset_firmware_queries, 0);
    }

    /// Stable bench with a confirmed activation: one volatile backup on disk.
    fn stable_bench_with_backup() -> (Bench, EqMemorySnapshot, usize) {
        let mut bench = Bench::new(device());
        bench.session.firmware_lock = FirmwareLock(true);
        bench.gates.eq_save = false;
        let revision = bench.run(MemoryRequest::Read).unwrap().revision.unwrap();
        let activated = bench
            .run(MemoryRequest::Change {
                revision,
                intent: EqPhysicalIntent::Activate { slot: 2 },
            })
            .unwrap();
        assert!(activated.recovery.as_ref().unwrap().can_restore);
        let records = records(bench.dir.path());
        assert_eq!(records, 1);
        let sent = bench.device.borrow().modifying_reports;
        assert_eq!(sent, 1);
        (bench, activated, sent)
    }

    fn assert_backup_kept(bench: &Bench, records_before: usize) {
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        let recovery = snapshot.recovery.expect("backup preservado");
        assert!(!recovery.interrupted && !recovery.persistent);
        assert_eq!(records(bench.dir.path()), records_before);
    }

    #[test]
    fn a_lost_link_or_reopened_session_drops_the_firmware_but_keeps_the_backup() {
        let (mut bench, activated, sent) = stable_bench_with_backup();
        // Loss of communication or a reopened handle (`ReadSession::connect`).
        bench.session.invalidate();
        assert_eq!(bench.session.firmware, None);
        let refused = bench.run(MemoryRequest::Change {
            revision: activated.revision.unwrap(),
            intent: EqPhysicalIntent::Restore,
        });
        assert_eq!(refused, Err(OperationError::Stale));
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        assert_backup_kept(&bench, 1);
        // A new reading takes the firmware again and recovery is offered again.
        let reread = bench.run(MemoryRequest::Read).unwrap();
        assert!(reread.writable && reread.recovery.unwrap().can_restore);
        assert_eq!(bench.session.firmware.map(validated), Some(true));
    }

    #[test]
    fn an_activation_after_a_reopened_session_reads_again_and_proceeds() {
        let mut bench = Bench::new(device());
        let read = bench.run(MemoryRequest::Read).unwrap();
        bench.session.invalidate();
        let activated = bench.activate(read.revision.unwrap(), 1).unwrap();
        assert_eq!(activated.memory.unwrap().active_slot, 1);
        assert_eq!(bench.device.borrow().modifying_reports, 1);
    }

    #[test]
    fn an_activation_after_a_reopened_session_still_refuses_a_changed_memory() {
        let changes: [fn(&mut EqMemory); 2] = [
            |memory| gain(memory, 0, 1),
            // The headset button.
            |memory| memory.active_slot = 2,
        ];
        for change in changes {
            let mut bench = Bench::new(device());
            let revision = bench.run(MemoryRequest::Read).unwrap().revision.unwrap();
            bench.session.invalidate();
            change(&mut bench.device.borrow_mut().memory);
            let refused = bench.activate(revision, 1);
            assert_eq!(refused, Err(OperationError::Stale));
            // Asking again with the same revision never turns the conflict into a write.
            assert_eq!(bench.activate(revision, 1), Err(OperationError::Stale));
            assert_eq!(bench.device.borrow().modifying_reports, 0);
            let read = bench.run(MemoryRequest::Read).unwrap();
            bench.activate(read.revision.unwrap(), 1).unwrap();
            assert_eq!(bench.device.borrow().modifying_reports, 1);
        }
    }

    #[test]
    fn an_activation_without_any_reading_or_with_the_headset_off_sends_nothing() {
        let mut bench = Bench::new(device());
        assert_eq!(bench.activate(0, 1), Err(OperationError::Stale));
        let revision = bench.run(MemoryRequest::Read).unwrap().revision.unwrap();
        bench.session.invalidate();
        bench.device.borrow_mut().headset = HeadsetState::Off;
        assert_eq!(
            bench.activate(revision, 1),
            Err(OperationError::NotAuthorized)
        );
        assert_eq!(bench.device.borrow().modifying_reports, 0);
    }

    #[test]
    fn another_headset_on_the_same_base_is_refused_before_any_write() {
        let (mut bench, activated, sent) = stable_bench_with_backup();
        // Another headset with the same memory replaces the first one on the
        // same base, between two polls: the reading is still fresh.
        bench.device.borrow_mut().firmware[1].1 = 44;
        let refused = bench.run(MemoryRequest::Change {
            revision: activated.revision.unwrap(),
            intent: EqPhysicalIntent::Activate { slot: 1 },
        });
        assert_eq!(refused, Err(OperationError::NotAuthorized));
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        assert!(snapshot.firmware_unvalidated && !snapshot.writable);
        assert_backup_kept(&bench, 1);
        // The refusal invalidated the reading: nothing goes out until a new one.
        let stale = bench.run(MemoryRequest::Change {
            revision: activated.revision.unwrap(),
            intent: EqPhysicalIntent::Restore,
        });
        assert_eq!(stale, Err(OperationError::Stale));
        let read = bench.run(MemoryRequest::Read).unwrap();
        assert!(!read.writable && read.firmware_unvalidated);
        assert!(!read.recovery.unwrap().can_restore);
        // A request built from that reading is refused by the contemporaneous reread.
        let refused = bench.run(MemoryRequest::Change {
            revision: read.revision.unwrap(),
            intent: EqPhysicalIntent::Restore,
        });
        assert_eq!(refused, Err(OperationError::NotAuthorized));
        assert_eq!(bench.device.borrow().modifying_reports, sent);
        assert_backup_kept(&bench, 1);
        // The validated headset comes back: a new reading clears the reason.
        bench.device.borrow_mut().firmware[1].1 = 43;
        let read = bench.run(MemoryRequest::Read).unwrap();
        assert!(read.writable && !read.firmware_unvalidated);
        assert!(read.recovery.unwrap().can_restore);
        assert_eq!(bench.device.borrow().modifying_reports, sent);
    }

    #[test]
    fn an_unreachable_headset_at_write_time_is_refused_without_a_report() {
        let (mut bench, activated, sent) = stable_bench_with_backup();
        bench.device.borrow_mut().headset = HeadsetState::Off;
        let refused = bench.run(MemoryRequest::Change {
            revision: activated.revision.unwrap(),
            intent: EqPhysicalIntent::Restore,
        });
        assert_eq!(refused, Err(OperationError::NotAuthorized));
        assert_eq!(bench.session.firmware, None);
        let device = bench.device.borrow();
        assert_eq!(device.modifying_reports, sent);
        // The headset firmware GET is never sent to an unreachable headset.
        assert_eq!(device.headset_firmware_queries, 0);
        drop(device);
        assert_backup_kept(&bench, 1);
    }

    #[test]
    fn reading_and_passive_observation_never_send_a_modifying_report() {
        // Every write gate open: only the absence of a request keeps the wire quiet.
        let mut bench = Bench::new(device());
        bench.session.firmware_lock = FirmwareLock(true);
        let read = bench.run(MemoryRequest::Read).unwrap();
        assert!(read.writable && read.savable);
        // Unchanged slot: the cheap observation path.
        for _ in 0..3 {
            bench.run(MemoryRequest::Observe).unwrap();
        }
        // Another application changes the slot in use: a full rereading.
        bench.device.borrow_mut().memory.active_slot = 1;
        assert_eq!(
            bench
                .run(MemoryRequest::Observe)
                .unwrap()
                .memory
                .unwrap()
                .active_slot,
            1
        );
        // Reopened session (`ReadSession::connect`): a full rereading again.
        bench.session.invalidate();
        bench.run(MemoryRequest::Observe).unwrap();
        // Another headset on the same base, then an unreachable headset.
        bench.device.borrow_mut().firmware[1].1 = 44;
        bench.session.invalidate();
        assert!(!bench.run(MemoryRequest::Observe).unwrap().writable);
        bench.device.borrow_mut().headset = HeadsetState::Off;
        bench.session.invalidate();
        let _ = bench.run(MemoryRequest::Observe);
        let device = bench.device.borrow();
        assert!(device.requests.len() > 40, "as leituras chegaram ao fio");
        assert!(device.requests.iter().all(|request| !request.modifies()));
        assert_eq!((device.modifying_reports, device.saves), (0, 0));
        drop(device);
        assert!(bench.read_records().is_empty());
    }

    #[test]
    fn an_unwritable_volatile_backup_blocks_the_write_and_is_reported() {
        let mut bench = Bench::new(device());
        let records = bench.dir.path().join("astro-eq-recovery");
        std::fs::create_dir(&records).unwrap();
        set_mode(&records, 0o750);
        let revision = bench.run(MemoryRequest::Read).unwrap().revision.unwrap();
        assert_eq!(
            bench.run(MemoryRequest::Change {
                revision,
                intent: EqPhysicalIntent::Activate { slot: 2 },
            }),
            Err(OperationError::NotAuthorized)
        );
        assert_eq!(bench.device.borrow().modifying_reports, 0);
        assert_eq!(
            bench
                .session
                .snapshot(Availability::Available, bench.gates)
                .record_failure,
            Some(EqRecordFailure::Backup)
        );
    }

    #[test]
    fn an_unrecorded_save_outcome_is_reported_and_blocks_further_writes() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        device.lock_records_at_save = true;
        let mut bench = Bench::new(device);
        let snapshot = bench.save(1).unwrap();
        // The device state is confirmed and published, with the record failure.
        let memory = snapshot.memory.as_ref().unwrap();
        assert_eq!(memory.slots[0].saved, memory.slots[0].active);
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::Outcome));
        assert!(!snapshot.writable && !snapshot.savable);
        let records = bench.read_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["state"], "pending");

        set_mode(&bench.dir.path().join("astro-eq-recovery"), 0o700);
        gain(&mut bench.device.borrow_mut().memory, 1, 1);
        for intent in [
            EqPhysicalIntent::Save {
                slot: 2,
                accepted: SavePending::default(),
            },
            EqPhysicalIntent::Activate { slot: 2 },
        ] {
            let snapshot = bench.run(MemoryRequest::Read).unwrap();
            assert_eq!(snapshot.record_failure, Some(EqRecordFailure::Outcome));
            let revision = snapshot.revision.unwrap();
            assert_eq!(
                bench.run(MemoryRequest::Change { revision, intent }),
                Err(OperationError::NotAuthorized)
            );
        }
        let device = bench.device.borrow();
        assert_eq!((device.saves, device.modifying_reports), (1, 1));
    }

    #[test]
    fn the_slot_in_use_is_edited_live_and_saved_after_an_activation() {
        let device = device();
        let original = device.memory.clone();
        let mut bench = Bench::new(device);
        let read = bench.run(MemoryRequest::Read).unwrap();
        let activated = bench
            .run(MemoryRequest::Change {
                revision: read.revision.unwrap(),
                intent: EqPhysicalIntent::Activate { slot: 2 },
            })
            .unwrap();
        assert_eq!(bench.read_records().len(), 1);
        let mut values = *original.slots[1].active.bands.as_array();
        let mut revision = activated.revision.unwrap();
        for gain in [0, -1, -2] {
            values[1].gain_db = gain;
            let edited = bench
                .run(MemoryRequest::Change {
                    revision,
                    intent: EqPhysicalIntent::ApplyBands {
                        slot: 2,
                        bands: EqBands::try_from(values).unwrap(),
                    },
                })
                .unwrap();
            let memory = edited.memory.unwrap();
            assert_eq!(memory.active_slot, 2);
            assert_eq!(memory.slots[1].active.bands.as_array()[1].gain_db, gain);
            assert_eq!(memory.slots[1].saved, original.slots[1].saved);
            revision = edited.revision.unwrap();
        }
        // One durable backup covers the whole unresolved sequence.
        assert_eq!(bench.read_records().len(), 1);
        let saved = bench.save(2).unwrap();
        assert_eq!((saved.save_block, saved.recovery), (None, None));
        let memory = saved.memory.unwrap();
        assert!(memory.slots[1].active_matches_saved());
        assert_eq!(memory.active_slot, 2);
        assert_eq!(bench.device.borrow().saves, 1);

        // Saved: the next edit starts another sequence, with its own backup.
        let records = bench.read_records().len();
        values[1].gain_db = 3;
        bench
            .run(MemoryRequest::Change {
                revision: saved.revision.unwrap(),
                intent: EqPhysicalIntent::ApplyBands {
                    slot: 2,
                    bands: EqBands::try_from(values).unwrap(),
                },
            })
            .unwrap();
        assert_eq!(bench.read_records().len(), records + 1);
    }

    #[test]
    fn other_pending_settings_are_saved_only_with_the_exact_accepted_list() {
        let mut device = device();
        gain(&mut device.memory, 2, 1);
        gain(&mut device.memory, 0, 1);
        device.native.sidetone.active = 100;
        let mut bench = Bench::new(device);
        let asked = bench.save(3).unwrap();
        assert_eq!(asked.save_block, Some(SaveBlock::ConfirmationRequired));
        let pending = asked.save_pending.unwrap();
        assert_eq!((pending.native.len(), &pending.slots[..]), (1, &[1][..]));
        assert_eq!(bench.device.borrow().saves, 0);
        assert!(bench.read_records().is_empty());

        // Something else changed after the dialog opened: ask again.
        bench.accepted = pending;
        bench.device.borrow_mut().native.alerts.active = 30;
        let again = bench.save(3).unwrap();
        assert_eq!(again.save_block, Some(SaveBlock::ConfirmationRequired));
        assert_eq!(bench.device.borrow().saves, 0);

        bench.accepted = again.save_pending.unwrap();
        assert_eq!(bench.accepted.native.len(), 2);
        let saved = bench.save(3).unwrap();
        assert_eq!((saved.save_block, saved.save_pending), (None, None));
        assert!(saved.recovery.is_none());
        assert_eq!(bench.device.borrow().saves, 1);
        assert_eq!(bench.device.borrow().native.sidetone.saved, 100);
    }

    #[test]
    fn a_save_proven_to_change_nothing_keeps_the_edit_and_can_be_asked_again() {
        let mut device = device();
        gain(&mut device.memory, 2, 1);
        device.save_ignored = true;
        let mut bench = Bench::new(device);
        let failed = bench.save(3).unwrap();
        assert_eq!(failed.save_block, Some(SaveBlock::NotPersisted));
        assert!(failed.recovery.is_none() && failed.savable);
        assert!(!failed.memory.unwrap().slots[2].active_matches_saved());
        // Never repeated by the Alloy itself.
        assert_eq!(bench.device.borrow().saves, 1);
        assert_eq!(bench.read_records()[1]["cause"], "not_persisted");

        bench.device.borrow_mut().save_ignored = false;
        assert_eq!(bench.save(3).unwrap().save_block, None);
        assert_eq!(bench.device.borrow().saves, 2);
    }

    #[test]
    fn a_restore_returns_to_the_state_before_the_first_live_edit() {
        let device = device();
        let original = device.memory.clone();
        let mut bench = Bench::new(device);
        let mut revision = bench.run(MemoryRequest::Read).unwrap().revision.unwrap();
        let mut bands = *original.slots[0].active.bands.as_array();
        bands[4].gain_db -= 1;
        for intent in [
            EqPhysicalIntent::Activate { slot: 2 },
            EqPhysicalIntent::ApplyBands {
                slot: 1,
                bands: EqBands::try_from(bands).unwrap(),
            },
            EqPhysicalIntent::Restore,
        ] {
            let restoring = intent == EqPhysicalIntent::Restore;
            let changed = bench
                .run(MemoryRequest::Change { revision, intent })
                .unwrap();
            assert_eq!(changed.recovery.is_none(), restoring);
            revision = changed.revision.unwrap();
        }
        assert_eq!(bench.device.borrow().memory, original);
    }

    #[test]
    fn a_change_on_the_final_reread_closes_the_pending_record_as_aborted() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        device.change_after_pending = true;
        let mut bench = Bench::new(device);
        assert_eq!(bench.save(1), Err(OperationError::Stale));
        assert_eq!(bench.device.borrow().saves, 0);
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        assert_eq!(snapshot.recovery, None);
        assert_eq!(snapshot.record_failure, None);
        let records = bench.read_records();
        assert_eq!(records.len(), 2);
        assert_eq!(records[1]["state"], "aborted_before_send");
        assert_eq!(records[1]["cause"], "final_reread_changed");
        assert_eq!(
            records[1]["intent"].as_str().unwrap(),
            records_names(&bench)[0]
        );
    }

    fn records_names(bench: &Bench) -> Vec<String> {
        std::fs::read_dir(bench.dir.path().join("astro-eq-recovery"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| {
                std::fs::read_to_string(bench.dir.path().join("astro-eq-recovery").join(name))
                    .unwrap()
                    .contains("\"state\":\"pending\"")
            })
            .collect()
    }

    #[test]
    fn a_proven_pre_send_rejection_is_aborted_not_indeterminate() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        device.save_result = Err(OperationError::PermissionDenied);
        let mut bench = Bench::new(device);
        assert_eq!(bench.save(1), Err(OperationError::PermissionDenied));
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        assert_eq!(snapshot.recovery, None);
        let records = bench.read_records();
        assert_eq!(records[1]["state"], "aborted_before_send");
        assert_eq!(records[1]["cause"], "rejected_before_send");
    }

    #[test]
    fn an_unstored_abort_is_reported_without_blocking_later_saves() {
        let mut device = device();
        gain(&mut device.memory, 0, 1);
        device.change_after_pending = true;
        device.lock_after_pending = true;
        let mut bench = Bench::new(device);
        assert_eq!(bench.save(1), Err(OperationError::Stale));
        let snapshot = bench.session.snapshot(Availability::Available, bench.gates);
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::Abort));
        assert_eq!(bench.read_records().len(), 1);

        // Nothing was sent. With a usable directory and slot 02 restored, a save proceeds.
        set_mode(&bench.dir.path().join("astro-eq-recovery"), 0o700);
        gain(&mut bench.device.borrow_mut().memory, 1, -1);
        assert_eq!(bench.save(1).unwrap().record_failure, None);
        assert_eq!(bench.device.borrow().saves, 1);
    }

    /// What happens to the headset when the n-th request of an operation gets no answer.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Silence {
        Left(HeadsetState),
        /// On its stand only until the base says so. Then everything answers again.
        Back,
        BaseSaysOn,
        Base,
    }

    /// The simulated headset behind the bytes of the real transport.
    struct Wire<'a> {
        device: &'a RefCell<Device>,
        dir: &'a Path,
        at: usize,
        silence: Silence,
        silent: bool,
    }

    impl ReportIo for Wire<'_> {
        fn exchange(
            &mut self,
            _: &Context,
            request: Request,
            _: Instant,
        ) -> Result<[u8; REPORT_SIZE], OperationError> {
            let mut device = self.device.borrow_mut();
            if device.requests.len() == self.at {
                self.silent = true;
                match self.silence {
                    Silence::Left(headset) => device.headset = headset,
                    Silence::Back => device.headset = HeadsetState::Docked,
                    Silence::BaseSaysOn | Silence::Base => {}
                }
            } else if self.silence == Silence::Back
                && self.silent
                && device.requests.len() == self.at + 4
            {
                self.silent = false;
                device.headset = HeadsetState::On;
            }
            let lost = device.requests.len() == self.at
                || self.silent && (self.silence == Silence::Base || request.reads_headset());
            if lost {
                device.requests.push(request);
                return Err(OperationError::Timeout);
            }
            let body = body(request, reply(&mut device, self.dir, request)?);
            let mut report = [0; REPORT_SIZE];
            report[..3].copy_from_slice(&[2, 2, body.len() as u8]);
            report[3..3 + body.len()].copy_from_slice(&body);
            Ok(report)
        }

        fn close(&mut self) {}
    }

    fn body(request: Request, reply: Reply) -> Vec<u8> {
        let command = request.encode().unwrap()[1];
        match (request, reply) {
            (Request::BaseMajor, Reply::FirmwareMajor(major)) => {
                [vec![0; 21], major.to_le_bytes().to_vec()].concat()
            }
            (_, Reply::FirmwareMajor(major)) => major.to_le_bytes().to_vec(),
            (_, Reply::Status(headset)) => vec![match headset {
                HeadsetState::On => 2,
                HeadsetState::Docked => 1,
                _ => 0,
            }],
            (_, Reply::Slider { index, value }) => vec![command, index, value.active, value.saved],
            (_, Reply::Sidetone(value)) => vec![command, 5, value.active, value.saved],
            (_, Reply::NoiseGate(value)) => {
                let mode = |mode| Request::SetNoiseGate(mode).encode().unwrap()[3];
                vec![command, mode(value.active), mode(value.saved)]
            }
            (
                _,
                Reply::FirmwareMinor(value)
                | Reply::AlertVolume { percent: value, .. }
                | Reply::DefaultBalance { value, .. }
                | Reply::MicEq { value, .. }
                | Reply::Equalizer(EqReply::Slot(value)),
            ) => vec![value],
            (Request::Equalizer(report), Reply::Equalizer(reply)) => match (report, reply) {
                (EqReport::Name(slot, _), EqReply::Name { text, .. }) => {
                    [vec![command, slot], text.to_vec()].concat()
                }
                (EqReport::Gains(slot), EqReply::Gains(active, saved)) => {
                    let gains = active
                        .into_iter()
                        .chain(saved)
                        .map(|gain| (gain + 12) as u8);
                    [command, slot].into_iter().chain(gains).collect()
                }
                (
                    EqReport::Band(slot, band),
                    EqReply::Band {
                        widths,
                        frequencies,
                    },
                ) => {
                    let values = widths.into_iter().chain(frequencies);
                    [command, slot, band]
                        .into_iter()
                        .chain(values.flat_map(u16::to_le_bytes))
                        .collect()
                }
                (EqReport::Save, _) => vec![command, 0],
                (EqReport::Activate(slot) | EqReport::SetGains(slot, _), _) => vec![command, slot],
                (EqReport::SetBand(slot, band), _) => vec![command, slot, band.index, 0],
                other => panic!("sem bytes: {other:?}"),
            },
            other => panic!("sem bytes: {other:?}"),
        }
    }

    impl Bench {
        /// Runs over the bytes, as the worker does. Returns also the failure that would
        /// block the USB connection, and whether the headset was found to have left.
        fn run_on_wire(
            &mut self,
            action: MemoryRequest,
            at: usize,
            silence: Silence,
        ) -> (Result<(), OperationError>, Option<OperationError>, bool) {
            let (context, gates) = (self.context.clone(), self.gates);
            let wire = Wire {
                device: &self.device,
                dir: self.dir.path(),
                at,
                silence,
                silent: false,
            };
            let mut handle = HidSession::new(context.clone(), wire);
            let mut progress = Progress::default();
            let mut transport_error = None;
            let result = self.session.run(
                action,
                gates,
                Some(&a50_backup::test_dir(self.dir.path())),
                &context,
                |request| {
                    let result = handle.step(&context, gates, request, &mut progress, Instant::now);
                    if let Err(error) = result
                        && progress.away.is_none()
                    {
                        transport_error = Some(error);
                    }
                    result
                },
            );
            if result.is_err() || progress.away.is_some() {
                self.session.invalidate();
            }
            (result, transport_error, progress.away.is_some())
        }
    }

    /// REF-091: the headset leaves at each request of each operation.
    fn leave_at_every_request(prepare: fn() -> Bench, action: fn(&Bench) -> MemoryRequest) {
        let never = usize::MAX;
        let mut bench = prepare();
        let first = bench.device.borrow().requests.len();
        let request = action(&bench);
        let complete = bench.run_on_wire(request, never, Silence::Base);
        assert_eq!(complete, (Ok(()), None, false));
        let requests = bench.device.borrow().requests[first..].to_vec();
        let writes = requests.iter().position(|request| request.modifies());
        let after = bench.device.borrow().memory.clone();

        for (index, lost) in requests.iter().enumerate() {
            for silence in [
                Silence::Left(HeadsetState::Off),
                Silence::Left(HeadsetState::Docked),
                Silence::Back,
                Silence::BaseSaysOn,
                Silence::Base,
            ] {
                let mut bench = prepare();
                let request = action(&bench);
                let settings = matches!(request, MemoryRequest::SaveSettings { .. });
                let (result, blocked, away) = bench.run_on_wire(request, first + index, silence);
                let sent = writes.is_some_and(|write| write <= index);
                let forgiven = matches!(silence, Silence::Left(_) | Silence::Back)
                    && !sent
                    && lost.reads_headset();
                let case = format!("pedido {index} ({lost:?}), {silence:?}");
                assert_eq!(away, forgiven, "{case}");
                assert_eq!(blocked.is_some(), !forgiven, "{case}");
                assert_eq!(bench.session.interrupted(), sent, "{case}");
                if !forgiven {
                    assert!(result.is_err(), "{case}");
                    continue;
                }
                let sequence = [
                    *lost,
                    Request::BaseMajor,
                    Request::Status,
                    Request::BaseMajor,
                ];
                assert!(
                    bench.device.borrow().requests.ends_with(&sequence),
                    "{case}"
                );
                assert_eq!(bench.device.borrow().modifying_reports, 0, "{case}");
                assert!(!bench.session.holds_write_authority(), "{case}");
                if settings {
                    let attempt = bench.session.take_attempt();
                    assert_eq!(attempt, SettingsAttempt::Unreachable, "{case}");
                }
                // The headset is back: the same connection reads it and the same request works.
                bench.device.borrow_mut().headset = HeadsetState::On;
                bench.run(MemoryRequest::Read).unwrap();
                // Repeating it takes real waits: a sample of the requests is enough.
                if index % 16 != 0 {
                    continue;
                }
                let request = action(&bench);
                let again = bench.run_on_wire(request, never, Silence::Base);
                assert_eq!(again, (Ok(()), None, false), "{case}");
                assert_eq!(bench.device.borrow().memory, after, "{case}");
            }
        }
    }

    fn read_bench() -> Bench {
        let mut bench = Bench::new(device());
        bench.run(MemoryRequest::Read).unwrap();
        bench
    }

    #[test]
    fn a_headset_that_leaves_during_a_reading_of_the_slots_never_blocks_the_base() {
        leave_at_every_request(|| Bench::new(device()), |_| MemoryRequest::Read);
        leave_at_every_request(read_bench, |_| MemoryRequest::Observe);
    }

    #[test]
    fn a_headset_that_leaves_during_a_change_blocks_the_base_only_after_a_write() {
        leave_at_every_request(read_bench, |bench| MemoryRequest::Change {
            revision: bench.session.revision,
            intent: EqPhysicalIntent::Activate { slot: 1 },
        });
        // After a reopened session it reads the memory and the firmware again first, and
        // goes on without the firmware of a headset that left.
        leave_at_every_request(
            || {
                let mut bench = read_bench();
                bench.session.invalidate();
                bench
            },
            |bench| MemoryRequest::Change {
                revision: bench.session.revision,
                intent: EqPhysicalIntent::Activate { slot: 1 },
            },
        );
        leave_at_every_request(read_bench, |bench| MemoryRequest::Change {
            revision: bench.session.revision,
            intent: EqPhysicalIntent::ApplyBands {
                slot: 3,
                bands: preset(1).1,
            },
        });
    }

    #[test]
    fn a_headset_that_leaves_during_a_save_blocks_the_base_only_after_the_command() {
        leave_at_every_request(
            || {
                let mut device = device();
                gain(&mut device.memory, 2, 1);
                let mut bench = Bench::new(device);
                bench.run(MemoryRequest::Read).unwrap();
                bench
            },
            |bench| MemoryRequest::Change {
                revision: bench.session.revision,
                intent: EqPhysicalIntent::Save {
                    slot: 3,
                    accepted: SavePending::default(),
                },
            },
        );
        leave_at_every_request(
            || settings_bench(35),
            |_| MemoryRequest::SaveSettings {
                accepted: vec![PendingNative {
                    setting: alloy_core::astro::equalizer::save_preflight::NativeSetting::Sidetone,
                    active: 35,
                    saved: 50,
                }],
            },
        );
    }
}
