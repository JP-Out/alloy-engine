use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
use alloy_core::notification::LinkState;
use alloy_core::{
    AudioRole, Availability, CONTRACT_VERSION, ConnectionState, DeviceSnapshot, InventorySource,
    ServiceStatus, SimulationScenario, TransportAccess, ValueFreshness,
    astro::{
        AstroAccess, AstroAudioRoute, AstroBattery, AstroIntent, AstroOperation, AstroOutcome,
        AstroSnapshot, BatteryReading, FirmwareReading, HeadsetState, NativeNoiseGate,
        NativePercent, NoiseGate,
        audio::{
            PairOutcome, PairRoute, PairWriter, RouteReading, WriteError, apply_pair, mix_gains,
            peak, resize_channels,
        },
        equalizer::{
            memory::{EqMemoryIntent, EqMemorySnapshot, EqSimulation},
            save_preflight::{NativeSetting, PendingNative, SettingsRefusal, pending_slots},
        },
        live_balance,
        settings_save::{
            SaveAccess, SettingsAttempt, SettingsSave, SettingsSaver, settings_reading,
        },
        telemetry::Telemetry,
        transport::Context,
    },
    operations::OperationError,
};

use super::AudioState;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum DemoScenario {
    #[default]
    On,
    Off,
    Disconnected,
    LowBattery,
    Charging,
    Stale,
    PermissionDenied,
    NoGame,
    NoChat,
    NoMicrophone,
    WriteFailure,
    External,
    Conflict,
    Timeout,
    /// REF-064: the base was just connected; the headset answers after the wait.
    Connecting,
    /// REF-068: a failed exchange blocked the USB connection of the base.
    Blocked,
    /// REF-058: a setting already pending when the application opens.
    Unsaved,
    /// The save is refused, never confirmed, not enabled or not validated.
    SaveFailure,
    SaveUnconfirmed,
    SaveDisabled,
    SaveFirmware,
    /// REF-088: someone presses the Game and Chat buttons of the headset.
    Balance,
}

impl DemoScenario {
    pub fn from_environment(value: &str) -> Option<Self> {
        Some(match value {
            "on" => Self::On,
            "off" => Self::Off,
            "disconnected" => Self::Disconnected,
            "low_battery" => Self::LowBattery,
            "charging" => Self::Charging,
            "stale" => Self::Stale,
            "permission_denied" => Self::PermissionDenied,
            "no_game" => Self::NoGame,
            "no_chat" => Self::NoChat,
            "no_microphone" => Self::NoMicrophone,
            "write_failure" => Self::WriteFailure,
            "external" => Self::External,
            "conflict" => Self::Conflict,
            "timeout" => Self::Timeout,
            "connecting" => Self::Connecting,
            "blocked" => Self::Blocked,
            "unsaved" => Self::Unsaved,
            "save_failure" => Self::SaveFailure,
            "save_unconfirmed" => Self::SaveUnconfirmed,
            "save_disabled" => Self::SaveDisabled,
            "save_firmware" => Self::SaveFirmware,
            "balance" => Self::Balance,
            _ => return None,
        })
    }

    pub fn disconnects_base(self) -> bool {
        self == Self::Disconnected
    }
}

#[derive(Clone, PartialEq)]
pub struct HidReading {
    status: Availability,
    /// REF-064: no reading yet, because the base is still starting.
    connecting: bool,
    /// REF-068: nothing is asked to the base until its USB is connected again.
    usb_blocked: bool,
    headset: HeadsetState,
    battery: Option<AstroBattery>,
    base_firmware: Option<FirmwareReading>,
    headset_firmware: Option<FirmwareReading>,
    sidetone: Option<NativePercent>,
    noise_gate: Option<NativeNoiseGate>,
    alerts: Option<NativePercent>,
    balance: Option<i16>,
    settings_save: Option<SettingsSave>,
    /// A save in progress or without confirmation: no setting may change.
    settings_locked: bool,
}

impl HidReading {
    /// What is known while a base that was just connected starts.
    #[cfg(target_os = "linux")]
    pub fn connecting() -> Self {
        Self {
            status: Availability::TemporarilyUnavailable,
            connecting: true,
            usb_blocked: false,
            headset: HeadsetState::Unknown,
            battery: None,
            base_firmware: None,
            headset_firmware: None,
            sidetone: None,
            noise_gate: None,
            alerts: None,
            balance: None,
            settings_save: None,
            settings_locked: false,
        }
    }

    #[cfg(target_os = "linux")]
    pub fn from_telemetry(
        context: &Context,
        telemetry: &Telemetry,
        status: Availability,
        now: Instant,
    ) -> Self {
        Self {
            status,
            connecting: false,
            usb_blocked: false,
            headset: telemetry.headset,
            battery: telemetry
                .battery
                .map(|value| value.classify(Some(context.hid_generation), telemetry.headset, now)),
            base_firmware: telemetry.base_firmware.clone(),
            headset_firmware: telemetry.headset_firmware.clone(),
            sidetone: telemetry.sidetone,
            noise_gate: telemetry.noise_gate,
            alerts: telemetry.alerts,
            balance: telemetry.balance.map(live_balance::position),
            settings_save: None,
            settings_locked: false,
        }
    }

    #[cfg(target_os = "linux")]
    pub fn with_settings_save(mut self, save: Option<SettingsSave>, locked: bool) -> Self {
        self.settings_save = save;
        self.settings_locked = locked;
        self
    }

    #[cfg(target_os = "linux")]
    pub fn with_usb_blocked(mut self, blocked: bool) -> Self {
        self.usb_blocked = blocked;
        self
    }

    #[cfg(target_os = "linux")]
    pub(super) fn balance(&self) -> Option<i16> {
        self.balance
    }

    pub(super) fn settings_locked(&self) -> bool {
        self.settings_locked
    }

    /// Only a failure of the communication itself starts an episode: a denied
    /// permission or a device in use is not solved by reconnecting the base.
    #[cfg(target_os = "linux")]
    pub(super) fn notice(&self) -> (HeadsetState, Option<AstroBattery>, LinkState) {
        let link = match self.status {
            Availability::Available => LinkState::Healthy,
            Availability::CommunicationFailure => LinkState::Failing,
            _ => LinkState::Unknown,
        };
        (self.headset, self.battery, link)
    }

    pub(super) fn reflect_inventory(reading: Option<&Self>, device: &mut DeviceSnapshot) {
        if device.recognition != alloy_core::Recognition::Recognized {
            return;
        }
        device.headset = Some(match reading.map(|reading| reading.headset) {
            Some(HeadsetState::On | HeadsetState::Docked) => ConnectionState::Connected,
            Some(HeadsetState::Off) => ConnectionState::Disconnected,
            _ => ConnectionState::Unknown,
        });
        device.connecting = reading.is_some_and(|reading| reading.connecting);
        device.usb_blocked = reading.is_some_and(|reading| reading.usb_blocked);
        let Some(capability) = device
            .capabilities
            .iter_mut()
            .find(|capability| capability.id == alloy_core::CapabilityId::Battery)
        else {
            return;
        };
        let sample = reading.and_then(|reading| reading.battery);
        device.battery_power = sample
            .filter(|s| s.freshness == ValueFreshness::Current)
            .map(|s| s.power);
        capability.freshness = sample.map_or(ValueFreshness::Missing, |sample| sample.freshness);
        capability.value =
            sample.map(|sample| alloy_core::CapabilityValue::BatteryPercent(sample.percent));
        capability.can_read = capability.freshness == ValueFreshness::Current;
        capability.availability = match capability.freshness {
            ValueFreshness::Current => Availability::Available,
            ValueFreshness::Stale => Availability::Stale,
            ValueFreshness::Missing => reading.map_or_else(
                || base_hid_availability(device.connection, device.access),
                |reading| {
                    if reading.status == Availability::Available {
                        Availability::TemporarilyUnavailable
                    } else {
                        reading.status
                    }
                },
            ),
        };
    }
}

fn base_hid_availability(connection: ConnectionState, access: TransportAccess) -> Availability {
    match (connection, access) {
        (ConnectionState::Disconnected, _) => Availability::Disconnected,
        (ConnectionState::Unknown, _) => Availability::InconclusiveIdentity,
        (_, TransportAccess::PermissionDenied) => Availability::PermissionDenied,
        (_, TransportAccess::Missing) => Availability::TemporarilyUnavailable,
        _ => Availability::NotImplemented,
    }
}

pub(super) fn physical_snapshot(
    device: &DeviceSnapshot,
    audio: &AudioState,
    reading: Option<&HidReading>,
) -> AstroSnapshot {
    let connected = device.connection == ConnectionState::Connected;
    let hid = reading.map_or_else(
        || base_hid_availability(device.connection, device.access),
        |reading| reading.status,
    );
    let setting = |present: bool| {
        AstroAccess::unavailable(if !present && hid == Availability::Available {
            Availability::TemporarilyUnavailable
        } else {
            hid
        })
    };
    let own = || {
        audio.levels.iter().filter(|reading| {
            connected && reading.id == device.id && reading.generation == device.generation
        })
    };
    let routes = own().map(|reading| reading.route.clone()).collect();
    let default_playback = own()
        .find(|reading| reading.system_default)
        .map(|reading| reading.route.role);
    let audio_availability = if !connected {
        hid
    } else {
        match audio.pipewire {
            Some(ServiceStatus::Available) => Availability::Available,
            Some(ServiceStatus::PermissionDenied) => Availability::PermissionDenied,
            Some(ServiceStatus::Unavailable) => Availability::TemporarilyUnavailable,
            _ => Availability::Unknown,
        }
    };
    AstroSnapshot {
        contract_version: CONTRACT_VERSION,
        source: InventorySource::System,
        id: device.id.clone(),
        generation: device.generation,
        hid_generation: device.hid_generation,
        revision: device.revision,
        confirmed_operation_id: None,
        headset: reading.map_or(HeadsetState::Unknown, |reading| reading.headset),
        connecting: reading.is_some_and(|reading| reading.connecting),
        usb_port: None,
        usb_id: None,
        base_firmware: reading.and_then(|value| value.base_firmware.clone()),
        headset_firmware: reading.and_then(|value| value.headset_firmware.clone()),
        battery: reading.and_then(|value| value.battery),
        hid_access: AstroAccess::unavailable(hid),
        sidetone: reading.and_then(|value| value.sidetone),
        noise_gate: reading.and_then(|value| value.noise_gate),
        alerts: reading.and_then(|value| value.alerts),
        routes,
        balance: None,
        headset_balance: reading.and_then(|value| value.balance),
        balance_reset_external: false,
        audio_availability,
        meter_available: false,
        default_playback,
        sidetone_access: setting(reading.is_some_and(|value| value.sidetone.is_some())),
        noise_gate_access: setting(reading.is_some_and(|value| value.noise_gate.is_some())),
        alerts_access: setting(reading.is_some_and(|value| value.alerts.is_some())),
        firmware_unvalidated: false,
        settings_save: reading.and_then(|value| value.settings_save.clone()),
        physical_safety: Default::default(),
    }
}

pub(super) struct DemoAstro {
    scenario: DemoScenario,
    pub(super) snapshot: AstroSnapshot,
    reference: [Vec<f64>; 3],
    last_nonzero: [Vec<f64>; 3],
    /// The simulated headset memory: slots and settings, saved together.
    memory: EqSimulation,
    saver: SettingsSaver,
    /// End of the simulated save in progress and what it was asked to persist.
    saving: Option<(Instant, Vec<PendingNative>)>,
    /// End of the simulated wait for the base and the device it belongs to.
    connecting: Option<(Instant, DeviceSnapshot)>,
    /// Balance made on the computer; the snapshot has what is heard.
    computer_balance: f64,
    /// The next simulated press of the buttons and its place in `DEMO_PRESSES`.
    press: Option<(Instant, usize)>,
}

/// A save on the bench took about two seconds.
const DEMO_SAVE_TIME: Duration = Duration::from_millis(1900);

/// Positions the headset goes through, again and again: Game to its end, the centre,
/// Chat to its end and back.
const DEMO_PRESSES: [i16; 14] = [0, -25, -50, -75, -100, -75, -50, 0, 25, 50, 75, 100, 75, 50];
const DEMO_PRESS_INTERVAL: Duration = Duration::from_millis(2500);

/// The wait of the reader after the base is connected (REF-060).
const DEMO_CONNECTING_TIME: Duration = Duration::from_secs(20);

impl DemoAstro {
    pub(super) fn new(
        device: &DeviceSnapshot,
        inventory: SimulationScenario,
        scenario: DemoScenario,
    ) -> Self {
        let mut snapshot = physical_snapshot(device, &AudioState::default(), None);
        let connected = !scenario.disconnects_base();
        let simulated_hid = inventory == SimulationScenario::Present
            && !matches!(
                scenario,
                DemoScenario::PermissionDenied | DemoScenario::Disconnected
            );
        let connecting = simulated_hid && scenario == DemoScenario::Connecting;
        let blocked = simulated_hid && scenario == DemoScenario::Blocked;
        let read = simulated_hid && !connecting && !blocked;
        let powered = read && scenario != DemoScenario::Off;
        snapshot.source = InventorySource::Simulation;
        snapshot.headset = if !simulated_hid {
            HeadsetState::Unknown
        } else {
            match scenario {
                DemoScenario::Off => HeadsetState::Off,
                DemoScenario::Connecting | DemoScenario::Blocked => HeadsetState::Unknown,
                DemoScenario::Charging => HeadsetState::Docked,
                _ => HeadsetState::On,
            }
        };
        snapshot.connecting = connecting;
        snapshot.hid_access = if powered {
            AstroAccess {
                availability: Availability::Available,
                can_write: true,
            }
        } else {
            AstroAccess::unavailable(match (scenario, inventory) {
                (DemoScenario::PermissionDenied, _) => Availability::PermissionDenied,
                (DemoScenario::Disconnected, _) => Availability::Disconnected,
                (DemoScenario::Blocked, _) | (_, SimulationScenario::CommunicationFailure) => {
                    Availability::CommunicationFailure
                }
                _ => Availability::TemporarilyUnavailable,
            })
        };
        snapshot.sidetone_access = snapshot.hid_access;
        snapshot.alerts_access = snapshot.hid_access;
        snapshot.noise_gate_access = snapshot.hid_access;
        // A sessão física também é simulada, como as leituras: a porta e o ID
        // USB só aparecem com ela, como no modo real (REF-044).
        if simulated_hid {
            snapshot.usb_port = Some("1-4".to_owned());
            snapshot.usb_id = Some(super::catalog::Candidate::Astro.usb_id());
        }
        snapshot.base_firmware = read.then(|| firmware("40372.43"));
        snapshot.headset_firmware = powered.then(|| firmware("39964.43"));
        if read {
            let now = Instant::now();
            let age = if scenario == DemoScenario::Stale {
                Duration::from_secs(90)
            } else {
                Duration::ZERO
            };
            let wall = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            let percent = if scenario == DemoScenario::LowBattery {
                10
            } else {
                99
            };
            let sample = BatteryReading::new(
                percent,
                scenario == DemoScenario::Charging,
                1,
                now - age,
                wall.saturating_sub(age).as_secs_f64() * 1000.0,
            )
            .expect("amostra simulada válida");
            snapshot.battery = Some(sample.classify(device.hid_generation, snapshot.headset, now));
        }
        snapshot.sidetone = powered.then_some(NativePercent {
            active: if scenario == DemoScenario::Unsaved {
                35
            } else {
                0
            },
            saved: 0,
        });
        snapshot.alerts = powered.then_some(NativePercent {
            active: 35,
            saved: 35,
        });
        snapshot.noise_gate = powered.then_some(NativeNoiseGate {
            active: NoiseGate::Home,
            saved: NoiseGate::Home,
        });
        let reference = [vec![0.72; 2], vec![0.58; 2], vec![0.68]];
        snapshot.routes = [
            (AudioRole::GamePlayback, DemoScenario::NoGame),
            (AudioRole::ChatPlayback, DemoScenario::NoChat),
            (AudioRole::Microphone, DemoScenario::NoMicrophone),
        ]
        .into_iter()
        .enumerate()
        .filter(|(_, (_, missing))| *missing != scenario && connected)
        .map(|(index, (role, _))| AstroAudioRoute {
            role,
            instance: index as u32 + 1,
            revision: 1,
            channels: Some(reference[index].clone()),
            reference_percent: Some(peak(&reference[index]) * 100.0),
            muted: Some(false),
            access: AstroAccess {
                availability: Availability::Available,
                can_write: true,
            },
            mute_access: AstroAccess {
                availability: Availability::Available,
                can_write: role == AudioRole::Microphone,
            },
        })
        .collect();
        snapshot.balance = (connected
            && snapshot
                .routes
                .iter()
                .filter(|r| r.role != AudioRole::Microphone)
                .count()
                == 2)
            .then_some(0);
        snapshot.audio_availability = if connected {
            Availability::Available
        } else {
            Availability::Disconnected
        };
        let mut saver = SettingsSaver::default();
        saver.set_access(
            match scenario {
                DemoScenario::SaveDisabled => SaveAccess::Disabled,
                DemoScenario::SaveFirmware => SaveAccess::FirmwareUnvalidated,
                _ => SaveAccess::Allowed,
            },
            Instant::now(),
        );
        let mut demo = Self {
            scenario,
            snapshot,
            last_nonzero: reference.clone(),
            reference,
            memory: EqSimulation::default(),
            saver,
            saving: None,
            connecting: connecting.then(|| (Instant::now() + DEMO_CONNECTING_TIME, device.clone())),
            computer_balance: 0.0,
            press: None,
        };
        demo.sync_memory();
        demo.review(Instant::now());
        if scenario == DemoScenario::Balance && powered {
            demo.press(DEMO_PRESSES[0]);
            demo.press = Some((Instant::now() + DEMO_PRESS_INTERVAL, 1));
        }
        demo
    }

    /// The settings of the controls belong to the same memory as the slots.
    fn sync_memory(&mut self) {
        let native = &mut self.memory.native;
        if let Some(value) = self.snapshot.sidetone {
            native.sidetone = value;
        }
        if let Some(value) = self.snapshot.noise_gate {
            native.noise_gate = value;
        }
        if let Some(value) = self.snapshot.alerts {
            native.alerts = value;
        }
    }

    /// Reads the memory back into the controls and into the state of the save.
    fn review(&mut self, now: Instant) {
        let native = &self.memory.native;
        // A headset turned off or without access shows no setting.
        if self.snapshot.sidetone.is_some() {
            self.snapshot.sidetone = Some(native.sidetone);
            self.snapshot.noise_gate = Some(native.noise_gate);
            self.snapshot.alerts = Some(native.alerts);
            self.saver.observe_native(native, now);
            self.saver.observe_slots(
                Some(pending_slots(&self.memory.memory)),
                self.memory.preview.as_ref().map(|preview| preview.slot),
                now,
            );
        }
        self.snapshot.settings_save = self.saver.view();
        let writable = self.snapshot.hid_access.can_write && !self.saver.locks_settings();
        for access in [
            &mut self.snapshot.sidetone_access,
            &mut self.snapshot.noise_gate_access,
            &mut self.snapshot.alerts_access,
        ] {
            access.can_write = writable;
        }
    }

    pub(super) fn next(&self) -> Option<Instant> {
        self.saver
            .next()
            .into_iter()
            .chain(self.saving.as_ref().map(|(until, _)| *until))
            .chain(self.connecting.as_ref().map(|(until, _)| *until))
            .chain(self.press.map(|(until, _)| until))
            .min()
    }

    /// Starts or ends a save and its notices. True when the snapshot changed.
    pub(super) fn tick(&mut self, now: Instant) -> bool {
        if let Some((_, device)) = self.connecting.take_if(|(until, _)| now >= *until) {
            self.connected(&device);
            return true;
        }
        let pressed = self.press.take_if(|(until, _)| now >= *until);
        if let Some((_, step)) = pressed {
            self.press(DEMO_PRESSES[step]);
            let next = (step + 1) % DEMO_PRESSES.len();
            self.press = Some((now + DEMO_PRESS_INTERVAL, next));
        }
        let before = self.snapshot.settings_save.clone();
        if self.saving.as_ref().is_some_and(|(until, _)| now >= *until) {
            self.finish_save(now);
        } else if self.saver.due(now) {
            self.start_save(self.saver.pending(), now);
        }
        self.saver.tick(now);
        self.review(now);
        pressed.is_some() || before != self.snapshot.settings_save
    }

    /// A button of the simulated headset: it wins over the balance of the computer.
    fn press(&mut self, position: i16) {
        self.snapshot.headset_balance = Some(position);
        if self.snapshot.balance.is_some() {
            self.update_mix(0.0);
            self.snapshot.balance = Some(position);
        }
    }

    /// The first reading arrives. The system audio did not wait for it.
    fn connected(&mut self, device: &DeviceSnapshot) {
        let ready = Self::new(device, SimulationScenario::Present, DemoScenario::On);
        let AstroSnapshot {
            routes,
            balance,
            revision,
            ..
        } = std::mem::replace(&mut self.snapshot, ready.snapshot);
        self.snapshot.routes = routes;
        self.snapshot.balance = balance;
        self.snapshot.revision = revision;
        self.memory = ready.memory;
        self.saver = ready.saver;
    }

    /// The Home shows the same simulated headset.
    pub(super) fn reflect_inventory(&self, device: &mut DeviceSnapshot) {
        if let Some(capability) = device
            .capabilities
            .iter_mut()
            .find(|c| c.id == alloy_core::CapabilityId::Battery)
        {
            capability.freshness = self
                .snapshot
                .battery
                .map_or(ValueFreshness::Missing, |sample| sample.freshness);
            capability.value = self
                .snapshot
                .battery
                .map(|sample| alloy_core::CapabilityValue::BatteryPercent(sample.percent));
            capability.availability = if capability.freshness == ValueFreshness::Stale {
                Availability::Stale
            } else {
                self.snapshot.hid_access.availability
            };
            capability.can_read =
                self.snapshot.battery.is_some() && self.snapshot.hid_access.can_write;
        }
        device.battery_power = self
            .snapshot
            .battery
            .filter(|s| s.freshness == ValueFreshness::Current)
            .map(|s| s.power);
        device.headset = Some(match self.snapshot.headset {
            HeadsetState::On | HeadsetState::Docked => ConnectionState::Connected,
            HeadsetState::Off => ConnectionState::Disconnected,
            HeadsetState::Unknown => ConnectionState::Unknown,
        });
        device.connecting = self.snapshot.connecting;
        device.usb_blocked = self.scenario == DemoScenario::Blocked;
    }

    fn start_save(&mut self, accepted: Vec<PendingNative>, now: Instant) {
        self.saver.start();
        self.saving = Some((now + DEMO_SAVE_TIME, accepted));
    }

    fn finish_save(&mut self, now: Instant) {
        let Some((_, accepted)) = self.saving.take() else {
            return;
        };
        let attempt = match self.scenario {
            DemoScenario::SaveFailure => SettingsAttempt::Failed,
            DemoScenario::SaveUnconfirmed => SettingsAttempt::Unconfirmed,
            _ => match self.memory.save_settings(&accepted) {
                Ok(()) => SettingsAttempt::Saved,
                Err(SettingsRefusal::OtherPending) => SettingsAttempt::Refused,
                Err(_) => SettingsAttempt::Failed,
            },
        };
        self.review(now);
        self.saver.finish(attempt, now);
        self.review(now);
    }

    pub(super) fn save_settings(&mut self, accepted: &[PendingNative], now: Instant) {
        if self.saver.accepts(accepted) {
            self.start_save(accepted.to_vec(), now);
            self.review(now);
        }
    }

    pub(super) fn postpone_save(&mut self, now: Instant) {
        self.saver.postpone(now);
    }

    #[cfg(target_os = "linux")]
    pub(super) fn dismiss_save(&mut self) -> bool {
        self.saver.dismiss();
        let view = self.saver.view();
        std::mem::replace(&mut self.snapshot.settings_save, view.clone()) != view
    }

    pub(super) fn memory(&self) -> EqMemorySnapshot {
        if self.scenario == DemoScenario::Blocked {
            return EqMemorySnapshot::unavailable(Availability::CommunicationFailure);
        }
        self.memory.snapshot()
    }

    /// One operation of the Equalizer. As in the headset, a save in progress ends first.
    pub(super) fn operate(
        &mut self,
        revision: u32,
        intent: EqMemoryIntent,
        now: Instant,
    ) -> Result<EqMemorySnapshot, OperationError> {
        self.finish_save(now);
        let cycle = intent == EqMemoryIntent::PowerCycle;
        let result = self.memory.operate(revision, intent);
        if cycle && result.is_ok() {
            self.saver.observe(None, now);
        }
        self.review(now);
        result
    }

    pub(super) fn apply(&mut self, request: &AstroOperation) -> AstroOutcome {
        let outcome = self.apply_intent(request);
        let setting = match request.intent {
            AstroIntent::Sidetone { .. } => NativeSetting::Sidetone,
            AstroIntent::NoiseGate { .. } => NativeSetting::NoiseGate,
            AstroIntent::Alerts { .. } => NativeSetting::Alerts,
            _ => return outcome,
        };
        if outcome == AstroOutcome::Confirmed {
            let now = Instant::now();
            self.sync_memory();
            let native = &self.memory.native;
            let changed = settings_reading(native.sidetone, native.noise_gate, native.alerts)
                .into_iter()
                .find(|item| item.setting == setting);
            if let Some(changed) = changed {
                self.saver.changed(changed, now);
            }
            self.review(now);
        }
        outcome
    }

    fn apply_intent(&mut self, request: &AstroOperation) -> AstroOutcome {
        let identity = &self.snapshot;
        if request.contract_version != CONTRACT_VERSION
            || request.operation_id == 0
            || request.id != identity.id
            || request.generation != identity.generation
        {
            return AstroOutcome::Rejected;
        }
        if request.revision != identity.revision || self.scenario == DemoScenario::Conflict {
            return AstroOutcome::Conflict;
        }
        match request.intent {
            AstroIntent::RouteGain {
                role,
                instance,
                revision,
                percent,
            } => {
                let Some(index) = self.verified_route(role, instance, revision) else {
                    return AstroOutcome::Conflict;
                };
                if percent > 100 {
                    return AstroOutcome::Rejected;
                }
                if let Some(failure) = self.failure() {
                    return failure;
                }
                let channel = match role {
                    AudioRole::GamePlayback => 0,
                    AudioRole::ChatPlayback => 1,
                    AudioRole::Microphone => 2,
                };
                let Some(reference) = resize_channels(
                    &self.reference[channel],
                    Some(&self.last_nonzero[channel]),
                    percent,
                ) else {
                    return AstroOutcome::Rejected;
                };
                if percent > 0 {
                    self.last_nonzero[channel].clone_from(&reference);
                }
                self.reference[channel] = reference.clone();
                self.snapshot.routes[index].reference_percent = Some(f64::from(percent));
                if role != AudioRole::Microphone && self.snapshot.balance.is_some() {
                    self.update_mix(self.computer_balance);
                } else {
                    self.snapshot.routes[index].channels = Some(reference);
                    self.snapshot.routes[index].revision += 1;
                }
            }
            AstroIntent::MicMute {
                instance,
                revision,
                muted,
            } => {
                let Some(index) = self.verified_route(AudioRole::Microphone, instance, revision)
                else {
                    return AstroOutcome::Conflict;
                };
                if let Some(failure) = self.failure() {
                    return failure;
                }
                let mic = &mut self.snapshot.routes[index];
                mic.muted = Some(muted);
                mic.revision += 1;
            }
            AstroIntent::Balance {
                game_instance,
                chat_instance,
                position,
            } => {
                let route_matches = |role, instance| {
                    self.snapshot.routes.iter().any(|route| {
                        route.role == role && route.instance == instance && route.access.can_write
                    })
                };
                if self.snapshot.balance.is_none()
                    || !(-100..=100).contains(&position)
                    || !route_matches(AudioRole::GamePlayback, game_instance)
                    || !route_matches(AudioRole::ChatPlayback, chat_instance)
                {
                    return AstroOutcome::Rejected;
                }
                let Some(computer) =
                    live_balance::computer_for(self.snapshot.headset_balance, position)
                else {
                    return AstroOutcome::Rejected;
                };
                if let Some(failure) = self.failure() {
                    return failure;
                }
                self.update_mix(computer);
                self.snapshot.balance = Some(position);
                self.snapshot.balance_reset_external = false;
                if self.scenario == DemoScenario::External && position != 0 {
                    self.observe_external_game();
                }
            }
            AstroIntent::Sidetone { percent } | AstroIntent::Alerts { percent } => {
                if !self.allow_native(request) || percent > 100 {
                    return AstroOutcome::Rejected;
                }
                if let Some(failure) = self.failure() {
                    return failure;
                }
                let target = if matches!(request.intent, AstroIntent::Sidetone { .. }) {
                    &mut self.snapshot.sidetone
                } else {
                    &mut self.snapshot.alerts
                };
                let Some(current) = target else {
                    return AstroOutcome::Rejected;
                };
                current.active = percent;
            }
            AstroIntent::NoiseGate { preset } => {
                if !self.allow_native(request) {
                    return AstroOutcome::Rejected;
                }
                if let Some(failure) = self.failure() {
                    return failure;
                }
                let Some(gate) = &mut self.snapshot.noise_gate else {
                    return AstroOutcome::Rejected;
                };
                gate.active = preset;
            }
        }
        AstroOutcome::Confirmed
    }

    fn allow_native(&self, operation: &AstroOperation) -> bool {
        let allowed = match operation.intent {
            AstroIntent::Sidetone { .. } => self.snapshot.sidetone_access.can_write,
            AstroIntent::Alerts { .. } => self.snapshot.alerts_access.can_write,
            AstroIntent::NoiseGate { .. } => self.snapshot.noise_gate_access.can_write,
            _ => false,
        };
        allowed
            && self.snapshot.hid_generation.is_some()
            && self.snapshot.hid_generation == operation.hid_generation
    }

    fn failure(&self) -> Option<AstroOutcome> {
        match self.scenario {
            DemoScenario::WriteFailure => Some(AstroOutcome::Rejected),
            DemoScenario::Timeout => Some(AstroOutcome::Unknown),
            _ => None,
        }
    }

    fn verified_route(&self, role: AudioRole, instance: u32, revision: u32) -> Option<usize> {
        self.snapshot.routes.iter().position(|route| {
            route.role == role
                && route.instance == instance
                && route.revision == revision
                && route.access.can_write
        })
    }

    fn update_mix(&mut self, position: f64) {
        self.computer_balance = position;
        let targets = mix_gains(&self.reference[0], &self.reference[1], position);
        let indices = [AudioRole::GamePlayback, AudioRole::ChatPlayback].map(|role| {
            self.snapshot
                .routes
                .iter()
                .position(|entry| entry.role == role)
        });
        let (Some(targets), [Some(game), Some(chat)]) = (targets, indices) else {
            return;
        };
        let pair = [game, chat].map(|index| {
            let route = &self.snapshot.routes[index];
            RouteReading {
                instance: route.instance,
                revision: route.revision,
                gains: route.channels.clone().unwrap_or_default(),
                muted: route.muted.unwrap_or(false),
            }
        });
        let mut writer = DemoPairWriter(pair.clone());
        if let PairOutcome::Confirmed(readings) =
            apply_pair(&mut writer, &pair, &targets, Instant::now())
        {
            for (index, reading) in [game, chat].into_iter().zip(readings) {
                self.snapshot.routes[index].channels = Some(reading.gains);
                self.snapshot.routes[index].revision = reading.revision;
            }
        }
    }

    fn observe_external_game(&mut self) {
        for (index, role) in [AudioRole::GamePlayback, AudioRole::ChatPlayback]
            .into_iter()
            .enumerate()
        {
            if let Some(route) = self
                .snapshot
                .routes
                .iter_mut()
                .find(|route| route.role == role)
            {
                let gains = if index == 0 {
                    vec![0.41; 2]
                } else {
                    route.channels.clone().unwrap_or_default()
                };
                self.reference[index].clone_from(&gains);
                if peak(&gains) > 0.0 {
                    self.last_nonzero[index].clone_from(&gains);
                }
                route.reference_percent = Some(peak(&gains) * 100.0);
                route.channels = Some(gains);
                route.revision += 1;
            }
        }
        self.computer_balance = 0.0;
        self.snapshot.balance = Some(0);
        self.snapshot.balance_reset_external = true;
    }
}

struct DemoPairWriter([RouteReading; 2]);

impl PairWriter for DemoPairWriter {
    fn read_pair(&mut self, deadline: Instant) -> Result<[RouteReading; 2], WriteError> {
        if Instant::now() > deadline {
            return Err(WriteError::Timeout);
        }
        Ok(self.0.clone())
    }

    fn write_gain(
        &mut self,
        route: PairRoute,
        expected: &[RouteReading; 2],
        gains: &[f64],
        deadline: Instant,
    ) -> Result<RouteReading, WriteError> {
        if self.read_pair(deadline)? != *expected {
            return Err(WriteError::Conflict);
        }
        let index = usize::from(route == PairRoute::Chat);
        let route = &mut self.0[index];
        route.gains = gains.to_owned();
        route.revision += 1;
        Ok(route.clone())
    }
}

fn firmware(version: &str) -> FirmwareReading {
    FirmwareReading {
        version: version.into(),
        freshness: ValueFreshness::Current,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::DeviceId;
    use alloy_core::astro::equalizer::save_preflight::SavePending;
    use alloy_core::astro::settings_save::SettingsSaveState;

    fn fixture(scenario: DemoScenario) -> DemoAstro {
        let device = crate::simulation::snapshot(SimulationScenario::Present)
            .devices
            .remove(0);
        DemoAstro::new(&device, SimulationScenario::Present, scenario)
    }

    fn operation(demo: &DemoAstro, intent: AstroIntent) -> AstroOperation {
        AstroOperation {
            contract_version: CONTRACT_VERSION,
            id: demo.snapshot.id.clone(),
            generation: demo.snapshot.generation,
            hid_generation: demo.snapshot.hid_generation,
            revision: demo.snapshot.revision,
            operation_id: 1,
            intent,
        }
    }

    /// REF-088: the simulated buttons move the bar and win over the computer.
    #[test]
    fn the_simulated_buttons_move_the_bar() {
        let still = fixture(DemoScenario::On);
        assert_eq!(still.snapshot.headset_balance, None);
        assert!(still.next().is_none());

        let mut demo = fixture(DemoScenario::Balance);
        let gains = |demo: &DemoAstro| {
            [0, 1].map(|index| peak(demo.snapshot.routes[index].channels.as_ref().unwrap()))
        };
        assert_eq!(demo.snapshot.headset_balance, Some(0));
        let balance = |position| AstroIntent::Balance {
            game_instance: 1,
            chat_instance: 2,
            position,
        };
        let request = operation(&demo, balance(100));
        assert_eq!(demo.apply(&request), AstroOutcome::Confirmed);
        assert_eq!(gains(&demo), [0.0, 0.58]);
        for expected in &DEMO_PRESSES[1..] {
            let next = demo.next().unwrap();
            assert!(demo.tick(next));
            assert_eq!(demo.snapshot.headset_balance, Some(*expected));
            assert_eq!(demo.snapshot.balance, Some(*expected));
            assert_eq!(gains(&demo), [0.72, 0.58]);
            if live_balance::at_end(*expected) {
                let request = operation(&demo, balance(0));
                assert_eq!(demo.apply(&request), AstroOutcome::Rejected);
            }
        }
    }

    #[test]
    fn fixtures_distinguish_power_age_permission_and_missing_routes() {
        use alloy_core::astro::BatteryPower;

        let off = fixture(DemoScenario::Off).snapshot;
        assert_eq!(off.headset, HeadsetState::Off);
        assert_eq!(off.battery.unwrap().freshness, ValueFreshness::Stale);
        let low = fixture(DemoScenario::LowBattery).snapshot;
        assert_eq!(low.battery.unwrap().percent, 10);
        let charging = fixture(DemoScenario::Charging).snapshot;
        assert_eq!(charging.headset, HeadsetState::Docked);
        assert_eq!(charging.battery.unwrap().power, BatteryPower::Charging);
        let stale = fixture(DemoScenario::Stale).snapshot;
        assert_eq!(stale.battery.unwrap().freshness, ValueFreshness::Stale);
        let denied = fixture(DemoScenario::PermissionDenied).snapshot;
        assert_eq!(
            denied.hid_access.availability,
            Availability::PermissionDenied
        );
        assert!(denied.battery.is_none());
        assert_eq!(denied.routes.len(), 3);
        // REF-044: porta e ID USB acompanham a sessão física simulada.
        let on = fixture(DemoScenario::On).snapshot;
        assert_eq!(on.usb_port.as_deref(), Some("1-4"));
        assert_eq!(on.usb_id.as_deref(), Some("9886:002c"));
        assert!(denied.usb_port.is_none() && denied.usb_id.is_none());
        let disconnected = fixture(DemoScenario::Disconnected).snapshot;
        assert!(disconnected.routes.is_empty());
        assert!(disconnected.usb_port.is_none() && disconnected.usb_id.is_none());
        assert_eq!(disconnected.audio_availability, Availability::Disconnected);
        for (scenario, expected) in [
            (DemoScenario::NoGame, AudioRole::GamePlayback),
            (DemoScenario::NoChat, AudioRole::ChatPlayback),
            (DemoScenario::NoMicrophone, AudioRole::Microphone),
        ] {
            let view = fixture(scenario).snapshot;
            assert_eq!(view.source, InventorySource::Simulation);
            assert_eq!(view.routes.len(), 2);
            assert!(!view.routes.iter().any(|route| route.role == expected));
        }
    }

    #[test]
    fn the_default_output_is_published_only_for_this_unit_and_generation() {
        let device = crate::simulation::snapshot(SimulationScenario::Present)
            .devices
            .remove(0);
        assert_eq!(device.connection, ConnectionState::Connected);
        let other = DeviceId::from_verified_key("outro").unwrap();
        let reading =
            |id: &DeviceId, generation, role, system_default| super::super::AudioReading {
                id: id.clone(),
                generation,
                writable: false,
                system_default,
                idle: true,
                last_nonzero: None,
                node: None,
                route: AstroAudioRoute {
                    role,
                    instance: 1,
                    revision: 1,
                    channels: None,
                    reference_percent: None,
                    muted: None,
                    access: AstroAccess::unavailable(Availability::Available),
                    mute_access: AstroAccess::unavailable(Availability::Available),
                },
            };
        let published = |levels| {
            physical_snapshot(
                &device,
                &AudioState {
                    levels,
                    ..Default::default()
                },
                None,
            )
            .default_playback
        };
        let id = &device.id;
        let current = device.generation;
        assert_eq!(
            published(vec![
                reading(id, current, AudioRole::GamePlayback, false),
                reading(id, current, AudioRole::ChatPlayback, true),
            ]),
            Some(AudioRole::ChatPlayback)
        );
        assert_eq!(
            published(vec![reading(id, current, AudioRole::GamePlayback, false)]),
            None
        );
        // Another unit or an earlier connection of this one never counts.
        assert_eq!(
            published(vec![
                reading(&other, current, AudioRole::ChatPlayback, true),
                reading(id, current.wrapping_add(1), AudioRole::ChatPlayback, true),
            ]),
            None
        );
    }

    #[test]
    fn authority_and_transient_failures_never_publish_fabricated_changes() {
        for (scenario, result) in [
            (DemoScenario::PermissionDenied, AstroOutcome::Rejected),
            (DemoScenario::WriteFailure, AstroOutcome::Rejected),
            (DemoScenario::Conflict, AstroOutcome::Conflict),
            (DemoScenario::Timeout, AstroOutcome::Unknown),
        ] {
            let mut demo = fixture(scenario);
            let original = demo.snapshot.clone();
            assert_eq!(
                demo.apply(&operation(&demo, AstroIntent::Alerts { percent: 20 })),
                result
            );
            assert_eq!(demo.snapshot, original);
        }
        let mut demo = fixture(DemoScenario::On);
        let mut request = operation(&demo, AstroIntent::Alerts { percent: 20 });
        request.hid_generation = Some(999);
        assert_eq!(demo.apply(&request), AstroOutcome::Rejected);
        request.id = DeviceId::from_verified_key("another-unit").unwrap();
        assert_eq!(demo.apply(&request), AstroOutcome::Rejected);
    }

    #[test]
    fn external_change_resets_mix_without_restoring_reference_or_mute() {
        let mut demo = fixture(DemoScenario::External);
        let intent = AstroIntent::Balance {
            game_instance: 1,
            chat_instance: 2,
            position: -100,
        };
        assert_eq!(
            demo.apply(&operation(&demo, intent)),
            AstroOutcome::Confirmed
        );
        assert_eq!(demo.snapshot.balance, Some(0));
        assert!(demo.snapshot.balance_reset_external);
        assert_eq!(demo.snapshot.routes[0].channels, Some(vec![0.41; 2]));
        assert_eq!(demo.snapshot.routes[1].channels, Some(vec![0.0; 2]));
        assert_eq!(demo.snapshot.routes[1].muted, Some(false));
    }

    #[test]
    fn mute_is_independent_and_missing_game_cannot_be_substituted() {
        let mut demo = fixture(DemoScenario::NoGame);
        assert!(demo.snapshot.balance.is_none());
        let gain_at_zero = operation(
            &demo,
            AstroIntent::RouteGain {
                role: AudioRole::Microphone,
                instance: 3,
                revision: 1,
                percent: 0,
            },
        );
        assert_eq!(demo.apply(&gain_at_zero), AstroOutcome::Confirmed);
        let mic = demo.snapshot.routes.last().unwrap();
        assert_eq!(mic.channels, Some(vec![0.0]));
        assert_eq!(mic.muted, Some(false));
        let mute = operation(
            &demo,
            AstroIntent::MicMute {
                instance: 3,
                revision: mic.revision,
                muted: true,
            },
        );
        assert_eq!(demo.apply(&mute), AstroOutcome::Confirmed);
        let mic = demo.snapshot.routes.last().unwrap();
        assert_eq!(mic.channels, Some(vec![0.0]));
        assert_eq!(mic.muted, Some(true));
    }
    fn change(demo: &mut DemoAstro, percent: u8) {
        let request = operation(demo, AstroIntent::Sidetone { percent });
        assert_eq!(demo.apply(&request), AstroOutcome::Confirmed);
    }

    fn save_state(demo: &DemoAstro) -> Option<SettingsSaveState> {
        demo.snapshot.settings_save.as_ref().map(|save| save.state)
    }

    fn later(seconds: u64) -> Instant {
        Instant::now() + Duration::from_secs(seconds)
    }

    #[test]
    fn a_changed_setting_is_saved_alone_after_the_wait() {
        let mut demo = fixture(DemoScenario::On);
        assert_eq!(save_state(&demo), None);
        change(&mut demo, 35);
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Waiting));
        demo.tick(later(4));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Waiting));
        demo.tick(later(6));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Saving));
        assert!(!demo.snapshot.sidetone_access.can_write);
        demo.tick(later(9));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Saved));
        assert_eq!(demo.snapshot.sidetone.unwrap().saved, 35);
        assert!(demo.snapshot.sidetone_access.can_write);
        demo.tick(later(14));
        assert_eq!(save_state(&demo), None);
    }

    #[test]
    fn a_pending_slot_holds_the_simulated_save_whenever_it_appears() {
        let mut demo = fixture(DemoScenario::On);
        change(&mut demo, 35);
        let revision = demo.memory().revision.unwrap();
        let slots = demo.memory().memory.unwrap().slots;
        let mut values = slots[1].active.clone();
        values.bands = slots[0].active.bands;
        assert_ne!(values, slots[1].active);
        let edit = EqMemoryIntent::Apply { slot: 2, values };
        demo.operate(revision, edit, later(4)).unwrap();
        let save = demo.snapshot.settings_save.clone().unwrap();
        assert_eq!(save.state, SettingsSaveState::SlotsPending);
        assert_eq!(save.slots, [2]);
        demo.tick(later(60));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::SlotsPending));
        assert!(!demo.memory().memory.unwrap().slots[1].active_matches_saved());
        assert_eq!(demo.snapshot.sidetone.unwrap().saved, 0);
        // The save of the slot, by its button, takes the setting along.
        let accepted = SavePending {
            native: save.settings,
            slots: Vec::new(),
        };
        let save = EqMemoryIntent::Save { slot: 2, accepted };
        let revision = demo.memory().revision.unwrap();
        demo.operate(revision, save, later(61)).unwrap();
        assert_eq!(demo.snapshot.sidetone.unwrap().saved, 35);
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Saved));
    }

    #[test]
    fn ending_a_simulated_preview_restarts_the_wait_or_points_to_the_edited_slot() {
        for edited in [false, true] {
            let mut demo = fixture(DemoScenario::On);
            let memory = demo.memory().memory.unwrap();
            let slot = memory.active_slot;
            if edited {
                let mut values = memory.slots[usize::from(slot - 1)].active.clone();
                values.bands = memory.slots[usize::from(slot % 3)].active.bands;
                let revision = demo.memory().revision.unwrap();
                let edit = EqMemoryIntent::Apply { slot, values };
                demo.operate(revision, edit, later(0)).unwrap();
            }
            change(&mut demo, 35);
            let preset = &alloy_core::astro::equalizer::factory_presets()[3];
            let play = EqMemoryIntent::Preview {
                slot,
                bands: preset.bands,
                preset: preset.name.clone(),
            };
            let revision = demo.memory().revision.unwrap();
            demo.operate(revision, play, later(1)).unwrap();
            assert_eq!(save_state(&demo), Some(SettingsSaveState::PreviewPending));
            demo.tick(later(30));
            assert_eq!(demo.snapshot.sidetone.unwrap().saved, 0);
            demo.operate(0, EqMemoryIntent::EndPreview, later(30))
                .unwrap();
            let save = demo.snapshot.settings_save.clone().unwrap();
            if edited {
                assert_eq!(save.state, SettingsSaveState::SlotsPending);
                assert_eq!(save.slots, [slot]);
            } else {
                assert_eq!(save.state, SettingsSaveState::Waiting);
            }
        }
    }

    #[test]
    fn a_pending_setting_found_on_open_waits_for_the_user() {
        let mut demo = fixture(DemoScenario::Unsaved);
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Found));
        demo.tick(later(60));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Found));
        let accepted = demo.snapshot.settings_save.clone().unwrap().settings;
        demo.save_settings(&[], later(60));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Found));
        demo.save_settings(&accepted, later(60));
        assert_eq!(save_state(&demo), Some(SettingsSaveState::Saving));
        demo.tick(later(63));
        assert_eq!(demo.snapshot.sidetone.unwrap().saved, 35);
    }

    #[test]
    fn each_simulated_failure_keeps_the_setting_unsaved() {
        for (scenario, expected) in [
            (DemoScenario::SaveFailure, SettingsSaveState::Failed),
            (
                DemoScenario::SaveUnconfirmed,
                SettingsSaveState::Unconfirmed,
            ),
            (DemoScenario::SaveDisabled, SettingsSaveState::Disabled),
            (
                DemoScenario::SaveFirmware,
                SettingsSaveState::FirmwareUnvalidated,
            ),
        ] {
            let mut demo = fixture(scenario);
            change(&mut demo, 35);
            for seconds in [6, 9, 60, 120] {
                demo.tick(later(seconds));
            }
            assert_eq!(save_state(&demo), Some(expected));
        }
    }
}
