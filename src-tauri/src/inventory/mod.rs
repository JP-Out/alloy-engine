pub mod astro;
#[cfg(target_os = "linux")]
pub(crate) mod audio_control;
#[cfg(target_os = "linux")]
pub(crate) mod volume_returns;
#[cfg(target_os = "linux")]
use alloy_core::astro::{
    audio::{BalanceSession, PairRoute, RouteReading, peak},
    live_balance,
};
use alloy_core::settings::PreferenceOwner;
#[cfg(target_os = "linux")]
pub(crate) use audio_control::QuietGame;
#[cfg(target_os = "linux")]
use audio_control::{AudioControl, AudioGates};
#[cfg(target_os = "linux")]
use volume_returns::VolumeReturns;
#[cfg(target_os = "linux")]
pub mod catalog;
pub mod dex;
pub mod vata;

use crate::{platform, simulation};
use alloy_core::astro::{
    AstroActivity, AstroAudioRoute, AstroOperation, AstroOutcome, AstroResult, AstroSnapshot,
    transport::Context,
};
use alloy_core::{
    AudioEndpoint, DeviceId, DeviceModel, DeviceSnapshot, DiscoveryState, InventorySnapshot,
    InventorySource, ServiceStatus, SimulationScenario, inventory::system_snapshot,
};
use alloy_core::{
    astro::equalizer::{
        memory::{EqMemoryIntent, EqMemorySnapshot},
        save_preflight::PendingNative,
    },
    dex::{DexIntent, DexSnapshot},
    operations::OperationError,
};
use astro::{DemoAstro, DemoScenario, HidReading, physical_snapshot};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;

#[cfg(target_os = "linux")]
use platform::linux::safety::{DeviceGuard, HardwareSafety, Refusal};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct AudioState {
    pub pipewire: Option<ServiceStatus>,
    pub wireplumber: Option<ServiceStatus>,
    pub endpoints: Vec<AudioEndpoint>,
    pub levels: Vec<AudioReading>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioReading {
    pub id: DeviceId,
    pub generation: u32,
    pub writable: bool,
    /// REF-047: this playback node is the system default output.
    pub system_default: bool,
    #[cfg(test)]
    pub idle: bool,
    pub last_nonzero: Option<Vec<f64>>,
    #[cfg(target_os = "linux")]
    pub node: Option<volume_returns::NodeIdentity>,
    pub route: AstroAudioRoute,
}

/// The outputs of the balance.
#[cfg(target_os = "linux")]
const BALANCED: [(PairRoute, alloy_core::AudioRole); 2] = [
    (PairRoute::Game, alloy_core::AudioRole::GamePlayback),
    (PairRoute::Chat, alloy_core::AudioRole::ChatPlayback),
];

/// Lets a bench change the volumes of the outputs, as the released application does.
#[cfg(all(target_os = "linux", test))]
pub(crate) fn release_volumes(
    published: &Arc<Mutex<Published>>,
    writer: platform::linux::audio::writer::Sender,
    file: std::path::PathBuf,
) -> AudioControl {
    published.lock().unwrap().volume_returns = VolumeReturns::open(file);
    let control = AudioControl::start(AudioGates::RELEASED, writer, published.clone())
        .expect("controle de áudio");
    let mut state = published.lock().unwrap();
    state.audio_gates = AudioGates::RELEASED;
    state.refresh_balances();
    drop(state);
    control
}

#[cfg(target_os = "linux")]
type QuietSwitch = dyn Fn(&DeviceId, u32) -> Option<QuietGame> + Send;

pub struct Inventory {
    state: Arc<Mutex<Published>>,
    #[cfg(target_os = "linux")]
    worker: Mutex<Option<platform::linux::discovery::Worker>>,
    #[cfg(target_os = "linux")]
    astro_control: Mutex<Option<AudioControl>>,
    #[cfg(target_os = "linux")]
    astro_activity: Mutex<AstroActivity>,
}

pub struct Published {
    snapshot: InventorySnapshot,
    listener: Option<(u32, Channel<InventorySnapshot>)>,
    audio: AudioState,
    audio_epoch: u64,
    audio_operation: Option<u32>,
    #[cfg(target_os = "linux")]
    audio_gates: AudioGates,
    #[cfg(target_os = "linux")]
    native_gates: alloy_core::astro::transport::Gates,
    #[cfg(target_os = "linux")]
    balances: Vec<(DeviceId, u32, BalanceSession)>,
    #[cfg(target_os = "linux")]
    volume_returns: VolumeReturns,
    /// Wakes the audio worker when outputs left low by a crash appear.
    #[cfg(target_os = "linux")]
    recovery: Option<Box<dyn Fn() + Send>>,
    /// Asks the audio worker to undo a balance overtaken by the headset (REF-088).
    #[cfg(target_os = "linux")]
    recenter: Option<Box<dyn Fn() + Send>>,
    /// Asks the audio worker to silence Game around a slot switch (REF-090).
    #[cfg(target_os = "linux")]
    quiet: Option<Box<QuietSwitch>>,
    /// Game is being lowered for a slot switch and still owes its volume.
    #[cfg(target_os = "linux")]
    hush: Option<volume_returns::Debt>,
    meter_allowed: bool,
    astro_revision: u32,
    astro_operation: Option<u32>,
    astro_ports: Vec<(DeviceId, u32, String)>,
    hid_readings: Vec<(Context, HidReading)>,
    demo: Option<DemoAstro>,
    astro_listener: Option<(DeviceId, u32, Channel<Option<AstroSnapshot>>)>,
    /// Shared physical safety of a system inventory. Absent in simulation.
    #[cfg(target_os = "linux")]
    safety: Option<Arc<HardwareSafety>>,
    /// Devices whose lock another Alloy Engine process holds, with its channel.
    physical_busy: Vec<(DeviceId, u32, Option<alloy_core::safety::ReleaseChannel>)>,
    /// USB token of each connected ASTRO, the key of its device lock.
    astro_usb: Vec<(DeviceId, u32, String)>,
    /// Identity and physical reading of the VATA PRO (07.3 and 07.4).
    vata: vata::VataBoard,
    /// The VATA view that is open, and whether it asked for the reading.
    vata_listener: Option<(
        DeviceId,
        u32,
        bool,
        Channel<Option<alloy_core::vata::reading::VataState>>,
    )>,
    /// The simulated mouse, which also shows adjustments and saves (REF-050).
    dex: Option<dex::DemoDex>,
    /// The real mouse, only read.
    dex_board: dex::board::Board,
    dex_listener: Option<(DeviceId, u32, Channel<Option<DexSnapshot>>)>,
    /// Wakes the desktop notifications (REF-026). One slot: the listener reads
    /// the current state, so repeated wakes coalesce.
    #[cfg(target_os = "linux")]
    notices: Option<std::sync::mpsc::SyncSender<()>>,
}

/// What the desktop notifications judge, read at once from the publication.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq)]
pub struct NoticeView {
    pub discovery: DiscoveryState,
    pub devices: Vec<DeviceSnapshot>,
    pub headsets: Vec<HeadsetView>,
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq)]
pub struct HeadsetView {
    pub device: DeviceId,
    pub headset: alloy_core::astro::HeadsetState,
    pub battery: Option<alloy_core::astro::AstroBattery>,
    pub link: alloy_core::notification::LinkState,
}

/// Runs the waits of the simulated devices, which have no worker of their own.
fn start_demo_clock(state: &Arc<Mutex<Published>>) {
    let state = Arc::downgrade(state);
    let clock = std::thread::Builder::new()
        .name("alloy-demo-clock".into())
        .spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let Some(state) = state.upgrade() else { return };
                let now = std::time::Instant::now();
                let mut state = state.lock().unwrap();
                if let Some(demo) = &mut state.demo
                    && demo.next().is_some_and(|next| now >= next)
                    && demo.tick(now)
                {
                    state.demo_changed();
                }
                if state.dex.as_mut().is_some_and(|dex| dex.tick(now)) {
                    state.dex_notify();
                }
            }
        });
    if let Err(error) = clock {
        eprintln!("Relógio da simulação não iniciado: {error}");
    }
}

impl Inventory {
    pub fn new(
        mode: Option<SimulationScenario>,
        automatic: bool,
        data_dir: Option<std::path::PathBuf>,
    ) -> Self {
        let fixture = mode
            .and_then(|_| std::env::var("ALLOY_ASTRO_DEMO").ok())
            .and_then(|value| DemoScenario::from_environment(&value))
            .unwrap_or_default();
        // Último brilho positivo do VATA, guardado no Alloy (fora do Git e dos builds).
        let restore_file = data_dir
            .as_ref()
            .filter(|_| mode.is_none())
            .map(|dir| dir.join(vata::RESTORE_FILE));
        // Automated tests never resolve the real root: they inject directories.
        #[cfg(all(target_os = "linux", not(test)))]
        let safety = mode
            .is_none()
            .then(|| HardwareSafety::new(data_dir.as_deref()));
        #[cfg(all(target_os = "linux", test))]
        let (safety, _) = (None, data_dir);
        #[cfg(not(target_os = "linux"))]
        let _ = data_dir;
        Self::with_demo(
            mode,
            automatic,
            fixture,
            #[cfg(target_os = "linux")]
            safety,
            restore_file,
        )
    }

    fn with_demo(
        mode: Option<SimulationScenario>,
        automatic: bool,
        fixture: DemoScenario,
        #[cfg(target_os = "linux")] safety: Option<Arc<HardwareSafety>>,
        restore_file: Option<std::path::PathBuf>,
    ) -> Self {
        // Simulation never reads or writes the shared safety root (D3).
        #[cfg(target_os = "linux")]
        let safety = safety.filter(|_| mode.is_none());
        let mut snapshot = match mode {
            Some(scenario) => simulation::snapshot(scenario),
            None => system_snapshot(DiscoveryState::Initializing),
        };
        let demo = mode.and_then(|scenario| {
            let device = snapshot
                .devices
                .iter_mut()
                .find(|d| d.model == DeviceModel::AstroA50Gen4PcXbox)?;
            if fixture.disconnects_base() {
                device.connection = alloy_core::ConnectionState::Disconnected;
                device.hid_generation = None;
            }
            let demo = DemoAstro::new(device, scenario, fixture);
            demo.reflect_inventory(device);
            Some(demo)
        });
        let dex = mode.and_then(|_| {
            let device = snapshot
                .devices
                .iter_mut()
                .find(|device| device.model == DeviceModel::LogitechSuperlight2Dex)?;
            let scenario = std::env::var("ALLOY_DEX_DEMO")
                .ok()
                .and_then(|value| dex::DexScenario::from_environment(&value))
                .unwrap_or_default();
            Some(dex::DemoDex::new(device, scenario))
        });
        // Automated tests inject their own file.
        #[cfg(all(target_os = "linux", not(test)))]
        let volume_returns = mode
            .is_none()
            .then(crate::channel::current)
            .map(|channel| VolumeReturns::open(VolumeReturns::of_instance(channel.identifier)))
            .unwrap_or_default();
        #[cfg(all(target_os = "linux", test))]
        let volume_returns = VolumeReturns::default();
        let state = Arc::new(Mutex::new(Published {
            snapshot,
            listener: None,
            audio: AudioState::default(),
            audio_epoch: 0,
            audio_operation: None,
            #[cfg(target_os = "linux")]
            audio_gates: AudioGates::default(),
            #[cfg(target_os = "linux")]
            native_gates: Default::default(),
            #[cfg(target_os = "linux")]
            balances: Vec::new(),
            #[cfg(target_os = "linux")]
            volume_returns,
            #[cfg(target_os = "linux")]
            recovery: None,
            #[cfg(target_os = "linux")]
            recenter: None,
            #[cfg(target_os = "linux")]
            quiet: None,
            #[cfg(target_os = "linux")]
            hush: None,
            meter_allowed: false,
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo,
            astro_listener: None,
            #[cfg(target_os = "linux")]
            safety: safety.clone(),
            physical_busy: Vec::new(),
            astro_usb: Vec::new(),
            vata: if mode.is_none() {
                let grants = crate::capabilities::process();
                vata::VataBoard::new(grants.vata_read)
                    .with_writes(grants.vata_write)
                    .with_keys_file(
                        restore_file
                            .as_ref()
                            .map(|file| file.with_file_name(vata::KEYS_FILE)),
                    )
                    .with_restore_file(restore_file)
            } else {
                vata::VataBoard::new(vata::ReadMode::Disabled)
            },
            vata_listener: None,
            dex,
            dex_board: dex::board::Board::new(
                mode.is_none() && crate::capabilities::process().dex_adjust,
            ),
            dex_listener: None,
            #[cfg(target_os = "linux")]
            notices: None,
        }));
        #[cfg(target_os = "linux")]
        let worker = mode
            .is_none()
            .then(|| {
                platform::linux::discovery::Worker::start(state.clone(), automatic, safety.clone())
            })
            .flatten();
        #[cfg(not(target_os = "linux"))]
        let _ = automatic;
        #[cfg(target_os = "linux")]
        let astro_control = {
            let gates = AudioGates::for_process();
            if let Some(worker) = &worker {
                let meter = worker.meter().is_some_and(|meter| meter.available());
                {
                    let mut published = state.lock().unwrap();
                    published.native_gates = worker.native_gates();
                    published.meter_allowed = meter;
                }
                // Only a process with a physical opt-in validates the root and
                // imports the legacy records. Nothing physical is allowed before.
                // The window opens meanwhile and shows the preparation.
                if let Some(safety) = &safety
                    && (worker.reads_astro()
                        || worker.reads_vata()
                        || worker.reads_dex()
                        || meter
                        || gates != AudioGates::default())
                {
                    safety.begin_preparation();
                    let (preparing, published) = (safety.clone(), state.clone());
                    let prepared_reader = worker.on_prepared();
                    let prepared = std::thread::Builder::new()
                        .name("alloy-safety".into())
                        .spawn(move || {
                            preparing.prepare();
                            prepared_reader();
                            published.lock().unwrap().astro_changed(None);
                        });
                    if let Err(error) = prepared {
                        eprintln!("Preparação da segurança física não iniciada: {error}");
                        safety.abandon_preparation();
                        worker.on_prepared()();
                        state.lock().unwrap().astro_changed(None);
                    }
                }
            }
            let control = worker
                .as_ref()
                .and_then(|worker| worker.audio_writer())
                .and_then(|writer| AudioControl::start(gates, writer, state.clone()));
            if control.is_some() {
                let mut state = state.lock().unwrap();
                state.audio_gates = gates;
                state.refresh_balances();
            }
            Mutex::new(control)
        };
        let this = Self {
            state,
            #[cfg(target_os = "linux")]
            worker: Mutex::new(worker),
            #[cfg(target_os = "linux")]
            astro_control,
            #[cfg(target_os = "linux")]
            astro_activity: Mutex::new(AstroActivity::Hidden),
        };
        let simulated = {
            let state = this.state.lock().unwrap();
            state.demo.is_some() || state.dex.is_some()
        };
        if simulated {
            start_demo_clock(&this.state);
        }
        if mode.is_none() {
            #[cfg(target_os = "linux")]
            let unavailable = this.worker.lock().unwrap().is_none();
            #[cfg(not(target_os = "linux"))]
            let unavailable = true;
            if unavailable {
                this.state
                    .lock()
                    .unwrap()
                    .replace(DiscoveryState::Unavailable, Vec::new());
            }
        }
        this
    }

    pub fn snapshot(&self) -> InventorySnapshot {
        self.state.lock().unwrap().snapshot.clone()
    }

    pub fn listen(&self, listener: Channel<InventorySnapshot>) -> InventorySnapshot {
        let mut state = self.state.lock().unwrap();
        state.listener = Some((listener.id(), listener));
        state.snapshot.clone()
    }

    pub fn unlisten(&self, id: u32) {
        let mut state = self.state.lock().unwrap();
        if state.listener.as_ref().is_some_and(|entry| entry.0 == id) {
            state.listener = None;
        }
    }

    pub fn watch_astro(
        &self,
        id: DeviceId,
        generation: u32,
        listener: Channel<Option<AstroSnapshot>>,
    ) -> Option<AstroSnapshot> {
        let mut state = self.state.lock().unwrap();
        let snapshot = state.astro_snapshot(&id, generation);
        if snapshot.is_some() {
            state.astro_listener = Some((id, generation, listener));
        }
        snapshot
    }

    pub fn unwatch_astro(&self, channel: u32) {
        let mut state = self.state.lock().unwrap();
        if state
            .astro_listener
            .as_ref()
            .is_some_and(|entry| entry.2.id() == channel)
        {
            state.astro_listener = None;
        }
    }

    pub fn apply_astro(&self, operation: AstroOperation) -> AstroResult {
        let mut state = self.state.lock().unwrap();
        let outcome = if state.snapshot.source == InventorySource::Simulation
            && let Some(demo) = &mut state.demo
        {
            demo.apply(&operation)
        } else {
            AstroOutcome::Rejected
        };
        if outcome == AstroOutcome::Confirmed {
            state.astro_changed(Some(operation.operation_id));
        }
        AstroResult {
            operation_id: operation.operation_id,
            outcome,
            snapshot: state
                .astro_snapshot(&operation.id, operation.generation)
                .filter(|snapshot| snapshot.generation == operation.generation),
        }
    }

    /// Saves exactly these headset settings (REF-058). The outcome arrives with
    /// the published snapshot; a list that is no longer current saves nothing.
    pub fn save_astro_settings(
        &self,
        id: DeviceId,
        generation: u32,
        hid_generation: u32,
        accepted: Vec<PendingNative>,
    ) {
        let mut state = self.state.lock().unwrap();
        let known = state
            .astro_snapshot(&id, generation)
            .is_some_and(|snapshot| {
                snapshot.generation == generation && snapshot.hid_generation == Some(hid_generation)
            });
        if !known {
            return;
        }
        if let Some(demo) = &mut state.demo {
            demo.save_settings(&accepted, std::time::Instant::now());
            state.astro_changed(None);
            return;
        }
        drop(state);
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.save_settings(
                Context {
                    device: id,
                    usb_generation: generation,
                    hid_generation,
                },
                accepted,
            );
        }
    }

    /// A headset setting is being adjusted: the wait of its save starts again.
    pub fn postpone_astro_save(&self) {
        if let Some(demo) = &mut self.state.lock().unwrap().demo {
            demo.postpone_save(std::time::Instant::now());
        }
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.postpone_settings_save();
        }
    }

    #[cfg(target_os = "linux")]
    fn dismiss_demo_save(&self) {
        let mut state = self.state.lock().unwrap();
        if state.demo.as_mut().is_some_and(DemoAstro::dismiss_save) {
            state.astro_changed(None);
        }
    }

    /// The memory of the simulated headset. `None` outside the simulation.
    pub fn simulated_memory(&self) -> Option<EqMemorySnapshot> {
        let state = self.state.lock().unwrap();
        state.demo.as_ref().map(DemoAstro::memory)
    }

    pub fn simulate_memory(
        &self,
        revision: u32,
        intent: EqMemoryIntent,
    ) -> Option<Result<EqMemorySnapshot, OperationError>> {
        let mut state = self.state.lock().unwrap();
        let demo = state.demo.as_mut()?;
        let before = demo.snapshot.clone();
        let result = demo.operate(revision, intent, std::time::Instant::now());
        if demo.snapshot != before {
            state.astro_changed(None);
        }
        Some(result)
    }

    pub fn refresh(&self) -> InventorySnapshot {
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            self.state.lock().unwrap().searching();
            worker.refresh();
        }
        self.snapshot()
    }

    pub fn set_automatic(&self, automatic: bool) {
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.set_automatic(automatic);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = automatic;
    }

    /// Sparse telemetry without an open view, for the notifications.
    pub fn set_monitoring(&self, monitoring: bool) {
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.set_monitoring(monitoring);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = monitoring;
    }

    /// Wakes for the notifications, only for the real inventory: simulated data
    /// never reaches the session. The channel closes at `shutdown`.
    #[cfg(target_os = "linux")]
    pub fn notices(&self) -> Option<std::sync::mpsc::Receiver<()>> {
        let mut state = self.state.lock().unwrap();
        if state.snapshot.source != InventorySource::System {
            return None;
        }
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        state.notices = Some(sender);
        Some(receiver)
    }

    /// Why the A50 connection was blocked, for the application records (REF-068).
    /// Absent in simulation, which never blocks.
    #[cfg(target_os = "linux")]
    pub(crate) fn block_entries(
        &self,
    ) -> Option<std::sync::mpsc::Receiver<platform::linux::safety::block_log::BlockEntry>> {
        self.state.lock().unwrap().safety.as_ref()?.blocks.listen()
    }

    #[cfg(target_os = "linux")]
    pub fn notice_view(&self) -> NoticeView {
        self.state.lock().unwrap().notice_view()
    }

    pub fn shutdown(&self) {
        #[cfg(target_os = "linux")]
        {
            self.state.lock().unwrap().notices = None;
            let control = self.astro_control.lock().unwrap().take();
            drop(control);
            let worker = self.worker.lock().unwrap().take();
            drop(worker);
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn eq_memory(
        &self,
        context: Context,
        request: platform::linux::discovery::MemoryRequest,
    ) -> Option<std::sync::mpsc::Receiver<alloy_core::astro::equalizer::memory::EqMemorySnapshot>>
    {
        let state = self.state.lock().unwrap();
        if state.snapshot.source != InventorySource::System
            || !state
                .snapshot
                .devices
                .iter()
                .any(|device| Published::matches_hid(&context, device))
        {
            return None;
        }
        drop(state);
        self.worker
            .lock()
            .unwrap()
            .as_ref()?
            .eq_memory(context, request)
    }

    pub fn set_astro_activity(&self, activity: AstroActivity) {
        #[cfg(target_os = "linux")]
        {
            {
                let mut previous = self.astro_activity.lock().unwrap();
                if *previous != activity {
                    if matches!(&*previous, AstroActivity::Device { .. }) {
                        self.dismiss_demo_save();
                    }
                    *previous = activity.clone();
                    self.stop_astro_meter(None);
                }
            }
            if let Some(control) = self.astro_control.lock().unwrap().as_ref() {
                control.set_activity(activity.clone());
            }
            if let Some(worker) = self.worker.lock().unwrap().as_ref() {
                worker.set_astro_activity(activity);
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = activity;
    }

    pub fn start_astro_meter(
        &self,
        id: DeviceId,
        generation: u32,
        instance: u32,
        changes: Channel<alloy_core::astro::AstroMeterFrame>,
    ) -> bool {
        #[cfg(target_os = "linux")]
        {
            let activity = self.astro_activity.lock().unwrap();
            if !matches!(&*activity, AstroActivity::Device {id:current, generation:usb, controls:true}
                if current == &id && *usb == generation)
            {
                return false;
            }
            let mut state = self.state.lock().unwrap();
            // The exclusive capture needs the device lock for as long as it exists.
            // The target is validated after the lock and the reread.
            let Ok(guard) = state.acquire_physical(&id, generation) else {
                return false;
            };
            if state.snapshot.source != InventorySource::System
                || !state
                    .astro_snapshot(&id, generation)
                    .is_some_and(|snapshot| {
                        snapshot.generation == generation
                            && snapshot.meter_available
                            && snapshot.routes.iter().any(|route| {
                                route.role == alloy_core::AudioRole::Microphone
                                    && route.instance == instance
                                    && route.muted == Some(false)
                            })
                    })
            {
                return false;
            }
            drop(state);
            self.worker
                .lock()
                .unwrap()
                .as_ref()
                .and_then(|worker| worker.meter())
                .is_some_and(|meter| {
                    // The capture owns the lock: it ends with the capture itself.
                    let started = meter.start(
                        platform::linux::audio::meter::Target {
                            id,
                            generation,
                            instance,
                        },
                        changes,
                        guard,
                    );
                    if started && !meter.available() {
                        self.state.lock().unwrap().meter_allowed = false;
                    }
                    started
                })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (id, generation, instance, changes);
            false
        }
    }

    pub fn stop_astro_meter(&self, channel_id: Option<u32>) {
        #[cfg(target_os = "linux")]
        if let Some(meter) = self
            .worker
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|worker| worker.meter())
        {
            meter.stop(channel_id);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = channel_id;
    }

    /// Opens the VATA view of one connection generation. `read` asks for the
    /// physical reading (Lighting); Settings only observes the identity.
    pub fn watch_vata(
        &self,
        id: DeviceId,
        generation: u32,
        read: bool,
        listener: Channel<Option<alloy_core::vata::reading::VataState>>,
    ) -> Option<alloy_core::vata::reading::VataState> {
        let mut state = self.state.lock().unwrap();
        let current = state.vata.state(&id, generation)?;
        state.vata_listener = Some((id.clone(), generation, read, listener));
        let pending = read.then(|| state.vata.request(&id, generation)).flatten();
        let snapshot = state.vata.state(&id, generation);
        drop(state);
        if let Some(key) = pending {
            self.submit_vata(key);
        }
        snapshot.or(Some(current))
    }

    pub fn unwatch_vata(&self, channel: u32) {
        let mut state = self.state.lock().unwrap();
        if state
            .vata_listener
            .as_ref()
            .is_some_and(|entry| entry.3.id() == channel)
        {
            state.vata_listener = None;
        }
    }

    /// Explicit reading on entry, focus return or "Ler novamente".
    pub fn refresh_vata(
        &self,
        id: DeviceId,
        generation: u32,
    ) -> Option<alloy_core::vata::reading::VataState> {
        let mut state = self.state.lock().unwrap();
        let pending = state.vata.request(&id, generation);
        let snapshot = state.vata.state(&id, generation);
        if pending.is_some() {
            state.vata_notify();
        }
        drop(state);
        if let Some(key) = pending {
            self.submit_vata(key);
        }
        snapshot
    }

    /// One intent of a finished gesture in Lighting. Validated here against
    /// the confirmed snapshot it was based on and again by the writer against
    /// a fresh reading. Never retried, never replayed on a reconnection.
    pub fn apply_vata(
        &self,
        id: DeviceId,
        generation: u32,
        revision: u32,
        intent: alloy_core::vata::control::Intent,
    ) -> Option<alloy_core::vata::reading::VataState> {
        let mut state = self.state.lock().unwrap();
        let job = match state.vata.prepare(&id, generation, revision, intent) {
            Ok(job) => job,
            Err(reason) => {
                state.vata.refuse(&id, generation, intent, reason);
                state.vata_notify();
                return state.vata.state(&id, generation);
            }
        };
        state.vata_notify();
        drop(state);
        #[cfg(target_os = "linux")]
        let job = match self.worker.lock().unwrap().as_ref() {
            Some(worker) => match worker.apply_vata(job) {
                Ok(replaced) => {
                    debug_assert!(replaced.is_none(), "uma intenção pendente por unidade");
                    let state = self.state.lock().unwrap();
                    return state.vata.state(&id, generation);
                }
                Err(job) => *job,
            },
            None => job,
        };
        let mut state = self.state.lock().unwrap();
        let key = job.key.clone();
        let _ = state.vata_applied(
            &key,
            vata::Applied {
                result: alloy_core::vata::control::WriteResult::Refused {
                    intent: job.intent,
                    reason: alloy_core::vata::writing::Refusal::Unavailable,
                },
                after: None,
                quarantined: false,
            },
        );
        state.vata.state(&id, generation)
    }

    /// Opens the view of the mouse and reads it again.
    pub fn watch_dex(
        &self,
        id: DeviceId,
        generation: u32,
        listener: Channel<Option<DexSnapshot>>,
    ) -> Option<DexSnapshot> {
        let mut state = self.state.lock().unwrap();
        if let Some(mouse) = state.dex_at(&id, generation) {
            mouse.refresh();
        }
        // Without a reading yet, the screen still waits for the first one.
        if !state.snapshot.devices.iter().any(|device| {
            device.id == id
                && device.generation == generation
                && device.model == DeviceModel::LogitechSuperlight2Dex
        }) {
            return None;
        }
        let snapshot = state.dex_snapshot(&id, generation);
        state.dex_listener = Some((id.clone(), generation, listener));
        drop(state);
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.watch_dex(Some(id));
        }
        snapshot
    }

    pub fn unwatch_dex(&self, channel: u32) {
        let mut state = self.state.lock().unwrap();
        if state
            .dex_listener
            .as_ref()
            .is_some_and(|entry| entry.2.id() == channel)
        {
            state.dex_listener = None;
            drop(state);
            #[cfg(target_os = "linux")]
            if let Some(worker) = self.worker.lock().unwrap().as_ref() {
                worker.watch_dex(None);
            }
        }
    }

    /// Reads the mouse again, when the window gets the focus back.
    pub fn refresh_dex(&self, id: DeviceId, generation: u32) -> Option<DexSnapshot> {
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.refresh_dex(&id);
        }
        self.with_dex(id, generation, dex::DemoDex::refresh)
    }

    /// One finished gesture in Controls: live at once, never saved here. On the
    /// real mouse, waits until it answers.
    pub fn apply_dex(
        &self,
        id: DeviceId,
        generation: u32,
        revision: u32,
        intent: DexIntent,
    ) -> Option<DexSnapshot> {
        #[cfg(target_os = "linux")]
        {
            let key = self
                .state
                .lock()
                .unwrap()
                .dex_board
                .accepts(&id, generation, revision);
            // The worker is free again before the wait.
            let outcome = key.and_then(|key| {
                let worker = self.worker.lock().unwrap();
                worker.as_ref()?.adjust_dex(key, intent)
            });
            if let Some(outcome) = outcome {
                let _ = outcome.recv();
            }
        }
        self.with_dex(id, generation, |mouse| {
            mouse.apply(revision, intent, std::time::Instant::now());
        })
    }

    /// Saves what is pending, only from "Gravar no mouse". The outcome arrives
    /// with the published snapshot. On the real mouse, waits until it ends.
    pub fn save_dex(&self, id: DeviceId, generation: u32, revision: u32) -> Option<DexSnapshot> {
        #[cfg(target_os = "linux")]
        {
            let key = {
                let mut state = self.state.lock().unwrap();
                let key = state.dex_board.begin_save(&id, generation, revision);
                if key.is_some() {
                    state.dex_notify();
                }
                key
            };
            if let Some(key) = key {
                let outcome = {
                    let worker = self.worker.lock().unwrap();
                    worker
                        .as_ref()
                        .and_then(|worker| worker.save_dex(key.clone()))
                };
                if let Some(outcome) = outcome {
                    let _ = outcome.recv();
                }
                let mut state = self.state.lock().unwrap();
                if state.dex_board.abandon(&key) {
                    state.dex_notify();
                }
            }
        }
        self.with_dex(id, generation, |mouse| {
            mouse.save(revision, std::time::Instant::now());
        })
    }

    /// Runs on the simulated mouse. For the real one, only gives what is known.
    fn with_dex(
        &self,
        id: DeviceId,
        generation: u32,
        run: impl FnOnce(&mut dex::DemoDex),
    ) -> Option<DexSnapshot> {
        let mut state = self.state.lock().unwrap();
        if let Some(mouse) = state.dex_at(&id, generation) {
            run(mouse);
            state.dex_notify();
        }
        state.dex_snapshot(&id, generation)
    }

    fn submit_vata(&self, key: vata::ReadKey) {
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref()
            && worker.read_vata(key.clone())
        {
            return;
        }
        // Without a reader the request cannot run: publish it as stale.
        let mut state = self.state.lock().unwrap();
        state.vata_complete(
            &key,
            vata::Outcome::Read(Err(alloy_core::vata::reading::ReadFailure::Stale)),
        );
    }

    /// Explicit retry: a failed preparation runs again and a device in use by
    /// another process is tried on the next physical operation.
    pub fn retry_physical(&self) {
        #[cfg(target_os = "linux")]
        {
            let safety = self.state.lock().unwrap().safety.clone();
            if let Some(safety) = safety {
                safety.retry();
            }
            self.state.lock().unwrap().probe_busy();
            if let Some(worker) = self.worker.lock().unwrap().as_ref() {
                worker.retry_astro();
            }
        }
    }

    pub fn persistent_model(&self, id: &DeviceId) -> Option<DeviceModel> {
        if self.source() == InventorySource::Simulation {
            return simulation::model(id);
        }
        // The current physical catalog has no verified per-unit identifier.
        None
    }

    /// Dono das preferências de apresentação de um dispositivo (REF-020).
    /// Unidade presente no inventário segue `PreferenceOwner::of`, que exige
    /// reconhecimento válido; a unidade só vale com identidade verificada e o
    /// modelo só no modo real. Identidade conhecida ausente do inventário
    /// (desconectada) continua editável. Não cria identidade física.
    pub fn preference_owner(&self, id: &DeviceId) -> Option<(DeviceModel, PreferenceOwner)> {
        let present = {
            let state = self.state.lock().unwrap();
            state
                .snapshot
                .devices
                .iter()
                .find(|device| &device.id == id)
                .cloned()
        };
        let Some(device) = present else {
            return self.persistent_model(id).map(|model| (model, id.into()));
        };
        match PreferenceOwner::of(&device)? {
            PreferenceOwner::Unit(_) => self.persistent_model(id).map(|model| (model, id.into())),
            owner if self.source() != InventorySource::Simulation => Some((device.model, owner)),
            PreferenceOwner::Model(_) => None,
        }
    }

    pub fn source(&self) -> InventorySource {
        self.state.lock().unwrap().snapshot.source
    }

    pub fn audio(&self) -> AudioState {
        let state = self.state.lock().unwrap();
        let mut audio = state.audio.clone();
        audio.endpoints.retain(|endpoint| {
            state.snapshot.devices.iter().any(|device| {
                device.id == endpoint.id
                    && device.generation == endpoint.generation
                    && device.connection == alloy_core::ConnectionState::Connected
            })
        });
        audio
    }

    #[cfg(target_os = "linux")]
    pub fn queue_astro_audio(
        &self,
        request: &AstroOperation,
    ) -> Option<std::sync::mpsc::Receiver<AstroOutcome>> {
        let control = self.astro_control.lock().unwrap();
        control
            .as_ref()?
            .submit(request, &self.state.lock().unwrap())
    }

    #[cfg(target_os = "linux")]
    pub fn enqueue_native(
        &self,
        request: &AstroOperation,
    ) -> Option<std::sync::mpsc::Receiver<AstroOutcome>> {
        use alloy_core::astro::{
            AstroIntent,
            transport::{NativeChange, NativeState},
        };
        let state = self.state.lock().unwrap();
        if state.snapshot.source != InventorySource::System
            || request.contract_version != alloy_core::CONTRACT_VERSION
            || request.operation_id == 0
        {
            return None;
        }
        let snapshot = state.astro_snapshot(&request.id, request.generation)?;
        let (change, expected) = match request.intent {
            AstroIntent::Sidetone { percent }
                if percent <= 100 && snapshot.sidetone_access.can_write =>
            {
                (
                    NativeChange::Sidetone(percent),
                    NativeState::Sidetone(snapshot.sidetone?),
                )
            }
            AstroIntent::NoiseGate { preset } if snapshot.noise_gate_access.can_write => (
                NativeChange::NoiseGate(preset),
                NativeState::NoiseGate(snapshot.noise_gate?),
            ),
            AstroIntent::Alerts { percent }
                if percent <= 100 && snapshot.alerts_access.can_write =>
            {
                (
                    NativeChange::Alerts(percent),
                    NativeState::Alerts(snapshot.alerts?),
                )
            }
            _ => return None,
        };
        let edit = platform::linux::discovery::NativeEdit {
            context: Context {
                device: request.id.clone(),
                usb_generation: request.generation,
                hid_generation: request.hid_generation?,
            },
            revision: request.revision,
            operation: request.operation_id,
            change,
            expected,
        };
        if !state.valid_native_edit(&edit) {
            let (response, result) = std::sync::mpsc::sync_channel(1);
            let _ = response.send(AstroOutcome::Conflict);
            return Some(result);
        }
        drop(state);
        self.worker.lock().unwrap().as_ref()?.queue_native(edit)
    }

    #[cfg(target_os = "linux")]
    pub fn complete_astro_audio(
        &self,
        request: &AstroOperation,
        outcome: AstroOutcome,
    ) -> AstroResult {
        let state = self.state.lock().unwrap();
        AstroResult {
            operation_id: request.operation_id,
            outcome,
            snapshot: state
                .astro_snapshot(&request.id, request.generation)
                .filter(|snapshot| snapshot.generation == request.generation),
        }
    }

    #[cfg(all(target_os = "linux", test))]
    pub(crate) fn published(&self) -> Arc<Mutex<Published>> {
        self.state.clone()
    }

    #[cfg(all(target_os = "linux", test))]
    pub fn audio_writer(&self) -> Option<platform::linux::audio::writer::Sender> {
        self.worker.lock().unwrap().as_ref()?.audio_writer()
    }
}

impl Published {
    /// Marks a device as held by another process, or clears the mark.
    pub fn set_physical_busy(
        &mut self,
        id: &DeviceId,
        generation: u32,
        owner: Option<Option<alloy_core::safety::ReleaseChannel>>,
    ) {
        let before = self.physical_busy.len();
        self.physical_busy
            .retain(|(key, usb, _)| key != id || *usb != generation);
        let changed = match owner {
            Some(owner) => {
                self.physical_busy.push((id.clone(), generation, owner));
                true
            }
            None => self.physical_busy.len() != before,
        };
        if changed {
            self.astro_changed(None);
        }
    }

    /// Explicit retry of the devices held by another process: each one is tried
    /// once now and released at once, so the interface shows the current owner
    /// or the free device instead of controls that the next operation refuses.
    #[cfg(target_os = "linux")]
    pub(crate) fn probe_busy(&mut self) {
        let busy = std::mem::take(&mut self.physical_busy);
        for (id, generation, _) in &busy {
            drop(self.acquire_physical(id, *generation));
        }
        if !busy.is_empty() {
            self.astro_changed(None);
        }
    }

    /// Takes the device lock for a PipeWire write or the meter. `None` without
    /// shared safety, only in automated tests.
    #[cfg(target_os = "linux")]
    pub(crate) fn acquire_physical(
        &mut self,
        id: &DeviceId,
        generation: u32,
    ) -> Result<Option<DeviceGuard>, ()> {
        match self.hold_physical(id, generation) {
            Ok(None) => Ok(None),
            Ok(guard) => {
                self.set_physical_busy(id, generation, None);
                Ok(guard)
            }
            Err(Some(Refusal::InUse(owner))) => {
                self.set_physical_busy(id, generation, Some(owner));
                Err(())
            }
            Err(Some(_)) => {
                self.astro_changed(None);
                Err(())
            }
            Err(None) => Err(()),
        }
    }

    /// The device lock without publishing the answer, for attempts nobody asked for.
    /// `Err(None)`: the headset is no longer connected.
    #[cfg(target_os = "linux")]
    fn hold_physical(
        &self,
        id: &DeviceId,
        generation: u32,
    ) -> Result<Option<DeviceGuard>, Option<Refusal>> {
        let Some(safety) = &self.safety else {
            return Ok(None);
        };
        let (_, _, token) = self
            .astro_usb
            .iter()
            .find(|(key, usb, _)| key == id && *usb == generation)
            .ok_or(None)?;
        safety.acquire(token).map(Some).map_err(Some)
    }

    fn physical_safety(
        &self,
        id: &DeviceId,
        generation: u32,
    ) -> alloy_core::safety::PhysicalSafety {
        use alloy_core::safety::PhysicalSafety;
        if let Some((_, _, owner)) = self
            .physical_busy
            .iter()
            .find(|(key, usb, _)| key == id && *usb == generation)
        {
            return PhysicalSafety::InUse { owner: *owner };
        }
        #[cfg(target_os = "linux")]
        if let Some(safety) = &self.safety {
            return safety.status();
        }
        PhysicalSafety::NotRequired
    }

    #[cfg(target_os = "linux")]
    fn wake_notices(&self) {
        if let Some(notices) = &self.notices {
            let _ = notices.try_send(());
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn notice_view(&self) -> NoticeView {
        NoticeView {
            discovery: self.snapshot.discovery,
            devices: self.snapshot.devices.clone(),
            headsets: self
                .snapshot
                .devices
                .iter()
                .filter_map(|device| {
                    if device.connection == alloy_core::ConnectionState::Disconnected {
                        return None;
                    }
                    // An inconclusive unit stays, without a reading: leaving the
                    // view would end its episode as a disconnection does.
                    use alloy_core::{astro::HeadsetState, notification::LinkState};
                    let unread = (HeadsetState::Unknown, None, LinkState::Unknown);
                    let (headset, battery, mut link) = match device.model {
                        DeviceModel::AstroA50Gen4PcXbox => {
                            self.hid_reading(device).map_or(unread, HidReading::notice)
                        }
                        // A mouse without an answer may only be asleep: it is
                        // never announced as a communication failure.
                        DeviceModel::LogitechSuperlight2Dex => {
                            self.dex_board.battery(device).map_or(unread, |battery| {
                                (HeadsetState::On, Some(battery), LinkState::Unknown)
                            })
                        }
                        _ => return None,
                    };
                    // REF-081: before the application is ready, no device of any
                    // model has failed.
                    if link == LinkState::Failing
                        && self.safety.as_ref().is_some_and(|safety| safety.starting())
                    {
                        link = LinkState::Unknown;
                    }
                    Some(HeadsetView {
                        device: device.id.clone(),
                        headset,
                        battery,
                        link,
                    })
                })
                .collect(),
        }
    }

    fn searching(&mut self) {
        let devices = self.snapshot.devices.clone();
        self.replace(DiscoveryState::Searching, devices);
    }

    pub fn replace(&mut self, discovery: DiscoveryState, mut devices: Vec<DeviceSnapshot>) {
        if self.snapshot.source == InventorySource::System {
            self.hid_readings.retain(|(context, _)| {
                devices
                    .iter()
                    .any(|device| Self::matches_hid(context, device))
            });
            for device in &mut devices {
                if device.model == DeviceModel::AstroA50Gen4PcXbox {
                    HidReading::reflect_inventory(self.hid_reading(device), device);
                }
                self.dex_board.reflect(device);
            }
        }
        if self.snapshot.discovery == discovery && self.snapshot.devices == devices {
            return;
        }
        self.snapshot.discovery = discovery;
        let astro_changed = |devices: &[DeviceSnapshot]| {
            devices
                .iter()
                .filter(|d| d.model == DeviceModel::AstroA50Gen4PcXbox)
                .cloned()
                .collect::<Vec<_>>()
        };
        let changed = astro_changed(&self.snapshot.devices) != astro_changed(&devices);
        self.snapshot.devices = devices;
        #[cfg(target_os = "linux")]
        if self.audio_operation.is_none() {
            self.refresh_balances();
        }
        if changed {
            self.astro_changed(None);
        }
        self.snapshot.revision = self
            .snapshot
            .revision
            .checked_add(1)
            .expect("revisão do inventário esgotada");
        #[cfg(target_os = "linux")]
        self.wake_notices();
        if let Some((_, listener)) = &self.listener
            && listener.send(self.snapshot.clone()).is_err()
        {
            self.listener = None;
        }
    }

    /// Publishes the identity of the VATA units and returns the readings that
    /// the open Lighting view needs again after a reconnection.
    pub fn vata_observe(&mut self, observations: Vec<vata::Observation>) -> Vec<vata::ReadKey> {
        let watched = self
            .vata_listener
            .as_ref()
            .map(|(id, generation, read, _)| (id.clone(), *generation, *read));
        let before = watched
            .as_ref()
            .and_then(|(id, generation, _)| self.vata.state(id, *generation));
        let reread = self.vata.observe(observations);
        let mut requests = Vec::new();
        if let Some((id, generation, true)) = &watched
            && reread
                .iter()
                .any(|key| key.id == *id && key.generation == *generation)
            && let Some(key) = self.vata.request(id, *generation)
        {
            requests.push(key);
        }
        let after = watched
            .as_ref()
            .and_then(|(id, generation, _)| self.vata.state(id, *generation));
        if before != after {
            self.vata_notify();
        }
        requests
    }

    pub fn vata_complete(&mut self, key: &vata::ReadKey, outcome: vata::Outcome) {
        if self.vata.complete(key, outcome) {
            self.vata_notify();
        }
    }

    /// Publishes a writer outcome; returns the reading to queue when the
    /// keyboard changed outside the Alloy.
    pub fn vata_applied(
        &mut self,
        key: &vata::ReadKey,
        applied: vata::Applied,
    ) -> Option<vata::ReadKey> {
        let (changed, reread) = self.vata.applied(key, applied);
        if changed {
            self.vata_notify();
        }
        reread
    }

    fn vata_notify(&mut self) {
        if let Some((id, generation, _, listener)) = &self.vata_listener
            && listener.send(self.vata.state(id, *generation)).is_err()
        {
            self.vata_listener = None;
        }
    }

    fn dex_at(&mut self, id: &DeviceId, generation: u32) -> Option<&mut dex::DemoDex> {
        self.dex.as_mut().filter(|mouse| {
            let snapshot = mouse.snapshot();
            snapshot.id == *id && snapshot.generation == generation
        })
    }

    fn dex_snapshot(&mut self, id: &DeviceId, generation: u32) -> Option<DexSnapshot> {
        match self.dex_at(id, generation) {
            Some(mouse) => Some(mouse.snapshot().clone()),
            None => self.dex_board.snapshot(id, generation),
        }
    }

    /// The mice of the last scan, before the inventory that shows them.
    pub fn dex_observe(&mut self, mice: Vec<(vata::ReadKey, alloy_core::dex::DexLink)>) {
        if self.dex_board.observe(mice) {
            self.dex_notify();
        }
    }

    pub fn dex_complete(&mut self, key: &vata::ReadKey, outcome: dex::board::Outcome, now_ms: f64) {
        if self.dex_board.complete(key, outcome, now_ms) {
            self.replace(self.snapshot.discovery, self.snapshot.devices.clone());
            self.dex_notify();
        }
    }

    /// The values that the mouse confirmed after a gesture, or none.
    pub fn dex_adjusted(
        &mut self,
        key: &vata::ReadKey,
        settings: Option<alloy_core::dex::DexSettings>,
    ) {
        if self.dex_board.adjusted(key, settings) {
            self.dex_notify();
        }
    }

    /// How a save on the real mouse ended.
    pub fn dex_saved(
        &mut self,
        key: &vata::ReadKey,
        save: alloy_core::dex::DexSave,
        settings: Option<alloy_core::dex::DexSettings>,
    ) {
        if self.dex_board.saved(key, save, settings) {
            self.dex_notify();
        }
    }

    fn dex_notify(&mut self) {
        if let Some((id, generation, listener)) = self.dex_listener.take()
            && listener.send(self.dex_snapshot(&id, generation)).is_ok()
        {
            self.dex_listener = Some((id, generation, listener));
        }
    }

    fn matches_hid(context: &Context, device: &DeviceSnapshot) -> bool {
        device.model == DeviceModel::AstroA50Gen4PcXbox
            && device.recognition == alloy_core::Recognition::Recognized
            && device.id == context.device
            && device.generation == context.usb_generation
            && device.hid_generation == Some(context.hid_generation)
            && device.connection == alloy_core::ConnectionState::Connected
            && device.access == alloy_core::TransportAccess::PermittedByMetadata
    }

    fn hid_reading(&self, device: &DeviceSnapshot) -> Option<&HidReading> {
        self.hid_readings
            .iter()
            .find_map(|(context, reading)| Self::matches_hid(context, device).then_some(reading))
    }

    #[cfg(target_os = "linux")]
    pub fn publish_hid(&mut self, context: &Context, reading: HidReading) {
        self.publish_hid_reading(context, reading, None);
    }

    #[cfg(target_os = "linux")]
    pub fn valid_native_edit(&self, edit: &platform::linux::discovery::NativeEdit) -> bool {
        self.snapshot.source == InventorySource::System
            && self.astro_revision == edit.revision
            && self.native_gates.permits_change(edit.change)
            && edit.permits_process_mode()
            && self
                .snapshot
                .devices
                .iter()
                .any(|device| Self::matches_hid(&edit.context, device))
    }

    #[cfg(target_os = "linux")]
    pub fn publish_native_result(
        &mut self,
        edit: &platform::linux::discovery::NativeEdit,
        reading: HidReading,
        operation: Option<u32>,
    ) -> bool {
        self.publish_hid_reading(&edit.context, reading, operation)
    }

    #[cfg(target_os = "linux")]
    fn publish_hid_reading(
        &mut self,
        context: &Context,
        reading: HidReading,
        operation: Option<u32>,
    ) -> bool {
        if self.snapshot.source != InventorySource::System
            || !self
                .snapshot
                .devices
                .iter()
                .any(|device| Self::matches_hid(context, device))
        {
            return false;
        }
        if let Some((_, previous)) = self.hid_readings.iter_mut().find(|(key, _)| key == context) {
            if *previous == reading && operation.is_none() {
                return true;
            }
            *previous = reading;
        } else {
            self.hid_readings.push((context.clone(), reading));
        }
        self.follow_headset();
        let previous = self.astro_revision;
        self.replace(self.snapshot.discovery, self.snapshot.devices.clone());
        if self.astro_revision == previous {
            self.astro_changed(operation);
        }
        true
    }

    pub(crate) fn astro_snapshot(&self, id: &DeviceId, generation: u32) -> Option<AstroSnapshot> {
        let device = self.snapshot.devices.iter().find(|device| {
            device.id == *id
                && device.model == DeviceModel::AstroA50Gen4PcXbox
                && device.recognition == alloy_core::Recognition::Recognized
        })?;
        let mut next = if let Some(demo) = &self.demo {
            demo.snapshot.clone()
        } else {
            let mut snapshot = physical_snapshot(device, &self.audio, self.hid_reading(device));
            #[cfg(target_os = "linux")]
            {
                // Stable: native writes only on the firmware of their evidence (D7).
                // The worker applies the same judgment again when the write runs.
                let locked = crate::capabilities::process().firmware_locked();
                let check = crate::capabilities::FirmwareCheck::native(
                    snapshot.base_firmware.as_ref(),
                    snapshot.headset_firmware.as_ref(),
                );
                let firmware = check.permits(locked);
                let gates = self.native_gates;
                snapshot.firmware_unvalidated = locked
                    && check == crate::capabilities::FirmwareCheck::Unvalidated
                    && (gates.sidetone || gates.noise_gate || gates.alerts);
                let locked = self
                    .hid_reading(device)
                    .is_some_and(HidReading::settings_locked);
                let native = |gate: bool| gate && firmware && !locked;
                snapshot.sidetone_access.can_write = native(self.native_gates.sidetone)
                    && snapshot.sidetone_access.availability == alloy_core::Availability::Available
                    && snapshot.sidetone.is_some();
                snapshot.noise_gate_access.can_write = native(self.native_gates.noise_gate)
                    && snapshot.noise_gate_access.availability
                        == alloy_core::Availability::Available
                    && snapshot.noise_gate.is_some();
                snapshot.alerts_access.can_write = native(self.native_gates.alerts)
                    && snapshot.alerts_access.availability == alloy_core::Availability::Available
                    && snapshot.alerts.is_some();
            }
            #[cfg(target_os = "linux")]
            for route in &mut snapshot.routes {
                let writable = self.audio.levels.iter().any(|reading| {
                    reading.route.instance == route.instance
                        && reading.id == snapshot.id
                        && reading.generation == snapshot.generation
                        && reading.writable
                });
                route.access.can_write = writable && self.audio_gates.can_write_route(route);
                route.mute_access.can_write = writable && self.audio_gates.can_mute(route);
            }
            #[cfg(target_os = "linux")]
            if let Some(balance) = self.balance_for(&snapshot.id, snapshot.generation) {
                let heard = live_balance::combined(snapshot.headset_balance, balance.position);
                snapshot.balance = Some(heard.round() as i16);
                snapshot.balance_reset_external = balance.reset_external;
                for route in &mut snapshot.routes {
                    let index = match route.role {
                        alloy_core::AudioRole::GamePlayback => 0,
                        alloy_core::AudioRole::ChatPlayback => 1,
                        _ => continue,
                    };
                    route.reference_percent = Some(peak(&balance.references[index]) * 100.0);
                }
            }
            snapshot.meter_available = self.meter_allowed
                && snapshot.routes.iter().any(|route| {
                    route.role == alloy_core::AudioRole::Microphone
                        && route.muted == Some(false)
                        && route
                            .channels
                            .as_ref()
                            .is_some_and(|channels| channels.len() == 1)
                });
            snapshot
        };
        // A mounted page can observe a replacement of its context, but operation results
        // never disclose or accept the replacement generation as the original target.
        if next.generation != generation && next.source == InventorySource::Simulation {
            return None;
        }
        if device.connection == alloy_core::ConnectionState::Connected
            && next.source == InventorySource::System
        {
            next.usb_port = self
                .astro_ports
                .iter()
                .find(|(key, generation, _)| *key == device.id && *generation == device.generation)
                .map(|(_, _, port)| port.clone());
            // O ID USB acompanha a sessão física, como a porta (REF-044).
            next.usb_id = next
                .usb_port
                .as_ref()
                .map(|_| catalog::Candidate::Astro.usb_id());
        }
        if next.source == InventorySource::System {
            next.physical_safety = self.physical_safety(&next.id, next.generation);
            #[cfg(target_os = "linux")]
            if self.safety.is_some() && !next.physical_safety.permits_physical() {
                // No physical capability is offered before the shared root is ready.
                for access in [
                    &mut next.sidetone_access,
                    &mut next.noise_gate_access,
                    &mut next.alerts_access,
                ] {
                    access.can_write = false;
                }
                for route in &mut next.routes {
                    route.access.can_write = false;
                    route.mute_access.can_write = false;
                }
                next.meter_available = false;
            }
        }
        next.revision = self.astro_revision;
        next.confirmed_operation_id = self.astro_operation;
        Some(next)
    }

    /// Publishes a change of the simulated headset, also to the Home.
    fn demo_changed(&mut self) {
        let mut devices = self.snapshot.devices.clone();
        if let Some(demo) = &self.demo
            && let Some(device) = devices
                .iter_mut()
                .find(|device| device.id == demo.snapshot.id)
        {
            demo.reflect_inventory(device);
        }
        let previous = self.astro_revision;
        self.replace(self.snapshot.discovery, devices);
        if self.astro_revision == previous {
            self.astro_changed(None);
        }
    }

    fn astro_changed(&mut self, confirmed_operation: Option<u32>) {
        self.astro_operation = confirmed_operation;
        self.astro_revision = self
            .astro_revision
            .checked_add(1)
            .expect("revisão do ASTRO esgotada");
        #[cfg(target_os = "linux")]
        self.wake_notices();
        if let Some(demo) = &mut self.demo {
            demo.snapshot.revision = self.astro_revision;
        }
        if let Some((id, generation, listener)) = &self.astro_listener
            && listener.send(self.astro_snapshot(id, *generation)).is_err()
        {
            self.astro_listener = None;
        }
    }

    #[cfg(target_os = "linux")]
    pub fn update_astro_ports(&mut self, supervisor: &alloy_core::inventory::Supervisor) {
        let next: Vec<_> = supervisor
            .astro_sessions()
            .into_iter()
            .filter_map(|(path, target)| {
                let port = std::path::Path::new(&path).file_name()?.to_str()?;
                let (bus, location) = port.split_once('-')?;
                if port.len() > 24
                    || bus.parse::<u16>().is_err()
                    || !location.split('.').all(|part| part.parse::<u16>().is_ok())
                {
                    return None;
                }
                Some((target.id, target.generation, port.to_owned()))
            })
            .collect();
        self.astro_usb = supervisor
            .astro_sessions()
            .into_values()
            .map(|target| (target.id, target.generation, target.incarnation))
            .collect();
        if next != self.astro_ports {
            self.astro_ports = next;
            self.astro_changed(None);
        }
    }

    #[cfg(target_os = "linux")]
    fn balance_for(&self, id: &DeviceId, generation: u32) -> Option<&BalanceSession> {
        self.balances
            .iter()
            .find_map(|(key, usb, balance)| (key == id && *usb == generation).then_some(balance))
    }

    #[cfg(target_os = "linux")]
    fn set_balance(
        &mut self,
        id: &DeviceId,
        generation: u32,
        mut balance: BalanceSession,
        headset: Option<i16>,
    ) {
        if let Some(previous) = self.balance_mut(id, generation) {
            balance.succeed(previous, headset);
            *previous = balance;
        }
    }

    /// Position set by the buttons of the headset, when it is read (REF-088).
    #[cfg(target_os = "linux")]
    fn headset_balance(&self, id: &DeviceId, generation: u32) -> Option<i16> {
        self.snapshot
            .devices
            .iter()
            .find(|device| device.id == *id && device.generation == generation)
            .and_then(|device| self.hid_reading(device))
            .and_then(HidReading::balance)
    }

    /// Compares each balance with the headset. One that was overtaken is undone by the
    /// audio worker.
    #[cfg(target_os = "linux")]
    fn follow_headset(&mut self) {
        let mut balances = std::mem::take(&mut self.balances);
        for (id, generation, balance) in &mut balances {
            balance.follow(self.headset_balance(id, *generation));
        }
        self.balances = balances;
        if self
            .balances
            .iter()
            .any(|(_, _, balance)| balance.overtaken)
            && let Some(wake) = &self.recenter
        {
            wake();
        }
    }

    #[cfg(target_os = "linux")]
    fn balance_mut(&mut self, id: &DeviceId, generation: u32) -> Option<&mut BalanceSession> {
        self.balances
            .iter_mut()
            .find_map(|(key, usb, balance)| (key == id && *usb == generation).then_some(balance))
    }

    #[cfg(target_os = "linux")]
    fn refresh_balances(&mut self) {
        // The low volume of a slot switch is nobody's choice: judged when it is back.
        if self.hush.is_some() {
            return;
        }
        if !self.audio_gates.can_balance() {
            self.balances.clear();
            return;
        }
        let prior = std::mem::take(&mut self.balances);
        self.balances = self
            .snapshot
            .devices
            .iter()
            .filter(|device| device.connection == alloy_core::ConnectionState::Connected)
            .filter_map(|device| {
                let get = |role| {
                    let reading = self.audio.levels.iter().find(|reading| {
                        reading.id == device.id
                            && reading.generation == device.generation
                            && reading.route.role == role
                            && reading.writable
                    })?;
                    let route = &reading.route;
                    Some(RouteReading {
                        instance: route.instance,
                        revision: route.revision,
                        gains: route.channels.clone()?,
                        muted: route.muted?,
                    })
                };
                let pair = [
                    get(alloy_core::AudioRole::GamePlayback)?,
                    get(alloy_core::AudioRole::ChatPlayback)?,
                ];
                let mut balance = prior.iter().find_map(|(id, generation, balance)| {
                    (id == &device.id && *generation == device.generation).then(|| balance.clone())
                });
                let balance = if let Some(balance) = balance.as_mut() {
                    balance.observe(pair);
                    balance.clone()
                } else {
                    let mut balance = BalanceSession::new(pair);
                    for (route, role) in BALANCED {
                        if let Some((node, gains)) =
                            self.node_of(&device.id, device.generation, role)
                            && let Some(reference) = self.volume_returns.claim(node, role, gains)
                        {
                            balance.recover(route, reference);
                        }
                    }
                    balance
                };
                Some((device.id.clone(), device.generation, balance))
            })
            .collect();
        if !self.balances.is_empty()
            && self.volume_returns.settle()
            && self.awaits_recovery()
            && let Some(wake) = &self.recovery
        {
            wake();
        }
        self.save_volume_returns();
    }

    /// Silences the Game output while the returned value lives (REF-090). `None` when
    /// this process may not change volumes.
    #[cfg(target_os = "linux")]
    pub(crate) fn quiet_game(&self, id: &DeviceId, generation: u32) -> Option<QuietGame> {
        self.quiet.as_ref()?(id, generation)
    }

    #[cfg(target_os = "linux")]
    fn node_of(
        &self,
        id: &DeviceId,
        generation: u32,
        role: alloy_core::AudioRole,
    ) -> Option<(volume_returns::NodeIdentity, &[f64])> {
        let reading = self.audio.levels.iter().find(|reading| {
            reading.id == *id && reading.generation == generation && reading.route.role == role
        })?;
        Some((reading.node?, reading.route.channels.as_deref()?))
    }

    /// Keeps on disk what a crash would leave lowered. Called before each write too.
    #[cfg(target_os = "linux")]
    fn save_volume_returns(&mut self) {
        let mut debts: Vec<_> = self.hush.iter().cloned().collect();
        for (id, generation, balance) in &self.balances {
            for (route, role) in BALANCED {
                if let Some((reference, gains)) = balance.debt(route)
                    && let Some((node, _)) = self.node_of(id, *generation, role)
                {
                    debts.push(volume_returns::Debt {
                        node,
                        role,
                        reference,
                        gains,
                    });
                }
            }
        }
        self.volume_returns.save(debts);
    }

    pub fn audio_update(&mut self, audio: AudioState) {
        if self.audio != audio {
            self.audio = audio;
            if self.audio_operation.is_none() {
                #[cfg(target_os = "linux")]
                self.refresh_balances();
                #[cfg(target_os = "linux")]
                self.follow_headset();
                self.audio_epoch = self.audio_epoch.wrapping_add(1);
                self.astro_changed(None);
            }
        }
    }
}

#[cfg(test)]
impl Published {
    #[cfg(target_os = "linux")]
    pub(crate) fn audio_state(&self) -> AudioState {
        self.audio.clone()
    }

    #[cfg(all(target_os = "linux", test))]
    pub(crate) fn forget_balances(&mut self) {
        self.balances.clear();
    }

    /// An empty system publication for worker regressions.
    pub(crate) fn for_tests() -> Self {
        Self {
            snapshot: system_snapshot(DiscoveryState::Initializing),
            listener: None,
            audio: AudioState::default(),
            audio_epoch: 0,
            audio_operation: None,
            #[cfg(target_os = "linux")]
            audio_gates: AudioGates::default(),
            #[cfg(target_os = "linux")]
            native_gates: Default::default(),
            #[cfg(target_os = "linux")]
            balances: Vec::new(),
            #[cfg(target_os = "linux")]
            volume_returns: Default::default(),
            #[cfg(target_os = "linux")]
            recovery: None,
            #[cfg(target_os = "linux")]
            recenter: None,
            #[cfg(target_os = "linux")]
            quiet: None,
            #[cfg(target_os = "linux")]
            hush: None,
            meter_allowed: false,
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
            #[cfg(target_os = "linux")]
            safety: None,
            physical_busy: Vec::new(),
            astro_usb: Vec::new(),
            vata: Default::default(),
            vata_listener: None,
            dex: None,
            dex_board: Default::default(),
            dex_listener: None,
            #[cfg(target_os = "linux")]
            notices: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astro_confirmations_correlate_with_intents_and_unsolicited_updates_do_not() {
        use alloy_core::{CONTRACT_VERSION, astro::AstroIntent};

        let inventory = Inventory::with_demo(
            Some(SimulationScenario::Present),
            true,
            DemoScenario::On,
            #[cfg(target_os = "linux")]
            None,
            None,
        );
        let device = inventory.snapshot().devices.remove(0);
        let request = AstroOperation {
            contract_version: CONTRACT_VERSION,
            id: device.id.clone(),
            generation: device.generation,
            hid_generation: device.hid_generation,
            revision: 1,
            operation_id: 20,
            intent: AstroIntent::Sidetone { percent: 42 },
        };
        let confirmed = inventory.apply_astro(request.clone());
        assert_eq!(confirmed.outcome, AstroOutcome::Confirmed);
        let confirmed = confirmed.snapshot.unwrap();
        assert_eq!(confirmed.confirmed_operation_id, Some(20));
        assert_eq!(confirmed.sidetone.unwrap().active, 42);

        let replay = inventory.apply_astro(request);
        assert_eq!(replay.outcome, AstroOutcome::Conflict);
        assert_eq!(replay.snapshot.unwrap().revision, confirmed.revision);

        let mut state = inventory.state.lock().unwrap();
        state.astro_changed(None);
        let published = state.astro_snapshot(&device.id, device.generation).unwrap();
        assert_eq!(published.confirmed_operation_id, None);
        assert!(published.revision > confirmed.revision);
    }

    #[test]
    fn a_simulated_device_has_no_authority_over_physical_preferences() {
        let id = DeviceId::from_verified_key("sim-astro-a50-01").unwrap();
        let demo = Inventory::new(Some(SimulationScenario::Absent), true, None);
        #[cfg(target_os = "linux")]
        assert!(demo.worker.lock().unwrap().is_none());
        assert!(demo.audio().endpoints.is_empty());
        assert_eq!(
            demo.persistent_model(&id),
            Some(DeviceModel::AstroA50Gen4PcXbox)
        );
        let published = Published {
            snapshot: system_snapshot(DiscoveryState::Unavailable),
            listener: None,
            audio: AudioState::default(),
            audio_epoch: 0,
            audio_operation: None,
            #[cfg(target_os = "linux")]
            audio_gates: AudioGates::default(),
            #[cfg(target_os = "linux")]
            native_gates: Default::default(),
            #[cfg(target_os = "linux")]
            balances: Vec::new(),
            #[cfg(target_os = "linux")]
            volume_returns: Default::default(),
            #[cfg(target_os = "linux")]
            recovery: None,
            #[cfg(target_os = "linux")]
            recenter: None,
            #[cfg(target_os = "linux")]
            quiet: None,
            #[cfg(target_os = "linux")]
            hush: None,
            meter_allowed: false,
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
            #[cfg(target_os = "linux")]
            safety: None,
            physical_busy: Vec::new(),
            astro_usb: Vec::new(),
            vata: Default::default(),
            vata_listener: None,
            dex: None,
            dex_board: Default::default(),
            dex_listener: None,
            #[cfg(target_os = "linux")]
            notices: None,
        };
        let real = Inventory {
            state: Arc::new(Mutex::new(published)),
            #[cfg(target_os = "linux")]
            worker: Mutex::new(None),
            #[cfg(target_os = "linux")]
            astro_control: Mutex::new(None),
            #[cfg(target_os = "linux")]
            astro_activity: Mutex::new(AstroActivity::Hidden),
        };
        assert_eq!(real.persistent_model(&id), None);
        assert_eq!(real.snapshot().devices.len(), 0);
    }
    #[test]
    #[cfg(target_os = "linux")]
    fn hid_readings_update_home_and_cannot_cross_an_acl_or_generation_change() {
        use alloy_core::{
            Availability, CapabilityId, CapabilityValue, Recognition, TransportAccess,
            ValueFreshness,
            astro::{BatteryReading, HeadsetState, telemetry::Telemetry},
            inventory::{Observation, Scan, Supervisor},
        };
        use std::{collections::BTreeSet, time::Instant};

        let scan = |access| Scan {
            present: BTreeSet::from(["port".into()]),
            observed: vec![Observation {
                key: "port".into(),
                incarnation: Some("attachment".into()),
                hid_incarnation: Some("hid".into()),
                model: DeviceModel::AstroA50Gen4PcXbox,
                recognition: Recognition::Recognized,
                access,
            }],
        };
        let permitted = TransportAccess::PermittedByMetadata;
        let mut supervisor = Supervisor::new("test".into());
        let initial = supervisor.reconcile(scan(permitted), &BTreeSet::new(), true);
        let device = &initial[0];
        let context = Context {
            device: device.id.clone(),
            usb_generation: device.generation,
            hid_generation: device.hid_generation.unwrap(),
        };
        let mut state = Published {
            snapshot: system_snapshot(DiscoveryState::Initializing),
            listener: None,
            audio: AudioState::default(),
            audio_epoch: 0,
            audio_operation: None,
            #[cfg(target_os = "linux")]
            audio_gates: AudioGates::default(),
            #[cfg(target_os = "linux")]
            native_gates: Default::default(),
            #[cfg(target_os = "linux")]
            balances: Vec::new(),
            #[cfg(target_os = "linux")]
            volume_returns: Default::default(),
            #[cfg(target_os = "linux")]
            recovery: None,
            #[cfg(target_os = "linux")]
            recenter: None,
            #[cfg(target_os = "linux")]
            quiet: None,
            #[cfg(target_os = "linux")]
            hush: None,
            meter_allowed: false,
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
            #[cfg(target_os = "linux")]
            safety: None,
            physical_busy: Vec::new(),
            astro_usb: Vec::new(),
            vata: Default::default(),
            vata_listener: None,
            dex: None,
            dex_board: Default::default(),
            dex_listener: None,
            #[cfg(target_os = "linux")]
            notices: None,
        };
        state.replace(DiscoveryState::Available, initial);
        let now = Instant::now();
        let battery = BatteryReading::new(73, false, context.hid_generation, now, 10.0).unwrap();
        let telemetry = Telemetry {
            headset: HeadsetState::On,
            battery: Some(battery),
            ..Telemetry::default()
        };
        let read =
            |now| HidReading::from_telemetry(&context, &telemetry, Availability::Available, now);
        let battery_capability = |published: &Published| {
            published.snapshot.devices[0]
                .capabilities
                .iter()
                .find(|capability| capability.id == CapabilityId::Battery)
                .unwrap()
                .clone()
        };
        state.publish_hid(&context, read(now));
        assert_eq!(
            battery_capability(&state).value,
            Some(CapabilityValue::BatteryPercent(73))
        );
        let rendered = state
            .astro_snapshot(&context.device, context.usb_generation)
            .unwrap();
        assert_eq!(rendered.headset, HeadsetState::On);
        assert_eq!(
            state.snapshot.devices[0].battery_power,
            Some(alloy_core::astro::BatteryPower::Discharging)
        );
        assert!(!rendered.hid_access.can_write);

        // REF-055: o percentual pode ficar estável ao iniciar a carga.
        let docked = Telemetry {
            headset: HeadsetState::Docked,
            battery: BatteryReading::new(73, true, context.hid_generation, now, 10.0),
            ..Telemetry::default()
        };
        state.publish_hid(
            &context,
            HidReading::from_telemetry(&context, &docked, Availability::Available, now),
        );
        assert_eq!(
            state.snapshot.devices[0].battery_power,
            Some(alloy_core::astro::BatteryPower::Charging)
        );
        let expiry = battery.expires_at().unwrap();
        state.publish_hid(&context, read(expiry));
        assert_eq!(battery_capability(&state).freshness, ValueFreshness::Stale);
        assert_eq!(state.snapshot.devices[0].battery_power, None);
        assert!(!battery_capability(&state).can_read);

        let denied = supervisor.reconcile(
            scan(TransportAccess::PermissionDenied),
            &BTreeSet::new(),
            false,
        );
        state.replace(DiscoveryState::Available, denied);
        assert_eq!(
            battery_capability(&state).availability,
            Availability::PermissionDenied
        );
        assert_eq!(battery_capability(&state).value, None);

        let recovered = supervisor.reconcile(scan(permitted), &BTreeSet::new(), false);
        assert_ne!(recovered[0].hid_generation, Some(context.hid_generation));
        state.replace(DiscoveryState::Available, recovered);
        state.publish_hid(&context, read(now));
        assert_eq!(battery_capability(&state).value, None);
        assert!(state.hid_readings.is_empty());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_mouse_that_was_read_reaches_the_home_and_the_battery_notice() {
        use alloy_core::{
            Recognition, TransportAccess,
            astro::{BatteryPower, HeadsetState},
            dex::{
                DexLink,
                hidpp::{Failure, MouseReading},
            },
            inventory::{Observation, Scan, Supervisor},
            notification::LinkState,
        };

        let devices = Supervisor::new("test".into()).reconcile(
            Scan {
                present: ["1-2".into()].into(),
                observed: vec![Observation {
                    key: "1-2".into(),
                    incarnation: Some("1".into()),
                    hid_incarnation: Some("hid".into()),
                    model: DeviceModel::LogitechSuperlight2Dex,
                    recognition: Recognition::Recognized,
                    access: TransportAccess::PermittedByMetadata,
                }],
            },
            &Default::default(),
            true,
        );
        let key = vata::ReadKey {
            id: devices[0].id.clone(),
            generation: devices[0].generation,
            hid_generation: devices[0].hid_generation.unwrap(),
        };
        let mut state = Published::for_tests();
        state.dex_observe(vec![(key.clone(), DexLink::Receiver)]);
        state.replace(DiscoveryState::Available, devices);
        assert_eq!(
            state.snapshot.devices[0].headset,
            Some(alloy_core::ConnectionState::Unknown)
        );
        let outcome = |mouse| dex::board::Outcome {
            receiver: Some("07.02.B0011".into()),
            mouse,
        };
        let answered = MouseReading {
            application: "MPM 37.03.0007".into(),
            bootloader: "BL2 38.03.0007".into(),
            battery: (15, BatteryPower::Discharging),
            settings: None,
        };
        state.dex_complete(&key, outcome(Ok(answered)), 1.0);
        assert_eq!(
            state.snapshot.devices[0].battery_power,
            Some(BatteryPower::Discharging)
        );
        let view = state.notice_view();
        assert_eq!(view.headsets[0].headset, HeadsetState::On);
        assert_eq!(view.headsets[0].battery.unwrap().percent, 15);

        // Asleep: no old charge and no communication failure to announce.
        state.dex_complete(&key, outcome(Err(Failure::Unanswered)), 2.0);
        assert_eq!(state.snapshot.devices[0].battery_power, None);
        let view = state.notice_view();
        assert_eq!(view.headsets[0].battery, None);
        assert_eq!(view.headsets[0].link, LinkState::Unknown);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn notices_keep_an_inconclusive_headset_and_drop_a_disconnected_one() {
        use alloy_core::{
            Availability, Recognition, TransportAccess,
            astro::telemetry::Telemetry,
            inventory::{Observation, Scan, Supervisor},
            notification::LinkState,
        };
        use std::collections::BTreeSet;

        let mut supervisor = Supervisor::new("test".into());
        let devices = supervisor.reconcile(
            Scan {
                present: BTreeSet::from(["1-4".into()]),
                observed: vec![Observation {
                    key: "1-4".into(),
                    incarnation: Some("1".into()),
                    hid_incarnation: Some("hid".into()),
                    model: DeviceModel::AstroA50Gen4PcXbox,
                    recognition: Recognition::Recognized,
                    access: TransportAccess::PermittedByMetadata,
                }],
            },
            &BTreeSet::new(),
            true,
        );
        let context = Context {
            device: devices[0].id.clone(),
            usb_generation: devices[0].generation,
            hid_generation: devices[0].hid_generation.unwrap(),
        };
        let (sender, wakes) = std::sync::mpsc::sync_channel(1);
        let mut state = Published::for_tests();
        state.notices = Some(sender);
        state.replace(DiscoveryState::Available, devices);
        assert_eq!(wakes.try_recv(), Ok(()));
        for (status, link) in [
            (Availability::CommunicationFailure, LinkState::Failing),
            (Availability::PermissionDenied, LinkState::Unknown),
            (Availability::Available, LinkState::Healthy),
        ] {
            state.publish_hid(
                &context,
                HidReading::from_telemetry(
                    &context,
                    &Telemetry::default(),
                    status,
                    std::time::Instant::now(),
                ),
            );
            assert_eq!(wakes.try_recv(), Ok(()));
            assert_eq!(state.notice_view().headsets[0].link, link);
        }

        // REF-081: the same failure says nothing until the application is ready.
        let dir = tempfile::tempdir().unwrap();
        let safety = std::sync::Arc::new(platform::linux::safety::test_safety(
            dir.path(),
            alloy_core::safety::ReleaseChannel::Stable,
            platform::linux::safety::STABLE_IDENTIFIER,
        ));
        safety.begin_preparation();
        state.safety = Some(safety.clone());
        state.publish_hid(
            &context,
            HidReading::from_telemetry(
                &context,
                &Telemetry::default(),
                Availability::CommunicationFailure,
                std::time::Instant::now(),
            ),
        );
        assert_eq!(state.notice_view().headsets[0].link, LinkState::Unknown);
        safety.abandon_preparation();
        assert_eq!(state.notice_view().headsets[0].link, LinkState::Failing);
        safety.prepare();
        assert_eq!(state.notice_view().headsets[0].link, LinkState::Failing);

        supervisor.suspend();
        state.replace(DiscoveryState::Degraded, supervisor.devices());
        let view = state.notice_view();
        assert_eq!(view.headsets[0].device, context.device);
        assert_eq!(view.headsets[0].link, LinkState::Unknown);
        supervisor.confirm_removals(&BTreeSet::from(["1-4".into()]));
        state.replace(DiscoveryState::Empty, supervisor.devices());
        assert!(state.notice_view().headsets.is_empty());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn physical_controls_follow_the_shared_safety_state() {
        use alloy_core::{
            Availability, Recognition, TransportAccess,
            astro::{HeadsetState, NativePercent, telemetry::Telemetry},
            inventory::{Observation, Scan, Supervisor},
            safety::{PhysicalSafety, ReleaseChannel},
        };
        use platform::linux::safety::test_safety;
        use std::{collections::BTreeSet, time::Instant};

        let dir = tempfile::tempdir().unwrap();
        let stable = Arc::new(test_safety(
            dir.path(),
            ReleaseChannel::Stable,
            "com.alloyengine.desktop",
        ));
        let dev = test_safety(
            dir.path(),
            ReleaseChannel::Development,
            "com.alloyengine.desktop.dev",
        );
        let mut supervisor = Supervisor::new("test".into());
        let initial = supervisor.reconcile(
            Scan {
                present: BTreeSet::from(["1-4".into()]),
                observed: vec![Observation {
                    key: "1-4".into(),
                    incarnation: Some("1:2:3:4".into()),
                    hid_incarnation: Some("hid".into()),
                    model: DeviceModel::AstroA50Gen4PcXbox,
                    recognition: Recognition::Recognized,
                    access: TransportAccess::PermittedByMetadata,
                }],
            },
            &BTreeSet::new(),
            true,
        );
        let device = initial[0].clone();
        let context = Context {
            device: device.id.clone(),
            usb_generation: device.generation,
            hid_generation: device.hid_generation.unwrap(),
        };
        let mut state = Published {
            snapshot: system_snapshot(DiscoveryState::Initializing),
            listener: None,
            audio: AudioState::default(),
            audio_epoch: 0,
            audio_operation: None,
            audio_gates: AudioGates::default(),
            native_gates: alloy_core::astro::transport::Gates {
                sidetone: true,
                ..Default::default()
            },
            balances: Vec::new(),
            #[cfg(target_os = "linux")]
            volume_returns: Default::default(),
            #[cfg(target_os = "linux")]
            recovery: None,
            #[cfg(target_os = "linux")]
            recenter: None,
            #[cfg(target_os = "linux")]
            quiet: None,
            #[cfg(target_os = "linux")]
            hush: None,
            meter_allowed: false,
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
            safety: Some(stable.clone()),
            physical_busy: Vec::new(),
            astro_usb: Vec::new(),
            vata: Default::default(),
            vata_listener: None,
            dex: None,
            dex_board: Default::default(),
            dex_listener: None,
            #[cfg(target_os = "linux")]
            notices: None,
        };
        state.replace(DiscoveryState::Available, initial);
        state.update_astro_ports(&supervisor);
        let firmware = |version: &str, freshness| {
            Some(alloy_core::astro::FirmwareReading {
                version: version.into(),
                freshness,
            })
        };
        let telemetry = Telemetry {
            headset: HeadsetState::On,
            base_firmware: firmware("40372.43", alloy_core::ValueFreshness::Current),
            headset_firmware: firmware("39964.43", alloy_core::ValueFreshness::Current),
            sidetone: Some(NativePercent {
                active: 10,
                saved: 10,
            }),
            ..Telemetry::default()
        };
        state.publish_hid(
            &context,
            HidReading::from_telemetry(
                &context,
                &telemetry,
                Availability::Available,
                Instant::now(),
            ),
        );
        let render =
            |state: &Published| state.astro_snapshot(&device.id, device.generation).unwrap();
        // Not prepared yet: no physical capability is offered.
        assert_eq!(render(&state).physical_safety, PhysicalSafety::NotRequired);
        assert!(!render(&state).sidetone_access.can_write);
        assert!(
            state
                .acquire_physical(&device.id, device.generation)
                .is_err()
        );

        stable.prepare();
        assert_eq!(render(&state).physical_safety, PhysicalSafety::Ready);
        assert!(render(&state).sidetone_access.can_write);

        dev.prepare();
        let held = dev.acquire("1:2:3:4").unwrap();
        assert!(
            state
                .acquire_physical(&device.id, device.generation)
                .is_err()
        );
        let busy = render(&state);
        assert_eq!(
            busy.physical_safety,
            PhysicalSafety::InUse {
                owner: Some(ReleaseChannel::Development)
            }
        );
        assert!(!busy.sidetone_access.can_write);
        // An explicit retry while the other process still holds the device
        // keeps the state; it never reopens the controls by itself.
        state.probe_busy();
        assert_eq!(render(&state).physical_safety, busy.physical_safety);
        drop(held);
        // Once released, the explicit retry frees the device at once.
        state.probe_busy();
        assert_eq!(render(&state).physical_safety, PhysicalSafety::Ready);
        assert!(dev.acquire("1:2:3:4").is_ok(), "the probe kept no lock");
        assert!(
            state
                .acquire_physical(&device.id, device.generation)
                .unwrap()
                .is_some()
        );
        assert!(render(&state).sidetone_access.can_write);
        assert!(!render(&state).firmware_unvalidated);

        // The firmware judgment of the worker (D7): another headset firmware is
        // refused with its own reason; a stale headset reading is only unknown.
        for (headset, reason) in [
            (
                firmware("39964.44", alloy_core::ValueFreshness::Current),
                true,
            ),
            (
                firmware("39964.43", alloy_core::ValueFreshness::Stale),
                false,
            ),
        ] {
            let other = Telemetry {
                headset_firmware: headset,
                ..telemetry.clone()
            };
            state.publish_hid(
                &context,
                HidReading::from_telemetry(
                    &context,
                    &other,
                    Availability::Available,
                    Instant::now(),
                ),
            );
            assert!(!render(&state).sidetone_access.can_write);
            assert_eq!(render(&state).firmware_unvalidated, reason);
        }
    }

    #[test]
    fn the_simulated_block_closes_the_headset_but_not_the_system_audio() {
        let demo = Inventory::with_demo(
            Some(SimulationScenario::Present),
            true,
            DemoScenario::Blocked,
            #[cfg(target_os = "linux")]
            None,
            None,
        );
        assert_eq!(demo.simulated_memory().unwrap().memory, None);
        let state = demo.state.lock().unwrap();
        let device = &state.snapshot.devices[0];
        assert!(device.usb_blocked && !device.connecting);
        assert_eq!(device.headset, Some(alloy_core::ConnectionState::Unknown));
        let page = state.astro_snapshot(&device.id, device.generation).unwrap();
        assert!(page.battery.is_none() && !page.sidetone_access.can_write);
        assert!(page.routes.iter().all(|route| route.access.can_write));
    }

    #[test]
    fn the_simulated_wait_ends_with_the_first_reading() {
        let demo = Inventory::with_demo(
            Some(SimulationScenario::Present),
            true,
            DemoScenario::Connecting,
            #[cfg(target_os = "linux")]
            None,
            None,
        );
        let mut state = demo.state.lock().unwrap();
        let view = |state: &Published| {
            let device = state.snapshot.devices[0].clone();
            let page = state.astro_snapshot(&device.id, device.generation).unwrap();
            assert_eq!(page.connecting, device.connecting);
            (device, page)
        };
        let (device, page) = view(&state);
        assert!(device.connecting);
        assert_eq!(device.battery_power, None);
        assert!(page.battery.is_none() && page.base_firmware.is_none());
        assert!(!page.sidetone_access.can_write);
        // The system audio does not wait for the headset.
        assert!(page.routes.iter().all(|route| route.access.can_write));
        assert_eq!(page.balance, Some(0));

        let inventory = state.snapshot.revision;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(21);
        assert!(state.demo.as_mut().unwrap().tick(end));
        state.demo_changed();
        let (device, next) = view(&state);
        assert!(!device.connecting);
        assert_eq!(device.headset, Some(alloy_core::ConnectionState::Connected));
        assert!(state.snapshot.revision > inventory);
        assert!(next.revision > page.revision);
        assert!(next.sidetone_access.can_write);
        assert_eq!(next.routes, page.routes);
        assert!(!state.demo.as_mut().unwrap().tick(end), "uma vez só");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn simulation_never_touches_the_shared_root() {
        use alloy_core::safety::{PhysicalSafety, ReleaseChannel};
        let dir = tempfile::tempdir().unwrap();
        let safety = Arc::new(platform::linux::safety::test_safety(
            dir.path(),
            ReleaseChannel::Development,
            "com.alloyengine.desktop.dev",
        ));
        let demo = Inventory::with_demo(
            Some(SimulationScenario::Present),
            true,
            DemoScenario::On,
            Some(safety.clone()),
            None,
        );
        assert!(demo.state.lock().unwrap().safety.is_none());
        assert_eq!(safety.status(), PhysicalSafety::NotRequired);
        assert!(!dir.path().join("home/.local").exists());
        assert!(!dir.path().join("run/alloy-engine").exists());
    }

    #[test]
    fn publication_drops_stale_audio_during_and_after_an_unverified_transition() {
        use alloy_core::{
            AudioRole, ConnectionState, Recognition, TransportAccess,
            inventory::{Observation, Scan, Supervisor},
        };
        use std::collections::BTreeSet;

        let scan = || Scan {
            present: BTreeSet::from(["port".into()]),
            observed: vec![Observation {
                key: "port".into(),
                incarnation: Some("attachment".into()),
                hid_incarnation: Some("hid".into()),
                model: DeviceModel::AstroA50Gen4PcXbox,
                recognition: Recognition::Recognized,
                access: TransportAccess::Unknown,
            }],
        };
        let mut supervisor = Supervisor::new("test".into());
        let devices = supervisor.reconcile(scan(), &BTreeSet::new(), true);
        let endpoint = AudioEndpoint {
            id: devices[0].id.clone(),
            generation: devices[0].generation,
            role: AudioRole::GamePlayback,
            active_route_observed: true,
            route_availability: ServiceStatus::Available,
        };
        let audio = |endpoint| AudioState {
            endpoints: vec![endpoint],
            ..Default::default()
        };
        let mut published = Published {
            snapshot: system_snapshot(DiscoveryState::Initializing),
            listener: None,
            audio: audio(endpoint.clone()),
            audio_epoch: 0,
            audio_operation: None,
            #[cfg(target_os = "linux")]
            audio_gates: AudioGates::default(),
            #[cfg(target_os = "linux")]
            native_gates: Default::default(),
            #[cfg(target_os = "linux")]
            balances: Vec::new(),
            #[cfg(target_os = "linux")]
            volume_returns: Default::default(),
            #[cfg(target_os = "linux")]
            recovery: None,
            #[cfg(target_os = "linux")]
            recenter: None,
            #[cfg(target_os = "linux")]
            quiet: None,
            #[cfg(target_os = "linux")]
            hush: None,
            meter_allowed: false,
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
            #[cfg(target_os = "linux")]
            safety: None,
            physical_busy: Vec::new(),
            astro_usb: Vec::new(),
            vata: Default::default(),
            vata_listener: None,
            dex: None,
            dex_board: Default::default(),
            dex_listener: None,
            #[cfg(target_os = "linux")]
            notices: None,
        };
        published.replace(DiscoveryState::Available, devices);
        let inventory = Inventory {
            state: Arc::new(Mutex::new(published)),
            #[cfg(target_os = "linux")]
            worker: Mutex::new(None),
            #[cfg(target_os = "linux")]
            astro_control: Mutex::new(None),
            #[cfg(target_os = "linux")]
            astro_activity: Mutex::new(AstroActivity::Hidden),
        };
        assert_eq!(inventory.audio().endpoints, vec![endpoint.clone()]);

        supervisor.suspend();
        let unknown = supervisor.devices();
        assert_eq!(unknown[0].connection, ConnectionState::Unknown);
        inventory
            .state
            .lock()
            .unwrap()
            .replace(DiscoveryState::Degraded, unknown);
        assert!(inventory.audio().endpoints.is_empty());

        let confirmed = supervisor.reconcile(scan(), &BTreeSet::new(), false);
        let generation = confirmed[0].generation;
        inventory
            .state
            .lock()
            .unwrap()
            .replace(DiscoveryState::Available, confirmed);
        assert!(inventory.audio().endpoints.is_empty());
        inventory
            .state
            .lock()
            .unwrap()
            .audio_update(audio(AudioEndpoint {
                generation,
                ..endpoint
            }));
        assert_eq!(inventory.audio().endpoints[0].generation, generation);
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requer unidades de bancada e sessão PipeWire ativa; somente metadados"]
    fn passive_linux_bench() {
        use alloy_core::{AudioRole, ConnectionState, Recognition};
        use std::{
            thread,
            time::{Duration, Instant},
        };

        let inventory = Inventory::new(None, true, None);
        let deadline = Instant::now() + Duration::from_secs(4);
        let (snapshot, audio) = loop {
            let snapshot = inventory.snapshot();
            let audio = inventory.audio();
            if (audio.endpoints.len() >= 3
                && audio
                    .endpoints
                    .iter()
                    .all(|node| node.active_route_observed))
                || Instant::now() >= deadline
            {
                break (snapshot, audio);
            }
            thread::sleep(Duration::from_millis(20));
        };
        println!(
            "descoberta: {:?}; áudio: {:?}/{:?}; rotas: {:?}",
            snapshot.discovery,
            audio.pipewire,
            audio.wireplumber,
            audio
                .endpoints
                .iter()
                .map(|n| (n.role, n.active_route_observed, n.route_availability))
                .collect::<Vec<_>>()
        );
        for model in [
            DeviceModel::AstroA50Gen4PcXbox,
            DeviceModel::RedragonVataProAbnt2,
        ] {
            let units = snapshot
                .devices
                .iter()
                .filter(|unit| unit.model == model)
                .collect::<Vec<_>>();
            assert_eq!(units.len(), 1);
            let unit = units[0];
            println!(
                "modelo: {:?}; acesso: {:?}; fone: {:?}",
                model, unit.access, unit.headset
            );
            assert_eq!(unit.recognition, Recognition::Recognized);
            assert_eq!(unit.connection, ConnectionState::Connected);
            assert!(!unit.persistent_identity);
            assert!(
                unit.capabilities
                    .iter()
                    .all(|cap| !cap.can_read && !cap.can_write && cap.value.is_none())
            );
        }
        assert_eq!(audio.pipewire, Some(ServiceStatus::Available));
        assert_eq!(audio.wireplumber, Some(ServiceStatus::Available));
        for role in [
            AudioRole::GamePlayback,
            AudioRole::ChatPlayback,
            AudioRole::Microphone,
        ] {
            assert!(
                audio
                    .endpoints
                    .iter()
                    .any(|node| node.role == role && node.active_route_observed)
            );
        }
        let settled = inventory.snapshot();
        assert_eq!(settled.discovery, DiscoveryState::Available);
        inventory.set_automatic(false);
        inventory.refresh();
        let deadline = Instant::now() + Duration::from_secs(2);
        while inventory.snapshot().discovery == DiscoveryState::Searching
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(20));
        }
        let rescanned = inventory.snapshot();
        assert_eq!(rescanned.discovery, DiscoveryState::Available);
        assert_eq!(rescanned.devices, settled.devices);
        println!(
            "busca manual: {} revisões, mesmas identidades e gerações",
            rescanned.revision - settled.revision
        );
        inventory.shutdown();
        inventory.shutdown();
    }
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requer A50 e sessão PipeWire ativa; assinatura de metadados somente"]
    fn passive_astro_node_props() {
        use std::{
            thread,
            time::{Duration, Instant},
        };
        let inventory = Inventory::new(None, true, None);
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let state = inventory.audio();
            if state
                .levels
                .iter()
                .filter(|entry| entry.route.channels.is_some() && entry.route.muted.is_some())
                .count()
                == 3
            {
                for entry in state.levels {
                    println!(
                        "nó {:?}: {} canais lineares, mute observado: {}",
                        entry.route.role,
                        entry.route.channels.as_ref().map_or(0, Vec::len),
                        entry.route.muted.is_some()
                    );
                    assert!(!entry.route.access.can_write);
                }
                break;
            }
            assert!(
                Instant::now() < deadline,
                "leituras publicadas: {:?}",
                state
                    .levels
                    .iter()
                    .map(|e| (
                        e.route.role,
                        e.route.channels.is_some(),
                        e.route.muted.is_some(),
                        e.route.access.availability
                    ))
                    .collect::<Vec<_>>()
            );
            thread::sleep(Duration::from_millis(40));
        }
        inventory.shutdown();
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requer PIPEWIRE_REMOTE apontando para socket de teste inexistente"]
    fn passive_linux_without_pipewire() {
        use std::{
            thread,
            time::{Duration, Instant},
        };

        assert_eq!(
            std::env::var("PIPEWIRE_REMOTE").as_deref(),
            Ok("alloy-test-no-audio")
        );
        let inventory = Inventory::new(None, true, None);
        let deadline = Instant::now() + Duration::from_secs(3);
        while inventory.audio().pipewire.is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(inventory.audio().pipewire, Some(ServiceStatus::Unavailable));
        assert!(inventory.audio().endpoints.is_empty());
        assert_eq!(inventory.source(), InventorySource::System);
        inventory.shutdown();
    }
}
