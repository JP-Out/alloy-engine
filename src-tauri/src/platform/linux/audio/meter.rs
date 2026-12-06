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

const WINDOW: Duration = Duration::from_millis(50);
const LINK_TIMEOUT: Duration = Duration::from_secs(2);
const VALIDATION_LIMIT: Duration = Duration::from_secs(20);
const SAMPLE_RATE: u32 = 16_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub id: DeviceId,
    pub generation: u32,
    pub instance: u32,
}

pub(super) struct Demand {
    pub target: Target,
    pub changes: Channel<AstroMeterFrame>,
    permit: Arc<AtomicBool>,
    started: Instant,
}

#[derive(Default)]
struct Signal {
    demand: Option<Demand>,
    used: bool,
    claimed: bool,
}

pub(crate) struct Control {
    enabled: bool,
    state: Mutex<Signal>,
    wake: UnixStream,
}

impl Control {
    pub(super) fn new(wake: UnixStream) -> Self {
        // The bench grants one bounded session. Normal availability requires
        // a separate release decision after validation.
        let enabled =
            !cfg!(test) && std::env::var("ALLOY_ASTRO_METER").as_deref() == Ok("validation");
        Self {
            enabled,
            state: Mutex::new(Signal::default()),
            wake,
        }
    }

    pub(crate) fn available(&self) -> bool {
        self.enabled && !self.state.lock().unwrap().used
    }

    pub(crate) fn start(&self, target: Target, changes: Channel<AstroMeterFrame>) -> bool {
        let mut state = self.state.lock().unwrap();
        if !self.enabled || state.used {
            return false;
        }
        state.used = true;
        state.demand = Some(Demand {
            target,
            changes,
            permit: Arc::new(AtomicBool::new(true)),
            started: Instant::now(),
        });
        let _ = (&self.wake).write(&[1]);
        true
    }

    pub(crate) fn stop(&self) {
        let mut state = self.state.lock().unwrap();
        if let Some(demand) = state.demand.take() {
            demand.permit.store(false, Ordering::Release);
            let _ = (&self.wake).write(&[1]);
            if !state.claimed {
                let _ = demand.changes.send(AstroMeterFrame::Stopped);
            }
        }
    }

    pub(super) fn claim(&self) -> Option<Demand> {
        let mut state = self.state.lock().unwrap();
        if state.claimed || state.demand.is_none() {
            return None;
        }
        state.claimed = true;
        state.demand.as_ref().map(|demand| Demand {
            target: demand.target.clone(),
            changes: demand.changes.clone(),
            permit: demand.permit.clone(),
            started: demand.started,
        })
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
        if !demand.permit.load(Ordering::Acquire) {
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
                move |_, _, id, pod| {
                    if id == ParamType::Format.as_raw()
                        && (pod.is_some() || negotiated.get().is_some())
                    {
                        let mut audio = AudioInfoRaw::new();
                        negotiated.set(Some(pod.is_some_and(|pod| {
                            audio.parse(pod).is_ok()
                                && audio.format() == AudioFormat::F32LE
                                && audio.channels() == 1
                                && audio.rate() == SAMPLE_RATE
                        })));
                    }
                }
            })
            .process({
                let authorized = authorized_to_sample.clone();
                let negotiated = negotiated.clone();
                let peak = peak.clone();
                let permit = demand.permit.clone();
                move |stream, _| {
                    let Some(mut buffer) = stream.dequeue_buffer() else {
                        return;
                    };
                    if !permit.load(Ordering::Acquire)
                        || !authorized.get()
                        || negotiated.get() != Some(true)
                    {
                        return;
                    }
                    {
                        let graph = graph.borrow();
                        if graph.capture_link(source, stream.node_id()) != Some(true)
                            || !graph
                                .confirmed_levels(source, instance)
                                .is_some_and(|route| !route.muted)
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
        let limit = self.demand.started + VALIDATION_LIMIT;
        if !self.demand.permit.load(Ordering::Acquire)
            || now >= limit
            || self.negotiated.get() == Some(false)
            || matches!(
                self.stream.state(),
                StreamState::Error(_) | StreamState::Unconnected
            )
            || !graph
                .confirmed_levels(self.source, self.instance)
                .is_some_and(|route| !route.muted)
        {
            return None;
        }
        let linked = graph.capture_link(self.source, self.stream.node_id())?;
        if !self.active {
            if linked {
                self.authorized_to_sample.set(true);
                self.stream.set_active(true).ok()?;
                self.active = true;
                self.last_buffer = now;
            } else {
                let deadline = self.started + LINK_TIMEOUT;
                return (now < deadline).then_some(deadline);
            }
        } else if !linked {
            return None;
        }

        let update = self.last_update + WINDOW;
        if now < update {
            return Some(update.min(limit));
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
            self.last_update = now;
            self.last_buffer = now;
        } else if now >= self.last_buffer + LINK_TIMEOUT {
            return None;
        } else {
            return Some((self.last_buffer + LINK_TIMEOUT).min(limit));
        }
        Some((now + WINDOW).min(limit))
    }

    pub(super) fn finish(self) {
        let changes = self.demand.changes.clone();
        drop(self);
        let _ = changes.send(AstroMeterFrame::Stopped);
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
