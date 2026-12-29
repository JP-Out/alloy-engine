//! What is known about the real Logitech DEX. It takes adjustments only with
//! the grant of the process, one save at a time, and the last values are not
//! kept when it stops answering.

use alloy_core::{
    Availability, CapabilityId, CapabilityValue, ConnectionState, DeviceId, DeviceModel,
    DeviceSnapshot, DeviceTransport, InventorySource, ValueFreshness,
    astro::AstroBattery,
    dex::{
        DPI, DexLink, DexSave, DexSettings, DexSnapshot, LODS,
        hidpp::{Battery, Failure, MouseReading, identity},
    },
};

use crate::inventory::vata::ReadKey;

/// One attempt to read the mouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Firmware of the receiver, which answers without the mouse.
    pub receiver: Option<String>,
    pub mouse: Result<MouseReading, Failure>,
}

struct Unit {
    key: ReadKey,
    link: DexLink,
    receiver: Option<String>,
    mouse: Option<MouseReading>,
    /// When the values in `mouse` were first read.
    read_at_ms: f64,
    /// The last gesture did not reach the mouse, until the next reading.
    change_failed: bool,
    /// After `Unconfirmed`, only another connection opens the mouse again.
    save: DexSave,
    revision: u32,
}

impl Unit {
    fn battery(&self) -> Option<AstroBattery> {
        let (percent, power): Battery = self.mouse.as_ref()?.battery;
        Some(AstroBattery {
            percent,
            power,
            freshness: ValueFreshness::Current,
            observed_at_ms: self.read_at_ms,
        })
    }
}

#[derive(Default)]
pub struct Board {
    units: Vec<Unit>,
    adjustable: bool,
}

impl Board {
    pub fn new(adjustable: bool) -> Self {
        Self {
            units: Vec::new(),
            adjustable,
        }
    }

    /// The connection that takes a gesture made on this revision.
    pub fn accepts(&self, id: &DeviceId, generation: u32, revision: u32) -> Option<ReadKey> {
        let unit = self
            .units
            .iter()
            .find(|unit| unit.key.id == *id && unit.key.generation == generation)?;
        let settings = unit.mouse.as_ref()?.settings.as_ref();
        let free = !matches!(unit.save, DexSave::Saving | DexSave::Unconfirmed);
        (self.adjustable && free && settings.is_some() && unit.revision == revision)
            .then(|| unit.key.clone())
    }

    /// The connection that starts a save asked on this revision, when the mouse
    /// has something pending that may be saved.
    pub fn begin_save(&mut self, id: &DeviceId, generation: u32, revision: u32) -> Option<ReadKey> {
        let key = self.accepts(id, generation, revision)?;
        let unit = self.units.iter_mut().find(|unit| unit.key == key)?;
        if !unit.mouse.as_ref()?.settings.as_ref()?.savable {
            return None;
        }
        unit.save = DexSave::Saving;
        unit.revision += 1;
        Some(key)
    }

    /// How a save ended, with the values in use when they are known. Whether
    /// something changed.
    pub fn saved(&mut self, key: &ReadKey, save: DexSave, settings: Option<DexSettings>) -> bool {
        let Some(unit) = self.units.iter_mut().find(|unit| unit.key == *key) else {
            return false;
        };
        unit.save = save;
        if let (Some(mouse), Some(settings)) = (&mut unit.mouse, settings) {
            mouse.settings = Some(settings);
        }
        unit.revision += 1;
        true
    }

    /// Ends a save that never reached the mouse. Whether it was still open.
    pub fn abandon(&mut self, key: &ReadKey) -> bool {
        let open = self
            .units
            .iter()
            .any(|unit| unit.key == *key && unit.save == DexSave::Saving);
        open && self.saved(key, DexSave::Failed, None)
    }

    /// The outcome of one gesture: the values confirmed by the mouse, or none
    /// when it was not applied. Whether something changed.
    pub fn adjusted(&mut self, key: &ReadKey, settings: Option<DexSettings>) -> bool {
        let Some(unit) = self.units.iter_mut().find(|unit| unit.key == *key) else {
            return false;
        };
        unit.change_failed = settings.is_none();
        if let (Some(mouse), Some(settings)) = (&mut unit.mouse, settings) {
            mouse.settings = Some(settings);
            if matches!(unit.save, DexSave::Failed | DexSave::LowBattery) {
                unit.save = DexSave::Idle;
            }
        }
        unit.revision += 1;
        true
    }

    /// The units of the last scan. A new connection starts without a reading.
    /// Whether any unit came or went.
    pub fn observe(&mut self, units: Vec<(ReadKey, DexLink)>) -> bool {
        if units
            .iter()
            .map(|(key, _)| key)
            .eq(self.units.iter().map(|unit| &unit.key))
        {
            return false;
        }
        let mut known = std::mem::take(&mut self.units);
        self.units = units
            .into_iter()
            .map(|(key, link)| {
                if let Some(index) = known.iter().position(|unit| unit.key == key) {
                    return known.swap_remove(index);
                }
                // The screen drops what is older than the revision it has.
                let revision = known
                    .iter()
                    .find(|unit| unit.key.id == key.id && unit.key.generation == key.generation)
                    .map_or(1, |unit| unit.revision + 1);
                Unit {
                    key,
                    link,
                    receiver: None,
                    mouse: None,
                    read_at_ms: 0.0,
                    change_failed: false,
                    save: DexSave::Idle,
                    revision,
                }
            })
            .collect();
        true
    }

    /// Whether something changed. A reading of an older connection is dropped.
    pub fn complete(&mut self, key: &ReadKey, outcome: Outcome, now_ms: f64) -> bool {
        let Some(unit) = self.units.iter_mut().find(|unit| unit.key == *key) else {
            return false;
        };
        // Its connection is closed: no answer does not say that it went away.
        if unit.save == DexSave::Unconfirmed {
            return false;
        }
        let mouse = outcome.mouse.ok();
        // Without an answer now, the version read on this connection stays.
        let receiver = outcome.receiver.or_else(|| unit.receiver.clone());
        let failed = std::mem::take(&mut unit.change_failed);
        if !failed && (&mouse, &receiver) == (&unit.mouse, &unit.receiver) {
            return false;
        }
        (unit.mouse, unit.receiver) = (mouse, receiver);
        unit.read_at_ms = now_ms;
        unit.revision += 1;
        true
    }

    pub fn snapshot(&self, id: &DeviceId, generation: u32) -> Option<DexSnapshot> {
        let unit = self
            .units
            .iter()
            .find(|unit| unit.key.id == *id && unit.key.generation == generation)?;
        let mouse = unit.mouse.as_ref();
        Some(DexSnapshot {
            source: InventorySource::System,
            id: id.clone(),
            generation,
            revision: unit.revision,
            link: mouse.map(|_| unit.link),
            battery: unit.battery(),
            identity: Some(identity(unit.link, unit.receiver.clone(), mouse)),
            dpi: DPI.to_vec(),
            lods: LODS.to_vec(),
            settings: mouse.and_then(|mouse| mouse.settings.clone()),
            save: unit.save,
            adjustable: self.adjustable,
            change_failed: unit.change_failed,
        })
    }

    /// Battery of the unit, for the desktop notifications.
    pub fn battery(&self, device: &DeviceSnapshot) -> Option<AstroBattery> {
        self.unit(device)?.battery()
    }

    fn unit(&self, device: &DeviceSnapshot) -> Option<&Unit> {
        self.units.iter().find(|unit| {
            unit.key.id == device.id
                && unit.key.generation == device.generation
                && Some(unit.key.hid_generation) == device.hid_generation
        })
    }

    /// Puts the reading on the inventory entry. What is plugged in is not the
    /// mouse: `headset` says whether the mouse itself answers.
    pub fn reflect(&self, device: &mut DeviceSnapshot) {
        if device.model != DeviceModel::LogitechSuperlight2Dex
            || device.connection == ConnectionState::Disconnected
        {
            return;
        }
        let unit = self.unit(device);
        let battery = unit.and_then(Unit::battery);
        if let Some(unit) = unit {
            device.transport = match unit.link {
                DexLink::Cable => DeviceTransport::Usb,
                DexLink::Receiver => DeviceTransport::Wireless,
            };
        }
        device.headset = Some(if battery.is_some() {
            ConnectionState::Connected
        } else {
            ConnectionState::Unknown
        });
        device.battery_power = battery.map(|battery| battery.power);
        let Some(capability) = device
            .capabilities
            .iter_mut()
            .find(|capability| capability.id == CapabilityId::Battery)
        else {
            return;
        };
        capability.can_read = battery.is_some();
        capability.value = battery.map(|battery| CapabilityValue::BatteryPercent(battery.percent));
        if battery.is_some() {
            capability.freshness = ValueFreshness::Current;
            capability.availability = Availability::Available;
        } else {
            capability.freshness = ValueFreshness::Missing;
            if unit.is_some() && capability.availability != Availability::PermissionDenied {
                capability.availability = Availability::TemporarilyUnavailable;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::{
        Recognition, TransportAccess,
        astro::BatteryPower,
        dex::{
            fixture::SimulatedMouse,
            session::{SaveGate, Session},
        },
        inventory::{Observation, Scan, Supervisor},
    };

    fn reading(percent: u8) -> MouseReading {
        MouseReading {
            application: "MPM 37.03.0007".into(),
            bootloader: "BL2 38.03.0007".into(),
            battery: (percent, BatteryPower::Discharging),
            settings: None,
        }
    }

    fn connected() -> (DeviceSnapshot, ReadKey, Board) {
        let device = Supervisor::new("test".into())
            .reconcile(
                Scan {
                    observed: vec![Observation {
                        key: "usb".into(),
                        incarnation: Some("1".into()),
                        hid_incarnation: Some("1".into()),
                        model: DeviceModel::LogitechSuperlight2Dex,
                        recognition: Recognition::Recognized,
                        access: TransportAccess::PermittedByMetadata,
                    }],
                    present: ["usb".to_owned()].into(),
                },
                &Default::default(),
                true,
            )
            .remove(0);
        let key = ReadKey {
            id: device.id.clone(),
            generation: device.generation,
            hid_generation: device.hid_generation.unwrap(),
        };
        let mut board = Board::default();
        board.observe(vec![(key.clone(), DexLink::Receiver)]);
        (device, key, board)
    }

    #[test]
    fn the_receiver_alone_is_not_a_mouse_that_answers() {
        let (mut device, key, mut board) = connected();
        let silent = Outcome {
            receiver: Some("07.02.B0011".into()),
            mouse: Err(Failure::Unanswered),
        };
        assert!(board.complete(&key, silent.clone(), 1.0));
        assert!(!board.complete(&key, silent, 2.0), "nada novo a publicar");
        board.reflect(&mut device);
        assert_eq!(device.transport, DeviceTransport::Wireless);
        assert_eq!(device.headset, Some(ConnectionState::Unknown));
        let battery = &device.capabilities[0];
        assert_eq!(battery.availability, Availability::TemporarilyUnavailable);
        let snapshot = board.snapshot(&key.id, key.generation).unwrap();
        assert_eq!((snapshot.link, snapshot.settings), (None, None));
        let identity = snapshot.identity.unwrap();
        assert_eq!(identity.receiver.as_deref(), Some("07.02.B0011"));
        assert_eq!(identity.application, None);
    }

    #[test]
    fn a_mouse_that_stops_answering_leaves_no_old_values() {
        let (mut device, key, mut board) = connected();
        let answered = Outcome {
            receiver: Some("07.02.B0011".into()),
            mouse: Ok(reading(64)),
        };
        assert!(board.complete(&key, answered, 5.0));
        board.reflect(&mut device);
        assert_eq!(device.headset, Some(ConnectionState::Connected));
        assert_eq!(
            device.capabilities[0].value,
            Some(CapabilityValue::BatteryPercent(64))
        );
        let first = board.snapshot(&key.id, key.generation).unwrap();
        assert_eq!(first.battery.unwrap().observed_at_ms, 5.0);
        assert!(!first.adjustable);

        let away = Outcome {
            receiver: None,
            mouse: Err(Failure::Unanswered),
        };
        assert!(board.complete(&key, away, 6.0));
        board.reflect(&mut device);
        assert_eq!(device.battery_power, None);
        assert_eq!(device.capabilities[0].value, None);
        let last = board.snapshot(&key.id, key.generation).unwrap();
        assert!(last.revision > first.revision && last.battery.is_none());
        assert!(last.identity.unwrap().receiver.is_some());
    }

    #[test]
    fn a_reading_of_an_older_connection_is_dropped() {
        let (_, key, mut board) = connected();
        let answered = Outcome {
            receiver: None,
            mouse: Ok(reading(64)),
        };
        board.complete(&key, answered.clone(), 1.0);
        let before = board.snapshot(&key.id, key.generation).unwrap();
        let next = ReadKey {
            hid_generation: key.hid_generation + 1,
            ..key.clone()
        };
        board.observe(vec![(next, DexLink::Receiver)]);
        assert!(!board.complete(&key, answered, 2.0));
        let after = board.snapshot(&key.id, key.generation).unwrap();
        assert!(after.battery.is_none() && after.revision > before.revision);
    }

    fn settings() -> DexSettings {
        let mut mouse = SimulatedMouse::new(DexLink::Receiver);
        Session::open(&mut mouse, SaveGate::Closed)
            .unwrap()
            .settings()
    }

    #[test]
    fn a_gesture_needs_the_grant_the_values_and_the_revision_on_screen() {
        let (_, key, mut board) = connected();
        let accepts = |board: &Board, revision| board.accepts(&key.id, key.generation, revision);
        let revision = |board: &Board| {
            let snapshot = board.snapshot(&key.id, key.generation);
            snapshot.unwrap().revision
        };
        board.adjustable = true;
        assert_eq!(accepts(&board, revision(&board)), None, "sem leitura");
        let mouse = MouseReading {
            settings: Some(settings()),
            ..reading(64)
        };
        let answered = Outcome {
            receiver: None,
            mouse: Ok(mouse),
        };
        board.complete(&key, answered, 1.0);
        let now = revision(&board);
        assert_eq!(accepts(&board, now), Some(key.clone()));
        assert_eq!(accepts(&board, now - 1), None);
        board.adjustable = false;
        assert_eq!(accepts(&board, now), None);
    }

    #[test]
    fn a_gesture_shows_what_the_mouse_confirmed_or_the_failure_until_the_next_reading() {
        let (_, key, mut board) = connected();
        let answered = Outcome {
            receiver: None,
            mouse: Ok(MouseReading {
                settings: Some(settings()),
                ..reading(64)
            }),
        };
        board.complete(&key, answered.clone(), 1.0);
        let snapshot = |board: &Board| board.snapshot(&key.id, key.generation).unwrap();
        assert!(board.adjusted(&key, None));
        assert!(snapshot(&board).change_failed);
        assert_eq!(snapshot(&board).settings, Some(settings()));
        assert!(board.complete(&key, answered, 2.0), "o aviso sai");
        let read = snapshot(&board);
        assert!(!read.change_failed);

        let mut faster = settings();
        faster.levels[0].x = 850;
        assert!(board.adjusted(&key, Some(faster.clone())));
        let adjusted = snapshot(&board);
        assert_eq!(adjusted.settings, Some(faster));
        assert!(adjusted.revision > read.revision && !adjusted.change_failed);
        let older = ReadKey {
            hid_generation: key.hid_generation + 1,
            ..key.clone()
        };
        assert!(!board.adjusted(&older, None));
    }

    /// A mouse with a pending adjustment that may be saved.
    fn pending() -> (ReadKey, Board, Outcome) {
        let (_, key, mut board) = connected();
        board.adjustable = true;
        let answered = Outcome {
            receiver: None,
            mouse: Ok(MouseReading {
                settings: Some(DexSettings {
                    savable: true,
                    ..settings()
                }),
                ..reading(64)
            }),
        };
        board.complete(&key, answered.clone(), 1.0);
        (key, board, answered)
    }

    #[test]
    fn one_save_at_a_time_and_only_of_what_may_be_saved() {
        let (key, mut board, _) = pending();
        let snapshot = |board: &Board| board.snapshot(&key.id, key.generation).unwrap();
        let begin = |board: &mut Board| {
            let revision = snapshot(board).revision;
            board.begin_save(&key.id, key.generation, revision)
        };
        let old = snapshot(&board).revision - 1;
        assert_eq!(board.begin_save(&key.id, key.generation, old), None);
        assert_eq!(begin(&mut board), Some(key.clone()));
        assert_eq!(snapshot(&board).save, DexSave::Saving);
        assert_eq!(begin(&mut board), None);
        let now = snapshot(&board).revision;
        assert_eq!(board.accepts(&key.id, key.generation, now), None);
        // A reading already under way does not end it.
        let silent = Outcome {
            receiver: None,
            mouse: Ok(reading(63)),
        };
        assert!(board.complete(&key, silent, 2.0));
        assert_eq!(snapshot(&board).save, DexSave::Saving);
        assert!(board.saved(&key, DexSave::Idle, None));
        assert!(!board.abandon(&key), "já terminou");
        // Nothing pending, nothing to save.
        let (key, mut board, _) = pending();
        assert!(board.adjusted(&key, Some(settings())));
        let revision = board.snapshot(&key.id, key.generation).unwrap().revision;
        assert_eq!(board.begin_save(&key.id, key.generation, revision), None);
    }

    #[test]
    fn a_failure_goes_with_the_next_adjustment_and_a_doubt_with_the_connection() {
        let (key, mut board, answered) = pending();
        let snapshot = |board: &Board| board.snapshot(&key.id, key.generation).unwrap();
        let revision = snapshot(&board).revision;
        board.begin_save(&key.id, key.generation, revision);
        assert!(board.abandon(&key), "o pedido se perdeu");
        board.complete(&key, answered.clone(), 2.0);
        assert_eq!(snapshot(&board).save, DexSave::Failed);
        board.adjusted(&key, None);
        assert_eq!(snapshot(&board).save, DexSave::Failed);
        board.adjusted(&key, Some(settings()));
        assert_eq!(snapshot(&board).save, DexSave::Idle);

        // Refused for its charge: the same, and the button works again.
        board.saved(&key, DexSave::LowBattery, None);
        board.complete(&key, answered.clone(), 2.5);
        let refused = snapshot(&board);
        assert_eq!(refused.save, DexSave::LowBattery);
        let again = board.begin_save(&key.id, key.generation, refused.revision);
        assert_eq!(again, Some(key.clone()));
        board.saved(&key, DexSave::LowBattery, None);
        board.adjusted(&key, Some(settings()));
        assert_eq!(snapshot(&board).save, DexSave::Idle);

        board.saved(&key, DexSave::Unconfirmed, None);
        let doubt = snapshot(&board);
        assert_eq!(board.accepts(&key.id, key.generation, doubt.revision), None);
        let closed = Outcome {
            receiver: None,
            mouse: Err(Failure::Blocked),
        };
        assert!(!board.complete(&key, closed, 3.0));
        assert_eq!(snapshot(&board), doubt);
        let next = ReadKey {
            hid_generation: key.hid_generation + 1,
            ..key.clone()
        };
        board.observe(vec![(next, DexLink::Cable)]);
        assert_eq!(snapshot(&board).save, DexSave::Idle);
    }
}
