//! Silence of the Game output around a slot switch made by Alloy (REF-090).
//!
//! The headset clicks when it changes slot with sound playing and not in silence. The
//! audio worker lowers Game, the switch is sent, and the volume comes back. It runs on
//! that worker so that no other volume change of Alloy can land in between. These are
//! system volumes, never the headset, and Chat is not touched.

use std::sync::mpsc::TryRecvError;

use super::*;
use crate::inventory::volume_returns::Debt;
use alloy_core::astro::audio::same_gains;

/// Equal steps, so that the fade itself does not click.
const FADE: [f64; 5] = [0.8, 0.6, 0.4, 0.2, 0.0];
/// Between steps: longer than a PipeWire cycle of 1024 frames, which would merge them.
const STEP: Duration = Duration::from_millis(25);
/// What is already in the way to the headset plays out before the switch.
const LEAD: Duration = Duration::from_millis(100);
/// The base confirms the slot before the headset necessarily settled.
const TAIL: Duration = Duration::from_millis(120);
/// The volume comes back even if the switch never ends.
const LIMIT: Duration = Duration::from_secs(2);
/// The switch does not wait longer than this for the silence.
const PATIENCE: Duration = Duration::from_secs(1);
/// A volume key pressed during the silence steps up from zero, not from the volume of
/// the user. Below this, the volume before the switch is the one that comes back.
const NEAR_SILENCE: f64 = 0.01;
/// Attempts to give the volume back, and the wait for a reading before each one.
const ATTEMPTS: usize = 4;
const READING: Duration = Duration::from_millis(500);

/// Held by whoever switches the slot. The volume comes back when it is dropped.
pub(crate) struct QuietGame {
    ready: Receiver<()>,
    _hold: SyncSender<()>,
}

impl QuietGame {
    /// Whether Game is silent. Without it, the switch goes on as it always did.
    pub(crate) fn wait(&self) -> bool {
        self.ready.recv_timeout(PATIENCE).is_ok()
    }
}

pub(super) struct Request {
    id: DeviceId,
    generation: u32,
    ready: SyncSender<()>,
    released: Receiver<()>,
}

pub(super) fn request(id: DeviceId, generation: u32) -> (Request, QuietGame) {
    let (ready, silent) = sync_channel(1);
    let (hold, released) = sync_channel(0);
    (
        Request {
            id,
            generation,
            ready,
            released,
        },
        QuietGame {
            ready: silent,
            _hold: hold,
        },
    )
}

impl Request {
    fn abandoned(&self) -> bool {
        self.released.try_recv() == Err(TryRecvError::Disconnected)
    }

    fn target(&self, state: &Published) -> Option<AudioTarget> {
        audio_target(state, &self.id, self.generation, AudioRole::GamePlayback)
    }

    fn hold(&self, stopping: impl Fn() -> bool) {
        let until = Instant::now() + LIMIT;
        while !self.abandoned() && !stopping() && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

pub(super) fn run(
    published: &Mutex<Published>,
    request: &Request,
    write: impl Fn(AudioTarget, Vec<f64>) -> Result<RouteReading, WriteError>,
    stopping: impl Fn() -> bool,
) {
    if request.abandoned() {
        return;
    }
    let (target, debt, _guard) = {
        let mut state = published.lock().unwrap();
        let gates = state.audio_gates;
        if gates.validation || !gates.allows(Control::Gain(AudioRole::GamePlayback)) {
            return;
        }
        let Some(target) = request.target(&state) else {
            return;
        };
        if target.observed.muted || peak(&target.observed.gains) == 0.0 {
            return;
        }
        let Some((node, _)) =
            state.node_of(&request.id, request.generation, AudioRole::GamePlayback)
        else {
            return;
        };
        // The switch already holds the device lock; this shares it.
        let Ok(guard) = state.hold_physical(&request.id, request.generation) else {
            return;
        };
        let debt = Debt {
            node,
            role: AudioRole::GamePlayback,
            // After a crash the balance starts at neutral, so its own volume is due.
            reference: state
                .balance_for(&request.id, request.generation)
                .and_then(|balance| balance.owed(PairRoute::Game))
                .map_or_else(|| target.observed.gains.clone(), <[f64]>::to_vec),
            gains: FADE
                .iter()
                .map(|part| target.observed.gains.iter().map(|v| v * part).collect())
                .collect(),
        };
        state.hush = Some(debt.clone());
        state.save_volume_returns();
        (target, debt, guard)
    };
    let original = target.observed.gains.clone();
    if fade(&write, target, debt.gains.iter().cloned()) {
        thread::sleep(LEAD);
        let _ = request.ready.send(());
        request.hold(stopping);
        thread::sleep(TAIL);
    }
    let returned = give_back(published, request, &write, &original, &debt);

    let mut state = published.lock().unwrap();
    state.hush = None;
    state.refresh_balances();
    if !returned {
        eprintln!("Volume Game ainda baixo depois da troca de slot; nova tentativa a seguir.");
        // The same path as a volume left low by a crash.
        if let Some(balance) = state.balance_mut(&request.id, request.generation) {
            balance.recover(PairRoute::Game, debt.reference);
            if let Some(wake) = &state.recovery {
                wake();
            }
        } else {
            state.volume_returns.owe(debt);
        }
        state.save_volume_returns();
    }
    state.follow_headset();
    state.audio_epoch = state.audio_epoch.wrapping_add(1);
    state.astro_changed(None);
}

/// Whether every step was confirmed.
fn fade(
    write: &impl Fn(AudioTarget, Vec<f64>) -> Result<RouteReading, WriteError>,
    mut target: AudioTarget,
    steps: impl Iterator<Item = Vec<f64>>,
) -> bool {
    for gains in steps {
        let started = Instant::now();
        let Ok(reading) = write(target.clone(), gains) else {
            return false;
        };
        target.observed = reading;
        thread::sleep(STEP.saturating_sub(started.elapsed()));
    }
    true
}

/// Whether Game no longer has a volume of the fade: it is back, or someone chose another.
fn give_back(
    published: &Mutex<Published>,
    request: &Request,
    write: &impl Fn(AudioTarget, Vec<f64>) -> Result<RouteReading, WriteError>,
    original: &[f64],
    debt: &Debt,
) -> bool {
    for attempt in 0..ATTEMPTS {
        // A refused write drops the reading until PipeWire answers again.
        let until = Instant::now() + READING;
        let target = loop {
            if let Some(target) = request.target(&published.lock().unwrap()) {
                break Some(target);
            }
            if Instant::now() >= until {
                break None;
            }
            thread::sleep(Duration::from_millis(10));
        };
        let Some(target) = target else {
            continue;
        };
        let now = &target.observed.gains;
        let lowered = debt.gains.iter().any(|gains| same_gains(gains, now));
        if same_gains(now, original) || !lowered && peak(now) >= NEAR_SILENCE {
            return true;
        }
        // One fade; after any surprise, straight to the volume.
        let skipped = if attempt == 0 && lowered {
            debt.gains
                .iter()
                .rev()
                .filter(|gains| peak(gains) > peak(now))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        if fade(
            write,
            target,
            skipped.into_iter().chain([original.to_vec()]),
        ) {
            return true;
        }
    }
    false
}
