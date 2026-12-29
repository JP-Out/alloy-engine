//! The simulated Logitech DEX of the demonstration (REF-050). Adjusting and
//! saving exist only here until the rehearsal of the levels passes on the real
//! mouse, which `board` only reads.

pub mod board;

use alloy_core::astro::{AstroBattery, BatteryPower};
use alloy_core::dex::{
    DPI, DexIdentity, DexIntent, DexLink, DexSave, DexSnapshot, LODS,
    fixture::{SimulatedMouse, WriteFault},
    hidpp,
    session::{ChangeError, SaveGate, Session},
};
use alloy_core::{
    Availability, ConnectionState, DeviceSnapshot, DeviceTransport, InventorySource, ValueFreshness,
};
use std::time::{Duration, Instant};

/// How long the demonstration shows a save in progress.
const SAVE_TIME: Duration = Duration::from_millis(1_500);
/// The real mouse takes minutes; the scenario only has to be watchable.
const IDLE_TIME: Duration = Duration::from_secs(10);

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum DexScenario {
    #[default]
    Receiver,
    Cable,
    Disconnected,
    NoResponse,
    ChangeFailure,
    SaveFailure,
    SaveUnconfirmed,
    /// Not enough charge to save.
    LowBattery,
    /// Back to the memory of the mouse after a while without use.
    Idle,
    /// Every level can be saved, as after the rehearsal on the real mouse.
    Released,
    /// The real mouse for now: values at sight, no adjustment.
    ReadOnly,
}

impl DexScenario {
    pub fn from_environment(value: &str) -> Option<Self> {
        Some(match value {
            "receiver" => Self::Receiver,
            "cable" => Self::Cable,
            "disconnected" => Self::Disconnected,
            "no_response" => Self::NoResponse,
            "change_failure" => Self::ChangeFailure,
            "save_failure" => Self::SaveFailure,
            "save_unconfirmed" => Self::SaveUnconfirmed,
            "low_battery" => Self::LowBattery,
            "idle" => Self::Idle,
            "released" => Self::Released,
            "read_only" => Self::ReadOnly,
            _ => return None,
        })
    }
}

/// The versions read from the mouse on the bench (LOGITECH_DEX.md).
fn identity(link: DexLink, answers: bool) -> DexIdentity {
    DexIdentity {
        application: answers.then(|| "MPM 37.03.0007".into()),
        bootloader: answers.then(|| "BL2 38.03.0007".into()),
        ..hidpp::identity(
            link,
            (link == DexLink::Receiver).then(|| "07.02.B0011".into()),
            None,
        )
    }
}

pub struct DemoDex {
    scenario: DexScenario,
    mouse: SimulatedMouse,
    session: Option<Session>,
    battery: AstroBattery,
    saving: Option<Instant>,
    /// The last save was refused for the charge.
    low_battery: bool,
    idle: Option<Instant>,
    snapshot: DexSnapshot,
}

impl DemoDex {
    /// Reads the simulated mouse and shows the scenario on its inventory entry.
    pub fn new(device: &mut DeviceSnapshot, scenario: DexScenario) -> Self {
        let link = if scenario == DexScenario::Cable {
            DexLink::Cable
        } else {
            DexLink::Receiver
        };
        let gate = if scenario == DexScenario::Released {
            SaveGate::Released
        } else {
            SaveGate::Proven
        };
        let mut mouse = SimulatedMouse::new(link);
        mouse.answers = !matches!(
            scenario,
            DexScenario::NoResponse | DexScenario::Disconnected
        ) && device.headset == Some(ConnectionState::Connected);
        mouse.ignores_changes = scenario == DexScenario::ChangeFailure;
        let session = Session::open(&mut mouse, gate).ok();
        if link == DexLink::Cable {
            device.transport = DeviceTransport::Usb;
        }
        if scenario == DexScenario::Disconnected {
            device.connection = ConnectionState::Disconnected;
            device.headset = None;
        } else if session.is_none() {
            device.headset = Some(ConnectionState::Unknown);
        }
        if session.is_none() {
            for capability in &mut device.capabilities {
                capability.availability = Availability::TemporarilyUnavailable;
                capability.freshness = ValueFreshness::Missing;
                capability.can_read = false;
                capability.value = None;
            }
        }
        let battery = AstroBattery {
            percent: if scenario == DexScenario::LowBattery {
                36
            } else {
                82
            },
            power: if link == DexLink::Cable {
                BatteryPower::Charging
            } else {
                BatteryPower::Discharging
            },
            freshness: ValueFreshness::Current,
            observed_at_ms: 0.0,
        };
        device.battery_power = session.is_some().then_some(battery.power);
        let snapshot = DexSnapshot {
            source: InventorySource::Simulation,
            id: device.id.clone(),
            generation: device.generation,
            revision: 0,
            link: None,
            battery: None,
            identity: (device.connection != ConnectionState::Disconnected)
                .then(|| identity(link, session.is_some())),
            dpi: DPI.to_vec(),
            lods: LODS.to_vec(),
            settings: None,
            save: DexSave::Idle,
            adjustable: scenario != DexScenario::ReadOnly,
            change_failed: false,
        };
        let mut demo = Self {
            scenario,
            mouse,
            session,
            battery,
            saving: None,
            low_battery: false,
            idle: None,
            snapshot,
        };
        demo.publish(false);
        demo
    }

    pub fn snapshot(&self) -> &DexSnapshot {
        &self.snapshot
    }

    fn publish(&mut self, change_failed: bool) {
        let session = self.session.as_ref();
        self.snapshot.link = session.map(Session::link);
        self.snapshot.battery = session.map(|_| self.battery);
        self.snapshot.settings = session.map(Session::settings);
        self.snapshot.save = if self.saving.is_some() {
            DexSave::Saving
        } else if self.low_battery {
            DexSave::LowBattery
        } else {
            session.map_or(DexSave::Idle, Session::save_state)
        };
        self.snapshot.change_failed = change_failed;
        self.snapshot.revision = self
            .snapshot
            .revision
            .checked_add(1)
            .expect("revisão do mouse esgotada");
    }

    /// Reads the mouse again. Sends no change.
    pub fn refresh(&mut self) {
        if self.saving.is_some() {
            return;
        }
        if let Some(session) = &mut self.session {
            let _ = session.refresh(&mut self.mouse);
            self.publish(false);
        }
    }

    /// One finished gesture, made on this revision.
    pub fn apply(&mut self, revision: u32, intent: DexIntent, now: Instant) {
        if !self.snapshot.adjustable || self.saving.is_some() || revision != self.snapshot.revision
        {
            return;
        }
        let Some(session) = &mut self.session else {
            return;
        };
        match session.change(&mut self.mouse, intent) {
            Ok(()) => {
                self.low_battery = false;
                self.idle = (self.scenario == DexScenario::Idle).then(|| now + IDLE_TIME);
                self.publish(false);
            }
            Err(ChangeError::Unconfirmed) => self.publish(true),
            Err(ChangeError::Rejected) => {}
        }
    }

    /// Starts the save asked by the person. It ends in `tick`.
    pub fn save(&mut self, revision: u32, now: Instant) {
        let savable = self
            .snapshot
            .settings
            .as_ref()
            .is_some_and(|settings| settings.savable);
        if savable && self.saving.is_none() && revision == self.snapshot.revision {
            self.saving = Some(now + SAVE_TIME);
            self.low_battery = false;
            self.publish(false);
        }
    }

    /// Ends what was waiting. True when the snapshot changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        if self.saving.is_some_and(|until| now >= until) {
            self.saving = None;
            if self.scenario == DexScenario::LowBattery {
                self.low_battery = true;
                self.publish(false);
                return true;
            }
            self.mouse.write_fault = match self.scenario {
                DexScenario::SaveFailure => Some(WriteFault::Refused),
                DexScenario::SaveUnconfirmed => Some(WriteFault::Torn),
                _ => None,
            };
            let lost =
                session.save(&mut self.mouse).is_err() && session.save_state() == DexSave::Idle;
            self.publish(lost);
            return true;
        }
        if self.saving.is_none() && self.idle.is_some_and(|until| now >= until) {
            self.idle = None;
            self.mouse.fall_back();
            self.refresh();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::{DeviceModel, SimulationScenario};

    fn demo(scenario: DexScenario) -> (DeviceSnapshot, DemoDex) {
        let mut device = crate::simulation::snapshot(SimulationScenario::Present)
            .devices
            .into_iter()
            .find(|device| device.model == DeviceModel::LogitechSuperlight2Dex)
            .unwrap();
        let demo = DemoDex::new(&mut device, scenario);
        (device, demo)
    }

    #[test]
    fn the_identity_follows_what_is_plugged_in_and_what_answers() {
        let (_, receiver) = demo(DexScenario::Receiver);
        let receiver = receiver.snapshot().identity.as_ref().unwrap();
        assert_eq!(receiver.usb_id, "046d:c54d");
        assert!(receiver.application.is_some() && receiver.receiver.is_some());
        let (_, cable) = demo(DexScenario::Cable);
        let cable = cable.snapshot().identity.as_ref().unwrap();
        assert_eq!(cable.usb_id, "046d:c0a0");
        assert!(cable.application.is_some() && cable.receiver.is_none());
        let (_, silent) = demo(DexScenario::NoResponse);
        let silent = silent.snapshot().identity.as_ref().unwrap();
        assert!(silent.application.is_none() && silent.bootloader.is_none());
        assert!(silent.receiver.is_some());
        assert!(
            demo(DexScenario::Disconnected)
                .1
                .snapshot()
                .identity
                .is_none()
        );
    }

    fn first_level(demo: &DemoDex) -> (u16, bool) {
        let level = &demo.snapshot().settings.as_ref().unwrap().levels[0];
        (level.x, level.pending)
    }

    const FASTER: DexIntent = DexIntent::Dpi {
        level: 0,
        x: 850,
        y: 850,
    };

    #[test]
    fn a_gesture_is_live_and_a_save_only_follows_the_request() {
        let (_, mut demo) = demo(DexScenario::Receiver);
        let now = Instant::now();
        let stale = demo.snapshot().revision;
        demo.apply(stale, FASTER, now);
        assert_eq!(first_level(&demo), (850, true));
        // A gesture made on an older reading changes nothing.
        demo.apply(stale, DexIntent::Rate { hz: 125 }, now);
        assert!(!demo.snapshot().settings.as_ref().unwrap().rate_pending);
        assert!(!demo.tick(now + SAVE_TIME * 10));
        assert_eq!(demo.mouse.writes, 0);

        demo.save(demo.snapshot().revision, now);
        assert_eq!(demo.snapshot().save, DexSave::Saving);
        demo.apply(demo.snapshot().revision, DexIntent::Rate { hz: 125 }, now);
        assert!(demo.tick(now + SAVE_TIME));
        assert_eq!(demo.snapshot().save, DexSave::Idle);
        assert_eq!((first_level(&demo), demo.mouse.writes), ((850, false), 1));
    }

    #[test]
    fn each_scenario_shows_its_own_failure() {
        let now = Instant::now();
        for (scenario, state) in [
            (DexScenario::SaveFailure, DexSave::Failed),
            (DexScenario::SaveUnconfirmed, DexSave::Unconfirmed),
            (DexScenario::LowBattery, DexSave::LowBattery),
        ] {
            let (_, mut demo) = demo(scenario);
            demo.apply(demo.snapshot().revision, FASTER, now);
            demo.save(demo.snapshot().revision, now);
            demo.tick(now + SAVE_TIME);
            assert_eq!(demo.snapshot().save, state);
            assert_eq!(first_level(&demo), (850, true));
        }
        let (_, mut demo) = demo(DexScenario::ChangeFailure);
        demo.apply(demo.snapshot().revision, FASTER, now);
        assert!(demo.snapshot().change_failed);
        assert_eq!(first_level(&demo), (800, false));
    }

    #[test]
    fn an_idle_mouse_goes_back_to_its_memory_and_keeps_the_draft() {
        let (_, mut demo) = demo(DexScenario::Idle);
        let now = Instant::now();
        demo.apply(demo.snapshot().revision, FASTER, now);
        assert!(demo.tick(now + IDLE_TIME));
        assert_eq!(demo.mouse.sensor.x, 800);
        assert_eq!(first_level(&demo), (850, true));
    }

    #[test]
    fn a_read_only_mouse_takes_no_gesture() {
        let (_, mut demo) = demo(DexScenario::ReadOnly);
        let revision = demo.snapshot().revision;
        demo.apply(revision, FASTER, Instant::now());
        demo.save(revision, Instant::now());
        assert_eq!((first_level(&demo), demo.mouse.writes), ((800, false), 0));
        assert_eq!(demo.snapshot().revision, revision);
    }

    #[test]
    fn a_mouse_without_an_answer_shows_no_values() {
        let (device, demo) = demo(DexScenario::NoResponse);
        assert_eq!(device.connection, ConnectionState::Connected);
        assert_eq!(device.headset, Some(ConnectionState::Unknown));
        assert!(device.capabilities.iter().all(|c| c.value.is_none()));
        assert_eq!(demo.snapshot().link, None);
        assert_eq!(demo.snapshot().battery, None);
        assert_eq!(demo.snapshot().settings, None);
    }
}
