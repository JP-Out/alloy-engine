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
        equalizer::{
            memory::{EqMemorySnapshot, EqPhysicalIntent, EqRecordFailure, EqReport},
            save_preflight::PendingNative,
        },
        protocol::Request,
        settings_save::{SaveAccess, SettingsAttempt, SettingsSaver, settings_reading},
        telemetry::{ReadSchedule, ReadScope, Telemetry, observe},
        transport::{
            Context, Gates, HidSession, NativeChange, NativeResult, NativeState, Progress,
        },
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
use crate::{
    inventory::{Published, astro::HidReading},
    platform::linux::safety::{
        DeviceGuard, HardwareSafety, RecordDir, Refusal,
        block_log::{BlockCause, BlockedOperation},
    },
};
use alloy_core::{
    astro::equalizer::save_preflight::SaveBlock,
    safety::{PhysicalSafety, ReleaseChannel, SafetyFailure},
};

/// Next background read after another process held the device.
const BACKGROUND_RETRY: Duration = Duration::from_secs(30);

/// How long a base is left alone after its USB enumeration. A failed exchange
/// blocks the connection until the next one, and it left a query sent five seconds
/// after the enumeration unanswered. Twenty were enough on the bench (REF-060).
const SETTLE: Duration = Duration::from_secs(20);

/// When a connection may be queried for the first time. Counted from the
/// enumeration, so an application opened with the base connected does not wait.
fn settled_at(usb: &Path, now: Instant) -> Instant {
    let enumerated = udev::Device::from_syspath(usb).ok().and_then(|device| {
        let micros = device.property_value("USEC_INITIALIZED")?.to_str()?;
        micros.parse().ok().map(Duration::from_micros)
    });
    // The clock of the udev timestamp.
    let clock = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let clock = Duration::new(clock.tv_sec as u64, clock.tv_nsec as u32);
    now + settle_left(enumerated, clock)
}

/// An unknown or impossible timestamp waits the whole interval.
fn settle_left(enumerated: Option<Duration>, clock: Duration) -> Duration {
    let age = enumerated.and_then(|at| clock.checked_sub(at));
    SETTLE.saturating_sub(age.unwrap_or_default())
}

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

impl MemoryJob {
    fn settles(&self) -> bool {
        matches!(
            self.request,
            MemoryRequest::Change {
                intent: EqPhysicalIntent::Preview { .. }
                    | EqPhysicalIntent::EndPreview
                    | EqPhysicalIntent::RestorePreview,
                ..
            }
        )
    }
}

struct ActiveMemory {
    context: Context,
    epoch: u64,
    report: Option<EqReport>,
    /// A modifying report was authorized. Its confirmation GETs no longer
    /// depend on the view: leaving the Equalizer must not strand a sent command.
    transmitted: bool,
    /// REF-060: a preview write, or the return of the bands after it. Once taken
    /// by the worker it completes without the view, also while the application
    /// exits: stopping halfway would leave a mix of two equalizations.
    settles: bool,
    /// REF-058: a save of the headset settings. The change made in Controls or
    /// Preferences asked for it, so it does not depend on an open view. Before
    /// SAVE_VALUES leaves, an exit still cancels it; after, the readings that
    /// confirm it complete.
    settings: bool,
}

impl ActiveMemory {
    /// Completes even while the application exits.
    fn completes(&self) -> bool {
        self.settles || self.settings && self.transmitted
    }
}

fn equalizer_visible(activity: &AstroActivity, context: &Context) -> bool {
    matches!(activity, AstroActivity::Equalizer { id, generation }
        if id == &context.device && *generation == context.usb_generation)
}

#[derive(Default)]
struct Input {
    targets: Vec<Target>,
    activity: AstroActivity,
    /// A notification needs the telemetry while no view asks for it (REF-026).
    monitoring: bool,
    stop: bool,
    version: u64,
    view_epoch: u64,
    jobs: Vec<Job>,
    active: Option<Active>,
    memory_job: Option<MemoryJob>,
    /// The user asked to save these settings, on this connection.
    settings_request: Option<(Context, Vec<PendingNative>)>,
    /// A setting is being adjusted: the wait of the automatic save starts again.
    adjusting: bool,
    active_memory: Option<ActiveMemory>,
    /// Increments on each explicit retry. A device in use by another process is
    /// only tried again after a new user action.
    retry_epoch: u64,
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

    /// Explicit retry after a device was found in use by another process.
    pub(super) fn retry(&self) {
        self.modify(|state| {
            state.retry_epoch = state.retry_epoch.wrapping_add(1);
            true
        });
    }

    /// The shared root is ready or failed: the worker judges the connections again.
    pub(super) fn wake(&self) {
        self.modify(|_| true);
    }

    fn retry_epoch(&self) -> u64 {
        self.0.0.lock().unwrap().retry_epoch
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

    pub(super) fn set_monitoring(&self, monitoring: bool) {
        self.modify(|state| std::mem::replace(&mut state.monitoring, monitoring) != monitoring);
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
        let completes = input
            .active_memory
            .as_ref()
            .is_some_and(|memory| memory.completes() && memory.context == target.context);
        if input.stop && !completes || !input.targets.contains(target) {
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
            let in_view = memory.settles
                || memory.settings
                || memory.epoch == input.view_epoch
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
            _ => scope(&input.activity, input.monitoring, &target.context) != ReadScope::Hidden,
        }
    }
}

impl Input {
    /// Whether a new memory operation is refused instead of queued. It waits for
    /// what an earlier view left running, such as a reading that is stopping or the
    /// return after a preview, and for a save of the settings.
    fn memory_busy(&self) -> bool {
        self.memory_job.is_some()
            || self.active_memory.as_ref().is_some_and(|memory| {
                !memory.settles && !memory.settings && memory.epoch == self.view_epoch
            })
    }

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
    pub(super) fn start(
        shared: Arc<Mutex<Published>>,
        safety: Option<Arc<HardwareSafety>>,
    ) -> Option<Self> {
        let targets = ReadTargets::default();
        let worker = targets.clone();
        let grants = crate::capabilities::process();
        let mut gates = a50_edit::process_gates();
        gates.eq_activate_bench = grants.eq_write;
        gates.eq_volatile_bench = grants.eq_write;
        // Persistence is a separate capability on top of the volatile gates.
        gates.eq_save = grants.eq_write && grants.eq_save;
        let thread = thread::Builder::new()
            .name("alloy-astro-read".into())
            .spawn(move || run(&worker, &shared, gates, safety))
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
        if !crate::capabilities::process().eq_read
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
                || state.memory_busy()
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

    /// Saves exactly these headset settings, if nothing else is pending. The
    /// result is published with the settings themselves.
    pub(super) fn save_settings(&self, context: Context, accepted: Vec<PendingNative>) {
        self.targets.modify(move |state| {
            state.settings_request = Some((context, accepted));
            true
        });
    }

    pub(super) fn postpone_settings_save(&self) {
        self.targets
            .modify(|state| !std::mem::replace(&mut state.adjusting, true));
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
    /// Applies only to background reads: an open view does not wait for it.
    background_retry: Option<Instant>,
    backoff: Option<Duration>,
    expired: bool,
    memory: MemorySession,
    /// Retry epoch and owner when another Alloy Engine process held the device.
    busy: Option<(u64, Option<ReleaseChannel>)>,
    /// The device lock of the session. It outlives a closed handle until every
    /// block of an inconclusive exchange is durable (`release_idle`).
    guard: Option<DeviceGuard>,
    /// The last retry epoch seen: an explicit retry also ends the backoff.
    seen_epoch: u64,
    /// The view that started the preview. Leaving it gives the slot back.
    preview_epoch: u64,
    /// REF-058: the settings changed here and not saved yet.
    saver: SettingsSaver,
    /// The gates of this process allow SAVE_VALUES.
    savable: bool,
    /// The open view of this unit: Controls (`true`) or Settings.
    viewed: Option<bool>,
    /// The last published availability, to publish the save again without a reading.
    status: Option<Availability>,
    /// Nothing is sent to a base that was just connected before this instant.
    settled_at: Option<Instant>,
    /// REF-068: this connection is quarantined and the page says how to release it.
    usb_blocked: bool,
}

/// Tells the page which connections only a USB reconnection releases. While the
/// durable blocks cannot be read, the shared safety explains the closed controls.
fn publish_blocks(
    sessions: &mut [(Target, ReadSession)],
    shared: &Mutex<Published>,
    retired: &BTreeSet<String>,
) {
    for (target, session) in sessions {
        let blocked = retired.contains(&target.usb_token) && !retired.contains(ALL_USB);
        if std::mem::replace(&mut session.usb_blocked, blocked) != blocked {
            session.republish(target, shared);
        }
    }
}

impl ReadSession {
    /// The instant to wait for, while the base is still starting.
    fn settling(&self, now: Instant) -> Option<Instant> {
        self.settled_at.filter(|at| now < *at)
    }

    fn preview_ended(&self, view_epoch: u64, stop: bool) -> bool {
        self.memory.preview_live() && (stop || self.preview_epoch != view_epoch)
    }

    /// Brings the saver up to date with the telemetry and the memory.
    fn review_settings(&mut self, now: Instant) {
        use crate::capabilities::FirmwareCheck;
        let telemetry = &self.telemetry;
        let check = FirmwareCheck::native(
            telemetry.base_firmware.as_ref(),
            telemetry.headset_firmware.as_ref(),
        );
        // An unknown firmware is read right before the save, which refuses it. That
        // refusal holds until a poll reads the validated pair.
        let refused = check == FirmwareCheck::Unvalidated
            || check == FirmwareCheck::Unknown && self.memory.refused_firmware();
        let access = if !self.savable {
            SaveAccess::Disabled
        } else if refused {
            SaveAccess::FirmwareUnvalidated
        } else {
            SaveAccess::Allowed
        };
        let reading = match (telemetry.sidetone, telemetry.noise_gate, telemetry.alerts) {
            (Some(sidetone), Some(gate), Some(alerts)) => {
                Some(settings_reading(sidetone, gate, alerts))
            }
            _ => None,
        };
        self.saver.set_access(access, now);
        self.saver.observe(reading, now);
    }

    /// The setting of a confirmed change, as the headset reports it now.
    fn changed_setting(&self, change: NativeChange) -> Option<PendingNative> {
        let telemetry = &self.telemetry;
        let reading = settings_reading(
            telemetry.sidetone?,
            telemetry.noise_gate?,
            telemetry.alerts?,
        );
        let index = match change {
            NativeChange::Sidetone(_) => 0,
            NativeChange::NoiseGate(_) => 1,
            NativeChange::Alerts(_) => 2,
        };
        Some(reading[index])
    }

    /// Takes what a memory operation read: the slots and, around a save, the settings.
    fn review_memory(&mut self, now: Instant) {
        if let Some(native) = self.memory.take_native() {
            self.telemetry.sidetone = Some(native.sidetone);
            self.telemetry.noise_gate = Some(native.noise_gate);
            self.telemetry.alerts = Some(native.alerts);
            self.saver.observe_native(&native, now);
        }
        self.saver
            .observe_slots(self.memory.pending_slots(), self.memory.preview_slot(), now);
    }

    fn start_settings_save(&mut self) {
        // The save of a slot also leaves a result, which is not about this attempt.
        let _ = self.memory.take_attempt();
        self.saver.start();
    }

    fn finish_settings_save(&mut self, now: Instant) {
        let attempt = self.memory.take_attempt();
        // What the attempt found replaces the older telemetry, which the next
        // publication would otherwise give back to the saver. The next poll reads it.
        let telemetry = &mut self.telemetry;
        match attempt {
            SettingsAttempt::Unreachable => {
                telemetry.sidetone = None;
                telemetry.noise_gate = None;
                telemetry.alerts = None;
                self.schedule = ReadSchedule::default();
            }
            SettingsAttempt::FirmwareUnvalidated => {
                telemetry.base_firmware = None;
                telemetry.headset_firmware = None;
                self.schedule = ReadSchedule::default();
            }
            _ => {}
        }
        self.saver.finish(attempt, now);
    }

    /// Publishes the last reading with the current state of the save.
    fn republish(&mut self, target: &Target, shared: &Mutex<Published>) {
        if let Some(status) = self.status {
            self.publish(target, shared, status, Instant::now());
        }
    }
}

/// The next operation of the worker, or `None` to stop. Leaving the Equalizer,
/// hiding the window or exiting ends a preview before anything else, including
/// the next operation and the exit itself.
fn take_work(
    input: &mut Input,
    sessions: &[(Target, ReadSession)],
    now: Instant,
) -> Option<(Option<Job>, Option<MemoryJob>)> {
    if let Some((target, _)) = sessions.iter().find(|(target, session)| {
        input.targets.contains(target) && session.preview_ended(input.view_epoch, input.stop)
    }) {
        let job = MemoryJob {
            context: target.context.clone(),
            epoch: input.view_epoch,
            request: MemoryRequest::Change {
                revision: 0,
                intent: EqPhysicalIntent::EndPreview,
            },
            response: sync_channel(1).0,
        };
        return Some((None, Some(job)));
    }
    if input.stop {
        return None;
    }
    if !input.jobs.is_empty() {
        return Some((Some(input.jobs.remove(0)), None));
    }
    // An edit already asked for goes first, so the save finds it pending.
    if let Some(job) = input.memory_job.take() {
        return Some((None, Some(job)));
    }
    Some((None, take_settings_save(input, sessions, now)))
}

/// The save the user asked for or, without one, the one whose wait is over.
fn take_settings_save(
    input: &mut Input,
    sessions: &[(Target, ReadSession)],
    now: Instant,
) -> Option<MemoryJob> {
    let request = input.settings_request.take();
    sessions
        .iter()
        // A base that is still starting answers nothing, and a refused attempt would
        // look like a failed save.
        .filter(|(target, session)| {
            input.targets.contains(target) && session.settling(now).is_none()
        })
        .find_map(|(target, session)| {
            let accepted = match &request {
                Some((context, accepted)) if *context == target.context => {
                    session.saver.accepts(accepted).then(|| accepted.clone())
                }
                _ => None,
            }
            .or_else(|| session.saver.due(now).then(|| session.saver.pending()))?;
            Some(MemoryJob {
                context: target.context.clone(),
                epoch: input.view_epoch,
                request: MemoryRequest::SaveSettings { accepted },
                response: sync_channel(1).0,
            })
        })
}

/// Returns the job to the queue while its base is starting: the reading waits for
/// the base instead of failing. The next poll wakes the worker to take it again.
fn hold_while_settling(
    input: &mut Input,
    sessions: &[(Target, ReadSession)],
    retired_usb: &BTreeSet<String>,
    job: MemoryJob,
) -> Option<MemoryJob> {
    let settling = sessions.iter().any(|(target, session)| {
        // A blocked connection is not polled: its refusal is answered at once.
        target.context == job.context
            && !usb_quarantined(retired_usb, &target.usb_token)
            && session.settling(Instant::now()).is_some()
    });
    if !settling {
        return Some(job);
    }
    input.active_memory = None;
    if input.stop || input.view_epoch != job.epoch {
        let _ = job.response.send(EqMemorySnapshot::unavailable(
            Availability::TemporarilyUnavailable,
        ));
    } else {
        input.memory_job = Some(job);
    }
    None
}

fn run(
    control: &ReadTargets,
    shared: &Mutex<Published>,
    gates: Gates,
    safety: Option<Arc<HardwareSafety>>,
) {
    let safety = safety.as_deref();
    let (state, wake) = &*control.0;
    let mut sessions: Vec<(Target, ReadSession)> = Vec::new();
    // A new fd or an ACL change on the same USB incarnation cannot disambiguate a
    // late untagged response. Retain these exclusions for the life of the worker.
    // Persisted per boot: restarting the app is not a recovery procedure.
    let mut retired_usb = BTreeSet::new();
    // Connections with an interrupted EQ operation or an unrecorded save outcome.
    let mut interrupted_usb = BTreeSet::new();
    let mut blocks = UsbBlocks::shared(safety, &mut retired_usb);
    // The last physical write was refused because its block could not be armed.
    let mut arm_failed = false;
    loop {
        // Before the root is read, so its preparation cannot end unnoticed.
        let version = state.lock().unwrap().version;
        blocks.sync(&mut retired_usb, &interrupted_usb);
        release_idle(&mut sessions, &blocks, &retired_usb);
        let (activity, monitoring, targets, edit, memory) = {
            let mut input = state.lock().unwrap();
            let now = Instant::now();
            if std::mem::take(&mut input.adjusting) {
                for (_, session) in &mut sessions {
                    session.saver.postpone(now);
                }
            }
            let Some((edit, memory)) = take_work(&mut input, &sessions, now) else {
                break;
            };
            if let Some(job) = &memory {
                input.active_memory = Some(ActiveMemory {
                    context: job.context.clone(),
                    epoch: job.epoch,
                    report: None,
                    transmitted: false,
                    settles: job.settles(),
                    settings: matches!(job.request, MemoryRequest::SaveSettings { .. }),
                });
            }
            (
                input.activity.clone(),
                input.monitoring,
                input.targets.clone(),
                edit,
                memory,
            )
        };
        sessions.retain(|(target, _)| targets.contains(target));
        for target in targets {
            if !sessions.iter().any(|(known, _)| *known == target) {
                let session = ReadSession {
                    savable: a50_memory::savable(gates),
                    settled_at: Some(settled_at(&target.path.usb, Instant::now())),
                    ..ReadSession::default()
                };
                sessions.push((target, session));
            }
        }
        for (target, session) in &mut sessions {
            let viewed = match &activity {
                AstroActivity::Device {
                    id,
                    generation,
                    controls,
                } if *id == target.context.device
                    && *generation == target.context.usb_generation =>
                {
                    Some(*controls)
                }
                _ => None,
            };
            let left = std::mem::replace(&mut session.viewed, viewed);
            if left.is_some() && left != viewed {
                session.saver.dismiss();
            }
        }
        publish_blocks(&mut sessions, shared, &retired_usb);
        let memory = memory.and_then(|job| {
            hold_while_settling(&mut state.lock().unwrap(), &sessions, &retired_usb, job)
        });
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
                        let link = Link {
                            control,
                            shared,
                            safety,
                        };
                        if let Err(outcome) =
                            begin_native_write(target, session, link, gates, &blocks)
                        {
                            arm_failed |= outcome == ArmFailure::NotArmed;
                            return AstroOutcome::from(outcome);
                        }
                        let outcome = apply_edit(
                            target,
                            session,
                            Link {
                                control,
                                shared,
                                safety,
                            },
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
            let ending = matches!(
                job.request,
                MemoryRequest::Change {
                    intent: EqPhysicalIntent::EndPreview | EqPhysicalIntent::RestorePreview,
                    ..
                }
            );
            if job.settles()
                && !ending
                && let Some((_, session)) = sessions
                    .iter_mut()
                    .find(|(target, _)| target.context == job.context)
            {
                session.preview_epoch = job.epoch;
            }
            let settings = matches!(job.request, MemoryRequest::SaveSettings { .. });
            if settings
                && let Some((target, session)) = sessions
                    .iter_mut()
                    .find(|(target, _)| target.context == job.context)
            {
                session.start_settings_save();
                session.republish(target, shared);
            }
            let result = sessions
                .iter_mut()
                .find(|(target, _)| target.context == job.context)
                .map_or_else(
                    || EqMemorySnapshot::unavailable(Availability::Disconnected),
                    |(target, session)| {
                        if job.request.changes() && blocks.failure(&retired_usb) {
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
                        let link = Link {
                            control,
                            shared,
                            safety,
                        };
                        if let Err(error) = session.connect(target, link, gates) {
                            session.memory.invalidate();
                            return session
                                .memory
                                .snapshot(availability(error), Gates::default());
                        }
                        // The shared root was reread after the lock: a pending save of
                        // another process or channel blocks this one.
                        if job.request.saves()
                            && safety.is_some_and(|safety| safety.reread().save_blocked)
                        {
                            let mut snapshot =
                                session.memory.snapshot(Availability::Available, gates);
                            snapshot.savable = false;
                            snapshot.save_block = Some(SaveBlock::PendingRecord);
                            return snapshot;
                        }
                        let changing = job.request.changes();
                        // Stored before any write, so an exit or a crash mid-operation
                        // leaves the connection blocked after a restart.
                        let operation = job.request.operation();
                        if changing && !blocks.arm(&target.usb_token) {
                            arm_failed = true;
                            return session.memory.snapshot(
                                availability(OperationError::NotAuthorized),
                                Gates::default(),
                            );
                        }
                        let handle = session.handle.as_mut().expect("handle do A50");
                        let mut transport_error = None;
                        let mut progress = Progress::default();
                        let data_dir = blocks.root();
                        let result = session.memory.run(
                            job.request,
                            gates,
                            data_dir.as_deref(),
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
                                let result = handle.step(
                                    &target.context,
                                    gates,
                                    command,
                                    &mut progress,
                                    Instant::now,
                                );
                                if let Err(error) = result
                                    && progress.away.is_none()
                                {
                                    transport_error = Some(error);
                                }
                                result
                            },
                        );
                        session.note_rejected(target, safety);
                        if let Some(error) = transport_error {
                            session.handle = None;
                            quarantine_after_exchange(
                                safety,
                                &mut retired_usb,
                                &target.usb_token,
                                operation,
                                error,
                            );
                        }
                        if progress.away.is_some() {
                            session.release_missed();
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
                            note_block(
                                safety,
                                &target.usb_token,
                                BlockCause::Interrupted(operation),
                            );
                        }
                        if changing {
                            blocks.disarm(&target.usb_token, &retired_usb, &interrupted_usb);
                        }
                        snapshot
                    },
                );
            // One attempt: a return that failed waits for the user.
            if ending
                && let Some((_, session)) = sessions
                    .iter_mut()
                    .find(|(target, _)| target.context == job.context)
            {
                session.memory.interrupt_preview();
            }
            if let Some((target, session)) = sessions
                .iter_mut()
                .find(|(target, _)| target.context == job.context)
            {
                let now = Instant::now();
                session.review_memory(now);
                if settings {
                    session.finish_settings_save(now);
                }
                session.republish(target, shared);
            }
            blocks.sync(&mut retired_usb, &interrupted_usb);
            release_idle(&mut sessions, &blocks, &retired_usb);
            publish_blocks(&mut sessions, shared, &retired_usb);
            let physical = sessions
                .iter()
                .find(|(target, _)| target.context == job.context)
                .and_then(|(_, session)| session.busy)
                .map_or_else(
                    || safety.map_or(PhysicalSafety::NotRequired, HardwareSafety::status),
                    |(_, owner)| PhysicalSafety::InUse { owner },
                );
            let result = blocks.report(
                &retired_usb,
                std::mem::take(&mut arm_failed),
                physical,
                result,
            );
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
                    scope(&activity, monitoring, &target.context),
                    Link {
                        control,
                        shared,
                        safety,
                    },
                    gates,
                    &mut retired_usb,
                )
            })
            .min();
        let now = Instant::now();
        for (target, session) in &mut sessions {
            session.saver.tick(now);
            session.republish(target, shared);
        }
        let next = sessions
            .iter()
            .filter_map(|(_, session)| session.saver.next())
            .chain(next)
            .min();
        blocks.sync(&mut retired_usb, &interrupted_usb);
        release_idle(&mut sessions, &blocks, &retired_usb);
        publish_blocks(&mut sessions, shared, &retired_usb);
        note_found(safety, &sessions, &retired_usb);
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

fn scope(activity: &AstroActivity, monitoring: bool, context: &Context) -> ReadScope {
    match activity {
        AstroActivity::Home => ReadScope::Home,
        AstroActivity::Device {
            id,
            generation,
            controls,
        } if id == &context.device && generation == &context.usb_generation => {
            if *controls {
                ReadScope::Controls
            } else {
                ReadScope::Device
            }
        }
        // REF-053: the Equalizer header shows the headset state and battery, so
        // they keep being read there, at the sparse Home rhythm (status and
        // battery only, no settings or firmware). Memory operations run on the
        // same worker and handle, one at a time, and block other reads while
        // active.
        AstroActivity::Equalizer { id, generation }
            if id == &context.device && generation == &context.usb_generation =>
        {
            ReadScope::Home
        }
        _ if monitoring => ReadScope::Background,
        _ => ReadScope::Hidden,
    }
}

impl ReadSession {
    fn poll(
        &mut self,
        target: &Target,
        scope: ReadScope,
        link: Link<'_>,
        gates: Gates,
        retired_usb: &mut BTreeSet<String>,
    ) -> Option<Instant> {
        let Link {
            control,
            shared,
            safety,
        } = link;
        let now = Instant::now();
        if retired_usb.contains(ALL_USB) && safety.is_some_and(HardwareSafety::starting) {
            // REF-081: nothing was asked to the base yet, so nothing failed. The end
            // of the preparation wakes the worker.
            self.handle = None;
            return None;
        }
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
        if let Some(at) = self.settling(now) {
            // REF-064: the page says that the headset is connecting. A blocked
            // connection was answered above and never gets here. An earlier failure
            // is over: republishing it would hide the wait.
            self.status = None;
            shared
                .lock()
                .unwrap()
                .publish_hid(&target.context, HidReading::connecting());
            return expiry(self).into_iter().chain([at]).min();
        }
        // Between background reads the node and the device lock are released, as
        // in a hidden window, so another channel can still use the headset.
        let background = scope == ReadScope::Background;
        if background {
            self.handle = None;
        }
        let epoch = control.retry_epoch();
        if self.seen_epoch != epoch {
            self.seen_epoch = epoch;
            self.retry = None;
            self.backoff = None;
        }
        let next = self
            .schedule
            .next_poll(now, scope, self.telemetry.headset)?;
        let due = self
            .retry
            .into_iter()
            .chain(self.background_retry.filter(|_| background))
            .fold(next, Instant::max);
        if now < due {
            return expiry(self).into_iter().chain([due]).min();
        }
        if !control.authorizes(target, None) {
            return expiry(self);
        }
        // Held by another process: only a new user action tries again. The
        // background has no user to ask and tries at its own rhythm.
        let was_busy = self.busy.is_some();
        if !background
            && self
                .busy
                .is_some_and(|(epoch, _)| epoch == control.retry_epoch())
        {
            return expiry(self);
        }
        if let Err(error) = self.connect(target, link, gates) {
            if background && self.busy.is_some() {
                // The other process is not a problem to report to the user here.
                if !was_busy {
                    self.busy = None;
                    shared.lock().unwrap().set_physical_busy(
                        &target.context.device,
                        target.context.usb_generation,
                        None,
                    );
                }
                self.background_retry = Some(now + BACKGROUND_RETRY);
                return expiry(self).into_iter().chain(self.background_retry).min();
            }
            if self.busy.is_some() {
                self.telemetry.invalidate();
                self.schedule = ReadSchedule::default();
                self.publish(target, shared, Availability::TemporarilyUnavailable, now);
                return expiry(self);
            }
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
        self.track_headset();
        self.note_rejected(target, safety);
        if self.schedule.headset_missed() {
            self.release_missed();
        }
        if background {
            self.handle = None;
        }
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
                quarantine_after_exchange(
                    link.safety,
                    retired_usb,
                    &target.usb_token,
                    BlockedOperation::Poll,
                    error,
                );
                self.publish(target, shared, availability(error), now);
                None
            }
        }
    }

    /// Opens the session under the device lock. The shared root and the legacy
    /// records are reread after the lock, before the hidraw node is opened.
    fn connect(
        &mut self,
        target: &Target,
        link: Link<'_>,
        gates: Gates,
    ) -> Result<(), OperationError> {
        if self.settling(Instant::now()).is_some() {
            return Err(OperationError::NotAuthorized);
        }
        if self.handle.is_none() {
            let Link {
                control,
                shared,
                safety,
            } = link;
            let device = &target.context.device;
            let generation = target.context.usb_generation;
            let guard = match safety
                .map(|safety| safety.acquire(&target.usb_token))
                .transpose()
            {
                Ok(guard) => guard,
                Err(Refusal::InUse(owner)) => {
                    self.busy = Some((control.retry_epoch(), owner));
                    shared
                        .lock()
                        .unwrap()
                        .set_physical_busy(device, generation, Some(owner));
                    return Err(OperationError::Full);
                }
                // A quarantine read from the root reaches `retired` on the next sync.
                Err(Refusal::Quarantined | Refusal::Unavailable(_)) => {
                    return Err(OperationError::NotAuthorized);
                }
            };
            self.guard.clone_from(&guard);
            if self.busy.take().is_some() {
                shared
                    .lock()
                    .unwrap()
                    .set_physical_busy(device, generation, None);
            }
            let authority = control.clone();
            let selected = target.clone();
            let transport = HidRaw::open(
                target.path.clone(),
                target.usb_token.clone(),
                &target.hid_token,
                target.context.clone(),
                gates,
                guard,
                move |request| authority.authorizes(&selected, request),
            )?;
            self.handle = Some(HidSession::new(target.context.clone(), transport));
            // A reopened session starts without authority from an earlier reading.
            self.memory.invalidate();
        }
        Ok(())
    }

    /// An unreachable headset may come back as another headset on the same
    /// base: the memory reading and its firmware no longer authorize writes.
    fn track_headset(&mut self) {
        if !self.telemetry.headset.permits_battery() {
            self.memory.invalidate();
        }
    }

    /// Keeps the shape of a report that was not a valid answer: the only trace of what the
    /// base said.
    fn note_rejected(&self, target: &Target, safety: Option<&HardwareSafety>) {
        if let Some(safety) = safety
            && let Some(rejected) = self.handle.as_ref().and_then(HidSession::rejected)
        {
            safety.blocks.note_rejected(&target.usb_token, rejected);
        }
    }

    /// A reading had no valid answer because the headset left. An answer that still comes
    /// finds no open session, so it is never taken for the reply to a later question.
    fn release_missed(&mut self) {
        self.handle = None;
        self.memory.invalidate();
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
        &mut self,
        target: &Target,
        shared: &Mutex<Published>,
        status: Availability,
        now: Instant,
    ) {
        let reading = self.reading(target, status, now);
        shared.lock().unwrap().publish_hid(&target.context, reading);
    }

    fn reading(&mut self, target: &Target, status: Availability, now: Instant) -> HidReading {
        self.status = Some(status);
        self.review_settings(now);
        HidReading::from_telemetry(&target.context, &self.telemetry, status, now)
            .with_settings_save(self.saver.view(), self.saver.locks_settings())
            .with_usb_blocked(self.usb_blocked)
    }
}

/// Why a native write did not start. Nothing was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArmFailure {
    /// The session could not be opened under the device lock.
    Refused,
    Conflict,
    /// The durable block could not be stored.
    NotArmed,
}

impl From<ArmFailure> for AstroOutcome {
    fn from(failure: ArmFailure) -> Self {
        match failure {
            ArmFailure::Conflict => Self::Conflict,
            ArmFailure::Refused | ArmFailure::NotArmed => Self::Rejected,
        }
    }
}

/// Takes the device lock, with its reread, before the durable block is armed.
/// Arming first would read the own block back as a quarantine, and a refused
/// acquisition would then lift a block that the owning process armed.
fn begin_native_write(
    target: &Target,
    session: &mut ReadSession,
    link: Link<'_>,
    gates: Gates,
    blocks: &UsbBlocks<'_>,
) -> Result<(), ArmFailure> {
    match session.connect(target, link, gates) {
        Ok(()) => {}
        Err(OperationError::Stale) => return Err(ArmFailure::Conflict),
        Err(_) => return Err(ArmFailure::Refused),
    }
    if !blocks.arm(&target.usb_token) {
        return Err(ArmFailure::NotArmed);
    }
    Ok(())
}

/// Releases the device lock of closed sessions only once every block is stored.
/// After an inconclusive exchange the session closes at once, but another
/// process must not take the device before its quarantine is durable.
fn release_idle(
    sessions: &mut [(Target, ReadSession)],
    blocks: &UsbBlocks<'_>,
    retired: &BTreeSet<String>,
) {
    if blocks.failure(retired) {
        return;
    }
    for (_, session) in sessions {
        if session.handle.is_none() {
            session.guard = None;
        }
    }
}

/// The Stable profile keeps native writes to the firmware of Gates F to H, with
/// the judgment the interface also uses (`FirmwareCheck::native`).
fn native_firmware_permits(locked: bool, telemetry: &Telemetry) -> bool {
    crate::capabilities::FirmwareCheck::native(
        telemetry.base_firmware.as_ref(),
        telemetry.headset_firmware.as_ref(),
    )
    .permits(locked)
}

/// Under the firmware lock, a native write reads both firmwares again right
/// before its first report: the telemetry may predate a reopened handle or
/// another headset on the same base. Only queries are sent, and an unreachable
/// headset or an unvalidated pair refuses the write before any SET.
fn firmware_at_write(
    locked: bool,
    query: impl Fn(Request) -> Result<alloy_core::astro::protocol::Reply, OperationError>,
) -> Result<(), OperationError> {
    if !locked {
        return Ok(());
    }
    if a50_memory::validated(a50_memory::read_firmware(&query)?) {
        Ok(())
    } else {
        Err(OperationError::NotAuthorized)
    }
}

/// What a session needs to authorize, publish and lock.
#[derive(Clone, Copy)]
struct Link<'a> {
    control: &'a ReadTargets,
    shared: &'a Mutex<Published>,
    safety: Option<&'a HardwareSafety>,
}

fn apply_edit(
    target: &Target,
    session: &mut ReadSession,
    link: Link<'_>,
    gates: Gates,
    retired_usb: &mut BTreeSet<String>,
    job: &Job,
) -> AstroOutcome {
    let Link {
        control, shared, ..
    } = link;
    if usb_quarantined(retired_usb, &target.usb_token)
        || !gates.permits_change(job.edit.change)
        || !native_firmware_permits(
            crate::capabilities::process().firmware_locked(),
            &session.telemetry,
        )
    {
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
        session.connect(target, link, gates).and_then(|_| {
            let handle = session.handle.as_mut().unwrap();
            let handle = std::cell::RefCell::new(handle);
            let progress = std::cell::RefCell::new(Progress::default());
            firmware_at_write(
                crate::capabilities::process().firmware_locked(),
                |request| {
                    handle.borrow_mut().step(
                        &target.context,
                        gates,
                        request,
                        &mut progress.borrow_mut(),
                        Instant::now,
                    )
                },
            )?;
            handle.into_inner().confirm_native_change(
                &target.context,
                gates,
                job.edit.change,
                Some(job.edit.expected),
                Instant::now,
            )
        })
    };
    control.0.0.lock().unwrap().active = None;
    session.note_rejected(target, link.safety);
    let (outcome, status, operation) = match result {
        Ok(NativeResult::HeadsetUnavailable(headset)) => {
            session.release_missed();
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
                    quarantine_after_exchange(
                        link.safety,
                        retired_usb,
                        &target.usb_token,
                        BlockedOperation::Setting,
                        error,
                    );
                    AstroOutcome::Unknown
                }
            };
            (outcome, availability(error), None)
        }
    };
    let now = Instant::now();
    if outcome == AstroOutcome::Confirmed
        && let Some(change) = session.changed_setting(job.edit.change)
    {
        session.saver.changed(change, now);
    }
    let reading = session.reading(target, status, now);
    if !shared
        .lock()
        .unwrap()
        .publish_native_result(&job.edit, reading, operation)
        && outcome == AstroOutcome::Confirmed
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

/// Where the durable USB blocks live.
enum BlockSource<'a> {
    /// No durable block: physical writes stay refused.
    None,
    /// A fixed directory, used by the regressions of the earlier stages.
    #[cfg_attr(not(test), allow(dead_code))]
    Fixed(PathBuf),
    /// The shared root, mirrored into the legacy identifier directory.
    Shared(&'a HardwareSafety),
}

/// The per-boot USB blocks that survive an app restart. Both failures close:
/// unreadable blocks quarantine every connection until a later read succeeds,
/// and an unstored block keeps physical writes refused while it is retried.
/// Either one reaches the interface.
struct UsbBlocks<'a> {
    source: BlockSource<'a>,
    persisted: BTreeSet<String>,
    unsaved: bool,
}

impl<'a> UsbBlocks<'a> {
    #[cfg(test)]
    fn load(dir: Option<&std::path::Path>, retired: &mut BTreeSet<String>) -> Self {
        Self::with_source(
            dir.map_or(BlockSource::None, |dir| {
                BlockSource::Fixed(dir.to_path_buf())
            }),
            retired,
        )
    }

    /// Every connection stays quarantined until the shared root is ready and read.
    fn shared(safety: Option<&'a HardwareSafety>, retired: &mut BTreeSet<String>) -> Self {
        Self::with_source(
            safety.map_or(BlockSource::None, BlockSource::Shared),
            retired,
        )
    }

    fn with_source(source: BlockSource<'a>, retired: &mut BTreeSet<String>) -> Self {
        let mut blocks = Self {
            source,
            persisted: BTreeSet::new(),
            unsaved: false,
        };
        if !matches!(blocks.source, BlockSource::None) {
            retired.insert(ALL_USB.to_owned());
        }
        blocks.sync(retired, &BTreeSet::new());
        blocks
    }

    /// The directory of blocks and recovery records, only while it can be
    /// trusted. Opened once: every record operation goes through its descriptor.
    fn root(&self) -> Option<Arc<RecordDir>> {
        match &self.source {
            BlockSource::None => None,
            BlockSource::Fixed(dir) => RecordDir::create(dir, rustix::process::geteuid().as_raw())
                .ok()
                .map(Arc::new),
            BlockSource::Shared(safety) => safety.root(),
        }
    }

    /// Legacy directories where binaries built before 06.6.2 look for quarantines.
    fn mirrors(&self) -> Vec<PathBuf> {
        match &self.source {
            BlockSource::Shared(safety) => safety.mirrors(),
            _ => Vec::new(),
        }
    }

    /// Stores one block in the root, then in every legacy mirror. All must succeed.
    fn store(&self, dir: &RecordDir, usb_token: &str) -> std::io::Result<()> {
        a50_backup::block_usb(dir, usb_token)?;
        self.mirrors().iter().try_for_each(|mirror| {
            let mirror = RecordDir::create(mirror, rustix::process::geteuid().as_raw())?;
            a50_backup::block_usb(&mirror, usb_token)
        })
    }

    /// Removes the mirrored copies first, so a concurrent import never copies
    /// the block back into the root, then the root block.
    fn lift(&self, dir: &RecordDir, usb_token: &str) -> std::io::Result<()> {
        self.mirrors().iter().try_for_each(|mirror| {
            match RecordDir::open(mirror, rustix::process::geteuid().as_raw()) {
                Ok(mirror) => a50_backup::unblock_mirror(&mirror, usb_token),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            }
        })?;
        a50_backup::unblock_usb(dir, usb_token)
    }

    /// Reloads unreadable blocks, then stores every retired or interrupted token.
    fn sync(&mut self, retired: &mut BTreeSet<String>, interrupted: &BTreeSet<String>) {
        let failing = self.failure(retired);
        if let BlockSource::Shared(safety) = &self.source {
            // Blocks found by the reread after each lock, including legacy ones.
            let found = safety.reread().blocked;
            self.persisted.extend(found.iter().cloned());
            retired.extend(found);
        }
        let Some(dir) = self.root() else {
            // Without a recovery directory no block survives a restart.
            self.unsaved = retired
                .iter()
                .chain(interrupted)
                .any(|token| token != ALL_USB);
            return;
        };
        let mut error = None;
        if retired.contains(ALL_USB) {
            let listed = a50_backup::blocked_usb(&dir).map_err(|cause| cause.to_string());
            let listed = match &self.source {
                BlockSource::Shared(safety) => listed.and_then(|tokens| {
                    safety
                        .settled_blocks(tokens, |_| {
                            a50_backup::blocked_usb(&dir).map_err(|_| SafetyFailure::Storage)
                        })
                        .map_err(|reason| format!("{reason:?}"))
                }),
                _ => listed,
            };
            match listed {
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
            match self.store(&dir, token) {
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
    /// With the shared root, the block is armed under the records lock of the
    /// process: until `disarm`, a PipeWire write, the meter or an import of
    /// another thread does not read it back as a quarantine (A1).
    fn arm(&self, usb_token: &str) -> bool {
        let Some(dir) = self.root() else { return false };
        let store = || self.store(&dir, usb_token);
        let stored = match &self.source {
            BlockSource::Shared(safety) => safety.arm(usb_token, store),
            _ => store(),
        };
        stored
            .inspect_err(|error| {
                eprintln!("Bloqueio USB do ASTRO não armado: {error}");
                // The root copy stays when only a mirror failed, and blocks.
                if let BlockSource::Shared(safety) = &self.source
                    && a50_backup::blocked_usb(&dir)
                        .is_ok_and(|blocked| blocked.contains(usb_token))
                {
                    safety.blocks.note(usb_token, BlockCause::NotArmed);
                }
            })
            .is_ok()
    }

    /// Ends the armed operation. The block is lifted only after a write that
    /// left the connection usable; a quarantined or interrupted connection keeps
    /// it, and from then on every scan reads it.
    fn disarm(&self, usb_token: &str, retired: &BTreeSet<String>, interrupted: &BTreeSet<String>) {
        let dir = self.root();
        let keep = usb_quarantined(retired, usb_token) || interrupted.contains(usb_token);
        let lift = || match &dir {
            Some(dir) => self.lift(dir, usb_token),
            None => Ok(()),
        };
        let lifted = match &self.source {
            BlockSource::Shared(safety) => safety.settle(
                usb_token,
                (!keep && dir.is_some()).then_some(&lift as &dyn Fn() -> std::io::Result<()>),
            ),
            _ if keep || dir.is_none() => Ok(()),
            _ => lift(),
        };
        if let Err(error) = lifted {
            // Stays blocked after a restart: conservative, never released.
            eprintln!("Bloqueio USB do ASTRO não removido: {error}");
            if let BlockSource::Shared(safety) = &self.source {
                safety.blocks.note(usb_token, BlockCause::NotRemoved);
            }
        }
    }

    /// Closes physical writes in the snapshot and names the failure.
    fn report(
        &self,
        retired: &BTreeSet<String>,
        arm_failed: bool,
        state: PhysicalSafety,
        mut snapshot: EqMemorySnapshot,
    ) -> EqMemorySnapshot {
        if arm_failed || self.failure(retired) {
            snapshot.writable = false;
            snapshot.savable = false;
            if snapshot.record_failure != Some(EqRecordFailure::Outcome) {
                snapshot.record_failure = Some(EqRecordFailure::UsbBlock);
            }
        }
        if let BlockSource::Shared(safety) = &self.source
            && safety.reread().save_blocked
        {
            snapshot.savable = false;
        }
        if state != PhysicalSafety::NotRequired && !state.permits_physical() {
            snapshot.writable = false;
            snapshot.savable = false;
        }
        snapshot.physical_safety = state;
        snapshot
    }
}

fn note_block(safety: Option<&HardwareSafety>, usb_token: &str, cause: BlockCause) {
    if let Some(safety) = safety {
        safety.blocks.note(usb_token, cause);
    }
}

/// Records the connected devices that were already blocked. Blocks of earlier
/// connections and roots that cannot be read name no connected device.
fn note_found(
    safety: Option<&HardwareSafety>,
    sessions: &[(Target, ReadSession)],
    retired: &BTreeSet<String>,
) {
    for (target, _) in sessions {
        if retired.contains(&target.usb_token) {
            note_block(safety, &target.usb_token, BlockCause::Found);
        }
    }
}

fn quarantine_after_exchange(
    safety: Option<&HardwareSafety>,
    retired: &mut BTreeSet<String>,
    usb_token: &str,
    operation: BlockedOperation,
    error: OperationError,
) {
    if !matches!(
        error,
        OperationError::NotAuthorized | OperationError::PermissionDenied | OperationError::Stale
    ) && retired.insert(usb_token.to_owned())
    {
        eprintln!("Conexão USB do ASTRO bloqueada após falha de comunicação: {error:?}");
        note_block(safety, usb_token, BlockCause::Failed(operation, error));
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
            quarantine_after_exchange(
                None,
                &mut retired,
                "original",
                BlockedOperation::Poll,
                error,
            );
            assert!(usb_quarantined(&retired, "original"));
            assert!(!usb_quarantined(&retired, "replacement"));
            retired.clear();
        }
        quarantine_after_exchange(
            None,
            &mut retired,
            "original",
            BlockedOperation::Poll,
            OperationError::Stale,
        );
        assert!(!usb_quarantined(&retired, "original"));
    }
}

#[cfg(test)]
mod block_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn set_mode(path: &std::path::Path, mode: u32) {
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
            PhysicalSafety::NotRequired,
            EqMemorySnapshot::unavailable(Availability::Available),
        );
        assert_eq!(snapshot.record_failure, Some(EqRecordFailure::UsbBlock));
        assert!(!snapshot.writable);
        // Armed while writable, the block survives a directory that turns read-only,
        // a failed persistence and an exit without any later retry.
        set_mode(&stored, 0o700);
        assert!(blocks.arm("1:2:3:4"));
        set_mode(&stored, 0o500);
        quarantine_after_exchange(
            None,
            &mut retired,
            "1:2:3:4",
            BlockedOperation::Poll,
            OperationError::Timeout,
        );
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
        a50_backup::block_usb(&a50_backup::test_dir(dir.path()), "1:2:3:4").unwrap();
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
            PhysicalSafety::NotRequired,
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
        quarantine_after_exchange(
            None,
            &mut retired,
            "1:2:3:4",
            BlockedOperation::Poll,
            OperationError::Timeout,
        );
        let interrupted = BTreeSet::from(["5:6:7:8".to_owned()]);
        blocks.sync(&mut retired, &interrupted);
        assert!(blocks.failure(&retired));
        assert!(usb_quarantined(&retired, "1:2:3:4"));
        let mut outcome = EqMemorySnapshot::unavailable(Availability::Available);
        outcome.record_failure = Some(EqRecordFailure::Outcome);
        // The unrecorded save outcome stays the reported failure.
        assert_eq!(
            blocks
                .report(&retired, false, PhysicalSafety::NotRequired, outcome)
                .record_failure,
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
mod shared_block_tests {
    use super::*;
    use crate::platform::linux::safety::{STABLE_IDENTIFIER, test_safety};
    use alloy_core::notification::LinkState;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn shared_blocks_are_mirrored_for_old_binaries_and_lifted_from_both() {
        let dir = tempfile::tempdir().unwrap();
        let safety = test_safety(dir.path(), ReleaseChannel::Development, "dev.identifier");
        assert_eq!(safety.prepare(), PhysicalSafety::Ready);
        let mut retired = BTreeSet::new();
        let blocks = UsbBlocks::shared(Some(&safety), &mut retired);
        assert!(!blocks.failure(&retired));
        let root = safety.root().unwrap();
        let mirrors = safety.mirrors();
        // The data directory of the process and the conventional one.
        assert_eq!(mirrors.len(), 2);
        assert!(
            mirrors
                .iter()
                .all(|mirror| mirror.ends_with(STABLE_IDENTIFIER))
        );
        let mirror = &mirrors[1];
        assert!(blocks.arm("1:2:3:4"));
        let opened = |dirs: &[PathBuf]| -> Vec<RecordDir> {
            dirs.iter().map(|dir| a50_backup::test_dir(dir)).collect()
        };
        for dir in opened(&mirrors).iter().chain([&*root]) {
            assert!(a50_backup::blocked_usb(dir).unwrap().contains("1:2:3:4"));
        }
        blocks.disarm("1:2:3:4", &retired, &BTreeSet::new());
        for dir in opened(&mirrors).iter().chain([&*root]) {
            assert!(a50_backup::blocked_usb(dir).unwrap().is_empty());
        }
        // A mirror that cannot be written refuses the physical write.
        let legacy = mirror.join(crate::platform::linux::safety::BLOCKED);
        std::fs::set_permissions(&legacy, std::fs::Permissions::from_mode(0o500)).unwrap();
        assert!(!blocks.arm("5:6:7:8"));
        // The copy in the root stays, so the reason is noted (REF-068).
        assert!(a50_backup::blocked_usb(&root).unwrap().contains("5:6:7:8"));
        let notes = safety.blocks.listen().unwrap();
        assert_eq!(
            notes.try_iter().map(|note| note.code).collect::<Vec<_>>(),
            ["not_armed"]
        );
        std::fs::set_permissions(&legacy, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn writes_stay_closed_before_the_root_is_ready_and_with_a_pending_save() {
        let dir = tempfile::tempdir().unwrap();
        let safety = test_safety(dir.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&safety), &mut retired);
        // Not prepared: every connection is quarantined and nothing is stored.
        assert!(usb_quarantined(&retired, "1:2:3:4") && blocks.failure(&retired));
        assert!(!blocks.arm("1:2:3:4"));
        let mut open = EqMemorySnapshot::unavailable(Availability::Available);
        open.writable = true;
        open.savable = true;
        let closed = blocks.report(&retired, false, PhysicalSafety::Preparing, open.clone());
        assert!(!closed.writable && !closed.savable);
        assert_eq!(closed.physical_safety, PhysicalSafety::Preparing);
        let busy = PhysicalSafety::InUse {
            owner: Some(ReleaseChannel::Development),
        };
        assert!(!blocks.report(&retired, false, busy, open.clone()).writable);

        safety.prepare();
        blocks.sync(&mut retired, &BTreeSet::new());
        assert!(!usb_quarantined(&retired, "1:2:3:4") && !blocks.failure(&retired));
        let root = safety
            .root_path()
            .join(crate::platform::linux::safety::RECOVERY);
        std::fs::write(
            root.join("11111111-aaaa.json"),
            br#"{"version":2,"operation":"save_values","state":"pending","createdAtMs":2000}"#,
        )
        .unwrap();
        safety.acquire("1:2:3:4").unwrap();
        let reported = blocks.report(&retired, false, PhysicalSafety::Ready, open);
        assert!(reported.writable && !reported.savable);
    }

    const TOKEN: &str = "1:2:3:4";

    fn target() -> Target {
        Target {
            path: NodePath {
                usb: "/invalid-usb".into(),
                hid: "/invalid-hid".into(),
                raw: "/nonexistent".into(),
                hid_token: "hid".into(),
            },
            usb_token: TOKEN.into(),
            hid_token: "hid".into(),
            context: Context {
                device: alloy_core::DeviceId::from_verified_key("bench").unwrap(),
                usb_generation: 1,
                hid_generation: 1,
            },
        }
    }

    fn pair(dir: &std::path::Path) -> (HardwareSafety, HardwareSafety) {
        let stable = test_safety(dir, ReleaseChannel::Stable, STABLE_IDENTIFIER);
        let dev = test_safety(
            dir,
            ReleaseChannel::Development,
            "com.alloyengine.desktop.dev",
        );
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        assert_eq!(dev.prepare(), PhysicalSafety::Ready);
        (stable, dev)
    }

    /// Review finding 1: the block was armed before `connect` took the lock.
    /// The own block came back as a quarantine, and a refused acquisition then
    /// lifted the block that the owning process had armed.
    #[test]
    fn a_native_write_takes_the_lock_before_arming_its_block() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let shared = Mutex::new(Published::for_tests());
        let control = ReadTargets::default();
        let mut retired = BTreeSet::new();
        let blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        let root = stable.root().unwrap();
        let link = Link {
            control: &control,
            shared: &shared,
            safety: Some(&stable),
        };
        let mut session = ReadSession::default();

        // The development process owns the device and armed its block.
        let owner = dev.acquire(TOKEN).unwrap();
        a50_backup::block_usb(&root, TOKEN).unwrap();
        assert_eq!(
            begin_native_write(&target(), &mut session, link, Gates::default(), &blocks),
            Err(ArmFailure::Refused)
        );
        assert_eq!(
            session.busy.map(|(_, owner)| owner),
            Some(Some(ReleaseChannel::Development))
        );
        // Refused before arming: the run loop never reaches `disarm`, so the
        // block of the owner stays.
        assert!(a50_backup::blocked_usb(&root).unwrap().contains(TOKEN));

        // The owner ends cleanly. With the device free, the lock and its reread
        // come first. The hidraw refuses without the read gate, nothing was armed
        // and this process is not quarantined by itself.
        a50_backup::unblock_usb(&root, TOKEN).unwrap();
        drop(owner);
        assert_eq!(
            begin_native_write(&target(), &mut session, link, Gates::default(), &blocks),
            Err(ArmFailure::Refused)
        );
        assert!(a50_backup::blocked_usb(&root).unwrap().is_empty());
        assert!(stable.reread().blocked.is_empty());
        assert!(stable.acquire(TOKEN).is_ok());
    }

    /// Second review, A1: an EQ write armed its block; a PipeWire write or the
    /// meter of the same process takes the lock meanwhile. After the clean end
    /// the next sync retires nothing and the root is empty.
    #[test]
    fn a_concurrent_pipewire_write_during_an_eq_write_quarantines_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        let _session = stable.acquire(TOKEN).unwrap();
        assert!(blocks.arm(TOKEN));
        let pipewire = stable.acquire(TOKEN);
        assert!(pipewire.is_ok(), "{:?}", pipewire.err());
        blocks.disarm(TOKEN, &retired, &BTreeSet::new());
        drop(pipewire);
        blocks.sync(&mut retired, &BTreeSet::new());
        assert!(!usb_quarantined(&retired, TOKEN));
        assert!(
            a50_backup::blocked_usb(&stable.root().unwrap())
                .unwrap()
                .is_empty()
        );
        assert!(stable.acquire(TOKEN).is_ok());
        drop(_session);
        assert!(dev.acquire(TOKEN).is_ok());
    }

    /// REF-068: the preventive block of the other channel belongs to a write in
    /// progress while that channel holds the device lock. Opening the application
    /// or using another device at that moment does not read it as a quarantine.
    #[test]
    fn the_armed_block_of_the_other_channel_is_not_read_as_a_quarantine() {
        const OTHER_DEVICE: &str = "5:6:7:8";
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let mut dev_retired = BTreeSet::new();
        let dev_blocks = UsbBlocks::shared(Some(&dev), &mut dev_retired);
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        let writing = dev.acquire(TOKEN).unwrap();
        assert!(dev_blocks.arm(TOKEN));

        // The Stable reads its keyboard, and a second one opens, during the write.
        drop(stable.acquire(OTHER_DEVICE).unwrap());
        blocks.sync(&mut retired, &BTreeSet::new());
        let opened = test_safety(dir.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        assert_eq!(opened.prepare(), PhysicalSafety::Ready);
        let mut opened_retired = BTreeSet::new();
        let _opened_blocks = UsbBlocks::shared(Some(&opened), &mut opened_retired);
        // The device itself stays refused while the other channel owns it.
        assert_eq!(
            stable.acquire(TOKEN).err(),
            Some(Refusal::InUse(Some(ReleaseChannel::Development)))
        );

        dev_blocks.disarm(TOKEN, &dev_retired, &BTreeSet::new());
        drop(writing);
        assert!(!usb_quarantined(&retired, TOKEN));
        assert!(!usb_quarantined(&opened_retired, TOKEN));
        assert!(stable.acquire(TOKEN).is_ok());
    }

    /// The same write cut by the end of its process, or without a clean end, still
    /// quarantines: nobody holds the device lock and the block is there.
    #[test]
    fn the_block_left_by_the_other_channel_is_a_quarantine_once_its_lock_is_free() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let mut dev_retired = BTreeSet::new();
        let dev_blocks = UsbBlocks::shared(Some(&dev), &mut dev_retired);
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        let writing = dev.acquire(TOKEN).unwrap();
        assert!(dev_blocks.arm(TOKEN));
        drop(stable.acquire("5:6:7:8").unwrap());
        drop(writing);
        assert_eq!(stable.acquire(TOKEN).err(), Some(Refusal::Quarantined));
        drop(stable.acquire("5:6:7:8").unwrap());
        blocks.sync(&mut retired, &BTreeSet::new());
        assert!(usb_quarantined(&retired, TOKEN));
    }

    /// The same flow with an inconclusive end keeps the block: the PipeWire
    /// write that follows is refused and the other channel finds it.
    #[test]
    fn a_kept_eq_block_still_quarantines_pipewire_and_the_other_channel() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        let session = stable.acquire(TOKEN).unwrap();
        assert!(blocks.arm(TOKEN));
        quarantine_after_exchange(
            None,
            &mut retired,
            TOKEN,
            BlockedOperation::Poll,
            OperationError::Timeout,
        );
        blocks.disarm(TOKEN, &retired, &BTreeSet::new());
        blocks.sync(&mut retired, &BTreeSet::new());
        assert_eq!(stable.acquire(TOKEN).err(), Some(Refusal::Quarantined));
        drop(session);
        assert_eq!(dev.acquire(TOKEN).err(), Some(Refusal::Quarantined));
    }

    /// The session closes at once after an inconclusive exchange, but the lock
    /// is kept until the resulting quarantine is durable in the shared root.
    #[test]
    fn the_lock_outlives_an_inconclusive_session_until_its_block_is_durable() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        let mut session = ReadSession {
            guard: Some(stable.acquire(TOKEN).unwrap()),
            ..ReadSession::default()
        };
        assert!(session.handle.is_none());
        let mut sessions = vec![(target(), std::mem::take(&mut session))];
        quarantine_after_exchange(
            None,
            &mut retired,
            TOKEN,
            BlockedOperation::Poll,
            OperationError::Timeout,
        );
        let stored = stable
            .root_path()
            .join(crate::platform::linux::safety::BLOCKED);
        std::fs::create_dir_all(&stored).unwrap();
        std::fs::set_permissions(&stored, std::fs::Permissions::from_mode(0o500)).unwrap();
        blocks.sync(&mut retired, &BTreeSet::new());
        release_idle(&mut sessions, &blocks, &retired);
        assert_eq!(
            dev.acquire(TOKEN).err(),
            Some(Refusal::InUse(Some(ReleaseChannel::Stable)))
        );

        std::fs::set_permissions(&stored, std::fs::Permissions::from_mode(0o700)).unwrap();
        blocks.sync(&mut retired, &BTreeSet::new());
        release_idle(&mut sessions, &blocks, &retired);
        assert!(sessions[0].1.guard.is_none());
        // Released only now, and the reread of the other process finds the block.
        assert_eq!(dev.acquire(TOKEN).err(), Some(Refusal::Quarantined));
    }

    /// "Tentar novamente" is an explicit action: it ends the backoff of a
    /// refused session at once instead of waiting up to 30 s.
    #[test]
    fn an_explicit_retry_ends_the_backoff_of_a_refused_session() {
        let control = ReadTargets::default();
        control.modify(|state| {
            state.targets = vec![target()];
            state.activity = AstroActivity::Home;
            true
        });
        let shared = Mutex::new(Published::for_tests());
        let link = Link {
            control: &control,
            shared: &shared,
            safety: None,
        };
        let mut retired = BTreeSet::new();
        let mut session = ReadSession {
            retry: Some(Instant::now() + Duration::from_secs(30)),
            backoff: Some(Duration::from_secs(30)),
            ..ReadSession::default()
        };
        // Waiting: no attempt while the backoff lasts.
        session.poll(
            &target(),
            ReadScope::Home,
            link,
            Gates::default(),
            &mut retired,
        );
        assert_eq!(session.backoff, Some(Duration::from_secs(30)));
        control.retry();
        session.poll(
            &target(),
            ReadScope::Home,
            link,
            Gates::default(),
            &mut retired,
        );
        // Attempted at once; the failed attempt starts a new, short backoff.
        assert_eq!(session.backoff, Some(Duration::from_secs(2)));
        assert!(session.retry.unwrap() < Instant::now() + Duration::from_secs(3));
    }

    #[test]
    fn the_wait_counts_from_the_usb_enumeration() {
        let at = Duration::from_secs;
        assert_eq!(settle_left(Some(at(100)), at(101)), SETTLE - at(1));
        // Connected long before the application opened: no wait.
        assert_eq!(settle_left(Some(at(100)), at(100) + SETTLE), Duration::ZERO);
        assert_eq!(settle_left(Some(at(100)), at(900)), Duration::ZERO);
        // Unknown, or ahead of the clock.
        assert_eq!(settle_left(None, at(900)), SETTLE);
        assert_eq!(settle_left(Some(at(901)), at(900)), SETTLE);
    }

    #[test]
    fn a_base_just_connected_is_neither_opened_nor_blocked() {
        let control = ReadTargets::default();
        control.modify(|state| {
            state.targets = vec![target()];
            state.activity = AstroActivity::Home;
            true
        });
        let shared = Mutex::new(Published::for_tests());
        let link = Link {
            control: &control,
            shared: &shared,
            safety: None,
        };
        let mut retired = BTreeSet::new();
        let ready = Instant::now() + Duration::from_secs(60);
        let mut session = ReadSession {
            settled_at: Some(ready),
            ..ReadSession::default()
        };
        let gates = Gates::READ_ONLY;
        let next = session.poll(&target(), ReadScope::Home, link, gates, &mut retired);
        assert_eq!(next, Some(ready));
        assert!(session.backoff.is_none(), "nenhuma tentativa");
        assert_eq!(
            session.connect(&target(), link, gates),
            Err(OperationError::NotAuthorized)
        );
        // An explicit retry does not skip the wait.
        control.retry();
        let next = session.poll(&target(), ReadScope::Home, link, gates, &mut retired);
        assert_eq!(next, Some(ready));
        assert!(session.backoff.is_none() && retired.is_empty());
        // Then the first attempt happens.
        session.settled_at = Some(Instant::now());
        session.poll(&target(), ReadScope::Home, link, gates, &mut retired);
        assert!(session.backoff.is_some());
    }

    /// A recognized base in the published inventory, and its target.
    fn connected() -> (Target, Published) {
        let mut supervisor = alloy_core::inventory::Supervisor::new("test".into());
        let devices = supervisor.reconcile(
            alloy_core::inventory::Scan {
                present: BTreeSet::from(["1-4".into()]),
                observed: vec![alloy_core::inventory::Observation {
                    key: "1-4".into(),
                    incarnation: Some("usb".into()),
                    hid_incarnation: Some("hid".into()),
                    model: alloy_core::DeviceModel::AstroA50Gen4PcXbox,
                    recognition: alloy_core::Recognition::Recognized,
                    access: alloy_core::TransportAccess::PermittedByMetadata,
                }],
            },
            &BTreeSet::new(),
            true,
        );
        let mut target = target();
        target.context = Context {
            device: devices[0].id.clone(),
            usb_generation: devices[0].generation,
            hid_generation: devices[0].hid_generation.unwrap(),
        };
        let mut published = Published::for_tests();
        published.replace(alloy_core::DiscoveryState::Available, devices);
        (target, published)
    }

    /// REF-064: the page tells the wait from a headset that did not answer.
    #[test]
    fn the_wait_is_published_until_the_first_reading_and_never_when_blocked() {
        let (target, published) = connected();
        let shared = Mutex::new(published);
        // The Home and the open page say the same.
        let connecting = || {
            let state = shared.lock().unwrap();
            let device = state.notice_view().devices[0].connecting;
            let page = state
                .astro_snapshot(&target.context.device, target.context.usb_generation)
                .unwrap();
            assert_eq!(page.connecting, device);
            assert_eq!(page.headset, alloy_core::astro::HeadsetState::Unknown);
            assert!(!page.sidetone_access.can_write);
            device
        };
        let control = ReadTargets::default();
        control.modify(|state| {
            state.targets = vec![target.clone()];
            state.activity = AstroActivity::Home;
            true
        });
        let link = Link {
            control: &control,
            shared: &shared,
            safety: None,
        };
        let gates = Gates::READ_ONLY;
        let mut session = ReadSession {
            settled_at: Some(Instant::now() + Duration::from_secs(60)),
            ..ReadSession::default()
        };
        assert!(!connecting(), "nada antes do worker");
        let mut blocked = BTreeSet::from([target.usb_token.clone()]);
        session.poll(&target, ReadScope::Home, link, gates, &mut blocked);
        assert!(!connecting(), "conexão bloqueada por segurança");
        let mut retired = BTreeSet::new();
        session.poll(&target, ReadScope::Home, link, gates, &mut retired);
        assert!(connecting());
        // The first attempt ends the wait, even when it fails.
        session.settled_at = Some(Instant::now());
        session.poll(&target, ReadScope::Home, link, gates, &mut retired);
        assert!(!connecting());
        // A base connected long before Alloy opened never waits.
        let mut session = ReadSession {
            settled_at: Some(Instant::now()),
            ..ReadSession::default()
        };
        session.poll(&target, ReadScope::Home, link, gates, &mut retired);
        assert!(!connecting());
    }

    /// REF-068: the Home inventory says which connection waits for a reconnection.
    /// Unreadable blocks close every connection, with the notice of the safety.
    #[test]
    fn a_blocked_connection_is_published_until_its_block_is_gone() {
        let (target, published) = connected();
        let shared = Mutex::new(published);
        let blocked = || {
            let state = shared.lock().unwrap();
            state.notice_view().devices[0].usb_blocked
        };
        let control = ReadTargets::default();
        let link = Link {
            control: &control,
            shared: &shared,
            safety: None,
        };
        let mut sessions = [(target.clone(), ReadSession::default())];
        let own = BTreeSet::from([target.usb_token.clone()]);
        let other = BTreeSet::from(["9:9:9:9".to_owned()]);
        let unreadable = BTreeSet::from([ALL_USB.to_owned(), target.usb_token.clone()]);
        for (mut retired, expected) in [
            (other.clone(), false),
            (own.clone(), true),
            (unreadable, false),
            (own, true),
            (other, false),
        ] {
            publish_blocks(&mut sessions, &shared, &retired);
            // The first pass has no earlier reading to publish again.
            let session = &mut sessions[0].1;
            session.poll(
                &target,
                ReadScope::Hidden,
                link,
                Gates::READ_ONLY,
                &mut retired,
            );
            assert_eq!(blocked(), expected, "{retired:?}");
        }
        // The exchange that fails is published before its block exists.
        let session = &mut sessions[0].1;
        session.publish(
            &target,
            &shared,
            Availability::CommunicationFailure,
            Instant::now(),
        );
        assert!(!blocked());
        publish_blocks(
            &mut sessions,
            &shared,
            &BTreeSet::from([target.usb_token.clone()]),
        );
        assert!(blocked());
    }

    /// REF-081: at login the reader can start before the shared root is ready. That
    /// is not a failure of the base, and the end of the preparation starts the reads.
    #[test]
    fn a_reader_started_before_the_root_reports_no_failure_and_wakes_when_it_ends() {
        let dir = tempfile::tempdir().unwrap();
        for (fails, monitoring) in [(false, true), (false, false), (true, true)] {
            let base = dir.path().join(format!("{fails}-{monitoring}"));
            std::fs::create_dir(&base).unwrap();
            let safety = test_safety(&base, ReleaseChannel::Stable, STABLE_IDENTIFIER);
            let safety = Arc::new(safety);
            safety.begin_preparation();
            let (target, published) = connected();
            let shared = Arc::new(Mutex::new(published));
            let state = || {
                let view = shared.lock().unwrap().notice_view();
                (view.headsets[0].link, view.devices[0].connecting)
            };
            let control = ReadTargets::default();
            control.modify(|input| {
                input.targets = vec![target.clone()];
                input.monitoring = monitoring;
                if !monitoring {
                    input.activity = AstroActivity::Home;
                }
                true
            });
            let worker = {
                let (control, shared, safety) = (control.clone(), shared.clone(), safety.clone());
                thread::spawn(move || run(&control, &shared, Gates::READ_ONLY, Some(safety)))
            };
            thread::sleep(Duration::from_millis(200));
            let before = state();
            if fails {
                let home = base.join("home");
                std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o777)).unwrap();
            }
            let prepared = safety.prepare();
            control.wake();
            // The base of the test has no enumeration time: its first state is the wait.
            let expected = if fails {
                (LinkState::Failing, false)
            } else {
                (LinkState::Unknown, true)
            };
            let limit = Instant::now() + Duration::from_secs(5);
            while state() != expected && Instant::now() < limit {
                thread::sleep(Duration::from_millis(5));
            }
            let after = state();
            control.modify(|input| {
                input.stop = true;
                true
            });
            worker.join().unwrap();
            assert_eq!(prepared == PhysicalSafety::Ready, !fails);
            assert_eq!(before, (LinkState::Unknown, false));
            assert_eq!(after, expected);
        }
    }

    /// Dev in use must not leave Stable "in use" when its window comes back,
    /// and the headset returns to the background reads without a user action.
    #[test]
    fn a_background_read_waits_for_the_other_channel_without_reporting_it() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let selected = Target {
            usb_token: TOKEN.into(),
            ..target()
        };
        let control = ReadTargets::default();
        control.modify(|state| {
            state.targets = vec![selected.clone()];
            state.monitoring = true;
            true
        });
        let shared = Mutex::new(Published::for_tests());
        let link = Link {
            control: &control,
            shared: &shared,
            safety: Some(&stable),
        };
        let mut retired = BTreeSet::new();
        let mut session = ReadSession::default();
        let held = dev.acquire(TOKEN).unwrap();
        let gates = Gates::default();
        let next = session.poll(&selected, ReadScope::Background, link, gates, &mut retired);
        assert!(next.unwrap() > Instant::now() + Duration::from_secs(20));
        assert!(session.busy.is_none() && session.retry.is_none() && session.guard.is_none());
        // An open view does not wait for the background: it finds the owner.
        control.set_activity(AstroActivity::Home);
        session.poll(&selected, ReadScope::Home, link, gates, &mut retired);
        assert!(session.busy.is_some());
        // Back to the background, the mark stays for the user until it is free.
        control.set_activity(AstroActivity::Hidden);
        session.background_retry = None;
        session.poll(&selected, ReadScope::Background, link, gates, &mut retired);
        assert!(session.busy.is_some());
        drop(held);
        session.background_retry = None;
        session.poll(&selected, ReadScope::Background, link, gates, &mut retired);
        assert!(session.busy.is_none());
        assert!(retired.is_empty());
    }

    fn noted(safety: &HardwareSafety) -> Vec<String> {
        let entries = safety.blocks.listen().unwrap();
        entries
            .try_iter()
            .map(|entry| entry.code.into_owned())
            .collect()
    }

    /// REF-068: the process that blocks says why, once. The next one, which only
    /// finds the block, says that. The block itself does not change.
    #[test]
    fn the_reason_of_a_block_is_noted_once_and_an_inherited_block_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, dev) = pair(dir.path());
        let none = BTreeSet::new();
        let sessions = [(target(), ReadSession::default())];
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&stable), &mut retired);
        note_found(Some(&stable), &sessions, &retired);
        quarantine_after_exchange(
            Some(&stable),
            &mut retired,
            TOKEN,
            BlockedOperation::Poll,
            OperationError::Timeout,
        );
        for _ in 0..3 {
            blocks.sync(&mut retired, &none);
            note_found(Some(&stable), &sessions, &retired);
        }
        assert_eq!(noted(&stable), ["poll_timeout"]);
        let root = stable
            .root_path()
            .join(crate::platform::linux::safety::BLOCKED);
        let files = std::fs::read_dir(root)
            .unwrap()
            .map(|file| file.unwrap().metadata().unwrap().len())
            .collect::<Vec<_>>();
        assert_eq!(files, [0]);

        assert_eq!(dev.prepare(), PhysicalSafety::Ready);
        let mut inherited = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&dev), &mut inherited);
        for _ in 0..3 {
            blocks.sync(&mut inherited, &none);
            note_found(Some(&dev), &sessions, &inherited);
        }
        assert_eq!(noted(&dev), ["already_blocked"]);
    }

    /// Reconnecting the base gives a new token: the old block is not reported, and
    /// neither is a root that is not ready yet.
    #[test]
    fn a_reconnected_base_and_an_unprepared_root_note_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let safety = test_safety(dir.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        let sessions = [(target(), ReadSession::default())];
        let mut retired = BTreeSet::new();
        let mut blocks = UsbBlocks::shared(Some(&safety), &mut retired);
        assert!(usb_quarantined(&retired, TOKEN));
        note_found(Some(&safety), &sessions, &retired);
        safety.prepare();
        a50_backup::block_usb(&safety.root().unwrap(), "1:2:3:3").unwrap();
        blocks.sync(&mut retired, &BTreeSet::new());
        assert!(usb_quarantined(&retired, "1:2:3:3"));
        note_found(Some(&safety), &sessions, &retired);
        assert!(noted(&safety).is_empty());
    }

    /// A refusal before anything is sent does not block, so it leaves no reason.
    #[test]
    fn a_refused_exchange_notes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (stable, _) = pair(dir.path());
        let mut retired = BTreeSet::new();
        for error in [
            OperationError::NotAuthorized,
            OperationError::PermissionDenied,
            OperationError::Stale,
        ] {
            quarantine_after_exchange(
                Some(&stable),
                &mut retired,
                TOKEN,
                BlockedOperation::Setting,
                error,
            );
        }
        assert!(retired.is_empty() && noted(&stable).is_empty());
    }

    #[test]
    fn a_retry_is_an_explicit_epoch() {
        let control = ReadTargets::default();
        let before = control.retry_epoch();
        control.retry();
        assert_ne!(control.retry_epoch(), before);
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;
    use alloy_core::DeviceId;
    use alloy_core::astro::settings_save::SettingsSaveState;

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
                settles: false,
                settings: false,
            });
            true
        });
        (control, target)
    }

    const READ: Request = Request::Equalizer(EqReport::ActiveSlot);

    #[test]
    fn the_equalizer_of_this_unit_keeps_status_and_battery_at_the_home_rhythm() {
        let target = target();
        let id = target.context.device.clone();
        let equalizer = |id, generation| AstroActivity::Equalizer { id, generation };
        assert_eq!(
            scope(&equalizer(id.clone(), 1), false, &target.context),
            ReadScope::Home
        );
        // Another unit or another USB generation is not this view.
        assert_eq!(
            scope(&equalizer(id, 2), false, &target.context),
            ReadScope::Hidden
        );
        assert_eq!(
            scope(
                &equalizer(DeviceId::from_verified_key("outro").unwrap(), 1),
                false,
                &target.context
            ),
            ReadScope::Hidden
        );
    }

    #[test]
    fn without_an_explicit_operation_every_modifying_report_is_refused() {
        use alloy_core::astro::NoiseGate;
        let target = target();
        let control = ReadTargets::default();
        let id = target.context.device.clone();
        // Opening, reconnection and passive polling: a visible device and no job.
        for activity in [
            AstroActivity::Home,
            AstroActivity::Device {
                id: id.clone(),
                generation: 1,
                controls: true,
            },
            AstroActivity::Equalizer { id, generation: 1 },
        ] {
            let polled = scope(&activity, false, &target.context) != ReadScope::Hidden;
            control.modify(|state| {
                state.targets = vec![target.clone()];
                state.activity = activity;
                true
            });
            for request in [
                Request::SetSidetone(1),
                Request::SetNoiseGate(NoiseGate::Home),
                Request::SetAlerts(35),
                Request::Equalizer(EqReport::Activate(2)),
                Request::Equalizer(EqReport::Save),
            ] {
                assert!(!control.authorizes(&target, Some(request)), "{request:?}");
            }
            // The passive reads of the scope stay allowed.
            assert_eq!(control.authorizes(&target, Some(Request::Status)), polled);
        }
    }

    /// REF-088: only the Controls page follows the buttons of the headset.
    #[test]
    fn the_balance_is_read_only_by_the_controls_page() {
        let target = target();
        for (controls, expected) in [(true, ReadScope::Controls), (false, ReadScope::Device)] {
            let page = AstroActivity::Device {
                id: target.context.device.clone(),
                generation: 1,
                controls,
            };
            assert_eq!(scope(&page, false, &target.context), expected);
        }
    }

    #[test]
    fn a_hidden_window_is_read_only_while_a_notification_needs_it() {
        let target = target();
        let control = ReadTargets::default();
        control.modify(|state| {
            state.targets = vec![target.clone()];
            true
        });
        assert!(!control.authorizes(&target, Some(Request::Status)));
        control.set_monitoring(true);
        assert_eq!(
            scope(&AstroActivity::Hidden, true, &target.context),
            ReadScope::Background
        );
        // An open view keeps its own scope.
        assert_eq!(
            scope(&AstroActivity::Home, true, &target.context),
            ReadScope::Home
        );
        assert!(control.authorizes(&target, Some(Request::Status)));
        assert!(control.authorizes(&target, Some(Request::Battery)));
        for request in [
            Request::SetSidetone(1),
            Request::SetAlerts(35),
            Request::Equalizer(EqReport::Activate(2)),
            READ,
        ] {
            assert!(!control.authorizes(&target, Some(request)), "{request:?}");
        }
        control.set_monitoring(false);
        assert!(!control.authorizes(&target, Some(Request::Status)));
    }

    #[test]
    fn leaving_the_view_before_sending_refuses_the_write_and_its_reads() {
        let (control, target) = running(EqReport::Activate(2));
        control.set_activity(AstroActivity::Home);
        assert!(!control.authorizes(&target, Some(Request::Equalizer(EqReport::Activate(2)))));
        assert!(!control.authorizes(&target, Some(READ)));
        assert!(!control.authorizes(&target, None));
    }

    #[test]
    fn a_preview_write_completes_after_leaving_the_view_or_stopping() {
        let report = EqReport::SetGains(2, [1; 5]);
        let (control, target) = running(report);
        control.modify(|state| {
            state.active_memory.as_mut().unwrap().settles = true;
            false
        });
        control.set_activity(AstroActivity::Home);
        control.modify(|state| {
            state.stop = true;
            false
        });
        assert!(control.authorizes(&target, Some(Request::Equalizer(report))));
        assert!(control.authorizes(&target, Some(READ)));
        // Only the report of the operation, never a save, and only on this connection.
        for other in [EqReport::SetGains(1, [1; 5]), EqReport::Save] {
            assert!(!control.authorizes(&target, Some(Request::Equalizer(other))));
        }
        control.clear();
        assert!(!control.authorizes(&target, Some(Request::Equalizer(report))));
        assert!(!control.authorizes(&target, Some(READ)));
    }

    #[test]
    fn reopening_the_view_queues_its_reading_after_the_one_that_is_stopping() {
        let (control, _) = running(EqReport::ActiveSlot);
        let (state, _) = &*control.0;
        assert!(
            state.lock().unwrap().memory_busy(),
            "uma operação por vez na mesma tela"
        );
        // The view closed, or its window was hidden, and opened again.
        state.lock().unwrap().cancel_edits();
        assert!(!state.lock().unwrap().memory_busy());
    }

    #[test]
    fn a_memory_reading_waits_for_the_base_to_start() {
        let target = target();
        let (response, answer) = sync_channel(1);
        let job = MemoryJob {
            context: target.context.clone(),
            epoch: 4,
            request: MemoryRequest::Read,
            response,
        };
        let mut input = Input {
            view_epoch: 4,
            ..Input::default()
        };
        let session = ReadSession {
            settled_at: Some(Instant::now() + Duration::from_secs(60)),
            ..ReadSession::default()
        };
        let mut sessions = vec![(target, session)];
        let blocked = BTreeSet::from([ALL_USB.to_owned()]);
        let job = hold_while_settling(&mut input, &sessions, &blocked, job).unwrap();
        let retired = BTreeSet::new();
        assert!(hold_while_settling(&mut input, &sessions, &retired, job).is_none());
        assert!(answer.try_recv().is_err(), "a leitura continua na fila");
        // Settled: the same job runs.
        sessions[0].1.settled_at = Some(Instant::now());
        let job = input.memory_job.take().unwrap();
        let job = hold_while_settling(&mut input, &sessions, &retired, job).unwrap();
        // The view closed meanwhile: answered, not queued again.
        sessions[0].1.settled_at = Some(Instant::now() + Duration::from_secs(60));
        input.view_epoch = 5;
        assert!(hold_while_settling(&mut input, &sessions, &retired, job).is_none());
        assert!(input.memory_job.is_none());
        assert_eq!(
            answer.try_recv().unwrap().availability,
            Availability::TemporarilyUnavailable
        );
    }

    #[test]
    fn leaving_the_view_or_exiting_ends_the_preview_before_any_other_work() {
        let target = target();
        let view = AstroActivity::Equalizer {
            id: target.context.device.clone(),
            generation: 1,
        };
        let ends = |work: Option<(Option<Job>, Option<MemoryJob>)>| {
            let (edit, memory) = work.expect("o worker continua");
            assert!(edit.is_none());
            memory.is_some_and(|job| {
                job.settles()
                    && matches!(
                        job.request,
                        MemoryRequest::Change {
                            intent: EqPhysicalIntent::EndPreview,
                            ..
                        }
                    )
            })
        };
        let mut input = Input {
            targets: vec![target.clone()],
            activity: view,
            view_epoch: 4,
            ..Input::default()
        };
        let mut session = ReadSession {
            preview_epoch: 4,
            ..ReadSession::default()
        };
        session.memory.assume_preview();
        let mut sessions = vec![(target.clone(), session)];
        assert!(
            !ends(take_work(&mut input, &sessions, Instant::now())),
            "a tela continua aberta"
        );
        // Another view, even if the Equalizer is already open again, with a
        // reading queued: the slot is returned first and the reading waits.
        input.cancel_edits();
        input.memory_job = Some(MemoryJob {
            context: target.context.clone(),
            epoch: input.view_epoch,
            request: MemoryRequest::Read,
            response: sync_channel(1).0,
        });
        assert!(ends(take_work(&mut input, &sessions, Instant::now())));
        assert!(input.memory_job.is_some());
        // The exit waits for the return, then stops.
        sessions[0].1.preview_epoch = input.view_epoch;
        input.stop = true;
        assert!(ends(take_work(&mut input, &sessions, Instant::now())));
        sessions[0].1.memory.interrupt_preview();
        assert!(
            take_work(&mut input, &sessions, Instant::now()).is_none(),
            "uma tentativa"
        );
        // A lost connection has nothing to write to.
        sessions[0].1.memory.assume_preview();
        input.targets.clear();
        assert!(take_work(&mut input, &sessions, Instant::now()).is_none());
    }

    fn pending(active: u8) -> PendingNative {
        PendingNative {
            setting: alloy_core::astro::equalizer::save_preflight::NativeSetting::Sidetone,
            active,
            saved: 0,
        }
    }

    /// A session whose sidetone was changed here to 30 % at `now`.
    fn changed(now: Instant) -> ReadSession {
        use alloy_core::astro::{NativeNoiseGate, NativePercent, NoiseGate};
        let mut session = ReadSession {
            savable: true,
            ..ReadSession::default()
        };
        let percent = |value| NativePercent {
            active: value,
            saved: value,
        };
        session.telemetry.sidetone = Some(percent(0));
        session.telemetry.noise_gate = Some(NativeNoiseGate {
            active: NoiseGate::Home,
            saved: NoiseGate::Home,
        });
        session.telemetry.alerts = Some(percent(40));
        session.review_settings(now);
        session.telemetry.sidetone = Some(NativePercent {
            active: 30,
            saved: 0,
        });
        session.saver.changed(pending(30), now);
        session
    }

    fn saves(work: Option<(Option<Job>, Option<MemoryJob>)>) -> Option<Vec<PendingNative>> {
        match work?.1?.request {
            MemoryRequest::SaveSettings { accepted } => Some(accepted),
            _ => None,
        }
    }

    #[test]
    fn the_settings_are_saved_after_the_wait_and_after_any_work_already_asked_for() {
        let target = target();
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut sessions = vec![(target.clone(), changed(start))];
        // No view is needed: the wait goes on in another page or hidden.
        let mut input = Input {
            targets: vec![target.clone()],
            ..Input::default()
        };
        assert_eq!(saves(take_work(&mut input, &sessions, after(4))), None);
        let due = Some(vec![pending(30)]);
        assert_eq!(saves(take_work(&mut input, &sessions, after(5))), due);
        // An edit of a slot queued during the wait goes first.
        input.memory_job = Some(MemoryJob {
            context: target.context.clone(),
            epoch: 0,
            request: MemoryRequest::Read,
            response: sync_channel(1).0,
        });
        let (_, first) = take_work(&mut input, &sessions, after(6)).unwrap();
        assert!(matches!(first.unwrap().request, MemoryRequest::Read));
        // It left the slot pending, so nothing is due anymore.
        let saver = &mut sessions[0].1.saver;
        saver.observe_slots(Some(vec![1]), None, after(6));
        assert_eq!(saves(take_work(&mut input, &sessions, after(60))), None);
        let saver = &mut sessions[0].1.saver;
        saver.observe_slots(Some(Vec::new()), None, after(60));
        assert_eq!(saves(take_work(&mut input, &sessions, after(64))), None);
        assert_eq!(saves(take_work(&mut input, &sessions, after(65))), due);
        // Neither the exit nor a lost connection saves.
        input.stop = true;
        assert!(take_work(&mut input, &sessions, after(66)).is_none());
        input.stop = false;
        input.targets.clear();
        assert_eq!(saves(take_work(&mut input, &sessions, after(66))), None);
    }

    /// Every publication reviews the telemetry again, which may be older than the
    /// attempt while no view reads the settings.
    fn save_state(session: &mut ReadSession, now: Instant) -> Option<SettingsSaveState> {
        session.review_settings(now);
        session.saver.view().map(|save| save.state)
    }

    #[test]
    fn a_headset_found_off_by_the_save_reports_the_lost_change_when_it_returns() {
        let now = Instant::now();
        let mut session = changed(now);
        let (gate, alerts) = (session.telemetry.noise_gate, session.telemetry.alerts);
        session.start_settings_save();
        session.memory.assume_attempt(SettingsAttempt::Unreachable);
        session.finish_settings_save(now);
        assert_eq!(save_state(&mut session, now), None);
        session.telemetry.sidetone = Some(alloy_core::astro::NativePercent {
            active: 0,
            saved: 0,
        });
        session.telemetry.noise_gate = gate;
        session.telemetry.alerts = alerts;
        assert_eq!(
            save_state(&mut session, now),
            Some(SettingsSaveState::Reverted)
        );
        assert_eq!(session.saver.view().unwrap().settings[0].active, 30);
    }

    #[test]
    fn a_headset_that_returns_with_the_change_pending_is_saved_after_a_new_wait() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut session = changed(start);
        let telemetry = &mut session.telemetry;
        let sidetone = telemetry.sidetone.take();
        let (gate, alerts) = (telemetry.noise_gate.take(), telemetry.alerts.take());
        assert_eq!(save_state(&mut session, after(4)), None);
        let mut sessions = vec![(target(), session)];
        let mut input = Input {
            targets: vec![target()],
            ..Input::default()
        };
        assert_eq!(saves(take_work(&mut input, &sessions, after(16))), None);
        let session = &mut sessions[0].1;
        session.telemetry.sidetone = sidetone;
        session.telemetry.noise_gate = gate;
        session.telemetry.alerts = alerts;
        let waiting = Some(SettingsSaveState::Waiting);
        assert_eq!(save_state(session, after(20)), waiting);
        assert_eq!(saves(take_work(&mut input, &sessions, after(24))), None);
        assert_eq!(
            saves(take_work(&mut input, &sessions, after(25))),
            Some(vec![pending(30)])
        );
    }

    #[test]
    fn the_result_of_an_earlier_save_is_not_the_one_of_this_attempt() {
        let now = Instant::now();
        let mut session = changed(now);
        session.memory.assume_attempt(SettingsAttempt::Saved);
        session.start_settings_save();
        // The attempt stops before reaching the memory.
        session.finish_settings_save(now);
        assert_eq!(
            save_state(&mut session, now),
            Some(SettingsSaveState::Failed)
        );
    }

    #[test]
    fn a_firmware_refused_by_the_save_is_not_tried_again_over_old_telemetry() {
        use alloy_core::{ValueFreshness, astro::FirmwareReading};
        let firmware = |version: &str| {
            Some(FirmwareReading {
                version: version.into(),
                freshness: ValueFreshness::Current,
            })
        };
        let now = Instant::now();
        let mut session = changed(now);
        session.telemetry.base_firmware = firmware("40372.43");
        session.telemetry.headset_firmware = firmware("39964.43");
        session.start_settings_save();
        session
            .memory
            .assume_attempt(SettingsAttempt::FirmwareUnvalidated);
        session.finish_settings_save(now);
        let refused = Some(SettingsSaveState::FirmwareUnvalidated);
        assert_eq!(save_state(&mut session, now), refused);
        assert!(!session.saver.due(now + Duration::from_secs(60)));
        session.telemetry.base_firmware = firmware("40372.43");
        session.telemetry.headset_firmware = firmware("39964.43");
        assert_eq!(
            save_state(&mut session, now),
            Some(SettingsSaveState::Waiting)
        );
    }

    #[test]
    fn a_base_still_starting_is_neither_tried_nor_reported_as_a_failed_save() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut session = changed(start);
        session.settled_at = Some(after(20));
        let mut sessions = vec![(target(), session)];
        let mut input = Input {
            targets: vec![target()],
            ..Input::default()
        };
        // Neither the end of the wait nor the button starts an attempt.
        for seconds in [5, 19] {
            input.settings_request = Some((target().context, vec![pending(30)]));
            assert_eq!(
                saves(take_work(&mut input, &sessions, after(seconds))),
                None
            );
            // Nothing stays queued, where it would hold the reading of the memory.
            assert!(input.memory_job.is_none() && input.settings_request.is_none());
        }
        let state = save_state(&mut sessions[0].1, after(19));
        assert_eq!(state, Some(SettingsSaveState::Waiting));
        // The first reading of the settings comes after it, then the save.
        let due = Some(vec![pending(30)]);
        assert_eq!(saves(take_work(&mut input, &sessions, after(20))), due);

        // A connection just made has no reading, so it has nothing to say or save.
        let mut fresh = ReadSession {
            savable: true,
            settled_at: Some(after(20)),
            ..ReadSession::default()
        };
        assert_eq!(save_state(&mut fresh, after(6)), None);
        assert_eq!(fresh.saver.next(), None);
    }

    #[test]
    fn a_save_asked_for_by_the_user_needs_the_same_list_and_connection() {
        let target = target();
        let start = Instant::now();
        let sessions = vec![(target.clone(), changed(start))];
        let mut input = Input {
            targets: vec![target.clone()],
            ..Input::default()
        };
        let mut other = target.context.clone();
        other.usb_generation = 2;
        for (context, value, saved) in [
            (target.context.clone(), 30, true),
            (target.context.clone(), 31, false),
            (other, 30, false),
        ] {
            input.settings_request = Some((context, vec![pending(value)]));
            let work = saves(take_work(&mut input, &sessions, start));
            assert_eq!(work.is_some(), saved);
            assert!(input.settings_request.is_none(), "um pedido, uma tentativa");
        }
    }

    #[test]
    fn a_save_of_the_settings_needs_no_view_and_sends_nothing_else() {
        let save = Request::Equalizer(EqReport::Save);
        let start = || {
            let (control, target) = running(EqReport::Save);
            control.modify(|state| {
                state.active_memory.as_mut().unwrap().settings = true;
                false
            });
            control.set_activity(AstroActivity::Hidden);
            (control, target)
        };
        let stop = |control: &ReadTargets| {
            control.modify(|state| {
                state.stop = true;
                false
            });
        };
        let (control, target) = start();
        assert!(control.authorizes(&target, Some(READ)));
        for other in [
            Request::Equalizer(EqReport::SetGains(1, [1; 5])),
            Request::Equalizer(EqReport::Activate(2)),
            Request::SetSidetone(1),
        ] {
            assert!(!control.authorizes(&target, Some(other)), "{other:?}");
        }
        // An exit before SAVE_VALUES leaves cancels it.
        stop(&control);
        assert!(!control.authorizes(&target, Some(READ)));
        assert!(!control.authorizes(&target, Some(save)));
        // After it left, only the readings that confirm it complete.
        let (control, target) = start();
        assert!(control.authorizes(&target, Some(save)));
        stop(&control);
        assert!(control.authorizes(&target, Some(READ)));
        control.clear();
        assert!(!control.authorizes(&target, Some(READ)));
        assert!(!control.authorizes(&target, Some(save)));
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

#[cfg(test)]
mod memory_lifecycle_tests {
    use alloy_core::astro::HeadsetState;

    use super::ReadSession;

    #[test]
    fn an_unreachable_headset_ends_the_authority_of_the_memory_reading() {
        for (headset, kept) in [
            (HeadsetState::On, true),
            (HeadsetState::Docked, true),
            (HeadsetState::Off, false),
            // `Telemetry::invalidate` after a loss of communication.
            (HeadsetState::Unknown, false),
        ] {
            let mut session = ReadSession::default();
            session.memory.assume_validated_reading();
            session.telemetry.headset = headset;
            session.track_headset();
            assert_eq!(session.memory.holds_write_authority(), kept, "{headset:?}");
        }
    }
}

#[cfg(test)]
mod firmware_lock_tests {
    use alloy_core::{ValueFreshness, astro::FirmwareReading};

    use super::{Telemetry, native_firmware_permits};

    fn reading(version: &str, freshness: ValueFreshness) -> Option<FirmwareReading> {
        Some(FirmwareReading {
            version: version.into(),
            freshness,
        })
    }

    #[test]
    fn a_native_write_reads_the_firmware_again_and_sends_only_queries_first() {
        use super::firmware_at_write;
        use alloy_core::astro::{
            HeadsetState,
            protocol::{Reply, Request},
        };
        use alloy_core::operations::OperationError;
        use std::cell::RefCell;

        let run = |locked, headset, firmware: [(u32, u8); 2]| {
            let sent = RefCell::new(Vec::new());
            let result = firmware_at_write(locked, |request| {
                sent.borrow_mut().push(request);
                Ok(match request {
                    Request::Status => Reply::Status(headset),
                    Request::BaseMajor => Reply::FirmwareMajor(firmware[0].0),
                    Request::BaseMinor => Reply::FirmwareMinor(firmware[0].1),
                    Request::HeadsetMajor => Reply::FirmwareMajor(firmware[1].0),
                    Request::HeadsetMinor => Reply::FirmwareMinor(firmware[1].1),
                    _ => unreachable!("somente consultas antes da escrita"),
                })
            });
            let sent = sent.into_inner();
            assert!(sent.iter().all(|request| !request.modifies()));
            (result, sent.len())
        };
        let validated = [(40372, 43), (39964, 43)];
        // The cached telemetry is not consulted: the pair is read at write time.
        assert_eq!(run(true, HeadsetState::On, validated), (Ok(()), 5));
        // Another headset on the same base.
        assert_eq!(
            run(true, HeadsetState::On, [(40372, 43), (39964, 44)]),
            (Err(OperationError::NotAuthorized), 5)
        );
        // An unreachable headset: refused after the status alone.
        assert_eq!(
            run(true, HeadsetState::Off, validated),
            (Err(OperationError::NotAuthorized), 1)
        );
        // Development keeps its opt-in rule and sends nothing extra.
        assert_eq!(run(false, HeadsetState::On, [(1, 1), (1, 1)]), (Ok(()), 0));
    }

    #[test]
    fn stable_native_writes_need_the_validated_and_current_firmware() {
        use ValueFreshness::{Current, Stale};
        let telemetry = |base, headset| Telemetry {
            base_firmware: base,
            headset_firmware: headset,
            ..Telemetry::default()
        };
        let validated = telemetry(reading("40372.43", Stale), reading("39964.43", Current));
        assert!(native_firmware_permits(true, &validated));
        for refused in [
            telemetry(reading("40372.43", Current), reading("39964.44", Current)),
            telemetry(reading("40372.42", Current), reading("39964.43", Current)),
            telemetry(reading("40372.43", Current), reading("39964.43", Stale)),
            telemetry(None, reading("39964.43", Current)),
            telemetry(reading("40372.43", Current), None),
        ] {
            assert!(!native_firmware_permits(true, &refused));
            // Development keeps the opt-in rule without a firmware condition.
            assert!(native_firmware_permits(false, &refused));
        }
    }
}
