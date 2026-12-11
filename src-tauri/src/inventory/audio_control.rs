//! Backend authority for ASTRO system audio, independent of renderer lifetime.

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
    AudioRole, Availability, CONTRACT_VERSION, InventorySource,
    astro::{
        AstroActivity, AstroAudioRoute, AstroIntent, AstroOperation, AstroOutcome,
        audio::{
            BalanceSession, COALESCE_INTERVAL, PairOutcome, RouteReading, WriteError, apply_pair,
            mix_gains, peak, resize_channels,
        },
    },
};

use super::Published;

const WRITER_DEADLINE: Duration = Duration::from_millis(500);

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
    const RELEASED: Self = Self {
        game_gain: true,
        chat_gain: true,
        microphone_gain: true,
        microphone_mute: true,
        balance: true,
        validation: false,
    };

    /// Stable profile: the gains and mute of Gates C and D. The balance of
    /// Gate E remains Experimental and outside the release.
    pub(super) const STABLE: Self = Self {
        balance: false,
        ..Self::RELEASED
    };

    pub(super) fn for_process() -> Self {
        use crate::capabilities::Grant;
        match &crate::capabilities::process().audio {
            Grant::Denied => Self::default(),
            Grant::Profile => Self::STABLE,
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

pub(super) struct AudioControl {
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
    loop {
        let job = {
            let mut state = queue.lock().unwrap();
            loop {
                if state.stop {
                    return;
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
                state = wake.wait(state).unwrap();
            }
        };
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

fn audio_target(
    state: &Published,
    request: &AstroOperation,
    role: AudioRole,
) -> Option<AudioTarget> {
    let device = state.snapshot.devices.iter().find(|device| {
        device.id == request.id
            && device.generation == request.generation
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
        position: i16,
    },
}

struct Confirmation {
    readings: Vec<(AudioRole, RouteReading)>,
    balance: Option<BalanceSession>,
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
                            balance: Some(balance),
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
    let get = |role| audio_target(state, request, role);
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
                && balance.position != 0
            {
                let pair = [get(AudioRole::GamePlayback)?, get(AudioRole::ChatPlayback)?];
                let index = usize::from(role == AudioRole::ChatPlayback);
                let mut references = balance.references.clone();
                references[index] =
                    resize_channels(&references[index], route.last_nonzero.as_deref(), percent)?;
                return Some(Plan::Pair {
                    routes: Box::new(pair),
                    references,
                    position: balance.position,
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
            if game_instance != game.observed.instance || chat_instance != chat.observed.instance {
                return None;
            }
            if state.audio_gates.validation
                && (balance
                    .references
                    .iter()
                    .any(|channels| peak(channels) != 1.0)
                    || (balance.position != 0 && position != 0))
            {
                return None;
            }
            Some(Plan::Pair {
                routes: Box::new([game, chat]),
                references: balance.references.clone(),
                position,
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
                audio_target(state, request, *role).is_some_and(|route| route.observed == *reading)
            }) =>
        {
            if let Some(balance) = confirmed.balance {
                state.set_balance(&request.id, request.generation, balance);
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
                state.astro_changed(Some(request.operation_id));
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
mod tests {
    use super::*;
    use alloy_core::DeviceId;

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
    fn the_stable_profile_keeps_the_experimental_balance_out() {
        let stable = AudioGates::STABLE;
        for control in [
            Control::Gain(AudioRole::GamePlayback),
            Control::Gain(AudioRole::ChatPlayback),
            Control::Gain(AudioRole::Microphone),
            Control::MicMute,
        ] {
            assert!(stable.allows(control));
        }
        assert!(!stable.allows(Control::Balance) && !stable.can_balance());
        // Trial limits belong to the Development validation mode only.
        assert!(!stable.validation);
        // Nothing is granted before the process resolves its release grants.
        assert_eq!(AudioGates::for_process(), AudioGates::default());
    }
}
