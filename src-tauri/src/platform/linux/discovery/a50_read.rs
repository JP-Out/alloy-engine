//! Owns the A50 transport and its work for an explicitly opted-in process.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use alloy_core::{
    Availability, ConnectionState, DeviceSnapshot, TransportAccess,
    astro::{
        AstroActivity, AstroOutcome,
        equalizer::memory::{EqMemorySnapshot, EqPhysicalIntent, EqRecordFailure, EqReport},
        protocol::Request,
        telemetry::{ReadSchedule, ReadScope, Telemetry, observe},
        transport::{Context, Gates, HidSession, NativeResult, NativeState},
    },
    inventory::Supervisor,
    operations::OperationError,
};

use super::{
    a50_backup,
    a50_edit::{self, Active, Edit, Job},
    a50_hid::{HidRaw, NodePath},
    a50_memory::{self, MemoryRequest, MemorySession},
};
use crate::inventory::{Published, astro::HidReading};

#[derive(Clone, PartialEq, Eq)]
struct Target {
    path: NodePath,
    usb_token: String,
    hid_token: String,
    context: Context,
}

pub(crate) type MemoryResult = EqMemorySnapshot;

struct MemoryJob {
    context: Context,
    epoch: u64,
    request: MemoryRequest,
    response: SyncSender<MemoryResult>,
}

struct ActiveMemory {
    context: Context,
    epoch: u64,
    report: Option<EqReport>,
    /// A modifying report was authorized. Its confirmation GETs no longer
    /// depend on the view: leaving the Equalizer must not strand a sent command.
    transmitted: bool,
}

fn equalizer_visible(activity: &AstroActivity, context: &Context) -> bool {
    matches!(activity, AstroActivity::Equalizer { id, generation }
        if id == &context.device && *generation == context.usb_generation)
}

#[derive(Default)]
struct Input {
    targets: Vec<Target>,
    activity: AstroActivity,
    stop: bool,
    version: u64,
    view_epoch: u64,
    jobs: Vec<Job>,
    active: Option<Active>,
    memory_job: Option<MemoryJob>,
    active_memory: Option<ActiveMemory>,
}

#[derive(Clone, Default)]
pub(super) struct ReadTargets(Arc<(Mutex<Input>, Condvar)>);

impl ReadTargets {
    pub(super) fn replace(&self, paths: &[NodePath], usb: &Supervisor, devices: &[DeviceSnapshot]) {
        let sessions = usb.astro_sessions();
        let targets = paths
            .iter()
            .filter_map(|path| {
                let key = path.usb.to_str()?;
                let target = sessions.get(key)?;
                let device = devices.iter().find(|device| {
                    device.id == target.id
                        && device.connection == ConnectionState::Connected
                        && device.access == TransportAccess::PermittedByMetadata
                })?;
                Some(Target {
                    path: path.clone(),
                    usb_token: target.incarnation.clone(),
                    hid_token: path.hid_token.clone(),
                    context: Context {
                        device: device.id.clone(),
                        usb_generation: device.generation,
                        hid_generation: device.hid_generation?,
                    },
                })
            })
            .collect::<Vec<_>>();
        self.modify(|state| {
            if state.targets == targets {
                return false;
            }
            state.targets = targets;
            state.jobs.retain(|job| {
                let valid = state
                    .targets
                    .iter()
                    .any(|target| target.context == job.edit.context);
                if !valid {
                    let _ = job.response.send(AstroOutcome::Conflict);
                }
                valid
            });
            true
        });
    }

    pub(super) fn clear(&self) {
        self.modify(|state| {
            let changed = !state.targets.is_empty();
            state.targets.clear();
            state.cancel_edits();
            changed
        });
    }

    pub(super) fn set_activity(&self, activity: AstroActivity) {
        self.modify(|state| {
            if state.activity == activity {
                return false;
            }
            state.activity = activity;
            state.cancel_edits();
            true
        });
    }

    fn modify(&self, update: impl FnOnce(&mut Input) -> bool) {
        let (input, wake) = &*self.0;
        let mut input = input.lock().unwrap();
        if update(&mut input) {
            input.version = input.version.wrapping_add(1);
            wake.notify_one();
        }
    }

    fn authorizes(&self, target: &Target, request: Option<Request>) -> bool {
        let mut input = self.0.0.lock().unwrap();
        let input = &mut *input;
        if input.stop || !input.targets.contains(target) {
            return false;
        }
        let active = input
            .active
            .as_ref()
            .filter(|active| active.context == target.context);
        if let Some(memory) = input.active_memory.as_mut()
            && memory.context == target.context
        {
            // Identity, generation and connection were checked above for every request.
            let in_view = memory.epoch == input.view_epoch
                && equalizer_visible(&input.activity, &target.context);
            return match request {
                None => in_view || memory.transmitted,
                // A new write always needs the original, still visible context.
                Some(Request::Equalizer(report)) if report.modifies() => {
                    let allowed = in_view && memory.report == Some(report);
                    memory.transmitted |= allowed;
                    allowed
                }
                Some(request) => {
                    a50_memory::permits_query(request) && (in_view || memory.transmitted)
                }
            };
        }
        match request {
            Some(Request::Equalizer(_)) => false,
            Some(request) if request.modifies() => active.is_some_and(|active| {
                active.view_epoch == input.view_epoch
                    && a50_edit::visible(&input.activity, &target.context, active.change)
                    && a50_edit::matches_command(active.change, request)
            }),
            Some(_) if active.is_some() => true,
            _ => scope(&input.activity, &target.context) != ReadScope::Hidden,
        }
    }
}

impl Input {
    fn cancel_edits(&mut self) {
        self.view_epoch = self.view_epoch.wrapping_add(1);
        if let Some(job) = self.memory_job.take() {
            let _ = job.response.send(EqMemorySnapshot::unavailable(
                Availability::TemporarilyUnavailable,
            ));
        }
        for pending in self.jobs.drain(..) {
            let _ = pending.response.send(AstroOutcome::Rejected);
        }
    }
}

pub(super) struct Reader {
    pub(super) targets: ReadTargets,
    thread: Option<JoinHandle<()>>,
    pub(super) gates: Gates,
}

impl Reader {
    pub(super) fn start(shared: Arc<Mutex<Published>>, data_dir: Option<PathBuf>) -> Option<Self> {
        let targets = ReadTargets::default();
        let worker = targets.clone();
        let mut gates = a50_edit::process_gates();
        let eq_write = std::env::var("ALLOY_ASTRO_EQ_WRITE").as_deref() == Ok("enabled");
        gates.eq_activate_bench = eq_write;
        gates.eq_volatile_bench = eq_write;
        // Persistence is a separate process opt-in on top of the volatile gates.
        gates.eq_save =
            eq_write && std::env::var("ALLOY_ASTRO_EQ_SAVE").as_deref() == Ok("enabled");
        let thread = thread::Builder::new()
            .name("alloy-astro-read".into())
            .spawn(move || run(&worker, &shared, gates, data_dir.as_deref()))
            .ok()?;
        Some(Self {
            targets,
            thread: Some(thread),
            gates,
        })
    }
    pub(super) fn eq_memory(
        &self,
        context: Context,
        request: MemoryRequest,
    ) -> Option<Receiver<MemoryResult>> {
        if std::env::var("ALLOY_ASTRO_EQ_READ").as_deref() != Ok("validation")
            || matches!(request, MemoryRequest::Change { .. }) && !a50_memory::writable(self.gates)
            || matches!(
                request,
                MemoryRequest::Change {
                    intent: EqPhysicalIntent::Save { .. },
                    ..
                }
            ) && !a50_memory::savable(self.gates)
        {
            return None;
        }
        let (response, receiver) = sync_channel(1);
        self.targets.modify(move |state| {
            if state.stop
                || state.memory_job.is_some()
                || state.active_memory.is_some()
                || !equalizer_visible(&state.activity, &context)
                || !state.targets.iter().any(|target| target.context == context)
            {
                let _ = response.send(EqMemorySnapshot::unavailable(
                    Availability::TemporarilyUnavailable,
                ));
                return false;
            }
            state.memory_job = Some(MemoryJob {
                context,
                epoch: state.view_epoch,
                request,
                response,
            });
            true
        });
        Some(receiver)
    }

    pub(super) fn submit(&self, edit: Edit) -> Option<Receiver<AstroOutcome>> {
        if !self.gates.permits_change(edit.change) {
            return None;
        }
        let (response, result) = sync_channel(1);
        self.targets.modify(move |state| {
            if state.stop
                || !a50_edit::visible(&state.activity, &edit.context, edit.change)
                || !state
                    .targets
                    .iter()
                    .any(|target| target.context == edit.context)
            {
                let _ = response.send(AstroOutcome::Rejected);
                return false;
            }
            if let Some(index) = state.jobs.iter().position(|job| {
                std::mem::discriminant(&job.edit.change) == std::mem::discriminant(&edit.change)
            }) {
                let old = state.jobs.remove(index);
                let _ = old.response.send(AstroOutcome::Rejected);
            }
            state.jobs.push(Job {
                edit,
                response,
                view_epoch: state.view_epoch,
            });
            true
        });
        Some(result)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.targets.modify(|state| {
            state.stop = true;
            state.cancel_edits();
            true
        });
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
struct ReadSession {
    handle: Option<HidSession<HidRaw>>,
    schedule: ReadSchedule,
    telemetry: Telemetry,
    opening_failure: Option<Availability>,
    retry: Option<Instant>,
    backoff: Option<Duration>,
    expired: bool,
    memory: MemorySession,
}

fn run(control: &ReadTargets, shared: &Mutex<Published>, gates: Gates, data_dir: Option<&Path>) {
    let (state, wake) = &*control.0;
    let mut sessions: Vec<(Target, ReadSession)> = Vec::new();
    // A new fd or an ACL change on the same USB incarnation cannot disambiguate a
    // late untagged response. Retain these exclusions for the life of the worker.
    // Persisted per boot: restarting the app is not a recovery procedure.
    let mut retired_usb = BTreeSet::new();
    // Connections with an interrupted EQ operation or an unrecorded save outcome.
    let mut interrupted_usb = BTreeSet::new();
    let mut blocks = UsbBlocks::load(data_dir, &mut retired_usb);
    // The last physical write was refused because its block could not be armed.
    let mut arm_failed = false;
    loop {
        blocks.sync(&mut retired_usb, &interrupted_usb);
        let (activity, targets, version, edit, memory) = {
            let mut input = state.lock().unwrap();
            if input.stop {
                break;
            }
            let edit = if input.jobs.is_empty() {
                None
            } else {
                Some(input.jobs.remove(0))
            };
            let memory = if edit.is_none() {
                input.memory_job.take()
            } else {
                None
            };
            if let Some(job) = &memory {
                input.active_memory = Some(ActiveMemory {
                    context: job.context.clone(),
                    epoch: job.epoch,
                    report: None,
                    transmitted: false,
                });
            }
            (
                input.activity.clone(),
                input.targets.clone(),
                input.version,
                edit,
                memory,
            )
        };
        sessions.retain(|(target, _)| targets.contains(target));
        for target in targets {
            if !sessions.iter().any(|(known, _)| *known == target) {
                sessions.push((target, ReadSession::default()));
            }
        }
        if let Some(job) = edit {
            // A block that cannot be stored or read keeps physical writes closed.
            let outcome = if blocks.failure(&retired_usb) {
                AstroOutcome::Rejected
            } else {
                sessions
                    .iter_mut()
                    .find(|(target, _)| target.context == job.edit.context)
                    .map_or(AstroOutcome::Conflict, |(target, session)| {
                        if usb_quarantined(&retired_usb, &target.usb_token) {
                            return AstroOutcome::Rejected;
                        }
                        if !blocks.arm(&target.usb_token) {
                            arm_failed = true;
                            return AstroOutcome::Rejected;
                        }
                        let outcome = apply_edit(
                            target,
                            session,
                            control,
                            shared,
                            gates,
                            &mut retired_usb,
                            &job,
                        );
                        blocks.disarm(&target.usb_token, &retired_usb, &interrupted_usb);
                        outcome
                    })
            };
            if std::mem::take(&mut arm_failed) {
                eprintln!("Bloqueio USB do ASTRO não armado: escrita nativa recusada");
            }
            let _ = job.response.send(outcome);
            continue;
        }
        if let Some(job) = memory {
            let result = sessions
                .iter_mut()
                .find(|(target, _)| target.context == job.context)
                .map_or_else(
                    || EqMemorySnapshot::unavailable(Availability::Disconnected),
                    |(target, session)| {
                        if matches!(job.request, MemoryRequest::Change { .. })
                            && blocks.failure(&retired_usb)
                        {
                            return session.memory.snapshot(
                                availability(OperationError::NotAuthorized),
                                Gates::default(),
                            );
                        }
                        if usb_quarantined(&retired_usb, &target.usb_token) {
                            return session
                                .memory
                                .snapshot(Availability::CommunicationFailure, Gates::default());
                        }
                        if let Err(error) = session.connect(target, control, gates) {
                            session.memory.invalidate();
                            return session
                                .memory
                                .snapshot(availability(error), Gates::default());
                        }
                        let changing = matches!(job.request, MemoryRequest::Change { .. });
                        // Stored before any write, so an exit or a crash mid-operation
                        // leaves the connection blocked after a restart.
                        if changing && !blocks.arm(&target.usb_token) {
                            arm_failed = true;
                            return session.memory.snapshot(
                                availability(OperationError::NotAuthorized),
                                Gates::default(),
                            );
                        }
                        let handle = session.handle.as_mut().expect("handle do A50");
                        let mut transport_error = None;
                        let result = session.memory.run(
                            job.request,
                            gates,
                            data_dir,
                            &target.context,
                            |command| {
                                {
                                    let mut input = state.lock().unwrap();
                                    let active =
                                        input.active_memory.as_mut().expect("operação EQ ativa");
                                    active.report = match command {
                                        Request::Equalizer(report) if report.modifies() => {
                                            Some(report)
                                        }
                                        _ => None,
                                    };
                                }
                                let result = handle.transact(
                                    &target.context,
                                    gates,
                                    command,
                                    Instant::now(),
                                    Instant::now,
                                );
                                if let Err(error) = result {
                                    transport_error = Some(error);
                                }
                                result
                            },
                        );
                        if let Some(error) = transport_error {
                            session.handle = None;
                            quarantine_after_exchange(&mut retired_usb, &target.usb_token, error);
                        }
                        let status = match result {
                            Ok(()) => Availability::Available,
                            Err(OperationError::Stale) if transport_error.is_none() => {
                                Availability::Stale
                            }
                            Err(error) => availability(error),
                        };
                        if result.is_err() {
                            session.memory.invalidate();
                        }
                        let snapshot = session.memory.snapshot(status, gates);
                        // An interrupted operation or an unrecorded save outcome stays
                        // blocked for this connection even after a restart.
                        if snapshot.recovery.as_ref().is_some_and(|r| r.interrupted)
                            || snapshot.record_failure == Some(EqRecordFailure::Outcome)
                        {
                            interrupted_usb.insert(target.usb_token.clone());
                        }
                        if changing {
                            blocks.disarm(&target.usb_token, &retired_usb, &interrupted_usb);
                        }
                        snapshot
                    },
                );
            blocks.sync(&mut retired_usb, &interrupted_usb);
            let result = blocks.report(&retired_usb, std::mem::take(&mut arm_failed), result);
            let mut guard = state.lock().unwrap();
            let transmitted = guard
                .active_memory
                .take()
                .is_some_and(|active| active.transmitted);
            // After a transmission the outcome is reported even if the view changed.
            let current = (transmitted || guard.view_epoch == job.epoch)
                && !guard.stop
                && guard
                    .targets
                    .iter()
                    .any(|target| target.context == job.context);
            let _ = job.response.send(if current {
                result
            } else {
                EqMemorySnapshot::unavailable(Availability::InconclusiveIdentity)
            });
            continue;
        }
        let next = sessions
            .iter_mut()
            .filter_map(|(target, session)| {
                session.poll(
                    target,
                    scope(&activity, &target.context),
                    control,
                    shared,
                    gates,
                    &mut retired_usb,
                )
            })
            .min();
        blocks.sync(&mut retired_usb, &interrupted_usb);
        let guard = state.lock().unwrap();
        let same = |current: &mut Input| current.version == version && !current.stop;
        if let Some(next) = next {
            drop(wake.wait_timeout_while(
                guard,
                next.saturating_duration_since(Instant::now()),
                same,
            ));
        } else {
            drop(wake.wait_while(guard, same));
        }
    }
}

fn scope(activity: &AstroActivity, context: &Context) -> ReadScope {
    match activity {
        AstroActivity::Home => ReadScope::Home,
        AstroActivity::Device { id, generation, .. }
            if id == &context.device && generation == &context.usb_generation =>
        {
            ReadScope::Device
        }
        _ => ReadScope::Hidden,
    }
}

impl ReadSession {
    fn poll(
        &mut self,
        target: &Target,
        scope: ReadScope,
        control: &ReadTargets,
        shared: &Mutex<Published>,
        gates: Gates,
        retired_usb: &mut BTreeSet<String>,
    ) -> Option<Instant> {
        let now = Instant::now();
        if usb_quarantined(retired_usb, &target.usb_token) {
            self.handle = None;
            self.telemetry.invalidate();
            self.publish(target, shared, Availability::CommunicationFailure, now);
            return None;
        }
        if let Some(expiry) = self
            .telemetry
            .battery
            .and_then(|battery| battery.expires_at())
            && now >= expiry
            && !self.expired
        {
            self.expired = true;
            self.publish(
                target,
                shared,
                self.opening_failure.unwrap_or(Availability::Available),
                now,
            );
        }
        let expiry = |state: &Self| {
            state
                .telemetry
                .battery
                .and_then(|battery| battery.expires_at())
                .filter(|_| !state.expired)
        };
        if scope == ReadScope::Hidden {
            self.handle = None;
            return expiry(self);
        }
        let next = self
            .schedule
            .next_poll(now, scope, self.telemetry.headset)?;
        let due = self.retry.map_or(next, |retry| retry.max(next));
        if now < due {
            return expiry(self).into_iter().chain([due]).min();
        }
        if !control.authorizes(target, None) {
            return expiry(self);
        }
        if let Err(error) = self.connect(target, control, gates) {
            self.defer(availability(error), now);
            self.publish(target, shared, availability(error), now);
            return expiry(self).into_iter().chain(self.retry).min();
        }
        let result = observe(
            self.handle.as_mut().expect("handle do A50"),
            &target.context,
            gates,
            &mut self.schedule,
            &mut self.telemetry,
            scope,
            || {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
            },
        );
        let now = Instant::now();
        self.expired = self
            .telemetry
            .battery
            .and_then(|battery| battery.expires_at())
            .is_some_and(|expiry| now >= expiry);
        match result {
            Ok(()) => {
                self.retry = None;
                self.backoff = None;
                self.opening_failure = None;
                self.publish(target, shared, Availability::Available, now);
                self.schedule
                    .next_poll(now, scope, self.telemetry.headset)
                    .into_iter()
                    .chain(expiry(self))
                    .min()
            }
            Err(OperationError::NotAuthorized) => {
                self.handle = None;
                self.schedule = ReadSchedule::default();
                self.publish(target, shared, Availability::TemporarilyUnavailable, now);
                None
            }
            Err(error @ (OperationError::PermissionDenied | OperationError::Stale)) => {
                // A validation failure before transmission leaves no reply in flight.
                self.handle = None;
                self.defer(availability(error), now);
                self.publish(target, shared, availability(error), now);
                self.retry
            }
            Err(error) => {
                self.handle = None;
                // The exchange may already have transmitted a request. Only a new
                // witnessed USB incarnation can recover an ambiguous session.
                quarantine_after_exchange(retired_usb, &target.usb_token, error);
                self.publish(target, shared, availability(error), now);
                None
            }
        }
    }

    fn connect(
        &mut self,
        target: &Target,
        control: &ReadTargets,
        gates: Gates,
    ) -> Result<(), OperationError> {
        if self.handle.is_none() {
            let authority = control.clone();
            let selected = target.clone();
            let transport = HidRaw::open(
                target.path.clone(),
                target.usb_token.clone(),
                &target.hid_token,
                target.context.clone(),
                gates,
                move |request| authority.authorizes(&selected, request),
            )?;
            self.handle = Some(HidSession::new(target.context.clone(), transport));
        }
        Ok(())
    }

    fn defer(&mut self, status: Availability, now: Instant) {
        self.telemetry.invalidate();
        self.schedule = ReadSchedule::default();
        self.opening_failure = Some(status);
        let wait = self.backoff.map_or(Duration::from_secs(2), |previous| {
            (previous * 2).min(Duration::from_secs(30))
        });
        self.backoff = Some(wait);
        self.retry = Some(now + wait);
    }

    fn publish(
        &self,
        target: &Target,
        shared: &Mutex<Published>,
        status: Availability,
        now: Instant,
    ) {
        shared.lock().unwrap().publish_hid(
            &target.context,
            HidReading::from_telemetry(&target.context, &self.telemetry, status, now),
        );
    }
}

fn apply_edit(
    target: &Target,
    session: &mut ReadSession,
    control: &ReadTargets,
    shared: &Mutex<Published>,
    gates: Gates,
    retired_usb: &mut BTreeSet<String>,
    job: &Job,
) -> AstroOutcome {
    if usb_quarantined(retired_usb, &target.usb_token) || !gates.permits_change(job.edit.change) {
        return AstroOutcome::Rejected;
    }
    {
        let mut input = control.0.0.lock().unwrap();
        if input.stop
            || input.view_epoch != job.view_epoch
            || !a50_edit::visible(&input.activity, &target.context, job.edit.change)
        {
            return AstroOutcome::Rejected;
        }
        input.active = Some(Active {
            context: target.context.clone(),
            change: job.edit.change,
            view_epoch: job.view_epoch,
        });
    }
    let result = if !shared.lock().unwrap().valid_native_edit(&job.edit) {
        Err(OperationError::Stale)
    } else {
        session.connect(target, control, gates).and_then(|_| {
            session.handle.as_mut().unwrap().confirm_native_change(
                &target.context,
                gates,
                job.edit.change,
                Some(job.edit.expected),
                Instant::now,
            )
        })
    };
    control.0.0.lock().unwrap().active = None;
    let (outcome, status, operation) = match result {
        Ok(NativeResult::HeadsetUnavailable(headset)) => {
            session.telemetry.invalidate();
            session.telemetry.headset = headset;
            session.schedule = ReadSchedule::default();
            (
                AstroOutcome::Rejected,
                Availability::TemporarilyUnavailable,
                None,
            )
        }
        Ok(confirmed) => {
            let (reading, outcome) = match confirmed {
                NativeResult::Confirmed(reading) => (reading, AstroOutcome::Confirmed),
                NativeResult::Diverged(reading) => (reading, AstroOutcome::Partial),
                NativeResult::HeadsetUnavailable(_) => unreachable!(),
            };
            match reading {
                NativeState::Sidetone(value) => session.telemetry.sidetone = Some(value),
                NativeState::NoiseGate(value) => session.telemetry.noise_gate = Some(value),
                NativeState::Alerts(value) => session.telemetry.alerts = Some(value),
            }
            (
                outcome,
                Availability::Available,
                (outcome == AstroOutcome::Confirmed).then_some(job.edit.operation),
            )
        }
        Err(error) => {
            session.telemetry.invalidate();
            session.handle = None;
            session.schedule = ReadSchedule::default();
            let outcome = match error {
                OperationError::NotAuthorized | OperationError::PermissionDenied => {
                    AstroOutcome::Rejected
                }
                OperationError::Stale => AstroOutcome::Conflict,
                _ => {
                    quarantine_after_exchange(retired_usb, &target.usb_token, error);
                    AstroOutcome::Unknown
                }
            };
            (outcome, availability(error), None)
        }
    };
    if !shared.lock().unwrap().publish_native_result(
        &job.edit,
        HidReading::from_telemetry(&target.context, &session.telemetry, status, Instant::now()),
        operation,
    ) && outcome == AstroOutcome::Confirmed
    {
        return AstroOutcome::Unknown;
    }
    outcome
}

fn usb_quarantined(retired: &BTreeSet<String>, usb_token: &str) -> bool {
    retired.contains(usb_token) || retired.contains(ALL_USB) || retired.len() >= 32
}

/// Quarantines every USB connection while the durable blocks cannot be read.
/// Real tokens hold only digits and colons, so it never names one connection.
const ALL_USB: &str = "*";

/// The per-boot USB blocks that survive an app restart. Both failures close:
/// unreadable blocks quarantine every connection until a later read succeeds,
/// and an unstored block keeps physical writes refused while it is retried.
/// Either one reaches the interface.
struct UsbBlocks<'a> {
    dir: Option<&'a Path>,
    persisted: BTreeSet<String>,
    unsaved: bool,
}

impl<'a> UsbBlocks<'a> {
    fn load(dir: Option<&'a Path>, retired: &mut BTreeSet<String>) -> Self {
        let mut blocks = Self {
            dir,
            persisted: BTreeSet::new(),
            unsaved: false,
        };
        if dir.is_some() {
            retired.insert(ALL_USB.to_owned());
        }
        blocks.sync(retired, &BTreeSet::new());
        blocks
    }

    /// Reloads unreadable blocks, then stores every retired or interrupted token.
    fn sync(&mut self, retired: &mut BTreeSet<String>, interrupted: &BTreeSet<String>) {
        let failing = self.failure(retired);
        let Some(dir) = self.dir else {
            // Without a recovery directory no block survives a restart.
            self.unsaved = retired.iter().chain(interrupted).next().is_some();
            return;
        };
        let mut error = None;
        if retired.contains(ALL_USB) {
            match a50_backup::blocked_usb(dir) {
                Ok(tokens) => {
                    retired.remove(ALL_USB);
                    self.persisted.extend(tokens.iter().cloned());
                    retired.extend(tokens);
                }
                Err(cause) => error = Some(format!("ilegíveis: {cause}")),
            }
        }
        self.unsaved = false;
        for token in retired.iter().chain(interrupted) {
            if token == ALL_USB || self.persisted.contains(token) {
                continue;
            }
            match a50_backup::block_usb(dir, token) {
                Ok(()) => {
                    self.persisted.insert(token.clone());
                }
                Err(cause) => {
                    self.unsaved = true;
                    error = Some(format!("não gravados: {cause}"));
                }
            }
        }
        if let Some(error) = error.filter(|_| !failing) {
            eprintln!("Bloqueios USB do ASTRO {error}");
        }
    }

    fn failure(&self, retired: &BTreeSet<String>) -> bool {
        self.unsaved || retired.contains(ALL_USB)
    }

    /// Stores the block of `usb_token` before a physical write. A crash or an exit
    /// during the write then leaves it blocked after a restart. Without a durable
    /// block the write must not start.
    fn arm(&self, usb_token: &str) -> bool {
        let Some(dir) = self.dir else { return false };
        a50_backup::block_usb(dir, usb_token)
            .inspect_err(|error| eprintln!("Bloqueio USB do ASTRO não armado: {error}"))
            .is_ok()
    }

    /// Lifts the armed block after a write that left the connection usable. A
    /// quarantined or interrupted connection keeps it.
    fn disarm(&self, usb_token: &str, retired: &BTreeSet<String>, interrupted: &BTreeSet<String>) {
        let Some(dir) = self.dir else { return };
        if usb_quarantined(retired, usb_token) || interrupted.contains(usb_token) {
            return;
        }
        if let Err(error) = a50_backup::unblock_usb(dir, usb_token) {
            // Stays blocked after a restart: conservative, never released.
            eprintln!("Bloqueio USB do ASTRO não removido: {error}");
        }
    }

    /// Closes physical writes in the snapshot and names the failure.
    fn report(
        &self,
        retired: &BTreeSet<String>,
        arm_failed: bool,
        mut snapshot: EqMemorySnapshot,
    ) -> EqMemorySnapshot {
        if arm_failed || self.failure(retired) {
            snapshot.writable = false;
            snapshot.savable = false;
            if snapshot.record_failure != Some(EqRecordFailure::Outcome) {
                snapshot.record_failure = Some(EqRecordFailure::UsbBlock);
            }
        }
        snapshot
    }
}

fn quarantine_after_exchange(
    retired: &mut BTreeSet<String>,
    usb_token: &str,
    error: OperationError,
) {
    if !matches!(
        error,
        OperationError::NotAuthorized | OperationError::PermissionDenied | OperationError::Stale
    ) {
        retired.insert(usb_token.to_owned());
    }
}

fn availability(error: OperationError) -> Availability {
    match error {
        OperationError::PermissionDenied => Availability::PermissionDenied,
        OperationError::Stale => Availability::InconclusiveIdentity,
        OperationError::Disconnected | OperationError::Full | OperationError::NotAuthorized => {
            Availability::TemporarilyUnavailable
        }
        _ => Availability::CommunicationFailure,
    }
}

#[cfg(test)]
mod quarantine_tests {
    use super::*;

    #[test]
    fn ambiguous_eq_read_retires_usb_for_both_reads_and_edits() {
        let mut retired = BTreeSet::new();
        for error in [
            OperationError::Partial,
            OperationError::Timeout,
            OperationError::Malformed,
        ] {
            assert!(!usb_quarantined(&retired, "original"));
            quarantine_after_exchange(&mut retired, "original", error);
            assert!(usb_quarantined(&retired, "original"));
            assert!(!usb_quarantined(&retired, "replacement"));
            retired.clear();
        }
        quarantine_after_exchange(&mut retired, "original", OperationError::Stale);
        assert!(!usb_quarantined(&retired, "original"));
    }
}

#[cfg(test)]
mod block_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn set_mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// The directory reads but refuses writes. Before the fix, a block that could
    /// not be stored vanished with the process and the restart released the same
    /// connection without any failure.
    #[test]
    fn a_read_only_block_directory_never_lets_a_restart_release_the_connection() {
        let dir = tempfile::tempdir().unwrap();
        let mut retired = BTreeSet::new();
        let blocks = UsbBlocks::load(Some(dir.path()), &mut retired);
        let stored = dir.path().join("astro-usb-blocked");
        std::fs::create_dir(&stored).unwrap();
        set_mode(&stored, 0o500);
        // No physical write starts without its durable block.
        assert!(!blocks.arm("1:2:3:4"));
        let snapshot = blocks.report(
            &retired,
            true,
            EqMemorySnapshot::unavailable(Availability::Available),
        );
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::UsbBlock));
        assert!(!snapshot.writable);
        // Armed while writable, the block survives a directory that turns read-only,
        // a failed persistence and an exit without any later retry.
        set_mode(&stored, 0o700);
        assert!(blocks.arm("1:2:3:4"));
        set_mode(&stored, 0o500);
        quarantine_after_exchange(&mut retired, "1:2:3:4", OperationError::Timeout);
        drop(blocks);
        let mut restarted = BTreeSet::new();
        let again = UsbBlocks::load(Some(dir.path()), &mut restarted);
        assert!(usb_quarantined(&restarted, "1:2:3:4"));
        assert!(!usb_quarantined(&restarted, "9:9:9:9"));
        assert!(!again.failure(&restarted));
    }

    #[test]
    fn an_armed_block_is_lifted_only_after_a_clean_write() {
        let dir = tempfile::tempdir().unwrap();
        let mut retired = BTreeSet::new();
        let blocks = UsbBlocks::load(Some(dir.path()), &mut retired);
        let none = BTreeSet::new();
        assert!(blocks.arm("1:2:3:4"));
        blocks.disarm("1:2:3:4", &retired, &none);
        let mut restarted = BTreeSet::new();
        UsbBlocks::load(Some(dir.path()), &mut restarted);
        assert!(!usb_quarantined(&restarted, "1:2:3:4"));
        // An interrupted operation keeps its armed block.
        let interrupted = BTreeSet::from(["1:2:3:4".to_owned()]);
        assert!(blocks.arm("1:2:3:4"));
        blocks.disarm("1:2:3:4", &retired, &interrupted);
        // A removal that fails also keeps it: never released by mistake.
        assert!(blocks.arm("5:6:7:8"));
        set_mode(&dir.path().join("astro-usb-blocked"), 0o500);
        blocks.disarm("5:6:7:8", &retired, &none);
        let mut restarted = BTreeSet::new();
        UsbBlocks::load(Some(dir.path()), &mut restarted);
        assert!(usb_quarantined(&restarted, "1:2:3:4"));
        assert!(usb_quarantined(&restarted, "5:6:7:8"));
    }

    #[test]
    fn unreadable_blocks_quarantine_every_connection_until_they_are_read() {
        let dir = tempfile::tempdir().unwrap();
        a50_backup::block_usb(dir.path(), "1:2:3:4").unwrap();
        let stored = dir.path().join("astro-usb-blocked");
        set_mode(&stored, 0o000);
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::load(Some(dir.path()), &mut retired);
        // A restart cannot read the list, so no connection is assumed safe.
        assert!(usb_quarantined(&retired, "1:2:3:4"));
        assert!(usb_quarantined(&retired, "9:9:9:9"));
        assert!(blocks.failure(&retired));
        let snapshot = blocks.report(
            &retired,
            false,
            EqMemorySnapshot::unavailable(Availability::CommunicationFailure),
        );
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::UsbBlock));
        assert!(!snapshot.writable && !snapshot.savable);
        set_mode(&stored, 0o700);
        blocks.sync(&mut retired, &BTreeSet::new());
        assert!(usb_quarantined(&retired, "1:2:3:4"));
        assert!(!usb_quarantined(&retired, "9:9:9:9"));
        assert!(!blocks.failure(&retired));
    }

    #[test]
    fn an_unstored_block_is_reported_kept_in_process_and_retried() {
        let dir = tempfile::tempdir().unwrap();
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::load(Some(dir.path()), &mut retired);
        assert!(!blocks.failure(&retired));
        let stored = dir.path().join("astro-usb-blocked");
        std::fs::create_dir(&stored).unwrap();
        set_mode(&stored, 0o500);
        quarantine_after_exchange(&mut retired, "1:2:3:4", OperationError::Timeout);
        let interrupted = BTreeSet::from(["5:6:7:8".to_owned()]);
        blocks.sync(&mut retired, &interrupted);
        assert!(blocks.failure(&retired));
        assert!(usb_quarantined(&retired, "1:2:3:4"));
        let mut outcome = EqMemorySnapshot::unavailable(Availability::Available);
        outcome.record_failure = Some(EqRecordFailure::Outcome);
        // The unrecorded save outcome stays the reported failure.
        assert_eq!(
            blocks.report(&retired, false, outcome).record_failure,
            Some(EqRecordFailure::Outcome)
        );
        set_mode(&stored, 0o700);
        blocks.sync(&mut retired, &interrupted);
        assert!(!blocks.failure(&retired));
        // After a restart both connections stay blocked.
        let mut restarted = BTreeSet::new();
        UsbBlocks::load(Some(dir.path()), &mut restarted);
        assert!(usb_quarantined(&restarted, "1:2:3:4"));
        assert!(restarted.contains("5:6:7:8"));
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;
    use alloy_core::DeviceId;

    fn target() -> Target {
        Target {
            path: NodePath {
                usb: "/sys/usb".into(),
                hid: "/sys/hid".into(),
                raw: "/sys/raw".into(),
                hid_token: "hid".into(),
            },
            usb_token: "usb".into(),
            hid_token: "hid".into(),
            context: Context {
                device: DeviceId::from_verified_key("bench").unwrap(),
                usb_generation: 1,
                hid_generation: 1,
            },
        }
    }

    fn running(report: EqReport) -> (ReadTargets, Target) {
        let target = target();
        let control = ReadTargets::default();
        control.modify(|state| {
            state.targets = vec![target.clone()];
            state.activity = AstroActivity::Equalizer {
                id: target.context.device.clone(),
                generation: 1,
            };
            state.active_memory = Some(ActiveMemory {
                context: target.context.clone(),
                epoch: state.view_epoch,
                report: Some(report),
                transmitted: false,
            });
            true
        });
        (control, target)
    }

    const READ: Request = Request::Equalizer(EqReport::ActiveSlot);

    #[test]
    fn leaving_the_view_before_sending_refuses_the_write_and_its_reads() {
        let (control, target) = running(EqReport::Activate(2));
        control.set_activity(AstroActivity::Home);
        assert!(!control.authorizes(&target, Some(Request::Equalizer(EqReport::Activate(2)))));
        assert!(!control.authorizes(&target, Some(READ)));
        assert!(!control.authorizes(&target, None));
    }

    #[test]
    fn leaving_the_view_after_sending_keeps_confirmation_reads_only() {
        let (control, target) = running(EqReport::Activate(2));
        assert!(control.authorizes(&target, Some(Request::Equalizer(EqReport::Activate(2)))));
        control.set_activity(AstroActivity::Home);
        // The readback of the command already sent continues.
        assert!(control.authorizes(&target, Some(READ)));
        assert!(control.authorizes(&target, None));
        // No further write is authorized outside the original context.
        control.modify(|state| {
            state.active_memory.as_mut().unwrap().report = Some(EqReport::Activate(3));
            false
        });
        assert!(!control.authorizes(&target, Some(Request::Equalizer(EqReport::Activate(3)))));
        // Identity and connection checks still apply to the readback.
        control.clear();
        assert!(!control.authorizes(&target, Some(READ)));
    }
}
