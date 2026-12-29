//! Backend authority for ASTRO system audio, independent of renderer lifetime.

mod slot_quiet;
pub(crate) use slot_quiet::QuietGame;

use std::{
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::platform::linux::audio::{
    write_props::Effect,
    writer::{AudioPair, AudioTarget, Sender},
};
use alloy_core::{
    AudioRole, Availability, CONTRACT_VERSION, DeviceId, InventorySource,
    astro::{
        AstroActivity, AstroAudioRoute, AstroIntent, AstroOperation, AstroOutcome,
        audio::{
            BalanceSession, COALESCE_INTERVAL, PairOutcome, PairRoute, RouteReading, WriteError,
            apply_pair, mix_gains, peak, resize_channels,
        },
        live_balance,
    },
};

use super::{BALANCED, Published};

const WRITER_DEADLINE: Duration = Duration::from_millis(500);
/// Between attempts to give back what a crash left low, while the headset is not released
/// to this process. Doubles up to the limit.
const RECOVERY_INTERVAL: Duration = Duration::from_secs(1);
const RECOVERY_LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct AudioGates {
    game_gain: bool,
    chat_gain: bool,
    microphone_gain: bool,
    microphone_mute: bool,
    balance: bool,
    validation: bool,
}

impl AudioGates {
    // Published capabilities must be explicitly released after the isolated
    // bench and an authorized test of the integrated application.
    pub(super) const RELEASED: Self = Self {
        game_gain: true,
        chat_gain: true,
        microphone_gain: true,
        microphone_mute: true,
        balance: true,
        validation: false,
    };

    pub(super) fn for_process() -> Self {
        use crate::capabilities::Grant;
        match &crate::capabilities::process().audio {
            Grant::Denied => Self::default(),
            Grant::Profile => Self::RELEASED,
            Grant::Environment(mode) => Self::select_mode(Some(mode)),
        }
    }

    fn select_mode(mode: Option<&str>) -> Self {
        match mode {
            Some("enabled") => Self::RELEASED,
            Some("validation") => Self {
                validation: true,
                ..Self::RELEASED
            },
            _ => Self::default(),
        }
    }

    fn permits_trial_intent(self, intent: &AstroIntent) -> bool {
        !self.validation
            || match intent {
                AstroIntent::RouteGain { percent, .. } => matches!(percent, 99 | 100),
                AstroIntent::MicMute { .. } => true,
                AstroIntent::Balance { position, .. } => matches!(position, -1..=1),
                _ => false,
            }
    }

    fn allows(self, control: Control) -> bool {
        match control {
            Control::Gain(AudioRole::GamePlayback) => self.game_gain,
            Control::Gain(AudioRole::ChatPlayback) => self.chat_gain,
            Control::Gain(AudioRole::Microphone) => self.microphone_gain,
            Control::MicMute => self.microphone_mute,
            Control::Balance => self.balance && self.game_gain && self.chat_gain,
        }
    }

    pub(super) fn can_balance(self) -> bool {
        self.allows(Control::Balance)
    }

    pub(super) fn can_mute(self, route: &AstroAudioRoute) -> bool {
        route.role == AudioRole::Microphone
            && route.mute_access.availability == Availability::Available
            && route.channels.is_some()
            && route.muted.is_some()
            && self.allows(Control::MicMute)
    }

    pub(super) fn can_write_route(self, route: &AstroAudioRoute) -> bool {
        route.access.availability == Availability::Available
            && route.channels.is_some()
            && route.muted.is_some()
            && self.allows(Control::Gain(route.role))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Gain(AudioRole),
    MicMute,
    Balance,
}

impl Control {
    fn of(intent: &AstroIntent) -> Option<Self> {
        match intent {
            AstroIntent::RouteGain { role, percent, .. } if *percent <= 100 => {
                Some(Self::Gain(*role))
            }
            AstroIntent::MicMute { .. } => Some(Self::MicMute),
            AstroIntent::Balance { position, .. } if (-100..=100).contains(position) => {
                Some(Self::Balance)
            }
            _ => None,
        }
    }

    fn continuous(self) -> bool {
        self != Self::MicMute
    }
}

/// A request of Alloy itself, which no page waits for: the balance of the computer goes
/// back to neutral, wherever the headset is by the time it runs (REF-088).
const NO_OPERATION: u32 = 0;

struct Job {
    control: Control,
    request: AstroOperation,
    audio_epoch: u64,
    view_epoch: u64,
    response: SyncSender<AstroOutcome>,
}

#[derive(Default)]
struct Queue {
    activity: AstroActivity,
    view_epoch: u64,
    stop: bool,
    /// Outputs left low by a crash were seen.
    recover: bool,
    /// The buttons of the headset overtook the balance of the computer (REF-088).
    recenter: bool,
    /// A slot switch is about to be sent (REF-090).
    quiet: Option<slot_quiet::Request>,
    jobs: Vec<Job>,
}

impl Queue {
    fn accepts(&self, operation: &AstroOperation) -> bool {
        !self.stop
            && matches!(&self.activity, AstroActivity::Device {id, generation, controls: true}
            if id == &operation.id && *generation == operation.generation)
    }

    fn invalidate(&mut self) {
        self.view_epoch = self.view_epoch.wrapping_add(1);
        for queued in self.jobs.drain(..) {
            let _ = queued.response.send(AstroOutcome::Rejected);
        }
    }

    fn replace(&mut self, job: Job) {
        if let Some(index) = self.jobs.iter().position(|old| old.control == job.control) {
            let displaced = self.jobs.remove(index);
            let _ = displaced.response.send(AstroOutcome::Rejected);
        }
        self.jobs.push(job);
    }
}

pub(crate) struct AudioControl {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    worker: Option<JoinHandle<()>>,
    gates: AudioGates,
}

impl AudioControl {
    pub(super) fn start(
        gates: AudioGates,
        writer: Sender,
        published: Arc<Mutex<Published>>,
    ) -> Option<Self> {
        if gates == AudioGates::default() {
            return None;
        }
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        {
            let mut state = published.lock().unwrap();
            queue.0.lock().unwrap().recover = state.awaits_recovery();
            let queue = queue.clone();
            let center = queue.clone();
            let quiet = queue.clone();
            state.recovery = Some(Box::new(move || {
                queue.0.lock().unwrap().recover = true;
                queue.1.notify_one();
            }));
            state.recenter = Some(Box::new(move || {
                center.0.lock().unwrap().recenter = true;
                center.1.notify_one();
            }));
            state.quiet = Some(Box::new(move |id, generation| {
                let mut queue = quiet.0.lock().unwrap();
                if queue.stop {
                    return None;
                }
                let (request, handle) = slot_quiet::request(id.clone(), generation);
                queue.quiet = Some(request);
                quiet.1.notify_one();
                Some(handle)
            }));
        }
        let input = queue.clone();
        let worker = thread::Builder::new()
            .name("alloy-astro-audio".into())
            .spawn(move || run(&input, &published, &writer))
            .ok()?;
        Some(Self {
            queue,
            worker: Some(worker),
            gates,
        })
    }

    pub(super) fn set_activity(&self, activity: AstroActivity) {
        let (queue, wake) = &*self.queue;
        let mut queue = queue.lock().unwrap();
        if queue.activity != activity {
            queue.activity = activity;
            queue.invalidate();
            queue.recenter = true;
            wake.notify_one();
        }
    }

    pub(super) fn submit(
        &self,
        request: &AstroOperation,
        state: &Published,
    ) -> Option<Receiver<AstroOutcome>> {
        let control = Control::of(&request.intent)?;
        if !self.gates.allows(control)
            || state.snapshot.source != InventorySource::System
            || request.contract_version != CONTRACT_VERSION
            || request.operation_id == 0
        {
            return None;
        }
        let (response, result) = sync_channel(1);
        let prepared = prepare(state, request, true);
        if prepared.is_none() || request.revision != state.astro_revision {
            let _ = response.send(AstroOutcome::Conflict);
            return Some(result);
        }
        let (queue, wake) = &*self.queue;
        let mut queue = queue.lock().unwrap();
        if !queue.accepts(request) {
            let _ = response.send(AstroOutcome::Rejected);
            return Some(result);
        }
        let view_epoch = queue.view_epoch;
        queue.replace(Job {
            request: request.clone(),
            control,
            audio_epoch: state.audio_epoch,
            view_epoch,
            response,
        });
        wake.notify_one();
        Some(result)
    }
}

impl Drop for AudioControl {
    fn drop(&mut self) {
        let (queue, wake) = &*self.queue;
        {
            let mut queue = queue.lock().unwrap();
            queue.stop = true;
            queue.quiet = None;
            queue.invalidate();
            wake.notify_one();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(input: &Arc<(Mutex<Queue>, Condvar)>, published: &Mutex<Published>, writer: &Sender) {
    let (queue, wake) = &**input;
    let mut last_started = None;
    let write = |target, gains| {
        let deadline = Instant::now() + WRITER_DEADLINE;
        writer.set(target, Effect::Gains(gains), deadline, || true)
    };
    let recover = || {
        return_volumes(published, Return::Recovered, write);
        published.lock().unwrap().awaits_recovery()
    };
    // Next attempt and the wait after it, while the headset is refused.
    let mut retry: Option<(Instant, Duration)> = None;
    loop {
        let job = {
            let mut state = queue.lock().unwrap();
            loop {
                if state.stop {
                    drop(state);
                    return_volumes(published, Return::Closing, write);
                    published.lock().unwrap().volume_returns.close();
                    return;
                }
                if let Some(request) = state.quiet.take() {
                    drop(state);
                    slot_quiet::run(published, &request, write, || queue.lock().unwrap().stop);
                    state = queue.lock().unwrap();
                    continue;
                }
                let due = retry.filter(|(at, _)| *at <= Instant::now());
                if std::mem::take(&mut state.recover) || due.is_some() {
                    drop(state);
                    let wait = due.map_or(RECOVERY_INTERVAL, |(_, wait)| wait);
                    retry =
                        recover().then(|| (Instant::now() + wait, (wait * 2).min(RECOVERY_LIMIT)));
                    state = queue.lock().unwrap();
                    continue;
                }
                if std::mem::take(&mut state.recenter) {
                    drop(state);
                    recenter(published, queue);
                    state = queue.lock().unwrap();
                    continue;
                }
                if let Some(job) = state.jobs.first() {
                    if job.control.continuous()
                        && let Some(previous) = last_started
                    {
                        let next: Instant = previous + COALESCE_INTERVAL;
                        let delay = next.saturating_duration_since(Instant::now());
                        if !delay.is_zero() {
                            state = wake.wait_timeout(state, delay).unwrap().0;
                            continue;
                        }
                    }
                    break state.jobs.remove(0);
                }
                state = match retry {
                    Some((at, _)) => {
                        let wait = at.saturating_duration_since(Instant::now());
                        wake.wait_timeout(state, wait).unwrap().0
                    }
                    None => wake.wait(state).unwrap(),
                };
            }
        };
        // A gesture would adopt the low volume as its reference. After a return, the
        // epoch below refuses it, and the page shows the volume that came back.
        if retry.is_some() && !recover() {
            retry = None;
        }
        let (plan, original_audio, guard) = {
            let mut state = published.lock().unwrap();
            let admission = queue.lock().unwrap();
            if state.audio_epoch != job.audio_epoch {
                let _ = job.response.send(AstroOutcome::Conflict);
                continue;
            }
            if !admission.accepts(&job.request) || admission.view_epoch != job.view_epoch {
                let _ = job.response.send(AstroOutcome::Rejected);
                continue;
            }
            // The device lock covers the whole write, up to the confirming reread.
            // The target is validated again only after the lock and the reread.
            let Ok(guard) = state.acquire_physical(&job.request.id, job.request.generation) else {
                let _ = job.response.send(AstroOutcome::Rejected);
                continue;
            };
            let Some(plan) = prepare(&state, &job.request, false) else {
                let _ = job.response.send(AstroOutcome::Conflict);
                continue;
            };
            state.audio_operation = Some(job.request.operation_id);
            if let Plan::Pair {
                references,
                position,
                ..
            } = &plan
                && let Some(targets) = mix_gains(&references[0], &references[1], *position)
                && let Some(balance) = state.balance_mut(&job.request.id, job.request.generation)
            {
                balance.send(references, &targets);
                state.save_volume_returns();
            }
            (plan, state.audio.clone(), guard)
        };
        let now = Instant::now();
        if job.control.continuous() {
            last_started = Some(now);
        }
        let permission = input.clone();
        let request = job.request.clone();
        let view_epoch = job.view_epoch;
        let permit: Permit = Arc::new(move || {
            let queue = permission.0.lock().unwrap();
            queue.view_epoch == view_epoch && queue.accepts(&request)
        });
        let result = plan.execute(published, writer, permit, now);
        let mut state = published.lock().unwrap();
        state.audio_operation = None;
        let outcome = finish(&job.request, &mut state, &original_audio, result);
        drop(guard);
        let _ = job.response.send(outcome);
    }
}

/// Queues the return of the balance of the computer to neutral and of the volumes to what
/// the user chose. A request of the page still waiting is newer and stays.
fn recenter(published: &Mutex<Published>, queue: &Mutex<Queue>) {
    let state = published.lock().unwrap();
    let mut queue = queue.lock().unwrap();
    let AstroActivity::Device { id, generation, .. } = queue.activity.clone() else {
        return;
    };
    if !state
        .balance_for(&id, generation)
        .is_some_and(|balance| balance.overtaken)
    {
        return;
    }
    let route =
        |role| audio_target(&state, &id, generation, role).map(|target| target.observed.instance);
    let (Some(game_instance), Some(chat_instance)) = (
        route(AudioRole::GamePlayback),
        route(AudioRole::ChatPlayback),
    ) else {
        return;
    };
    let request = AstroOperation {
        contract_version: CONTRACT_VERSION,
        id,
        generation,
        hid_generation: None,
        revision: state.astro_revision,
        operation_id: NO_OPERATION,
        intent: AstroIntent::Balance {
            game_instance,
            chat_instance,
            position: 0,
        },
    };
    if !queue.accepts(&request) || queue.jobs.iter().any(|job| job.control == Control::Balance) {
        return;
    }
    let view_epoch = queue.view_epoch;
    queue.replace(Job {
        control: Control::Balance,
        request,
        audio_epoch: state.audio_epoch,
        view_epoch,
        response: sync_channel(1).0,
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Return {
    /// Every output lowered by the balance.
    Closing,
    /// Only those lowered by an Alloy that ended without closing.
    Recovered,
}

impl Published {
    pub(crate) fn awaits_recovery(&self) -> bool {
        self.balances.iter().any(|(_, _, balance)| {
            balance.recovered
                && BALANCED
                    .iter()
                    .any(|(route, _)| balance.owed(*route).is_some())
        })
    }
}

/// Gives each output lowered by the balance its volume back, once: when Alloy closes or,
/// if it ended without closing, when it opens again.
/// These are system volumes, never the headset. The writer refuses an output that
/// changed after this reading, so a volume chosen elsewhere is never replaced.
fn return_volumes(
    published: &Mutex<Published>,
    why: Return,
    mut write: impl FnMut(AudioTarget, Vec<f64>) -> Result<RouteReading, WriteError>,
) {
    let mut state = published.lock().unwrap();
    let devices: Vec<_> = state
        .balances
        .iter()
        .filter(|(_, _, balance)| {
            (why == Return::Closing || balance.recovered)
                && BALANCED
                    .iter()
                    .any(|(route, _)| balance.owed(*route).is_some())
        })
        .map(|(id, generation, _)| (id.clone(), *generation))
        .collect();
    for (id, generation) in devices {
        // Without the device lock, as when another Alloy holds it, nothing is written.
        let guard = match why {
            Return::Closing => state.acquire_physical(&id, generation).ok(),
            Return::Recovered => state.hold_physical(&id, generation).ok(),
        };
        let Some(guard) = guard else {
            if why == Return::Closing {
                eprintln!(
                    "Volumes do balanço não devolvidos: o headset não está liberado para esta instância."
                );
            }
            continue;
        };
        if let Some(balance) = state.balance_mut(&id, generation) {
            balance.recovered = false;
        }
        for (route, role) in BALANCED {
            let Some(gains) = state
                .balance_for(&id, generation)
                .and_then(|balance| balance.owed(route))
                .map(<[f64]>::to_vec)
            else {
                continue;
            };
            let Some(target) = audio_target(&state, &id, generation, role) else {
                continue;
            };
            // The confirmation needs the publication, which waits for this lock.
            drop(state);
            if let Err(error) = write(target, gains) {
                eprintln!("Volume do balanço não devolvido: {error:?}");
            }
            state = published.lock().unwrap();
        }
        drop(guard);
    }
}

fn audio_target(
    state: &Published,
    id: &DeviceId,
    generation: u32,
    role: AudioRole,
) -> Option<AudioTarget> {
    let device = state.snapshot.devices.iter().find(|device| {
        device.id == *id
            && device.generation == generation
            && device.connection == alloy_core::ConnectionState::Connected
            && device.recognition == alloy_core::Recognition::Recognized
            && device.model == alloy_core::DeviceModel::AstroA50Gen4PcXbox
    })?;
    let reading = state.audio.levels.iter().find(|reading| {
        reading.id == device.id
            && reading.generation == device.generation
            && reading.route.role == role
    })?;
    let route = &reading.route;
    if !reading.writable || route.access.availability != Availability::Available {
        return None;
    }
    Some(AudioTarget {
        id: device.id.clone(),
        generation: device.generation,
        role,
        observed: RouteReading {
            instance: route.instance,
            revision: route.revision,
            gains: route.channels.clone()?,
            muted: route.muted?,
        },
        last_nonzero: reading.last_nonzero.clone(),
        require_idle: state.audio_gates.validation,
    })
}

type Permit = Arc<dyn Fn() -> bool + Send + Sync>;

enum Plan {
    Single(AudioTarget, Effect),
    Pair {
        routes: Box<[AudioTarget; 2]>,
        references: [Vec<f64>; 2],
        /// Balance of the computer, which completes the one of the headset.
        position: f64,
        headset: Option<i16>,
    },
}

struct Confirmation {
    readings: Vec<(AudioRole, RouteReading)>,
    balance: Option<(BalanceSession, Option<i16>)>,
}

impl Plan {
    fn execute(
        self,
        state: &Mutex<Published>,
        writer: &Sender,
        permit: Permit,
        now: Instant,
    ) -> Result<Confirmation, AstroOutcome> {
        match self {
            Self::Single(route, effect) => {
                let role = route.role;
                let confirmed = writer
                    .set(route, effect, now + WRITER_DEADLINE, move || permit())
                    .map_err(|error| match error {
                        WriteError::Timeout | WriteError::Unconfirmed => AstroOutcome::Unknown,
                        WriteError::Conflict => AstroOutcome::Conflict,
                        WriteError::Unavailable => AstroOutcome::Rejected,
                    })?;
                Ok(Confirmation {
                    readings: vec![(role, confirmed)],
                    balance: None,
                })
            }
            Self::Pair {
                routes,
                references,
                position,
                headset,
            } => {
                let targets = mix_gains(&references[0], &references[1], position)
                    .ok_or(AstroOutcome::Rejected)?;
                let original = [routes[0].observed.clone(), routes[1].observed.clone()];
                let mut bridge = AudioPair {
                    sender: writer,
                    targets: *routes,
                    observe: &|| state.lock().unwrap().audio.clone(),
                    permit,
                };
                match apply_pair(&mut bridge, &original, &targets, now) {
                    PairOutcome::Confirmed(confirmed) => {
                        let readings = vec![
                            (AudioRole::GamePlayback, confirmed[0].clone()),
                            (AudioRole::ChatPlayback, confirmed[1].clone()),
                        ];
                        let mut balance = BalanceSession::new(original);
                        balance.confirm(position, references, confirmed);
                        Ok(Confirmation {
                            readings,
                            balance: Some((balance, headset)),
                        })
                    }
                    PairOutcome::Restored(_) => Err(AstroOutcome::Rejected),
                    PairOutcome::Partial(_) => Err(AstroOutcome::Partial),
                    PairOutcome::Conflict => Err(AstroOutcome::Conflict),
                }
            }
        }
    }
}

fn prepare(state: &Published, request: &AstroOperation, exact_revision: bool) -> Option<Plan> {
    if !state.audio_gates.permits_trial_intent(&request.intent) {
        return None;
    }
    let get = |role| audio_target(state, &request.id, request.generation, role);
    let verified = |role, instance, revision| {
        let target = get(role)?;
        (target.observed.instance == instance
            && (!exact_revision || target.observed.revision == revision))
            .then_some(target)
    };
    match request.intent {
        AstroIntent::RouteGain {
            role,
            instance,
            revision,
            percent,
        } => {
            let route = verified(role, instance, revision)?;
            if state.audio_gates.validation {
                let previous = if percent == 99 { 1.0 } else { 0.99 };
                if (peak(&route.observed.gains) - previous).abs() > 0.000_05 {
                    return None;
                }
            }
            if role != AudioRole::Microphone
                && let Some(balance) = state.balance_for(&request.id, request.generation)
                && balance.position != 0.0
            {
                let pair = [get(AudioRole::GamePlayback)?, get(AudioRole::ChatPlayback)?];
                let index = usize::from(role == AudioRole::ChatPlayback);
                let mut references = balance.references.clone();
                references[index] =
                    resize_channels(&references[index], route.last_nonzero.as_deref(), percent)?;
                return Some(Plan::Pair {
                    routes: Box::new(pair),
                    references,
                    // Overtaken by the headset, it goes back to neutral here too.
                    position: if balance.overtaken {
                        0.0
                    } else {
                        balance.position
                    },
                    headset: state.headset_balance(&request.id, request.generation),
                });
            }
            let gain = resize_channels(
                &route.observed.gains,
                route.last_nonzero.as_deref(),
                percent,
            )?;
            Some(Plan::Single(route, Effect::Gains(gain)))
        }
        AstroIntent::MicMute {
            instance,
            revision,
            muted,
        } => Some(Plan::Single(
            verified(AudioRole::Microphone, instance, revision)?,
            Effect::MicMute(muted),
        )),
        AstroIntent::Balance {
            game_instance,
            chat_instance,
            position,
        } => {
            let game = get(AudioRole::GamePlayback)?;
            let chat = get(AudioRole::ChatPlayback)?;
            let balance = state.balance_for(&request.id, request.generation)?;
            let headset = state.headset_balance(&request.id, request.generation);
            let position = if request.operation_id == NO_OPERATION {
                0.0
            } else {
                live_balance::computer_for(headset, position)?
            };
            if game_instance != game.observed.instance || chat_instance != chat.observed.instance {
                return None;
            }
            if state.audio_gates.validation
                && (balance
                    .references
                    .iter()
                    .any(|channels| peak(channels) != 1.0)
                    || (balance.position != 0.0 && position != 0.0))
            {
                return None;
            }
            Some(Plan::Pair {
                routes: Box::new([game, chat]),
                references: balance.references.clone(),
                position,
                headset,
            })
        }
        _ => None,
    }
}

fn finish(
    request: &AstroOperation,
    state: &mut Published,
    original: &super::AudioState,
    result: Result<Confirmation, AstroOutcome>,
) -> AstroOutcome {
    let outcome = match result {
        Ok(confirmed)
            if confirmed.readings.iter().all(|(role, reading)| {
                audio_target(state, &request.id, request.generation, *role)
                    .is_some_and(|route| route.observed == *reading)
            }) =>
        {
            if let Some((balance, headset)) = confirmed.balance {
                state.set_balance(&request.id, request.generation, balance, headset);
            } else if let AstroIntent::RouteGain { role, .. } = request.intent
                && let Some(route) = match role {
                    AudioRole::GamePlayback => Some(PairRoute::Game),
                    AudioRole::ChatPlayback => Some(PairRoute::Chat),
                    AudioRole::Microphone => None,
                }
                && let Some(balance) = state.balance_mut(&request.id, request.generation)
            {
                balance.keep(route);
            }
            let unaffected = |level: &&super::AudioReading| {
                level.id != request.id
                    || level.generation != request.generation
                    || !confirmed
                        .readings
                        .iter()
                        .any(|(role, _)| *role == level.route.role)
            };
            state.refresh_balances();
            state.follow_headset();
            if original.endpoints != state.audio.endpoints
                || original.levels.iter().filter(unaffected).ne(state
                    .audio
                    .levels
                    .iter()
                    .filter(unaffected))
            {
                state.audio_epoch = state.audio_epoch.wrapping_add(1);
                state.astro_changed(None);
            } else {
                let operation = request.operation_id;
                state.astro_changed((operation != NO_OPERATION).then_some(operation));
            }
            return AstroOutcome::Confirmed;
        }
        Ok(_) => AstroOutcome::Unknown,
        Err(outcome) => outcome,
    };
    state.refresh_balances();
    state.audio_epoch = state.audio_epoch.wrapping_add(1);
    state.astro_changed(None);
    outcome
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::inventory::VolumeReturns;
    use crate::inventory::astro::HidReading;
    use crate::inventory::{AudioReading, AudioState};
    use alloy_core::{
        DeviceModel, DeviceSnapshot, DiscoveryState, Recognition, TransportAccess,
        astro::{AstroAccess, telemetry::Telemetry, transport::Context},
        inventory::{Observation, Scan, Supervisor},
    };
    use std::{collections::BTreeSet, path::Path};

    fn headset() -> DeviceSnapshot {
        Supervisor::new("test".into())
            .reconcile(
                Scan {
                    present: BTreeSet::from(["port".into()]),
                    observed: vec![Observation {
                        key: "port".into(),
                        incarnation: Some("attachment".into()),
                        hid_incarnation: Some("hid".into()),
                        model: DeviceModel::AstroA50Gen4PcXbox,
                        recognition: Recognition::Recognized,
                        access: TransportAccess::Unknown,
                    }],
                },
                &BTreeSet::new(),
                true,
            )
            .remove(0)
    }

    fn level(
        device: &DeviceSnapshot,
        role: AudioRole,
        instance: u32,
        revision: u32,
        gain: f64,
    ) -> AudioReading {
        AudioReading {
            id: device.id.clone(),
            generation: device.generation,
            writable: true,
            system_default: false,
            idle: false,
            last_nonzero: Some(vec![gain; 2]),
            node: Some((9, instance.into())),
            route: AstroAudioRoute {
                role,
                instance,
                revision,
                channels: Some(vec![gain; 2]),
                reference_percent: Some(gain * 100.0),
                muted: Some(false),
                access: AstroAccess::unavailable(Availability::Available),
                mute_access: AstroAccess::unavailable(Availability::Available),
            },
        }
    }

    /// Alloy with a headset whose outputs, Game 80% and Chat 60%, exist only here.
    pub(crate) struct Bench {
        device: DeviceSnapshot,
        published: Arc<Mutex<Published>>,
        control: Option<AudioControl>,
        writes: Arc<Mutex<Vec<(AudioRole, f64)>>>,
        /// Another program changes this output right before the next write.
        intruder: Arc<Mutex<Option<(AudioRole, f64)>>>,
        /// The write after this many others takes effect without a confirmation.
        lost: Arc<Mutex<Option<usize>>>,
        operation: u32,
    }

    fn change(published: &Mutex<Published>, role: AudioRole, gains: &[f64]) -> RouteReading {
        let mut state = published.lock().unwrap();
        let mut audio = state.audio.clone();
        let route = &mut audio
            .levels
            .iter_mut()
            .find(|level| level.route.role == role)
            .unwrap()
            .route;
        route.channels = Some(gains.to_vec());
        route.revision += 1;
        let reading = RouteReading {
            instance: route.instance,
            revision: route.revision,
            gains: gains.to_vec(),
            muted: route.muted.unwrap(),
        };
        state.audio_update(audio);
        reading
    }

    impl Bench {
        pub(crate) fn new() -> Self {
            Self::open([0.8, 0.6], [1, 2], None)
        }

        /// Alloy over outputs with these volumes and PipeWire nodes.
        fn open([game, chat]: [f64; 2], nodes: [u32; 2], file: Option<&Path>) -> Self {
            let mut device = headset();
            device.access = TransportAccess::PermittedByMetadata;
            let mut state = Published::for_tests();
            if let Some(file) = file {
                state.volume_returns = VolumeReturns::open(file.into());
            }
            state.audio_gates = AudioGates::RELEASED;
            state.replace(DiscoveryState::Available, vec![device.clone()]);
            state.audio_update(AudioState {
                levels: vec![
                    level(&device, AudioRole::GamePlayback, nodes[0], 1, game),
                    level(&device, AudioRole::ChatPlayback, nodes[1], 1, chat),
                ],
                ..Default::default()
            });
            let published = Arc::new(Mutex::new(state));
            let writes = Arc::new(Mutex::new(Vec::new()));
            let intruder = Arc::new(Mutex::new(None));
            let lost = Arc::new(Mutex::new(None));
            let writer = Sender::served({
                let (published, writes, intruder) =
                    (published.clone(), writes.clone(), intruder.clone());
                let lost = lost.clone();
                move |target, effect| {
                    if let Some((role, gain)) = intruder.lock().unwrap().take() {
                        change(&published, role, &[gain; 2]);
                    }
                    let live = published
                        .lock()
                        .unwrap()
                        .audio
                        .levels
                        .iter()
                        .find(|level| level.route.role == target.role)
                        .unwrap()
                        .route
                        .revision;
                    if live != target.observed.revision {
                        return Err(WriteError::Conflict);
                    }
                    let Effect::Gains(gains) = effect else {
                        panic!("só volumes");
                    };
                    writes.lock().unwrap().push((target.role, peak(gains)));
                    let reading = change(&published, target.role, gains);
                    let mut lost = lost.lock().unwrap();
                    *lost = match lost.take() {
                        Some(0) => return Err(WriteError::Unconfirmed),
                        left => left.map(|left: usize| left - 1),
                    };
                    Ok(reading)
                }
            });
            let control =
                AudioControl::start(AudioGates::RELEASED, writer, published.clone()).unwrap();
            control.set_activity(AstroActivity::Device {
                id: device.id.clone(),
                generation: device.generation,
                controls: true,
            });
            Self {
                device,
                published,
                control: Some(control),
                writes,
                intruder,
                lost,
                operation: 0,
            }
        }

        /// The headset as the HID worker sees it, with the volume of Game.
        pub(crate) fn outside_view(&self) -> (Arc<Mutex<Published>>, Context) {
            let context = Context {
                device: self.device.id.clone(),
                usb_generation: self.device.generation,
                hid_generation: 1,
            };
            (self.published.clone(), context)
        }

        pub(crate) fn game(&self) -> f64 {
            self.volumes()[0]
        }

        fn quiet(&self) -> Option<QuietGame> {
            let state = self.published.lock().unwrap();
            state.quiet_game(&self.device.id, self.device.generation)
        }

        /// The audio worker is done with the last slot switch.
        pub(crate) fn quiet_ends(&self) {
            let until = Instant::now() + Duration::from_secs(5);
            while self.published.lock().unwrap().hush.is_some() {
                assert!(Instant::now() < until, "volume Game sem volta");
                thread::sleep(Duration::from_millis(5));
            }
        }

        fn mute(&self, muted: bool) {
            let mut state = self.published.lock().unwrap();
            let mut audio = state.audio.clone();
            audio.levels[0].route.muted = Some(muted);
            audio.levels[0].route.revision += 1;
            state.audio_update(audio);
        }

        fn reset_external(&self) -> bool {
            let state = self.published.lock().unwrap();
            let balance = state.balance_for(&self.device.id, self.device.generation);
            balance.unwrap().reset_external
        }

        /// The headset is read with its buttons at this raw position; `None` is off.
        fn read_headset(&self, balance: Option<u8>) {
            let context = Context {
                device: self.device.id.clone(),
                usb_generation: self.device.generation,
                hid_generation: self.device.hid_generation.unwrap(),
            };
            let telemetry = Telemetry {
                balance,
                ..Telemetry::default()
            };
            let reading = HidReading::from_telemetry(
                &context,
                &telemetry,
                Availability::Available,
                Instant::now(),
            );
            self.published
                .lock()
                .unwrap()
                .publish_hid(&context, reading);
        }

        /// The position on the bar and the volume of each output.
        fn heard(&self) -> (Option<i16>, [f64; 2]) {
            let state = self.published.lock().unwrap();
            let view = state
                .astro_snapshot(&self.device.id, self.device.generation)
                .unwrap();
            let gain = |index: usize| peak(view.routes[index].channels.as_ref().unwrap());
            (view.balance, [gain(0), gain(1)])
        }

        fn settles(&self, expected: (Option<i16>, [f64; 2])) {
            let until = Instant::now() + Duration::from_secs(5);
            while self.heard() != expected && Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(self.heard(), expected);
        }

        fn ask(&mut self, intent: AstroIntent) {
            assert_eq!(self.answer(intent), AstroOutcome::Confirmed);
        }

        fn answer(&mut self, intent: AstroIntent) -> AstroOutcome {
            self.operation += 1;
            let state = self.published.lock().unwrap();
            let request = AstroOperation {
                contract_version: CONTRACT_VERSION,
                id: self.device.id.clone(),
                generation: self.device.generation,
                hid_generation: None,
                revision: state.astro_revision,
                operation_id: self.operation,
                intent,
            };
            let answer = self.control.as_ref().unwrap().submit(&request, &state);
            drop(state);
            answer.unwrap().recv().unwrap()
        }

        fn balance(&mut self, position: i16) {
            self.ask(AstroIntent::Balance {
                game_instance: 1,
                chat_instance: 2,
                position,
            });
        }

        fn volume(&mut self, role: AudioRole, percent: u8) {
            let (instance, revision) = {
                let state = self.published.lock().unwrap();
                let route = &state
                    .audio
                    .levels
                    .iter()
                    .find(|level| level.route.role == role)
                    .unwrap()
                    .route;
                (route.instance, route.revision)
            };
            self.ask(AstroIntent::RouteGain {
                role,
                instance,
                revision,
                percent,
            });
        }

        fn volumes(&self) -> [f64; 2] {
            let state = self.published.lock().unwrap();
            [0, 1].map(|index| {
                let gain = peak(state.audio.levels[index].route.channels.as_ref().unwrap());
                (gain * 1000.0).round() / 1000.0
            })
        }

        /// The process ends without closing: outputs and file stay as they are.
        fn crash(self, file: &Path) -> ([f64; 2], Option<Vec<u8>>) {
            let left = (self.volumes(), std::fs::read(file).ok());
            self.published.lock().unwrap().volume_returns.close();
            left
        }

        fn outside(&self, role: AudioRole, gain: f64) {
            change(&self.published, role, &[gain; 2]);
        }

        /// Closes Alloy. The volumes left, Game and Chat, and what the exit wrote.
        fn close(mut self) -> ([f64; 2], Vec<(AudioRole, f64)>) {
            self.writes.lock().unwrap().clear();
            drop(self.control.take());
            (self.volumes(), self.writes.lock().unwrap().clone())
        }
    }

    const GAME: AudioRole = AudioRole::GamePlayback;
    const CHAT: AudioRole = AudioRole::ChatPlayback;

    #[test]
    fn closing_gives_back_only_the_volume_the_balance_lowered() {
        // Never moved, or back at the centre: closing writes nothing.
        assert_eq!(Bench::new().close(), ([0.8, 0.6], vec![]));
        let mut bench = Bench::new();
        bench.balance(100);
        bench.balance(0);
        assert_eq!(bench.close(), ([0.8, 0.6], vec![]));

        for (position, written) in [(100, (GAME, 0.8)), (-100, (CHAT, 0.6)), (30, (GAME, 0.8))] {
            let mut bench = Bench::new();
            bench.balance(position);
            assert_eq!(bench.close(), ([0.8, 0.6], vec![written]), "{position}");
        }

        // The page is hidden before the window closes.
        let mut bench = Bench::new();
        bench.balance(100);
        let control = bench.control.as_ref().unwrap();
        control.set_activity(AstroActivity::Hidden);
        assert_eq!(bench.close().0, [0.8, 0.6]);

        // A volume chosen in Alloy with the balance on is the one that returns.
        let mut bench = Bench::new();
        bench.balance(100);
        bench.volume(GAME, 40);
        assert_eq!(bench.close(), ([0.4, 0.6], vec![(GAME, 0.4)]));
    }

    #[test]
    fn closing_never_replaces_a_volume_changed_elsewhere() {
        // The lowered output itself.
        let mut bench = Bench::new();
        bench.balance(50);
        bench.outside(GAME, 0.2);
        assert_eq!(bench.close(), ([0.2, 0.6], vec![]));

        // The other output, as with the volume keys: only the lowered one returns.
        let mut bench = Bench::new();
        bench.balance(100);
        bench.outside(CHAT, 0.3);
        assert_eq!(bench.close(), ([0.8, 0.3], vec![(GAME, 0.8)]));

        // Then the user picks 0% for it in Alloy: that is the volume now.
        let mut bench = Bench::new();
        bench.balance(100);
        bench.outside(CHAT, 0.3);
        bench.volume(GAME, 0);
        assert_eq!(bench.close(), ([0.0, 0.3], vec![]));

        // Changed between the last reading and the write of the exit.
        let mut bench = Bench::new();
        bench.balance(100);
        *bench.intruder.lock().unwrap() = Some((GAME, 0.25));
        assert_eq!(bench.close(), ([0.25, 0.6], vec![]));
    }

    #[test]
    fn a_balance_that_failed_never_claims_a_later_volume() {
        let failed = || {
            let mut bench = Bench::new();
            *bench.intruder.lock().unwrap() = Some((GAME, 0.5));
            let outcome = bench.answer(AstroIntent::Balance {
                game_instance: 1,
                chat_instance: 2,
                position: 100,
            });
            assert_eq!(outcome, AstroOutcome::Partial);
            bench
        };
        // The user picks 0% in Alloy, the gain the balance had asked for.
        let mut bench = failed();
        bench.volume(GAME, 0);
        assert_eq!(bench.close(), ([0.0, 0.6], vec![]));
        // Another program does.
        let bench = failed();
        bench.outside(GAME, 0.0);
        assert_eq!(bench.close(), ([0.0, 0.6], vec![]));
    }

    #[test]
    fn opening_after_a_crash_gives_back_what_the_balance_left_low() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("balance.json");
        // Runs `before` until a crash, then opens Alloy again over what it left.
        let reopen = |before: &dyn Fn(&mut Bench), change: &dyn Fn(&mut [f64; 2]), nodes| {
            let _ = std::fs::remove_file(&file);
            let mut bench = Bench::open([0.8, 0.6], [1, 2], Some(&file));
            before(&mut bench);
            let (mut volumes, record) = bench.crash(&file);
            change(&mut volumes);
            match record {
                Some(record) => std::fs::write(&file, record).unwrap(),
                None => assert!(!file.exists()),
            }
            let bench = Bench::open(volumes, nodes, Some(&file));
            let until = Instant::now() + Duration::from_secs(5);
            while bench.published.lock().unwrap().awaits_recovery() {
                assert!(Instant::now() < until, "devolução sem fim");
                thread::sleep(Duration::from_millis(5));
            }
            let volumes = bench.volumes();
            // Nothing else is owed, on disk or at the exit.
            let closed = bench.close();
            assert_eq!(closed, (volumes, vec![]));
            assert!(!file.exists());
            volumes
        };
        let same = |_: &mut [f64; 2]| {};
        let end = |bench: &mut Bench| bench.balance(100);
        assert_eq!(reopen(&end, &same, [1, 2]), [0.8, 0.6]);
        assert_eq!(reopen(&|b| b.balance(-40), &same, [1, 2]), [0.8, 0.6]);
        // The volume chosen in Alloy with the balance on.
        let chosen = |bench: &mut Bench| {
            bench.balance(100);
            bench.volume(GAME, 40);
        };
        assert_eq!(reopen(&chosen, &same, [1, 2]), [0.4, 0.6]);
        // Back at the centre, or 0% chosen later: nothing to give back.
        let centred = |bench: &mut Bench| {
            bench.balance(100);
            bench.balance(0);
        };
        assert_eq!(reopen(&centred, &same, [1, 2]), [0.8, 0.6]);
        let silent = |bench: &mut Bench| {
            bench.balance(100);
            bench.outside(CHAT, 0.3);
            bench.volume(GAME, 0);
        };
        assert_eq!(reopen(&silent, &same, [1, 2]), [0.0, 0.3]);
        // Another program changed the volume, or the output is another one.
        let raised = |volumes: &mut [f64; 2]| volumes[0] = 0.5;
        assert_eq!(reopen(&end, &raised, [1, 2]), [0.5, 0.6]);
        assert_eq!(reopen(&end, &same, [7, 2]), [0.0, 0.6]);
    }

    /// Outputs left at 0% and 60% by a crash with the balance at the Chat end.
    fn crashed(file: &Path) -> Bench {
        let mut bench = Bench::open([0.8, 0.6], [1, 2], Some(file));
        bench.balance(100);
        let (volumes, record) = bench.crash(file);
        assert_eq!(volumes, [0.0, 0.6]);
        std::fs::write(file, record.unwrap()).unwrap();
        Bench::open(volumes, [1, 2], None)
    }

    #[test]
    fn a_gesture_right_after_the_outputs_appear_does_not_lose_the_return() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("balance.json");
        for _ in 0..20 {
            let mut bench = crashed(&file);
            let outputs = {
                let mut state = bench.published.lock().unwrap();
                let outputs = state.audio.clone();
                state.audio_update(AudioState::default());
                state.volume_returns = VolumeReturns::open(file.clone());
                outputs
            };
            // Published and asked at once, before the worker can look.
            let answer = {
                let mut state = bench.published.lock().unwrap();
                state.audio_update(outputs);
                assert!(state.awaits_recovery());
                let request = AstroOperation {
                    contract_version: CONTRACT_VERSION,
                    id: bench.device.id.clone(),
                    generation: bench.device.generation,
                    hid_generation: None,
                    revision: state.astro_revision,
                    operation_id: 1,
                    intent: AstroIntent::Balance {
                        game_instance: 1,
                        chat_instance: 2,
                        position: -50,
                    },
                };
                bench.control.as_ref().unwrap().submit(&request, &state)
            };
            assert_eq!(answer.unwrap().recv().unwrap(), AstroOutcome::Conflict);
            assert_eq!(bench.volumes(), [0.8, 0.6]);
            bench.balance(-50);
            assert_eq!(bench.close().0, [0.8, 0.6]);
        }
    }

    #[test]
    fn a_refused_headset_is_retried_without_touching_the_page() {
        use crate::platform::linux::safety::{STABLE_IDENTIFIER, test_safety};
        use alloy_core::safety::ReleaseChannel;

        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("balance.json");
        let stable = test_safety(directory.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        stable.prepare();
        let dev = test_safety(
            directory.path(),
            ReleaseChannel::Development,
            "dev.identifier",
        );
        dev.prepare();
        let held = stable.acquire("1:2:3:4").ok().unwrap();
        let bench = crashed(&file);
        {
            let mut state = bench.published.lock().unwrap();
            let outputs = state.audio.clone();
            state.audio_update(AudioState::default());
            state.safety = Some(Arc::new(dev));
            state.astro_usb = vec![(
                bench.device.id.clone(),
                bench.device.generation,
                "1:2:3:4".into(),
            )];
            state.volume_returns = VolumeReturns::open(file.clone());
            state.audio_update(outputs);
        }
        let revision = bench.published.lock().unwrap().astro_revision;
        // The attempt of the appearance and the one a second later.
        thread::sleep(Duration::from_millis(1300));
        {
            let state = bench.published.lock().unwrap();
            assert!(state.awaits_recovery());
            assert_eq!(state.astro_revision, revision);
        }
        assert_eq!(bench.volumes(), [0.0, 0.6]);
        drop(held);
        let until = Instant::now() + Duration::from_secs(5);
        while bench.volumes() != [0.8, 0.6] {
            assert!(Instant::now() < until, "não tentou de novo");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_crash_in_the_middle_of_a_write_is_covered_before_and_after_it() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("balance.json");
        let bench = Bench::open([0.8, 0.6], [1, 2], Some(&file));
        {
            let mut state = bench.published.lock().unwrap();
            let references = [vec![0.8; 2], vec![0.6; 2]];
            let targets = [vec![0.4; 2], vec![0.6; 2]];
            let (id, generation) = (bench.device.id.clone(), bench.device.generation);
            let balance = state.balance_mut(&id, generation).unwrap();
            balance.send(&references, &targets);
            state.save_volume_returns();
        }
        let (_, record) = bench.crash(&file);
        for (left, expected) in [(0.8, 0.8), (0.4, 0.8), (0.3, 0.3)] {
            std::fs::write(&file, record.as_ref().unwrap()).unwrap();
            let bench = Bench::open([left, 0.6], [1, 2], Some(&file));
            let until = Instant::now() + Duration::from_secs(5);
            while bench.published.lock().unwrap().awaits_recovery() {
                assert!(Instant::now() < until);
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(bench.close().0, [expected, 0.6]);
        }
    }

    #[test]
    fn closing_without_the_outputs_writes_nothing() {
        let mut bench = Bench::new();
        bench.balance(100);
        bench
            .published
            .lock()
            .unwrap()
            .audio_update(AudioState::default());
        bench.writes.lock().unwrap().clear();
        drop(bench.control.take());
        assert!(bench.writes.lock().unwrap().is_empty());
    }

    /// Runs the audio worker around a slot switch, with `during` while Game is silent.
    fn switching(bench: &Bench, during: impl FnOnce(&Bench)) {
        let quiet = bench.quiet().expect("volume liberado");
        assert!(quiet.wait());
        assert_eq!(bench.volumes()[0], 0.0);
        during(bench);
        drop(quiet);
        bench.quiet_ends();
    }

    /// REF-090: only Game is lowered, in steps, and it comes back in steps.
    #[test]
    fn a_slot_switch_silences_game_and_gives_its_volume_back() {
        let bench = Bench::new();
        switching(&bench, |_| {});
        assert_eq!(bench.heard(), (Some(0), [0.8, 0.6]));
        let writes = bench.writes.lock().unwrap().clone();
        assert!(writes.iter().all(|(role, _)| *role == GAME));
        let gains: Vec<_> = writes
            .iter()
            .map(|(_, gain)| (gain * 100.0).round())
            .collect();
        assert_eq!(
            gains,
            [64.0, 48.0, 32.0, 16.0, 0.0, 16.0, 32.0, 48.0, 64.0, 80.0]
        );
        // Nothing is owed at the exit.
        assert_eq!(bench.close(), ([0.8, 0.6], vec![]));
    }

    /// REF-090: the balance is still on after the switch, and is still undone at the exit.
    #[test]
    fn a_slot_switch_keeps_the_balance() {
        let mut bench = Bench::new();
        bench.balance(50);
        assert_eq!(bench.heard(), (Some(50), [0.4, 0.6]));
        switching(&bench, |_| {});
        assert_eq!(bench.heard(), (Some(50), [0.4, 0.6]));
        assert!(!bench.reset_external());
        assert_eq!(bench.close(), ([0.8, 0.6], vec![(GAME, 0.8)]));
    }

    #[test]
    fn a_volume_chosen_during_the_switch_stays_and_a_step_from_silence_does_not() {
        for (chosen, left) in [(0.5, 0.5), (0.05, 0.05), (0.001, 0.8)] {
            let bench = Bench::new();
            switching(&bench, |bench| bench.outside(GAME, chosen));
            assert_eq!(bench.close(), ([left, 0.6], vec![]), "{chosen}");
        }
        // Chosen while the volume is already coming back.
        let bench = Bench::new();
        switching(&bench, |bench| {
            *bench.intruder.lock().unwrap() = Some((GAME, 0.3));
        });
        assert_eq!(bench.close(), ([0.3, 0.6], vec![]));
        // Chat belongs to the user all along.
        let bench = Bench::new();
        switching(&bench, |bench| bench.outside(CHAT, 0.2));
        assert_eq!(bench.close(), ([0.8, 0.2], vec![]));
    }

    #[test]
    fn a_mute_during_the_switch_stays_and_the_volume_returns() {
        let bench = Bench::new();
        switching(&bench, |bench| bench.mute(true));
        assert_eq!(bench.volumes(), [0.8, 0.6]);
        let state = bench.published.lock().unwrap();
        assert_eq!(state.audio.levels[0].route.muted, Some(true));
    }

    #[test]
    fn a_switch_without_sound_or_permission_changes_no_volume() {
        let untouched = |bench: &Bench| {
            assert!(!bench.quiet().is_some_and(|quiet| quiet.wait()));
            assert!(bench.writes.lock().unwrap().is_empty());
        };
        let bench = Bench::new();
        bench.mute(true);
        untouched(&bench);
        let bench = Bench::open([0.0, 0.6], [1, 2], None);
        untouched(&bench);
        for gates in [
            AudioGates::default(),
            AudioGates::select_mode(Some("validation")),
        ] {
            let bench = Bench::new();
            bench.published.lock().unwrap().audio_gates = gates;
            untouched(&bench);
        }
        let mut bench = Bench::new();
        bench.control = None;
        untouched(&bench);
    }

    #[test]
    fn a_switch_that_never_ends_or_a_closing_alloy_returns_the_volume() {
        let bench = Bench::new();
        let quiet = bench.quiet().unwrap();
        assert!(quiet.wait());
        bench.quiet_ends();
        assert_eq!(bench.volumes(), [0.8, 0.6]);
        drop(quiet);

        let bench = Bench::new();
        let quiet = bench.quiet().unwrap();
        assert!(quiet.wait());
        let started = Instant::now();
        assert_eq!(bench.close().0, [0.8, 0.6]);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(quiet);

        // Given up before the silence: the volume does not stay low either.
        let bench = Bench::new();
        drop(bench.quiet().unwrap());
        thread::sleep(Duration::from_millis(50));
        bench.quiet_ends();
        assert_eq!(bench.volumes(), [0.8, 0.6]);
    }

    /// A write that PipeWire does not confirm, at each step of the way.
    #[test]
    fn an_unconfirmed_write_never_leaves_game_low() {
        for lost in 0..10 {
            let bench = Bench::new();
            *bench.lost.lock().unwrap() = Some(lost);
            if let Some(quiet) = bench.quiet() {
                assert_eq!(quiet.wait(), lost >= 5, "{lost}");
            }
            bench.quiet_ends();
            assert!(bench.lost.lock().unwrap().is_none());
            assert_eq!(bench.close(), ([0.8, 0.6], vec![]), "{lost}");
        }
    }

    #[test]
    fn a_crash_during_a_switch_is_undone_when_alloy_opens_again() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("balance.json");
        // With the balance on, the volume that it owed is the one that returns.
        for position in [0, 50] {
            let _ = std::fs::remove_file(&file);
            let mut bench = Bench::open([0.8, 0.6], [1, 2], Some(&file));
            if position != 0 {
                bench.balance(position);
            }
            let quiet = bench.quiet().unwrap();
            assert!(quiet.wait());
            let record = std::fs::read(&file).unwrap();
            drop(quiet);
            bench.quiet_ends();
            assert_eq!(file.exists(), position != 0);
            bench.crash(&file);
            let before = if position == 0 { 0.8 } else { 0.4 };
            for left in [0.0, before * 0.2, before * 0.8] {
                std::fs::write(&file, &record).unwrap();
                let bench = Bench::open([left, 0.6], [1, 2], Some(&file));
                bench.settles((Some(0), [0.8, 0.6]));
                bench.close();
                assert!(!file.exists());
            }
        }
    }

    /// The base is unplugged during the switch and the same outputs come back low.
    #[test]
    fn outputs_that_vanish_while_low_get_their_volume_when_they_return() {
        let bench = Bench::new();
        let mut low = None;
        switching(&bench, |bench| {
            let mut state = bench.published.lock().unwrap();
            low = Some(state.audio.clone());
            state.audio_update(AudioState::default());
        });
        bench.published.lock().unwrap().audio_update(low.unwrap());
        bench.settles((Some(0), [0.8, 0.6]));
        assert_eq!(bench.close(), ([0.8, 0.6], vec![]));
    }

    fn balance(position: i16) -> AstroIntent {
        AstroIntent::Balance {
            game_instance: 1,
            chat_instance: 2,
            position,
        }
    }

    /// REF-088: the bar goes where the buttons leave it, and nothing is written.
    #[test]
    fn the_bar_follows_the_headset_without_touching_the_volumes() {
        let bench = Bench::new();
        for (raw, position) in [(126, 0), (192, -50), (255, -100), (130, 0), (0, 100)] {
            bench.read_headset(Some(raw));
            assert_eq!(bench.heard(), (Some(position), [0.8, 0.6]));
        }
        bench.read_headset(None);
        assert_eq!(bench.heard(), (Some(0), [0.8, 0.6]));
        assert!(bench.writes.lock().unwrap().is_empty());
    }

    /// REF-088: the last adjustment wins, and the two never add up.
    #[test]
    fn a_press_on_the_headset_undoes_the_balance_of_the_computer() {
        let mut bench = Bench::new();
        bench.read_headset(Some(126));
        bench.ask(balance(-100));
        assert_eq!(bench.heard(), (Some(-100), [0.8, 0.0]));
        // The same position again, or the other stop of the centre, is not a press.
        bench.read_headset(Some(130));
        bench.read_headset(None);
        bench.read_headset(Some(126));
        assert_eq!(bench.heard(), (Some(-100), [0.8, 0.0]));
        bench.read_headset(Some(192));
        bench.settles((Some(-50), [0.8, 0.6]));
        // Nothing is left for Alloy to give back when it closes.
        let written = bench.writes.lock().unwrap().len();
        bench.control = None;
        assert_eq!(bench.writes.lock().unwrap().len(), written);
    }

    /// REF-088: the headset moves again, or turns off, while the return to neutral waits
    /// in the queue right after a drag.
    #[test]
    fn a_second_press_does_not_leave_the_computer_away_from_neutral() {
        for (second, position) in [(Some(224), -75), (None, 0)] {
            let mut bench = Bench::new();
            bench.read_headset(Some(126));
            bench.ask(balance(100));
            bench.read_headset(Some(192));
            thread::sleep(Duration::from_millis(5));
            bench.read_headset(second);
            bench.settles((Some(position), [0.8, 0.6]));
        }
    }

    /// REF-088: a press seen with the page closed is answered when it opens again.
    #[test]
    fn a_press_waits_for_the_page() {
        let mut bench = Bench::new();
        bench.read_headset(Some(126));
        bench.ask(balance(100));
        let control = bench.control.as_ref().unwrap();
        control.set_activity(AstroActivity::Hidden);
        bench.read_headset(Some(192));
        thread::sleep(Duration::from_millis(100));
        assert_eq!(bench.heard().1, [0.0, 0.6]);
        control.set_activity(AstroActivity::Device {
            id: bench.device.id.clone(),
            generation: bench.device.generation,
            controls: true,
        });
        bench.settles((Some(-50), [0.8, 0.6]));
    }

    /// REF-088: dragging still works away from the centre of the headset, by lowering
    /// the louder output. At an end of the headset it does not.
    #[test]
    fn the_bar_completes_the_headset_until_it_is_all_on_one_side() {
        let mut bench = Bench::new();
        bench.read_headset(Some(192));
        bench.ask(balance(0));
        assert_eq!(bench.heard(), (Some(0), [0.4, 0.6]));
        // Volume Game keeps the proportion.
        bench.ask(AstroIntent::RouteGain {
            role: AudioRole::GamePlayback,
            instance: 1,
            revision: 2,
            percent: 40,
        });
        assert_eq!(bench.heard(), (Some(0), [0.2, 0.6]));
        bench.read_headset(Some(255));
        bench.settles((Some(-100), [0.4, 0.6]));
        assert_ne!(bench.answer(balance(0)), AstroOutcome::Confirmed);
        assert_eq!(bench.heard(), (Some(-100), [0.4, 0.6]));
    }

    #[test]
    fn native_audio_queue_is_bounded_by_control_and_cancels_when_the_view_changes() {
        let id = DeviceId::from_verified_key("astro-control-fixture").unwrap();
        let mut queue = Queue {
            activity: AstroActivity::Device {
                id: id.clone(),
                generation: 4,
                controls: true,
            },
            ..Queue::default()
        };
        let op = |operation_id, role| AstroOperation {
            contract_version: CONTRACT_VERSION,
            id: id.clone(),
            generation: 4,
            hid_generation: None,
            revision: 7,
            operation_id,
            intent: AstroIntent::RouteGain {
                role,
                instance: 10,
                revision: 5,
                percent: 30,
            },
        };
        let job = |request: AstroOperation| {
            let (response, replied) = sync_channel(1);
            let control = Control::of(&request.intent).unwrap();
            (
                Job {
                    control,
                    request,
                    audio_epoch: 1,
                    view_epoch: 0,
                    response,
                },
                replied,
            )
        };
        let (first, discarded) = job(op(1, AudioRole::GamePlayback));
        let (other, other_response) = job(op(2, AudioRole::ChatPlayback));
        let (last, last_response) = job(op(3, AudioRole::GamePlayback));
        assert!(queue.accepts(&first.request));
        queue.replace(first);
        queue.replace(other);
        queue.replace(last);
        assert_eq!(discarded.try_recv().unwrap(), AstroOutcome::Rejected);
        assert_eq!(
            queue
                .jobs
                .iter()
                .map(|job| job.request.operation_id)
                .collect::<Vec<_>>(),
            [2, 3]
        );
        queue.activity = AstroActivity::Hidden;
        queue.invalidate();
        assert_eq!(other_response.try_recv().unwrap(), AstroOutcome::Rejected);
        assert_eq!(last_response.try_recv().unwrap(), AstroOutcome::Rejected);
        assert!(!queue.accepts(&op(4, AudioRole::GamePlayback)));
        assert_eq!(queue.view_epoch, 1);
    }

    #[test]
    fn effect_gates_are_separate_and_all_default_to_denial() {
        let game = Control::Gain(AudioRole::GamePlayback);
        let chat = Control::Gain(AudioRole::ChatPlayback);
        let mic_gain = Control::Gain(AudioRole::Microphone);
        for control in [game, chat, mic_gain, Control::MicMute, Control::Balance] {
            assert!(!AudioGates::select_mode(None).allows(control));
            assert!(!AudioGates::select_mode(Some("unknown")).allows(control));
            assert!(AudioGates::select_mode(Some("enabled")).allows(control));
        }
        let validation = AudioGates::select_mode(Some("validation"));
        let gain = |percent| AstroIntent::RouteGain {
            role: AudioRole::GamePlayback,
            instance: 3,
            revision: 1,
            percent,
        };
        assert!(validation.permits_trial_intent(&gain(99)));
        assert!(validation.permits_trial_intent(&gain(100)));
        assert!(!validation.permits_trial_intent(&gain(98)));
        assert!(AudioGates::select_mode(Some("enabled")).permits_trial_intent(&gain(98)));
        let policy = AudioGates {
            microphone_mute: true,
            ..AudioGates::default()
        };
        assert!(policy.allows(Control::MicMute));
        assert!(!policy.allows(mic_gain));
        let policy = AudioGates {
            game_gain: true,
            ..AudioGates::default()
        };
        assert!(policy.allows(game));
        assert!(!policy.allows(chat));
        assert!(!policy.allows(Control::Balance));
        assert!(!policy.allows(Control::MicMute));
    }
    #[test]
    fn the_stable_profile_grants_every_released_control() {
        let stable = AudioGates::RELEASED;
        for control in [
            Control::Gain(AudioRole::GamePlayback),
            Control::Gain(AudioRole::ChatPlayback),
            Control::Gain(AudioRole::Microphone),
            Control::MicMute,
            Control::Balance,
        ] {
            assert!(stable.allows(control));
        }
        // Trial limits belong to the Development validation mode only.
        assert!(!stable.validation);
        // Nothing is granted before the process resolves its release grants.
        assert_eq!(AudioGates::for_process(), AudioGates::default());
    }

    /// REF-018: what the page shows and may ask, from the published state alone.
    #[test]
    fn the_balance_follows_the_published_routes_and_never_survives_a_change_of_them() {
        let device = headset();
        let level = |role, instance, revision, gain| level(&device, role, instance, revision, gain);
        let audio = |levels| AudioState {
            levels,
            ..Default::default()
        };
        let game =
            |instance, revision, gain| level(AudioRole::GamePlayback, instance, revision, gain);
        let chat = || level(AudioRole::ChatPlayback, 2, 1, 0.6);
        let mut state = Published::for_tests();
        state.audio_gates = AudioGates::RELEASED;
        state.replace(DiscoveryState::Available, vec![device.clone()]);
        state.audio_update(audio(vec![game(1, 1, 0.8), chat()]));
        let shown = |state: &Published| {
            let snapshot = state.astro_snapshot(&device.id, device.generation).unwrap();
            let references: Vec<_> = snapshot
                .routes
                .iter()
                .map(|route| route.reference_percent.unwrap().round())
                .collect();
            (
                snapshot.balance,
                snapshot.balance_reset_external,
                references,
            )
        };
        assert_eq!(shown(&state), (Some(0), false, vec![80.0, 60.0]));
        let ask = |intent| AstroOperation {
            contract_version: CONTRACT_VERSION,
            id: device.id.clone(),
            generation: device.generation,
            hid_generation: None,
            revision: 1,
            operation_id: 1,
            intent,
        };
        let to_chat = ask(AstroIntent::Balance {
            game_instance: 1,
            chat_instance: 2,
            position: 100,
        });
        let Some(Plan::Pair { references, .. }) = prepare(&state, &to_chat, true) else {
            panic!("balanço recusado com as duas saídas");
        };

        // The writer confirms the end: Game silent, both references kept.
        let mut session = state
            .balance_for(&device.id, device.generation)
            .unwrap()
            .clone();
        let mut confirmed = session.confirmed.clone();
        confirmed[0].gains = vec![0.0; 2];
        confirmed[0].revision = 2;
        state.audio = audio(vec![game(1, 2, 0.0), chat()]);
        session.confirm(100, references, confirmed);
        state.set_balance(&device.id, device.generation, session, None);
        state.refresh_balances();
        assert_eq!(shown(&state), (Some(100), false, vec![80.0, 60.0]));

        // Volume Game at the silent end only changes its reference.
        let volume = ask(AstroIntent::RouteGain {
            role: AudioRole::GamePlayback,
            instance: 1,
            revision: 2,
            percent: 40,
        });
        let Some(Plan::Pair {
            references,
            position: 100.0,
            ..
        }) = prepare(&state, &volume, true)
        else {
            panic!("o volume perdeu o balanço");
        };
        assert_eq!(references, [vec![0.4; 2], vec![0.6; 2]]);

        // Another mixer raises Game: neutral, with the audible gains as references.
        state.audio_update(audio(vec![game(1, 3, 0.5), chat()]));
        assert_eq!(shown(&state), (Some(0), true, vec![50.0, 60.0]));
        // A new instance of the route starts neutral, without the notice.
        state.audio_update(audio(vec![game(3, 1, 0.5), chat()]));
        assert_eq!(shown(&state), (Some(0), false, vec![50.0, 60.0]));
        assert!(
            prepare(&state, &to_chat, true).is_none(),
            "instância antiga"
        );
        // Without one of the routes there is no balance, only its volume.
        state.audio_update(audio(vec![chat()]));
        assert_eq!(shown(&state), (None, false, vec![60.0]));

        // Without the grant: the same routes, no position and nothing to ask for.
        state.audio_gates = AudioGates::default();
        state.audio_update(audio(vec![game(1, 1, 0.8), chat()]));
        assert_eq!(shown(&state), (None, false, vec![80.0, 60.0]));
        assert!(prepare(&state, &to_chat, true).is_none());
    }
}
