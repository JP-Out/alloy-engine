#[cfg(target_os = "linux")]
pub mod catalog;

use crate::{platform, simulation};
use alloy_core::{
    AudioEndpoint, DeviceId, DeviceModel, DeviceSnapshot, DiscoveryState, InventorySnapshot,
    InventorySource, ServiceStatus, SimulationScenario, inventory::system_snapshot,
};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AudioState {
    pub pipewire: Option<ServiceStatus>,
    pub wireplumber: Option<ServiceStatus>,
    pub endpoints: Vec<AudioEndpoint>,
}

pub struct Inventory {
    state: Arc<Mutex<Published>>,
    #[cfg(target_os = "linux")]
    worker: Mutex<Option<platform::linux::discovery::Worker>>,
}

pub struct Published {
    snapshot: InventorySnapshot,
    listener: Option<(u32, Channel<InventorySnapshot>)>,
    audio: AudioState,
}

impl Inventory {
    pub fn new(mode: Option<SimulationScenario>, automatic: bool) -> Self {
        let snapshot = match mode {
            Some(scenario) => simulation::snapshot(scenario),
            None => system_snapshot(DiscoveryState::Initializing),
        };
        let state = Arc::new(Mutex::new(Published {
            snapshot,
            listener: None,
            audio: AudioState::default(),
        }));
        #[cfg(target_os = "linux")]
        let worker = mode
            .is_none()
            .then(|| platform::linux::discovery::Worker::start(state.clone(), automatic))
            .flatten();
        #[cfg(not(target_os = "linux"))]
        let _ = automatic;
        let this = Self {
            state,
            #[cfg(target_os = "linux")]
            worker: Mutex::new(worker),
        };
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

    pub fn shutdown(&self) {
        #[cfg(target_os = "linux")]
        {
            let worker = self.worker.lock().unwrap().take();
            drop(worker);
        }
    }

    pub fn persistent_model(&self, id: &DeviceId) -> Option<DeviceModel> {
        if self.source() == InventorySource::Simulation {
            return simulation::model(id);
        }
        // The current physical catalog has no verified per-unit identifier.
        None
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
}

impl Published {
    fn searching(&mut self) {
        let devices = self.snapshot.devices.clone();
        self.replace(DiscoveryState::Searching, devices);
    }

    pub fn replace(&mut self, discovery: DiscoveryState, devices: Vec<DeviceSnapshot>) {
        if self.snapshot.discovery == discovery && self.snapshot.devices == devices {
            return;
        }
        self.snapshot.discovery = discovery;
        self.snapshot.devices = devices;
        self.snapshot.revision = self
            .snapshot
            .revision
            .checked_add(1)
            .expect("revisão do inventário esgotada");
        if let Some((_, listener)) = &self.listener
            && listener.send(self.snapshot.clone()).is_err()
        {
            self.listener = None;
        }
    }

    pub fn audio_update(&mut self, audio: AudioState) {
        self.audio = audio;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_simulated_device_has_no_authority_over_physical_preferences() {
        let id = DeviceId::from_verified_key("sim-astro-a50-01").unwrap();
        let demo = Inventory::new(Some(SimulationScenario::Absent), true);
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
        };
        let real = Inventory {
            state: Arc::new(Mutex::new(published)),
            #[cfg(target_os = "linux")]
            worker: Mutex::new(None),
        };
        assert_eq!(real.persistent_model(&id), None);
        assert_eq!(real.snapshot().devices.len(), 0);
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
        };
        published.replace(DiscoveryState::Available, devices);
        let inventory = Inventory {
            state: Arc::new(Mutex::new(published)),
            #[cfg(target_os = "linux")]
            worker: Mutex::new(None),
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

        let inventory = Inventory::new(None, true);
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
        let inventory = Inventory::new(None, true);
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
