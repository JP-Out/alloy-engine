pub mod astro;
#[cfg(target_os = "linux")]
pub mod catalog;

use crate::{platform, simulation};
use alloy_core::astro::{
    AstroActivity, AstroAudioRoute, AstroOperation, AstroOutcome, AstroResult, AstroSnapshot,
    transport::Context,
};
use alloy_core::{
    AudioEndpoint, DeviceId, DeviceModel, DeviceSnapshot, DiscoveryState, InventorySnapshot,
    InventorySource, ServiceStatus, SimulationScenario, inventory::system_snapshot,
};
use astro::{DemoAstro, DemoScenario, HidReading, physical_snapshot};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;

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
    pub route: AstroAudioRoute,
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
    astro_revision: u32,
    astro_operation: Option<u32>,
    astro_ports: Vec<(DeviceId, u32, String)>,
    hid_readings: Vec<(Context, HidReading)>,
    demo: Option<DemoAstro>,
    astro_listener: Option<(DeviceId, u32, Channel<Option<AstroSnapshot>>)>,
}

impl Inventory {
    pub fn new(mode: Option<SimulationScenario>, automatic: bool) -> Self {
        let fixture = mode
            .and_then(|_| std::env::var("ALLOY_ASTRO_DEMO").ok())
            .and_then(|value| DemoScenario::from_environment(&value))
            .unwrap_or_default();
        Self::with_demo(mode, automatic, fixture)
    }

    fn with_demo(mode: Option<SimulationScenario>, automatic: bool, fixture: DemoScenario) -> Self {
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
            if let Some(capability) = device
                .capabilities
                .iter_mut()
                .find(|c| c.id == alloy_core::CapabilityId::Battery)
            {
                capability.freshness = demo
                    .snapshot
                    .battery
                    .map_or(alloy_core::ValueFreshness::Missing, |sample| {
                        sample.freshness
                    });
                capability.value = demo
                    .snapshot
                    .battery
                    .map(|sample| alloy_core::CapabilityValue::BatteryPercent(sample.percent));
                capability.availability =
                    if capability.freshness == alloy_core::ValueFreshness::Stale {
                        alloy_core::Availability::Stale
                    } else {
                        demo.snapshot.hid_access.availability
                    };
                capability.can_read =
                    demo.snapshot.battery.is_some() && demo.snapshot.hid_access.can_write;
            }
            device.headset = Some(match demo.snapshot.headset {
                alloy_core::astro::HeadsetState::On | alloy_core::astro::HeadsetState::Docked => {
                    alloy_core::ConnectionState::Connected
                }
                alloy_core::astro::HeadsetState::Off => alloy_core::ConnectionState::Disconnected,
                alloy_core::astro::HeadsetState::Unknown => alloy_core::ConnectionState::Unknown,
            });
            Some(demo)
        });
        let state = Arc::new(Mutex::new(Published {
            snapshot,
            listener: None,
            audio: AudioState::default(),
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo,
            astro_listener: None,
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

    pub fn set_astro_activity(&self, activity: AstroActivity) {
        #[cfg(target_os = "linux")]
        if let Some(worker) = self.worker.lock().unwrap().as_ref() {
            worker.set_astro_activity(activity);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = activity;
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
        if changed {
            self.astro_changed(None);
        }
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
        if self.snapshot.source != InventorySource::System
            || !self
                .snapshot
                .devices
                .iter()
                .any(|device| Self::matches_hid(context, device))
        {
            return;
        }
        if let Some((_, previous)) = self.hid_readings.iter_mut().find(|(key, _)| key == context) {
            if *previous == reading {
                return;
            }
            *previous = reading;
        } else {
            self.hid_readings.push((context.clone(), reading));
        }
        let previous = self.astro_revision;
        self.replace(self.snapshot.discovery, self.snapshot.devices.clone());
        if self.astro_revision == previous {
            self.astro_changed(None);
        }
    }

    fn astro_snapshot(&self, id: &DeviceId, generation: u32) -> Option<AstroSnapshot> {
        let device = self.snapshot.devices.iter().find(|device| {
            device.id == *id
                && device.model == DeviceModel::AstroA50Gen4PcXbox
                && device.recognition == alloy_core::Recognition::Recognized
        })?;
        let mut next = if let Some(demo) = &self.demo {
            demo.snapshot.clone()
        } else {
            physical_snapshot(device, &self.audio, self.hid_reading(device))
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
        }
        next.revision = self.astro_revision;
        next.confirmed_operation_id = self.astro_operation;
        Some(next)
    }

    fn astro_changed(&mut self, confirmed_operation: Option<u32>) {
        self.astro_operation = confirmed_operation;
        self.astro_revision = self
            .astro_revision
            .checked_add(1)
            .expect("revisão do ASTRO esgotada");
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
        if next != self.astro_ports {
            self.astro_ports = next;
            self.astro_changed(None);
        }
    }

    pub fn audio_update(&mut self, audio: AudioState) {
        if self.audio != audio {
            self.audio = audio;
            self.astro_changed(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astro_confirmations_correlate_with_intents_and_unsolicited_updates_do_not() {
        use alloy_core::{CONTRACT_VERSION, astro::AstroIntent};

        let inventory =
            Inventory::with_demo(Some(SimulationScenario::Present), true, DemoScenario::On);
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
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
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
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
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
        assert!(!rendered.hid_access.can_write);

        let expiry = battery.expires_at().unwrap();
        state.publish_hid(&context, read(expiry));
        assert_eq!(battery_capability(&state).freshness, ValueFreshness::Stale);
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
            astro_revision: 1,
            astro_operation: None,
            astro_ports: Vec::new(),
            hid_readings: Vec::new(),
            demo: None,
            astro_listener: None,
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
    #[ignore = "requer A50 e sessão PipeWire ativa; assinatura de metadados somente"]
    fn passive_astro_node_props() {
        use std::{
            thread,
            time::{Duration, Instant},
        };
        let inventory = Inventory::new(None, true);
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
