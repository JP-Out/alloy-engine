use std::{cell::RefCell, path::Path, thread, time::Duration};

use super::a50_backup;

use alloy_core::{
    Availability,
    astro::{
        equalizer::memory::{
            EqMemory, EqMemorySnapshot, EqPhysicalIntent, EqRecovery, EqReply, EqReport,
            VolatileFailure, await_active_slot, plan_volatile, read_active_slot, read_memory,
            verify_rollback, verify_volatile,
        },
        protocol::{Reply, Request},
        transport::{Context, Gates, NativeState, read_native_backup},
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
}

pub(super) fn writable(gates: Gates) -> bool {
    gates.eq_activate_bench && gates.eq_volatile_bench
}

pub(super) fn permits_query(request: Request) -> bool {
    matches!(
        request,
        Request::Status | Request::Sidetone | Request::NoiseGate | Request::AlertVolume(_)
    ) || matches!(request, Request::Equalizer(report) if !report.modifies())
}

#[derive(Default)]
pub(super) struct MemorySession {
    revision: u32,
    observed: Option<EqMemory>,
    fresh: bool,
    backup: Option<Backup>,
}

struct Backup {
    original: EqMemory,
    native: [NativeState; 3],
    last_confirmed: EqMemory,
    interrupted: Option<(u32, bool)>,
}

impl MemorySession {
    pub(super) fn snapshot(&self, status: Availability, writable: bool) -> EqMemorySnapshot {
        let mut snapshot = EqMemorySnapshot::unavailable(status);
        if status == Availability::Available
            && let Some(memory) = self.observed.as_ref()
        {
            snapshot.memory = Some(memory.clone());
            snapshot.revision = Some(self.revision);
            snapshot.writable = writable;
            snapshot.renameable_slots = (1..=3)
                .filter(|slot| memory.slots[usize::from(*slot - 1)].can_rename())
                .collect();
        }
        if let Some(backup) = &self.backup {
            let (confirmed_writes, pending_write) = backup.interrupted.unwrap_or_default();
            snapshot.recovery = Some(EqRecovery {
                can_restore: snapshot.writable
                    && self.observed.as_ref() == Some(&backup.last_confirmed)
                    && backup.original != backup.last_confirmed,
                interrupted: backup.interrupted.is_some(),
                confirmed_writes,
                pending_write,
            });
        }
        snapshot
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
        data_dir: Option<&Path>,
        context: &Context,
        query: impl FnMut(Request) -> Result<Reply, OperationError>,
    ) -> Result<(), OperationError> {
        let query = RefCell::new(query);
        let query = |request| (query.borrow_mut())(request);
        if matches!(action, MemoryRequest::Observe)
            && self.fresh
            && let Some(memory) = self.observed.as_ref()
            && read_active_slot(&mut |request| query(request))? == memory.active_slot
        {
            return Ok(());
        }
        if matches!(action, MemoryRequest::Change { .. }) && !self.fresh {
            return Err(OperationError::Stale);
        }
        self.fresh = false;
        match action {
            MemoryRequest::Read | MemoryRequest::Observe => {
                let read = || read_memory(&mut |request| query(request));
                let first = read()?;
                let second = read()?;
                if first != second {
                    return Err(OperationError::Stale);
                }
                self.publish(second)
            }
            MemoryRequest::Change { revision, intent } => {
                self.change(revision, intent, query, |original, expected, native| {
                    a50_backup::save(
                        data_dir.ok_or(OperationError::NotAuthorized)?,
                        context,
                        revision,
                        original,
                        expected,
                        native,
                    )
                    .map_err(|_| OperationError::NotAuthorized)
                })
            }
        }
    }

    fn change(
        &mut self,
        revision: u32,
        intent: EqPhysicalIntent,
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
            (expected.clone(), native, Some(planned))
        };
        let needs_backup = match &planned {
            Some(intent) => !plan_volatile(&expected, intent)?.is_empty(),
            None => true,
        };
        let mut save_backup = needs_backup.then_some(save_backup);
        let observe = || {
            let memory = read_memory(&mut |request| query(request))?;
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
            Ok(memory) => {
                if restoring {
                    self.backup = None;
                } else if memory != expected {
                    self.backup = Some(Backup {
                        original,
                        native,
                        last_confirmed: memory.clone(),
                        interrupted: None,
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
                });
                Err(cause)
            }
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.fresh = false;
    }
}
