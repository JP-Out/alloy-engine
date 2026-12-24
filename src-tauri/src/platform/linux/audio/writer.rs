//! Event-loop side of the ASTRO audio writer. Only verified audio resources enter this path.

use std::{
    cell::RefCell,
    io::Write,
    os::unix::net::UnixStream,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
    },
    time::Instant,
};

use alloy_core::{
    AudioRole, DeviceId,
    astro::audio::{PairRoute, PairWriter, RouteReading, WriteError},
};
use pipewire as pw;
use pw::spa::{param::ParamType, pod::Pod};

use super::{
    Proxy,
    graph::{Graph, Levels, levels},
    write_props::Effect,
};
use crate::inventory::AudioState;

#[derive(Clone, Debug)]
pub(crate) struct AudioTarget {
    pub id: DeviceId,
    pub generation: u32,
    pub role: AudioRole,
    pub observed: RouteReading,
    pub last_nonzero: Option<Vec<f64>>,
    pub require_idle: bool,
}

pub(super) struct Message {
    target: AudioTarget,
    peer: Option<AudioTarget>,
    effect: Effect,
    deadline: Instant,
    response: SyncSender<Result<RouteReading, WriteError>>,
    permit: Box<dyn Fn() -> bool + Send>,
}

#[derive(Clone)]
pub(crate) struct Sender {
    queue: SyncSender<Message>,
    wake: Arc<UnixStream>,
}

impl Sender {
    pub(super) fn new(wake: UnixStream) -> (Self, Receiver<Message>) {
        let (queue, incoming) = sync_channel(1);
        (
            Self {
                queue,
                wake: Arc::new(wake),
            },
            incoming,
        )
    }

    pub(crate) fn set(
        &self,
        target: AudioTarget,
        effect: Effect,
        deadline: Instant,
        permit: impl Fn() -> bool + Send + 'static,
    ) -> Result<RouteReading, WriteError> {
        self.set_checked(target, None, effect, deadline, permit)
    }

    pub(super) fn set_checked(
        &self,
        target: AudioTarget,
        peer: Option<AudioTarget>,
        effect: Effect,
        deadline: Instant,
        permit: impl Fn() -> bool + Send + 'static,
    ) -> Result<RouteReading, WriteError> {
        let wait = deadline
            .checked_duration_since(Instant::now())
            .ok_or(WriteError::Timeout)?;
        let (response, confirmed) = sync_channel(1);
        self.queue
            .try_send(Message {
                target,
                peer,
                effect,
                deadline,
                response,
                permit: Box::new(permit),
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => WriteError::Conflict,
                TrySendError::Disconnected(_) => WriteError::Unavailable,
            })?;
        let _ = (&*self.wake).write(&[1]);
        confirmed
            .recv_timeout(wait)
            .map_err(|_| WriteError::Timeout)?
    }
}

#[cfg(test)]
impl Sender {
    /// A writer without PipeWire: `serve` stands in for the outputs.
    pub(crate) fn served(
        serve: impl Fn(&AudioTarget, &Effect) -> Result<RouteReading, WriteError> + Send + 'static,
    ) -> Self {
        let (wake, _) = UnixStream::pair().unwrap();
        let (sender, incoming) = Self::new(wake);
        std::thread::spawn(move || {
            for message in incoming {
                let result = if (message.permit)() {
                    serve(&message.target, &message.effect)
                } else {
                    Err(WriteError::Unavailable)
                };
                let _ = message.response.send(result);
            }
        });
        sender
    }
}

impl Message {
    pub(super) fn start(
        self,
        graph: &Graph,
        state: &AudioState,
        proxies: &std::collections::BTreeMap<u32, Proxy>,
        registry: &pw::registry::Registry,
    ) -> Option<Pending> {
        match self.open(graph, state, proxies, registry) {
            Ok(probe) => Some(Pending {
                message: self,
                probe,
            }),
            Err(error) => {
                let _ = self.response.send(Err(error));
                None
            }
        }
    }

    fn open(
        &self,
        graph: &Graph,
        state: &AudioState,
        proxies: &std::collections::BTreeMap<u32, Proxy>,
        registry: &pw::registry::Registry,
    ) -> Result<Probe, WriteError> {
        if !(self.permit)() {
            return Err(WriteError::Unavailable);
        }
        if Instant::now() >= self.deadline {
            return Err(WriteError::Timeout);
        }
        if matches!(self.effect, Effect::MicMute(_)) && self.target.role != AudioRole::Microphone {
            return Err(WriteError::Unavailable);
        }
        if let Some(peer) = &self.peer
            && !current(state, peer).is_some_and(|reading| reading == peer.observed)
        {
            return Err(WriteError::Conflict);
        }
        let observed = current(state, &self.target).ok_or(WriteError::Unavailable)?;
        if observed != self.target.observed {
            return Err(WriteError::Conflict);
        }
        let id = graph
            .active_level_instances()
            .find_map(|(id, instance)| (instance == self.target.observed.instance).then_some(id))
            .ok_or(WriteError::Unavailable)?;
        if self.target.require_idle && graph.has_links(id) {
            return Err(WriteError::Unavailable);
        }
        let Some(
            proxy @ Proxy::Node {
                binding,
                _proxy: writer,
                ..
            },
        ) = proxies.get(&id)
        else {
            return Err(WriteError::Unavailable);
        };
        if !proxy.allows_props_write() {
            return Err(WriteError::Unavailable);
        }
        if let Some(peer) = &self.peer {
            let other = graph
                .active_level_instances()
                .find_map(|(id, instance)| (instance == peer.observed.instance).then_some(id))
                .ok_or(WriteError::Unavailable)?;
            if !proxies.get(&other).is_some_and(Proxy::allows_props_write)
                || (peer.require_idle && graph.has_links(other))
            {
                return Err(WriteError::Unavailable);
            }
        }
        let bytes = self
            .effect
            .encode(&observed)
            .ok_or(WriteError::Unavailable)?;
        let pod = Pod::from_bytes(&bytes).ok_or(WriteError::Unavailable)?;

        // The original writer proxy is already bound to the verified object.
        // A separate reply proxy avoids consuming a queued subscription update
        // from before this operation as its readback.
        let probe: pw::node::Node = registry
            .bind(binding)
            .map_err(|_| WriteError::Unavailable)?;
        let received = Rc::new(RefCell::new(None));
        let listener = probe
            .add_listener_local()
            .param({
                let received = received.clone();
                move |_, kind, index, _, pod| {
                    if kind == ParamType::Props
                        && index == 0
                        && let Some(reading) = pod.and_then(levels)
                    {
                        *received.borrow_mut() = Some(reading);
                    }
                }
            })
            .register();
        if !(self.permit)() {
            return Err(WriteError::Unavailable);
        }
        if Instant::now() >= self.deadline {
            return Err(WriteError::Timeout);
        }
        writer.set_param(ParamType::Props, 0, pod);
        probe.subscribe_params(&[ParamType::Props]);
        Ok(Probe {
            node: id,
            _listener: listener,
            _proxy: probe,
            received,
        })
    }
}

struct Probe {
    node: u32,
    _listener: pw::node::NodeListener,
    _proxy: pw::node::Node,
    received: Rc<RefCell<Option<Levels>>>,
}

pub(super) struct Pending {
    message: Message,
    probe: Probe,
}

impl Pending {
    pub(super) fn deadline(&self) -> Instant {
        self.message.deadline
    }

    pub(super) fn poll(
        &self,
        state: &AudioState,
        graph: &mut Graph,
    ) -> Option<Result<RouteReading, WriteError>> {
        let result = self.readback(state, graph)?;
        if result.is_err() {
            graph.invalidate_level_instance(self.probe.node, self.message.target.observed.instance);
        }
        Some(result)
    }

    fn readback(
        &self,
        state: &AudioState,
        graph: &mut Graph,
    ) -> Option<Result<RouteReading, WriteError>> {
        if Instant::now() >= self.message.deadline {
            return Some(Err(WriteError::Timeout));
        }
        let observed = current(state, &self.message.target);
        let original = &self.message.target.observed;
        let Some(observed) = observed else {
            #[cfg(test)]
            if self.message.target.require_idle {
                let instance_active = graph
                    .active_level_instances()
                    .any(|(id, instance)| id == self.probe.node && instance == original.instance);
                eprintln!("readback: route-absent; current instance active: {instance_active}");
            }
            return Some(Err(WriteError::Conflict));
        };
        if self.message.target.require_idle && graph.has_links(self.probe.node) {
            #[cfg(test)]
            eprintln!("readback: route-in-use");
            return Some(Err(WriteError::Conflict));
        }
        if let Some(peer) = &self.message.peer
            && (current(state, peer).as_ref() != Some(&peer.observed)
                || (peer.require_idle
                    && !graph.active_level_instances().any(|(id, instance)| {
                        instance == peer.observed.instance && !graph.has_links(id)
                    })))
        {
            return Some(Err(WriteError::Conflict));
        }
        if let Some(fresh) = self.probe.received.borrow_mut().take() {
            let readback = fresh.as_reading(original.instance, observed.revision)?;
            match assess_readback(&self.message.effect, original, &observed, &readback)? {
                Ok(()) => {}
                Err(error) => {
                    #[cfg(test)]
                    if self.message.target.require_idle {
                        eprintln!(
                            "readback: divergent; monitored gains {:?}, mute {}, revision {}; probe gains {:?}, mute {}",
                            observed.gains,
                            observed.muted,
                            observed.revision,
                            readback.gains,
                            readback.muted
                        );
                    }
                    return Some(Err(error));
                }
            }
            graph.update_levels(self.probe.node, original.instance, Some(fresh));
            return Some(
                graph
                    .confirmed_levels(self.probe.node, original.instance)
                    .ok_or(WriteError::Unconfirmed),
            );
        }
        None
    }

    pub(super) fn finish(self, result: Result<RouteReading, WriteError>) {
        let _ = self.message.response.send(result);
    }
}

fn assess_readback(
    effect: &Effect,
    original: &RouteReading,
    observed: &RouteReading,
    readback: &RouteReading,
) -> Option<Result<(), WriteError>> {
    use alloy_core::astro::audio::same_gains;

    if observed != original && !effect.confirmed(original, observed) {
        return Some(Err(WriteError::Conflict));
    }
    if effect.confirmed(original, readback) {
        return Some(Ok(()));
    }
    // The isolated subscription can send its initial value before the device
    // publishes an asynchronous set. Keep waiting within the same deadline.
    if readback.instance == original.instance
        && readback.muted == original.muted
        && same_gains(&readback.gains, &original.gains)
    {
        return None;
    }
    Some(Err(WriteError::Unconfirmed))
}

fn current(state: &AudioState, target: &AudioTarget) -> Option<RouteReading> {
    let route = &state
        .levels
        .iter()
        .find(|entry| {
            entry.id == target.id
                && entry.generation == target.generation
                && entry.route.role == target.role
                && entry.route.instance == target.observed.instance
        })?
        .route;
    Some(RouteReading {
        instance: route.instance,
        revision: route.revision,
        gains: route.channels.clone()?,
        muted: route.muted?,
    })
}

pub(crate) struct AudioPair<'a> {
    pub sender: &'a Sender,
    pub targets: [AudioTarget; 2],
    pub observe: &'a dyn Fn() -> AudioState,
    pub permit: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl PairWriter for AudioPair<'_> {
    fn read_pair(&mut self, deadline: Instant) -> Result<[RouteReading; 2], WriteError> {
        if Instant::now() >= deadline {
            return Err(WriteError::Timeout);
        }
        let audio = (self.observe)();
        Ok([
            current(&audio, &self.targets[0]).ok_or(WriteError::Conflict)?,
            current(&audio, &self.targets[1]).ok_or(WriteError::Conflict)?,
        ])
    }

    fn write_gain(
        &mut self,
        route: PairRoute,
        expected: &[RouteReading; 2],
        gain: &[f64],
        deadline: Instant,
    ) -> Result<RouteReading, WriteError> {
        let index = match route {
            PairRoute::Game => 0,
            PairRoute::Chat => 1,
        };
        let opposite = 1 - index;
        let mut destination = self.targets[index].clone();
        destination.observed = expected[index].clone();
        let mut peer = self.targets[opposite].clone();
        peer.observed = expected[opposite].clone();
        let permit = self.permit.clone();
        self.sender.set_checked(
            destination,
            Some(peer),
            Effect::Gains(gain.to_vec()),
            deadline,
            move || permit(),
        )
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use alloy_core::{
        Availability,
        astro::{AstroAccess, AstroAudioRoute},
    };
    use pw::{permissions::PermissionFlags, registry::GlobalObject, types::ObjectType};
    use std::{cell::Cell, collections::BTreeMap, time::Duration};

    pub(in crate::platform::linux::audio) fn exercise_isolated_source(
        loop_: &pw::loop_::Loop,
        registry: &pw::registry::Registry,
        graph: &RefCell<Graph>,
        id: u32,
        version: u32,
        permissions: PermissionFlags,
    ) -> RouteReading {
        let binding = GlobalObject {
            id,
            permissions,
            type_: ObjectType::Node,
            version,
            props: None,
        };
        let proxy: pw::node::Node = registry.bind(&binding).unwrap();
        let writable = Rc::new(Cell::new(false));
        let listener = proxy
            .add_listener_local()
            .info({
                let writable = writable.clone();
                move |info| {
                    writable.set(info.params().iter().any(|param| {
                        param.id() == ParamType::Props
                            && param
                                .flags()
                                .contains(pw::spa::param::ParamInfoFlags::READWRITE)
                    }));
                }
            })
            .register();
        let proxies = BTreeMap::from([(
            id,
            Proxy::Node {
                _listener: listener,
                _proxy: proxy,
                binding,
                writable,
                serial: None,
            },
        )]);
        let deadline = Instant::now() + Duration::from_secs(1);
        while !proxies[&id].allows_props_write() {
            assert!(
                Instant::now() < deadline,
                "fonte virtual sem Props gravável"
            );
            loop_.iterate(pw::loop_::Timeout::Finite(Duration::from_millis(10)));
        }
        let device = DeviceId::from_verified_key("virtual-fixture").unwrap();
        let mut confirmed = graph.borrow().confirmed_levels(id, 1).unwrap();
        for effect in [
            Effect::Gains(vec![0.99]),
            Effect::Gains(vec![1.0]),
            Effect::MicMute(true),
            Effect::MicMute(false),
        ] {
            let before = confirmed;
            let original = crate::inventory::AudioReading {
                id: device.clone(),
                generation: 1,
                writable: true,
                system_default: false,
                idle: true,
                last_nonzero: Some(before.gains.clone()),
                node: None,
                route: AstroAudioRoute {
                    role: AudioRole::Microphone,
                    instance: before.instance,
                    revision: before.revision,
                    channels: Some(before.gains.clone()),
                    reference_percent: Some(before.gains[0] * 100.0),
                    muted: Some(before.muted),
                    access: AstroAccess::unavailable(Availability::Available),
                    mute_access: AstroAccess::unavailable(Availability::Available),
                },
            };
            let state = AudioState {
                levels: vec![original],
                ..AudioState::default()
            };
            let (response, _result) = sync_channel(1);
            let request = Message {
                target: AudioTarget {
                    id: device.clone(),
                    generation: 1,
                    role: AudioRole::Microphone,
                    observed: before.clone(),
                    last_nonzero: Some(before.gains.clone()),
                    require_idle: true,
                },
                peer: None,
                effect: effect.clone(),
                deadline: Instant::now() + Duration::from_millis(500),
                response,
                permit: Box::new(|| true),
            };
            let pending = request
                .start(&graph.borrow(), &state, &proxies, registry)
                .expect("escrita virtual não iniciou");
            confirmed = loop {
                loop_.iterate(pw::loop_::Timeout::Finite(Duration::from_millis(10)));
                if let Some(result) = pending.poll(&state, &mut graph.borrow_mut()) {
                    let result = result.expect("escrita virtual não confirmada por releitura");
                    pending.finish(Ok(result.clone()));
                    break result;
                }
            };
            assert!(effect.confirmed(&before, &confirmed));
        }
        confirmed
    }

    #[test]
    fn a_stale_initial_readback_waits_but_never_confirms_or_replaces_an_external_change() {
        let original = RouteReading {
            instance: 4,
            revision: 20,
            gains: vec![1.0],
            muted: false,
        };
        let effect = Effect::Gains(vec![0.99]);
        let own = RouteReading {
            revision: 21,
            gains: vec![0.99],
            ..original.clone()
        };
        let external = RouteReading {
            muted: true,
            ..own.clone()
        };
        assert_eq!(
            assess_readback(&effect, &original, &original, &original),
            None
        );
        assert_eq!(
            assess_readback(&effect, &original, &own, &own),
            Some(Ok(()))
        );
        assert_eq!(
            assess_readback(&effect, &original, &external, &own),
            Some(Err(WriteError::Conflict))
        );
        assert_eq!(
            assess_readback(&effect, &original, &original, &external),
            Some(Err(WriteError::Unconfirmed))
        );
    }
}
