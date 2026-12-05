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

use alloy_core::{DeviceId, ServiceStatus, inventory::Supervisor};
use graph::{Association, Graph, card, endpoint, route, usb_path};
use pipewire as pw;
use pw::{
    spa::{param::ParamType, utils::dict::DictRef},
    types::ObjectType,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
};

use crate::inventory::{AudioState, Published};

type Connections = BTreeMap<String, (DeviceId, u32)>;

#[derive(Default, Clone)]
pub struct UsbTargets(Arc<Mutex<TargetState>>);

#[derive(Default)]
struct TargetState {
    connections: Connections,
    wake: Option<UnixStream>,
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
        if target.connections != connections {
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
                        endpoints: Vec::new(),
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
    },
    Client {
        _listener: pw::client::ClientListener,
        _proxy: pw::client::Client,
    },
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
            let weak_proxy = Rc::downgrade(&proxy);
            let weak_route_proxy = weak_proxy.clone();
            let listener = proxy
                .add_listener_local()
                .info({
                    let graph = graph.clone();
                    move |info| {
                        let mut graph = graph.borrow_mut();
                        let Some(new) = info.props().and_then(card) else {
                            if graph.cards.remove(&id).is_some() {
                                graph.associations.insert(id, Association::Retired);
                                graph.routes.retain(|&(card, _), _| card != id);
                            }
                            return;
                        };
                        match graph.cards.insert(id, new) {
                            Some(old) if old != new => {
                                graph.associations.insert(id, Association::Retired);
                                graph.routes.retain(|&(card, _), _| card != id);
                            }
                            None => {
                                if let Some(proxy) = weak_proxy.upgrade() {
                                    proxy.subscribe_params(&[ParamType::Profile, ParamType::Route]);
                                }
                            }
                            _ => {}
                        }
                    }
                })
                .param(move |_, kind, index, _, pod| {
                    let mut graph = graph.borrow_mut();
                    if !graph.cards.contains_key(&id) {
                        return;
                    }
                    if kind == ParamType::Profile {
                        graph.routes.retain(|&(card, _), _| card != id);
                        if let Some(proxy) = weak_route_proxy.upgrade() {
                            proxy.enum_params(0, Some(ParamType::Route), 0, 32);
                        }
                    } else if kind == ParamType::Route && index < 32 {
                        if let Some(route) = pod.and_then(route) {
                            graph.routes.insert((id, index), route);
                        } else {
                            graph.routes.remove(&(id, index));
                        }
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
                    let mut graph = graph.borrow_mut();
                    if let Some(value) = info.props().and_then(endpoint) {
                        graph.nodes.insert(id, value);
                    } else {
                        graph.nodes.remove(&id);
                    }
                })
                .register();
            Some(Proxy::Node {
                _listener: listener,
                _proxy: proxy,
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
                if let Some(registry) = registry.upgrade()
                    && let Some(proxy) = bind(&registry, global, &graph)
                {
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
    while !stop.load(Ordering::Acquire) && error.get().is_none() {
        if ready.get() {
            let connections = targets.0.lock().unwrap().connections.clone();
            let state = graph.borrow_mut().snapshot(&connections, usb_path);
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
