//! An opt-in, exact-source monitor. Only a peak survives a PipeWire buffer.

use std::{
    cell::{Cell, RefCell},
    io::{Cursor, Write},
    os::unix::net::UnixStream,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use alloy_core::{
    DeviceId,
    astro::{AstroMeterFrame, audio::Meter},
};
use pipewire as pw;
use pw::{
    core::CoreRc,
    spa::{
        param::{
            ParamType,
            audio::{AudioFormat, AudioInfoRaw},
        },
        pod::{Object, Pod, Value, serialize::PodSerializer},
        utils::{Direction, SpaTypes},
    },
    stream::{StreamFlags, StreamListener, StreamRc, StreamState},
};
use tauri::ipc::Channel;

use super::graph::Graph;
use crate::platform::linux::safety::DeviceGuard;

const WINDOW: Duration = Duration::from_millis(50);
const LINK_TIMEOUT: Duration = Duration::from_secs(2);
const VALIDATION_LIMIT: Duration = Duration::from_secs(10);
const SAMPLE_RATE: u32 = 16_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub id: DeviceId,
    pub generation: u32,
    pub instance: u32,
}

#[derive(Clone)]
pub(super) struct Demand {
    pub target: Target,
    pub changes: Channel<AstroMeterFrame>,
    permit: Arc<AtomicBool>,
    limit: Option<Instant>,
    /// The device lock lives exactly as long as this capture (A3): it is
    /// released when the last copy of the demand is dropped, after a stop of
    /// this capture or after it ends by itself, never by a late stop of another.
    _guard: Option<DeviceGuard>,
}

impl Demand {
    fn permits_at(&self, now: Instant) -> bool {
        self.permit.load(Ordering::Acquire) && self.limit.is_none_or(|limit| now < limit)
    }

    fn wake_at(&self, deadline: Instant) -> Instant {
        self.limit.map_or(deadline, |limit| deadline.min(limit))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Disabled,
    Validation,
    Enabled,
}

impl Mode {
    fn select(value: Option<&str>) -> Self {
        match value {
            Some("validation") => Self::Validation,
            Some("enabled") => Self::Enabled,
            _ => Self::Disabled,
        }
    }
}

#[derive(Default)]
struct Signal {
    demand: Option<Demand>,
    used: bool,
    claimed: bool,
}

pub(crate) struct Control {
    mode: Mode,
    state: Mutex<Signal>,
    wake: UnixStream,
}

impl Control {
    pub(super) fn new(wake: UnixStream) -> Self {
        Self {
            mode: if cfg!(test) {
                Mode::Disabled
            } else {
                let grants = crate::capabilities::process();
                Mode::select(crate::capabilities::Grants::mode(&grants.meter, "enabled"))
            },
            state: Mutex::new(Signal::default()),
            wake,
        }
    }

    pub(crate) fn available(&self) -> bool {
        match self.mode {
            Mode::Disabled => false,
            Mode::Validation => !self.state.lock().unwrap().used,
            Mode::Enabled => true,
        }
    }

    pub(crate) fn start(
        &self,
        target: Target,
        changes: Channel<AstroMeterFrame>,
        guard: Option<DeviceGuard>,
    ) -> bool {
        let mut state = self.state.lock().unwrap();
        if self.mode == Mode::Disabled
            || state.demand.is_some()
            || (self.mode == Mode::Validation && state.used)
        {
            return false;
        }
        state.used = true;
        state.demand = Some(Demand {
            target,
            changes,
            permit: Arc::new(AtomicBool::new(true)),
            limit: (self.mode == Mode::Validation).then(|| Instant::now() + VALIDATION_LIMIT),
            _guard: guard,
        });
        let _ = (&self.wake).write(&[1]);
        true
    }

    pub(crate) fn stop(&self, channel_id: Option<u32>) {
        let mut state = self.state.lock().unwrap();
        if channel_id.is_some_and(|id| {
            state
                .demand
                .as_ref()
                .is_some_and(|demand| demand.changes.id() != id)
        }) {
            return;
        }
        if let Some(demand) = state.demand.take() {
            let claimed = std::mem::take(&mut state.claimed);
            demand.permit.store(false, Ordering::Release);
            let _ = (&self.wake).write(&[1]);
            drop(state);
            if !claimed {
                let _ = demand.changes.send(AstroMeterFrame::Stopped);
            }
        }
    }

    pub(super) fn complete(&self, finished: &Demand) {
        let mut state = self.state.lock().unwrap();
        if state
            .demand
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(&current.permit, &finished.permit))
        {
            state.demand = None;
            state.claimed = false;
        }
        finished.permit.store(false, Ordering::Release);
    }

    pub(super) fn claim(&self) -> Option<Demand> {
        let mut state = self.state.lock().unwrap();
        if state.claimed || state.demand.is_none() {
            return None;
        }
        state.claimed = true;
        state.demand.clone()
    }
}

#[derive(Default)]
struct Peak {
    value: f32,
    received: bool,
}

pub(super) struct Session {
    source: u32,
    instance: u32,
    _listener: StreamListener<()>,
    stream: StreamRc,
    demand: Demand,
    negotiated: Rc<Cell<Option<bool>>>,
    peak: Rc<RefCell<Peak>>,
    authorized_to_sample: Rc<Cell<bool>>,
    meter: Meter,
    started: Instant,
    last_update: Instant,
    last_buffer: Instant,
    active: bool,
}

impl Session {
    pub(super) fn open(
        core: &CoreRc,
        graph: Rc<RefCell<Graph>>,
        demand: Demand,
        source: u32,
        serial: u64,
    ) -> Option<Self> {
        if !demand.permits_at(Instant::now()) {
            return None;
        }
        let stream = StreamRc::new(
            core.clone(),
            "Alloy ASTRO Level",
            pw::properties::properties! {
                "media.type" => "Audio",
                "media.category" => "Capture",
                "media.role" => "Production",
                "node.name" => "alloy-astro-level",
                "node.dont-move" => "true",
                "node.dont-fallback" => "true",
                "node.dont-reconnect" => "true",
                "state.restore-props" => "false",
                "state.restore-target" => "false",
                "target.object" => serial.to_string(),
            },
        )
        .ok()?;
        let instance = demand.target.instance;
        let negotiated = Rc::new(Cell::new(None));
        let peak = Rc::new(RefCell::new(Peak::default()));
        let authorized_to_sample = Rc::new(Cell::new(false));
        let listener = stream
            .add_local_listener_with_user_data(())
            .param_changed({
                let negotiated = negotiated.clone();
                let demand = demand.clone();
                move |_, _, id, pod| {
                    if id == ParamType::Format.as_raw()
                        && (pod.is_some() || negotiated.get().is_some())
                    {
                        let mut audio = AudioInfoRaw::new();
                        let compatible = pod.is_some_and(|pod| {
                            audio.parse(pod).is_ok()
                                && audio.format() == AudioFormat::F32LE
                                && audio.channels() == 1
                                && audio.rate() == SAMPLE_RATE
                        });
                        if negotiated.replace(Some(compatible)) != Some(compatible)
                            && demand.limit.is_some()
                            && demand.permits_at(Instant::now())
                        {
                            eprintln!(
                                "astro-meter: {}",
                                if compatible {
                                    "format-confirmed"
                                } else {
                                    "format-unavailable"
                                }
                            );
                        }
                    }
                }
            })
            .process({
                let authorized = authorized_to_sample.clone();
                let negotiated = negotiated.clone();
                let peak = peak.clone();
                let demand = demand.clone();
                move |stream, _| {
                    let Some(mut buffer) = stream.dequeue_buffer() else {
                        return;
                    };
                    if !demand.permits_at(Instant::now())
                        || !authorized.get()
                        || negotiated.get() != Some(true)
                    {
                        return;
                    }
                    {
                        let graph = graph.borrow();
                        if graph.capture_link(source, stream.node_id()) != Some(true)
                            || !graph.microphone_unmuted(source, instance)
                        {
                            return;
                        }
                    }
                    let Some(data) = buffer.datas_mut().first_mut() else {
                        return;
                    };
                    let offset = data.chunk().offset() as usize;
                    let size = data.chunk().size() as usize;
                    if !matches!(data.chunk().stride(), 0 | 4) {
                        return;
                    }
                    if let Some(value) = data.data().and_then(|bytes| pcm_peak(bytes, offset, size))
                    {
                        let mut peak = peak.borrow_mut();
                        peak.value = peak.value.max(value);
                        peak.received = true;
                    }
                }
            })
            .register()
            .ok()?;
        let mut format = AudioInfoRaw::new();
        format.set_format(AudioFormat::F32LE);
        format.set_channels(1);
        format.set_rate(SAMPLE_RATE);
        let pod = Value::Object(Object {
            type_: SpaTypes::ObjectParamFormat.as_raw(),
            id: ParamType::EnumFormat.as_raw(),
            properties: format.into(),
        });
        let (data, _) = PodSerializer::serialize(Cursor::new(Vec::new()), &pod).ok()?;
        stream
            .connect(
                Direction::Input,
                None,
                StreamFlags::AUTOCONNECT
                    | StreamFlags::INACTIVE
                    | StreamFlags::MAP_BUFFERS
                    | StreamFlags::DONT_RECONNECT,
                &mut [Pod::from_bytes(data.get_ref())?],
            )
            .ok()?;
        let now = Instant::now();
        Some(Self {
            source,
            instance,
            _listener: listener,
            stream,
            demand,
            negotiated,
            peak,
            authorized_to_sample,
            meter: Meter::default(),
            started: now,
            last_update: now,
            last_buffer: now,
            active: false,
        })
    }

    /// Returns the next wake time or `None` once the stream must be destroyed.
    pub(super) fn advance(&mut self, graph: &Graph, now: Instant) -> Option<Instant> {
        if !self.demand.permits_at(now)
            || self.negotiated.get() == Some(false)
            || matches!(
                self.stream.state(),
                StreamState::Error(_) | StreamState::Unconnected
            )
            || !graph.microphone_unmuted(self.source, self.instance)
        {
            return None;
        }
        let linked = graph.capture_link(self.source, self.stream.node_id())?;
        if !self.active {
            if linked {
                self.authorized_to_sample.set(true);
                self.stream.set_active(true).ok()?;
                if self.demand.limit.is_some() {
                    eprintln!("astro-meter: exclusive-link-confirmed");
                }
                self.active = true;
                self.last_buffer = now;
            } else {
                let deadline = self.started + LINK_TIMEOUT;
                return (now < deadline).then(|| self.demand.wake_at(deadline));
            }
        } else if !linked {
            return None;
        }

        let update = self.last_update + WINDOW;
        if now < update {
            return Some(self.demand.wake_at(update));
        }
        let value = std::mem::take(&mut *self.peak.borrow_mut());
        if value.received {
            let (dbfs, clipped) = self
                .meter
                .update(&[value.value], now - self.last_update, now);
            self.demand
                .changes
                .send(AstroMeterFrame::Level { dbfs, clipped })
                .ok()?;
            if self.last_update == self.started && self.demand.limit.is_some() {
                eprintln!("astro-meter: first-level-published");
            }
            self.last_update = now;
            self.last_buffer = now;
        } else if now >= self.last_buffer + LINK_TIMEOUT {
            return None;
        } else {
            return Some(self.demand.wake_at(self.last_buffer + LINK_TIMEOUT));
        }
        Some(self.demand.wake_at(now + WINDOW))
    }

    pub(super) fn exit_frame(&self, now: Instant) -> AstroMeterFrame {
        if self.demand.permits_at(now) {
            AstroMeterFrame::Unavailable
        } else {
            AstroMeterFrame::Stopped
        }
    }

    pub(super) fn demand(&self) -> &Demand {
        &self.demand
    }

    pub(super) fn finish(self, frame: AstroMeterFrame) {
        let changes = self.demand.changes.clone();
        let diagnostic = self.demand.limit.is_some();
        drop(self);
        if diagnostic {
            eprintln!("astro-meter: stream-closed");
        }
        let _ = changes.send(frame);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.demand.permit.store(false, Ordering::Release);
        self.authorized_to_sample.set(false);
        if self.active {
            let _ = self.stream.set_active(false);
        }
        let _ = self.stream.disconnect();
    }
}

fn pcm_peak(data: &[u8], offset: usize, size: usize) -> Option<f32> {
    if size == 0 || size > SAMPLE_RATE as usize * 4 || !size.is_multiple_of(4) {
        return None;
    }
    let sample = data.get(offset..offset.checked_add(size)?)?;
    let mut peak = 0.0_f32;
    for &bytes in sample.as_chunks::<4>().0 {
        let value = f32::from_le_bytes(bytes);
        if value.is_finite() {
            peak = peak.max(value.abs());
        }
    }
    Some(peak)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_allows_restart_and_delayed_stops_cannot_revoke_a_new_channel() {
        let (wake, _receiver) = UnixStream::pair().unwrap();
        let mut control = Control::new(wake);
        let target = Target {
            id: DeviceId::from_verified_key("virtual-fixture").unwrap(),
            generation: 1,
            instance: 1,
        };
        let channel = || Channel::new(|_| Ok(()));
        assert!(!control.available());
        assert!(!control.start(target.clone(), channel(), None));
        assert!(control.claim().is_none());
        control.mode = Mode::select(Some("enabled"));
        let previous = channel();
        let previous_id = previous.id();
        assert!(control.start(target.clone(), previous, None));
        assert!(!control.start(target.clone(), channel(), None));
        let previous = control.claim().unwrap();
        assert!(previous.limit.is_none());

        control.stop(Some(previous_id));
        assert!(!previous.permits_at(Instant::now()));
        assert!(control.start(target.clone(), channel(), None));
        control.stop(Some(previous_id));
        control.complete(&previous);
        let current = control.claim().unwrap();
        assert!(current.permits_at(Instant::now()));
        control.stop(None);
        assert!(!current.permits_at(Instant::now()));

        control.mode = Mode::select(Some("validation"));
        control.state.get_mut().unwrap().used = false;
        assert!(control.start(target.clone(), channel(), None));
        let one_trial = control.claim().unwrap();
        assert!(!one_trial.permits_at(one_trial.limit.unwrap()));
        control.complete(&one_trial);
        assert!(!control.available());
        assert!(!control.start(target, channel(), None));
    }

    /// Second review, A3: the device lock belongs to the capture itself. A late
    /// stop of an earlier capture keeps it; a stop of this capture or its own
    /// end releases it once the capture lets go of the demand.
    #[test]
    fn the_device_lock_lives_exactly_as_long_as_its_capture() {
        use crate::platform::linux::safety::{STABLE_IDENTIFIER, test_safety};
        let base = tempfile::tempdir().unwrap();
        let safety = test_safety(
            base.path(),
            alloy_core::safety::ReleaseChannel::Stable,
            STABLE_IDENTIFIER,
        );
        safety.prepare();
        let (wake, _receiver) = UnixStream::pair().unwrap();
        let mut control = Control::new(wake);
        control.mode = Mode::select(Some("enabled"));
        let target = Target {
            id: DeviceId::from_verified_key("virtual-fixture").unwrap(),
            generation: 1,
            instance: 1,
        };
        let channel = || Channel::new(|_| Ok(()));
        let earlier = channel().id();

        // A late stop of an earlier capture does not release the current one.
        let guard = safety.acquire("1:2:3:4").unwrap();
        let lock = guard.watch();
        assert!(control.start(target.clone(), channel(), Some(guard)));
        control.stop(Some(earlier));
        let capture = control.claim().unwrap();
        assert!(lock.upgrade().is_some());

        // The capture ends by itself: released when it lets go of the demand.
        control.complete(&capture);
        assert!(
            lock.upgrade().is_some(),
            "the running capture still holds it"
        );
        drop(capture);
        assert!(lock.upgrade().is_none());

        // A stop of this capture releases it after the capture closes.
        let guard = safety.acquire("1:2:3:4").unwrap();
        let lock = guard.watch();
        let current = channel();
        let id = current.id();
        assert!(control.start(target, current, Some(guard)));
        let capture = control.claim().unwrap();
        control.stop(Some(id));
        assert!(lock.upgrade().is_some());
        control.complete(&capture);
        drop(capture);
        assert!(lock.upgrade().is_none());
    }

    #[test]
    #[ignore = "Requer grafo PipeWire isolado composto apenas pela fonte virtual alloy-test-mic"]
    fn isolated_virtual_meter_disconnects_after_revocation() {
        use pw::types::ObjectType;
        use tauri::ipc::InvokeResponseBody;
        let runtime = std::path::PathBuf::from(std::env::var_os("PIPEWIRE_RUNTIME_DIR").unwrap());
        assert!(runtime.starts_with("/tmp") && runtime.is_dir());
        assert_eq!(
            std::env::var("PIPEWIRE_REMOTE").as_deref(),
            Ok("alloy-test")
        );
        let loop_ = pw::main_loop::MainLoopRc::new(None).unwrap();
        let ctx = pw::context::ContextRc::new(&loop_, None).unwrap();
        let core = ctx.connect_rc(None).unwrap();
        let registry = core.get_registry_rc().unwrap();
        let graph = Rc::new(RefCell::new(Graph::default()));
        let fixture = Rc::new(Cell::new(None));
        let _registry_listener = registry
            .add_listener_local()
            .global({
                let graph = graph.clone();
                let fixture = fixture.clone();
                move |global| match global.type_ {
                    ObjectType::Link => graph.borrow_mut().register_link(global.id, global.props),
                    ObjectType::Node
                        if global.props.is_some_and(|p| {
                            p.get("node.name") == Some("alloy-test-mic")
                                && p.get("media.class") == Some("Audio/Source/Virtual")
                        }) =>
                    {
                        let serial: u64 = global
                            .props
                            .unwrap()
                            .get("object.serial")
                            .unwrap()
                            .parse()
                            .unwrap();
                        fixture.set(Some((
                            global.id,
                            serial,
                            global.version,
                            global.permissions,
                        )));
                    }
                    _ => {}
                }
            })
            .global_remove({
                let graph = graph.clone();
                move |id| graph.borrow_mut().remove(id)
            })
            .register();
        let wait = loop_.loop_();
        let ready = Instant::now() + Duration::from_secs(3);
        let (source, serial, version, permissions) = loop {
            assert!(Instant::now() < ready, "fonte virtual ausente");
            wait.iterate(pw::loop_::Timeout::Finite(Duration::from_millis(10)));
            if let Some(found) = fixture.get() {
                break found;
            }
        };
        graph.borrow_mut().add_virtual_test_source(source, 1);
        assert!(!graph.borrow().has_links(source));
        let restored = super::super::writer::tests::exercise_isolated_source(
            wait,
            &registry,
            &graph,
            source,
            version,
            permissions,
        );
        assert_eq!(restored.gains, vec![1.0]);
        assert!(!restored.muted);
        let (wake, _receiver) = UnixStream::pair().unwrap();
        let mut control = Control::new(wake);
        control.mode = Mode::Enabled;
        let target = Target {
            id: DeviceId::from_verified_key("virtual-fixture").unwrap(),
            generation: 1,
            instance: 1,
        };
        for _ in 0..2 {
            let frames = Arc::new(Mutex::new(Vec::new()));
            let changes = Channel::new({
                let frames = frames.clone();
                move |payload| {
                    let InvokeResponseBody::Json(body) = payload else {
                        panic!("recebido formato diferente do contrato")
                    };
                    frames
                        .lock()
                        .unwrap()
                        .push(serde_json::from_str::<AstroMeterFrame>(&body).unwrap());
                    Ok(())
                }
            });
            let channel = changes.id();
            assert!(control.start(target.clone(), changes, None));
            let demand = control.claim().unwrap();
            let mut session = Session::open(&core, graph.clone(), demand, source, serial).unwrap();
            let deadline = Instant::now() + Duration::from_secs(4);
            loop {
                wait.iterate(pw::loop_::Timeout::Finite(Duration::from_millis(10)));
                let now = Instant::now();
                assert!(
                    now < deadline && session.advance(&graph.borrow(), now).is_some(),
                    "medidor encerrado antes de confirmar áudio virtual: state={:?}; link={:?}; format={:?}",
                    session.stream.state(),
                    graph
                        .borrow()
                        .capture_link(source, session.stream.node_id()),
                    session.negotiated.get()
                );
                if !frames.lock().unwrap().is_empty() {
                    break;
                }
            }
            let captured = frames.lock().unwrap().len();
            control.stop(Some(channel));
            assert!(session.advance(&graph.borrow(), Instant::now()).is_none());
            let ended = session.exit_frame(Instant::now());
            control.complete(session.demand());
            session.finish(ended);
            assert_eq!(frames.lock().unwrap().len(), captured + 1);
            assert!(matches!(
                frames.lock().unwrap().last(),
                Some(AstroMeterFrame::Stopped)
            ));
            let deadline = Instant::now() + Duration::from_secs(2);
            while graph.borrow().has_links(source) {
                assert!(Instant::now() < deadline, "link virtual não liberado");
                wait.iterate(pw::loop_::Timeout::Finite(Duration::from_millis(10)));
            }
        }
    }

    #[test]
    fn peak_from_pcm_respects_chunk_bounds_and_ignores_non_finite_values() {
        let input: Vec<_> = [10.0_f32, 0.0, -0.4, f32::NAN, 1.0, 2.0]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        assert_eq!(pcm_peak(&input, 4, 12), Some(0.4));
        assert_eq!(pcm_peak(&input, 16, 4), Some(1.0));
        assert_eq!(pcm_peak(&input, 16, 12), None);
        assert_eq!(pcm_peak(&input, usize::MAX, 4), None);
        assert_eq!(pcm_peak(&input, 0, 3), None);
    }
}
