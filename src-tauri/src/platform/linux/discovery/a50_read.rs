//! Read-only A50 worker. The desktop opens hidraw only for an opted-in process.

use std::{
    collections::BTreeSet,
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use alloy_core::{
    Availability, ConnectionState, DeviceSnapshot, TransportAccess,
    astro::{
        AstroActivity,
        telemetry::{ReadSchedule, ReadScope, Telemetry, observe},
        transport::{Context, Gates, HidSession},
    },
    inventory::Supervisor,
    operations::OperationError,
};

use super::a50_hid::{HidRaw, NodePath};
use crate::inventory::{Published, astro::HidReading};

const READ_ONLY: Gates = Gates {
    read: true,
    sidetone: false,
    noise_gate: false,
    alerts: false,
};

#[derive(Clone, PartialEq, Eq)]
struct Target {
    path: NodePath,
    usb_token: String,
    hid_token: String,
    context: Context,
}

#[derive(Clone, Default)]
struct Input {
    targets: Vec<Target>,
    activity: AstroActivity,
    stop: bool,
    version: u64,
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
            true
        });
    }

    pub(super) fn clear(&self) {
        self.modify(|state| {
            let changed = !state.targets.is_empty();
            state.targets.clear();
            changed
        });
    }

    pub(super) fn set_activity(&self, activity: AstroActivity) {
        self.modify(|state| {
            if state.activity == activity {
                return false;
            }
            state.activity = activity;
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

    fn authorizes(&self, target: &Target) -> bool {
        let input = self.0.0.lock().unwrap();
        !input.stop
            && scope(&input.activity, &target.context) != ReadScope::Hidden
            && input.targets.contains(target)
    }
}

pub(super) struct Reader {
    pub(super) targets: ReadTargets,
    thread: Option<JoinHandle<()>>,
}

impl Reader {
    pub(super) fn start(shared: Arc<Mutex<Published>>) -> Option<Self> {
        let targets = ReadTargets::default();
        let worker = targets.clone();
        let thread = thread::Builder::new()
            .name("alloy-astro-read".into())
            .spawn(move || run(&worker, &shared))
            .ok()?;
        Some(Self {
            targets,
            thread: Some(thread),
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.targets.modify(|state| {
            state.stop = true;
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
}

fn run(control: &ReadTargets, shared: &Mutex<Published>) {
    let (state, wake) = &*control.0;
    let mut sessions: Vec<(Target, ReadSession)> = Vec::new();
    // A new fd or an ACL change on the same USB incarnation cannot disambiguate a
    // late untagged response. Retain these exclusions for the life of the worker.
    let mut retired_usb = BTreeSet::new();
    loop {
        let input = state.lock().unwrap().clone();
        if input.stop {
            break;
        }
        sessions.retain(|(target, _)| input.targets.contains(target));
        for target in input.targets {
            if !sessions.iter().any(|(known, _)| *known == target) {
                sessions.push((target, ReadSession::default()));
            }
        }
        let next = sessions
            .iter_mut()
            .filter_map(|(target, session)| {
                session.poll(
                    target,
                    scope(&input.activity, &target.context),
                    control,
                    shared,
                    &mut retired_usb,
                )
            })
            .min();
        let guard = state.lock().unwrap();
        let same = |current: &mut Input| current.version == input.version && !current.stop;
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
        AstroActivity::Device { id, generation }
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
        retired_usb: &mut BTreeSet<String>,
    ) -> Option<Instant> {
        let now = Instant::now();
        if retired_usb.contains(&target.usb_token) || retired_usb.len() >= 32 {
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
        if !control.authorizes(target) {
            return expiry(self);
        }
        if self.handle.is_none() {
            let authority = control.clone();
            let selected = target.clone();
            match HidRaw::open(
                target.path.clone(),
                target.usb_token.clone(),
                &target.hid_token,
                target.context.clone(),
                move || authority.authorizes(&selected),
            ) {
                Ok(io) => self.handle = Some(HidSession::new(target.context.clone(), io)),
                Err(error) => {
                    self.defer(availability(error), now);
                    self.publish(target, shared, availability(error), now);
                    return expiry(self).into_iter().chain(self.retry).min();
                }
            }
        }
        let result = observe(
            self.handle.as_mut().expect("handle do A50"),
            &target.context,
            READ_ONLY,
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
                retired_usb.insert(target.usb_token.clone());
                self.publish(target, shared, availability(error), now);
                None
            }
        }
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
