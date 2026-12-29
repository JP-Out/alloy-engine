//! Event-driven PipeWire observation with individually gated ASTRO operations.

mod graph;
pub(crate) mod meter;
#[cfg(test)]
pub(crate) mod reconnect_bench;
mod recovery;
#[cfg(test)]
mod write_bench;
pub(crate) mod write_props;
pub(crate) mod writer;

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io::{Read, Write},
    os::unix::net::UnixStream,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use alloy_core::{
    ServiceStatus,
    astro::{AstroMeterFrame, audio::WriteError},
    inventory::{AudioTarget, Supervisor},
};
use graph::{Graph, card, endpoint, levels, profile_index, route};
use pipewire as pw;
use pw::{
    proxy::ProxyT,
    registry::GlobalObject,
    spa::{
        param::{ParamInfoFlags, ParamType},
        utils::dict::DictRef,
    },
    types::ObjectType,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
};

use crate::inventory::{AudioState, Published};

type Connections = BTreeMap<String, AudioTarget>;

#[derive(Default, Clone)]
pub struct UsbTargets(Arc<Mutex<TargetState>>);

#[derive(Default)]
struct TargetState {
    connections: Connections,
    wake: Option<UnixStream>,
    needs_recheck: bool,
}

impl UsbTargets {
    pub fn replace(&self, supervisor: &Supervisor) {
        self.update(supervisor.astro_sessions());
    }

    pub fn clear(&self) {
        self.update(BTreeMap::new());
    }

    fn update(&self, connections: Connections) {
        let mut target = self.0.lock().unwrap();
        if target.connections != connections || target.needs_recheck {
            target.connections = connections;
            if let Some(wake) = &target.wake {
                let _ = (&*wake).write(&[1]);
            }
        }
    }
}

pub struct Observer {
    wake: UnixStream,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    writer: writer::Sender,
    meter: Arc<meter::Control>,
}

impl Observer {
    pub fn start(shared: Arc<Mutex<Published>>, targets: UsbTargets) -> Option<Self> {
        let (wake, incoming) = UnixStream::pair().ok()?;
        wake.set_nonblocking(true).ok()?;
        incoming.set_nonblocking(true).ok()?;
        targets.0.lock().unwrap().wake = Some(wake.try_clone().ok()?);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let (writer, effects) = writer::Sender::new(wake.try_clone().ok()?);
        let meter = Arc::new(meter::Control::new(wake.try_clone().ok()?));
        let worker_meter = meter.clone();
        let thread = thread::Builder::new()
            .name("alloy-pipewire".into())
            .spawn(move || {
                let mut backoff = 1;
                while !worker_stop.load(Ordering::Acquire) {
                    let (status, ran) = observe(
                        &incoming,
                        &worker_stop,
                        &shared,
                        &targets,
                        &effects,
                        &worker_meter,
                    );
                    shared.lock().unwrap().audio_update(AudioState {
                        pipewire: Some(status),
                        wireplumber: Some(ServiceStatus::Unknown),
                        ..Default::default()
                    });
                    if worker_stop.load(Ordering::Acquire) {
                        break;
                    }
                    if ran {
                        backoff = 1;
                    }
                    wait_before_retry(&incoming, &worker_stop, backoff);
                    backoff = (backoff * 2).min(30);
                }
            })
            .ok()?;
        Some(Self {
            wake,
            stop,
            thread: Some(thread),
            writer,
            meter,
        })
    }

    pub fn writer(&self) -> writer::Sender {
        self.writer.clone()
    }
    pub fn meter(&self) -> Arc<meter::Control> {
        self.meter.clone()
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = (&self.wake).write(&[1]);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn wait_before_retry(incoming: &UnixStream, stop: &AtomicBool, seconds: u64) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while !stop.load(Ordering::Acquire) {
        let remaining = until.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let timeout = Timespec {
            tv_sec: remaining.as_secs() as i64,
            tv_nsec: remaining.subsec_nanos().into(),
        };
        match poll(&mut [PollFd::new(incoming, PollFlags::IN)], Some(&timeout)) {
            Ok(0) => break,
            Ok(_) => {
                let _ = (&*incoming).read(&mut [0; 256]);
            }
            Err(Errno::INTR) => {}
            Err(_) => break,
        }
    }
}

enum Proxy {
    Device {
        _listener: pw::device::DeviceListener,
        _proxy: pw::device::Device,
    },
    Node {
        _listener: pw::node::NodeListener,
        _proxy: pw::node::Node,
        binding: GlobalObject<&'static DictRef>,
        writable: Rc<Cell<bool>>,
        serial: Option<u64>,
    },
    Client {
        _listener: pw::client::ClientListener,
        _proxy: pw::client::Client,
    },
    Metadata {
        _listener: pw::metadata::MetadataListener,
        _proxy: pw::metadata::Metadata,
    },
}

impl Proxy {
    fn allows_props_write(&self) -> bool {
        matches!(self, Self::Node { binding, writable, .. } if writable.get()
            && binding.permissions.contains(pw::permissions::PermissionFlags::W | pw::permissions::PermissionFlags::X))
    }
}

struct LevelSubscription {
    _listener: pw::node::NodeListener,
    _proxy_listener: pw::proxy::ProxyListener,
    _proxy: pw::node::Node,
    status: Rc<Cell<recovery::Status>>,
}

impl LevelSubscription {
    fn bind(
        registry: &pw::registry::Registry,
        binding: &GlobalObject<&DictRef>,
        graph: &Rc<RefCell<Graph>>,
        instance: u32,
    ) -> Option<Self> {
        let proxy: pw::node::Node = registry.bind(binding).ok()?;
        let graph = graph.clone();
        let id = binding.id;
        let status = Rc::new(Cell::new(recovery::Status::Waiting));
        let _proxy_listener = proxy
            .upcast_ref()
            .add_listener_local()
            .removed({
                let status = status.clone();
                let graph = graph.clone();
                move || {
                    status.set(recovery::Status::Failed);
                    graph.borrow_mut().update_levels(id, instance, None);
                }
            })
            .error({
                let status = status.clone();
                let graph = graph.clone();
                move |_, _, _| {
                    status.set(recovery::Status::Failed);
                    graph.borrow_mut().update_levels(id, instance, None);
                }
            })
            .register();
        // Bind Props on its own proxy for this observation. PipeWire dispatches
        // events by client proxy ID, which it releases after core remove_id.
        // The original registry ID can survive a change of profile or route.
        let listener = proxy
            .add_listener_local()
            .param({
                let status = status.clone();
                move |_, kind, index, _, pod| {
                    if kind == ParamType::Props
                        && index == 0
                        && status.get() != recovery::Status::Failed
                    {
                        let reading = pod.and_then(levels);
                        if reading.is_some() {
                            status.set(recovery::Status::Ready);
                        }
                        graph.borrow_mut().update_levels(id, instance, reading);
                    }
                }
            })
            .register();
        // The native subscription first returns the current Props, then changes.
        proxy.subscribe_params(&[ParamType::Props]);
        Some(Self {
            _listener: listener,
            _proxy_listener,
            _proxy: proxy,
            status,
        })
    }
}

fn bind(
    registry: &pw::registry::Registry,
    global: &pw::registry::GlobalObject<&DictRef>,
    graph: &Rc<RefCell<Graph>>,
) -> Option<Proxy> {
    let id = global.id;
    let props = global.props?;
    let graph = graph.clone();
    match global.type_ {
        ObjectType::Device if props.get("media.class") == Some("Audio/Device") => {
            let proxy: pw::device::Device = registry.bind(global).ok()?;
            let listener = proxy
                .add_listener_local()
                .info({
                    let graph = graph.clone();
                    move |info| {
                        if info
                            .change_mask()
                            .contains(pw::device::DeviceChangeMask::PROPS)
                        {
                            graph
                                .borrow_mut()
                                .update_card(id, info.props().and_then(card));
                        }
                        if info
                            .change_mask()
                            .contains(pw::device::DeviceChangeMask::PARAMS)
                        {
                            graph.borrow_mut().request_routes(id);
                        }
                    }
                })
                .param(move |_, kind, index, _, pod| {
                    let mut graph = graph.borrow_mut();
                    if !graph.can_observe_routes(id) {
                        return;
                    }
                    if kind == ParamType::Profile {
                        graph.observe_profile(id, pod.and_then(profile_index));
                    } else if kind == ParamType::Route && index < 32 {
                        graph.update_route(id, pod.and_then(route));
                    }
                })
                .register();
            Some(Proxy::Device {
                _listener: listener,
                _proxy: proxy,
            })
        }
        ObjectType::Node
            if matches!(
                props.get("media.class"),
                Some("Audio/Sink" | "Audio/Source")
            ) =>
        {
            let proxy: pw::node::Node = registry.bind(global).ok()?;
            let writable = Rc::new(Cell::new(false));
            let listener = proxy
                .add_listener_local()
                .info({
                    let writable = writable.clone();
                    move |info| {
                        graph
                            .borrow_mut()
                            .update_node_info(id, info.change_mask(), info.props());
                        if info
                            .change_mask()
                            .contains(pw::node::NodeChangeMask::PARAMS)
                        {
                            writable.set(info.params().iter().any(|param| {
                                param.id() == ParamType::Props
                                    && param.flags().contains(ParamInfoFlags::READWRITE)
                            }));
                        }
                    }
                })
                .register();
            Some(Proxy::Node {
                _listener: listener,
                _proxy: proxy,
                writable,
                serial: props
                    .get("object.serial")
                    .and_then(|value| value.parse().ok()),
                binding: GlobalObject {
                    id,
                    permissions: global.permissions,
                    type_: ObjectType::Node,
                    version: global.version,
                    props: None,
                },
            })
        }
        ObjectType::Client
            if props
                .get("application.name")
                .is_some_and(|name| name.starts_with("WirePlumber")) =>
        {
            let proxy: pw::client::Client = registry.bind(global).ok()?;
            let listener = proxy
                .add_listener_local()
                .info(move |info| {
                    let manager = info.props().is_some_and(|props| {
                        props.get("application.process.binary") == Some("wireplumber")
                            && props.get("application.name") == Some("WirePlumber")
                    });
                    graph.borrow_mut().clients.insert(id, manager);
                })
                .register();
            Some(Proxy::Client {
                _listener: listener,
                _proxy: proxy,
            })
        }
        // REF-047: read-only; the system default output is only compared with
        // the headset's own Chat node, never used to find it or changed.
        ObjectType::Metadata if props.get("metadata.name") == Some("default") => {
            let proxy: pw::metadata::Metadata = registry.bind(global).ok()?;
            graph.borrow_mut().watch_default_metadata(id);
            let listener = proxy
                .add_listener_local()
                .property(move |subject, key, _, value| {
                    if subject == pw::core::PW_ID_CORE {
                        graph.borrow_mut().update_default_metadata(key, value);
                    }
                    0
                })
                .register();
            Some(Proxy::Metadata {
                _listener: listener,
                _proxy: proxy,
            })
        }
        _ => None,
    }
}

fn observe(
    incoming: &UnixStream,
    stop: &AtomicBool,
    shared: &Mutex<Published>,
    targets: &UsbTargets,
    effects: &Receiver<writer::Message>,
    meter: &meter::Control,
) -> (ServiceStatus, bool) {
    let unavailable = (ServiceStatus::Unavailable, false);
    let Ok(mainloop) = pw::main_loop::MainLoopRc::new(None) else {
        return unavailable;
    };
    let Ok(context) = pw::context::ContextRc::new(&mainloop, None) else {
        return unavailable;
    };
    let core = match context.connect_rc(None) {
        Ok(core) => core,
        Err(_) => return unavailable,
    };
    let Ok(registry) = core.get_registry_rc() else {
        return unavailable;
    };
    let Ok(sync) = core.sync(0) else {
        return unavailable;
    };
    let ready = Rc::new(Cell::new(false));
    let error = Rc::new(Cell::new(None));
    let cookie = Rc::new(Cell::new(None));
    let _core_listener = core
        .add_listener_local()
        .info({
            let cookie = cookie.clone();
            move |info| cookie.set(Some(info.cookie()))
        })
        .done({
            let ready = ready.clone();
            move |id, seq| {
                if id == pw::core::PW_ID_CORE && seq == sync {
                    ready.set(true)
                }
            }
        })
        .error({
            let error = error.clone();
            move |id, _, code, _| {
                if id == pw::core::PW_ID_CORE {
                    error.set(Some(
                        if matches!(Errno::from_raw_os_error(-code), Errno::ACCESS | Errno::PERM) {
                            ServiceStatus::PermissionDenied
                        } else {
                            ServiceStatus::Unavailable
                        },
                    ));
                }
            }
        })
        .register();
    let graph = Rc::new(RefCell::new(Graph::default()));
    let proxies = Rc::new(RefCell::new(BTreeMap::new()));
    let _registry_listener = registry
        .add_listener_local()
        .global({
            let registry = registry.downgrade();
            let graph = graph.clone();
            let proxies = proxies.clone();
            move |global| {
                if global.type_ == ObjectType::Link {
                    graph.borrow_mut().register_link(global.id, global.props);
                    return;
                }
                if proxies.borrow().contains_key(&global.id) {
                    return;
                }
                if let Some(registry) = registry.upgrade()
                    && let Some(proxy) = bind(&registry, global, &graph)
                {
                    match global.type_ {
                        ObjectType::Device => graph.borrow_mut().register_card(global.id),
                        ObjectType::Node => {
                            graph.borrow_mut().register_node(global.id);
                            if let Some(props) = global.props {
                                graph.borrow_mut().update_node(global.id, endpoint(props));
                                graph
                                    .borrow_mut()
                                    .update_node_name(global.id, props.get("node.name"));
                            }
                        }
                        _ => {}
                    }
                    proxies.borrow_mut().insert(global.id, proxy);
                }
            }
        })
        .global_remove({
            let graph = graph.clone();
            let proxies = proxies.clone();
            move |id| {
                proxies.borrow_mut().remove(&id);
                graph.borrow_mut().remove(id);
            }
        })
        .register();

    let handshake_deadline = Instant::now() + Duration::from_secs(3);
    let loop_ = mainloop.loop_();
    let mut initial_registry = true;
    let mut level_subscriptions = BTreeMap::new();
    let mut pending: Option<writer::Pending> = None;
    let mut capture = None;
    while !stop.load(Ordering::Acquire) && error.get().is_none() {
        let mut next_retry = None;
        if ready.get() {
            if std::mem::take(&mut initial_registry) {
                graph.borrow_mut().finish_initial_registry();
            }
            let connections = targets.0.lock().unwrap().connections.clone();
            let (mut state, needs_recheck) = graph.borrow_mut().current_snapshot(&connections);
            let requests = graph.borrow_mut().take_route_requests();
            for id in requests {
                if let Some(Proxy::Device { _proxy: proxy, .. }) = proxies.borrow().get(&id) {
                    // Never subscribe_params: the card belongs to WirePlumber, and the
                    // server drops the params another process answers later. A change
                    // arrives only as info, and each param needs its own request.
                    proxy.enum_params(0, Some(ParamType::Profile), 0, 32);
                    proxy.enum_params(0, Some(ParamType::Route), 0, 32);
                }
            }
            let active: BTreeMap<_, _> = graph.borrow().active_level_instances().collect();
            level_subscriptions.retain(|id, (instance, _)| active.get(id) == Some(instance));
            for (id, instance) in active {
                if let Some(Proxy::Node { binding, .. }) = proxies.borrow().get(&id) {
                    let now = Instant::now();
                    let (_, recovery) = level_subscriptions
                        .entry(id)
                        .or_insert_with(|| (instance, recovery::Recovery::new(now)));
                    if let Some(retry) = recovery.step(
                        now,
                        |subscription: &LevelSubscription| subscription.status.get(),
                        || LevelSubscription::bind(&registry, binding, &graph, instance),
                    ) {
                        next_retry =
                            Some(next_retry.map_or(retry, |next: Instant| next.min(retry)));
                    }
                }
            }
            targets.0.lock().unwrap().needs_recheck = needs_recheck;
            let finished = pending
                .as_ref()
                .and_then(|p| p.poll(&state, &mut graph.borrow_mut()));
            if finished.is_some() {
                (state, _) = graph.borrow_mut().current_snapshot(&connections);
            }
            if pending.is_none()
                && let Ok(effect) = effects.try_recv()
            {
                pending = effect.start(&graph.borrow(), &state, &proxies.borrow(), &registry);
            }
            for (id, instance) in graph.borrow().active_level_instances() {
                let proxies = proxies.borrow();
                if let Some(proxy) = proxies.get(&id)
                    && proxy.allows_props_write()
                    && let Some(reading) = state
                        .levels
                        .iter_mut()
                        .find(|entry| entry.route.instance == instance)
                {
                    reading.writable = true;
                    if let Proxy::Node { serial, .. } = proxy {
                        reading.node = cookie.get().zip(*serial);
                    }
                }
            }
            if let Some(deadline) =
                service_capture(&mut capture, meter, &core, &graph, &proxies, &state)
            {
                next_retry = Some(next_retry.map_or(deadline, |next: Instant| next.min(deadline)));
            }
            shared.lock().unwrap().audio_update(state);
            if let Some(result) = finished {
                pending.take().unwrap().finish(result);
            }
            if let Some(write) = &pending {
                let deadline = write.deadline();
                next_retry = Some(next_retry.map_or(deadline, |next: Instant| next.min(deadline)));
            }
        }
        let mut fds = [
            PollFd::new(incoming, PollFlags::IN),
            PollFd::from_borrowed_fd(loop_.fd(), PollFlags::IN),
        ];
        let deadline = if ready.get() {
            next_retry
        } else {
            if Instant::now() >= handshake_deadline {
                break;
            }
            Some(handshake_deadline)
        };
        let timeout = deadline.map(|deadline| {
            let left = deadline.saturating_duration_since(Instant::now());
            Timespec {
                tv_sec: left.as_secs() as i64,
                tv_nsec: left.subsec_nanos().into(),
            }
        });
        match poll(&mut fds, timeout.as_ref()) {
            Err(Errno::INTR) => continue,
            Ok(0) if ready.get() => continue,
            Ok(n) if n > 0 => {}
            _ => break,
        }
        if !fds[0].revents().is_empty() {
            let _ = (&*incoming).read(&mut [0; 256]);
        }
        if !fds[1].revents().is_empty() && loop_.iterate(pw::loop_::Timeout::None) < 0 {
            break;
        }
    }
    meter.stop(None);
    if let Some(capture) = capture {
        capture.finish(AstroMeterFrame::Stopped);
    }
    if let Some(write) = pending {
        write.finish(Err(WriteError::Unconfirmed));
    }
    (
        error.get().unwrap_or(ServiceStatus::Unavailable),
        ready.get(),
    )
}

fn service_capture(
    capture: &mut Option<meter::Session>,
    meter: &meter::Control,
    core: &pw::core::CoreRc,
    graph: &Rc<RefCell<Graph>>,
    proxies: &RefCell<BTreeMap<u32, Proxy>>,
    state: &AudioState,
) -> Option<Instant> {
    if let Some(session) = capture {
        let now = Instant::now();
        let until = session.advance(&graph.borrow(), now);
        if until.is_none() {
            let frame = session.exit_frame(now);
            meter.complete(session.demand());
            capture.take().unwrap().finish(frame);
            // A new explicit start may be waiting for the revoked stream to close.
            return Some(now);
        }
        return until;
    }
    let demand = meter.claim()?;
    let source = state
        .levels
        .iter()
        .find(|level| {
            level.id == demand.target.id
                && level.generation == demand.target.generation
                && level.route.instance == demand.target.instance
                && level.route.role == alloy_core::AudioRole::Microphone
                && level.route.muted == Some(false)
        })
        .and_then(|_| {
            graph
                .borrow()
                .active_level_instances()
                .find_map(|(id, instance)| (instance == demand.target.instance).then_some(id))
        });
    let changes = demand.changes.clone();
    *capture = source
        .filter(|id| !graph.borrow().has_links(*id))
        .and_then(|id| {
            let serial = match proxies.borrow().get(&id) {
                Some(Proxy::Node { serial, .. }) => *serial,
                _ => None,
            }?;
            meter::Session::open(core, graph.clone(), demand.clone(), id, serial)
        });
    if capture.is_none() {
        eprintln!("astro-meter: stream-unavailable");
        meter.complete(&demand);
        let _ = changes.send(AstroMeterFrame::Unavailable);
        Some(Instant::now())
    } else {
        eprintln!("astro-meter: stream-opened");
        let _ = changes.send(AstroMeterFrame::Waiting);
        Some(Instant::now() + Duration::from_secs(2))
    }
}
