//! Event-driven, read-only PipeWire registry and object properties. No audio streams.

mod graph;

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io::{Read, Write},
    os::unix::net::UnixStream,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use alloy_core::{
    ServiceStatus,
    inventory::{AudioTarget, Supervisor},
};
use graph::{Graph, card, endpoint, levels, route};
use pipewire as pw;
use pw::{
    registry::GlobalObject,
    spa::{param::ParamType, utils::dict::DictRef},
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
}

impl Observer {
    pub fn start(shared: Arc<Mutex<Published>>, targets: UsbTargets) -> Option<Self> {
        let (wake, incoming) = UnixStream::pair().ok()?;
        wake.set_nonblocking(true).ok()?;
        incoming.set_nonblocking(true).ok()?;
        targets.0.lock().unwrap().wake = Some(wake.try_clone().ok()?);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let thread = thread::Builder::new()
            .name("alloy-pipewire".into())
            .spawn(move || {
                let mut backoff = 1;
                while !worker_stop.load(Ordering::Acquire) {
                    let (status, ran) = observe(&incoming, &worker_stop, &shared, &targets);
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
        })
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
        _proxy: Rc<pw::device::Device>,
    },
    Node {
        _listener: pw::node::NodeListener,
        _proxy: pw::node::Node,
        binding: GlobalObject<&'static DictRef>,
    },
    Client {
        _listener: pw::client::ClientListener,
        _proxy: pw::client::Client,
    },
}

struct LevelSubscription {
    _listener: pw::node::NodeListener,
    _proxy: pw::node::Node,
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
        // Bind Props on its own proxy for this observation. PipeWire dispatches
        // events by client proxy ID, which it releases after core remove_id.
        // The original registry ID can survive a change of profile or route.
        let listener = proxy
            .add_listener_local()
            .param(move |_, kind, index, _, pod| {
                if kind == ParamType::Props && index == 0 {
                    graph
                        .borrow_mut()
                        .update_levels(id, instance, pod.and_then(levels));
                }
            })
            .register();
        // The native subscription first returns the current Props, then changes.
        proxy.subscribe_params(&[ParamType::Props]);
        Some(Self {
            _listener: listener,
            _proxy: proxy,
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
            let proxy = Rc::new(registry.bind::<pw::device::Device, _>(global).ok()?);
            let weak_route_proxy = Rc::downgrade(&proxy);
            let listener = proxy
                .add_listener_local()
                .info({
                    let graph = graph.clone();
                    move |info| {
                        let Some(props) = info.props() else { return };
                        graph.borrow_mut().update_card(id, card(props));
                    }
                })
                .param(move |_, kind, index, _, pod| {
                    let mut graph = graph.borrow_mut();
                    if !graph.can_observe_routes(id) {
                        return;
                    }
                    if kind == ParamType::Profile {
                        graph.profile_changed(id);
                        if let Some(proxy) = weak_route_proxy.upgrade() {
                            proxy.enum_params(0, Some(ParamType::Route), 0, 32);
                        }
                    } else if kind == ParamType::Route && index < 32 {
                        graph.update_route(id, index, pod.and_then(route));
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
            let listener = proxy
                .add_listener_local()
                .info(move |info| {
                    if let Some(props) = info.props() {
                        graph.borrow_mut().update_node(id, endpoint(props));
                    }
                })
                .register();
            Some(Proxy::Node {
                _listener: listener,
                _proxy: proxy,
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
        _ => None,
    }
}

fn observe(
    incoming: &UnixStream,
    stop: &AtomicBool,
    shared: &Mutex<Published>,
    targets: &UsbTargets,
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
    let _core_listener = core
        .add_listener_local()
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
    while !stop.load(Ordering::Acquire) && error.get().is_none() {
        if ready.get() {
            if std::mem::take(&mut initial_registry) {
                graph.borrow_mut().finish_initial_registry();
            }
            let connections = targets.0.lock().unwrap().connections.clone();
            let (state, needs_recheck) = graph.borrow_mut().current_snapshot(&connections);
            let subscriptions = graph.borrow_mut().take_route_subscriptions();
            for id in subscriptions {
                if let Some(Proxy::Device { _proxy: proxy, .. }) = proxies.borrow().get(&id) {
                    proxy.subscribe_params(&[ParamType::Profile, ParamType::Route]);
                }
            }
            let active: BTreeMap<_, _> = graph.borrow().active_level_instances().collect();
            level_subscriptions.retain(|id, (instance, _)| active.get(id) == Some(instance));
            for (id, instance) in active {
                if let Some(Proxy::Node { binding, .. }) = proxies.borrow().get(&id) {
                    level_subscriptions.entry(id).or_insert_with(|| {
                        (
                            instance,
                            LevelSubscription::bind(&registry, binding, &graph, instance),
                        )
                    });
                }
            }
            targets.0.lock().unwrap().needs_recheck = needs_recheck;
            shared.lock().unwrap().audio_update(state);
        }
        let mut fds = [
            PollFd::new(incoming, PollFlags::IN),
            PollFd::from_borrowed_fd(loop_.fd(), PollFlags::IN),
        ];
        let timeout = if ready.get() {
            None
        } else {
            let left = handshake_deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            Some(Timespec {
                tv_sec: left.as_secs() as i64,
                tv_nsec: left.subsec_nanos().into(),
            })
        };
        match poll(&mut fds, timeout.as_ref()) {
            Err(Errno::INTR) => continue,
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
    (
        error.get().unwrap_or(ServiceStatus::Unavailable),
        ready.get(),
    )
}
