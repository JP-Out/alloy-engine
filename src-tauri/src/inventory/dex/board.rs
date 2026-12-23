//! What is known about the real Logitech DEX. It is only read: no adjustment
//! or save reaches it, and the last values are not kept when it stops answering.

use alloy_core::{
    Availability, CapabilityId, CapabilityValue, ConnectionState, DeviceId, DeviceModel,
    DeviceSnapshot, DeviceTransport, InventorySource, ValueFreshness,
    astro::AstroBattery,
    dex::{
        DPI, DexLink, DexSave, DexSnapshot, LODS,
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
pub struct Board(Vec<Unit>);

impl Board {
    /// The units of the last scan. A new connection starts without a reading.
    /// Whether any unit came or went.
    pub fn observe(&mut self, units: Vec<(ReadKey, DexLink)>) -> bool {
        if units
            .iter()
            .map(|(key, _)| key)
            .eq(self.0.iter().map(|unit| &unit.key))
        {
            return false;
        }
        let mut known = std::mem::take(&mut self.0);
        self.0 = units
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
                    revision,
                }
            })
            .collect();
        true
    }

    /// Whether something changed. A reading of an older connection is dropped.
    pub fn complete(&mut self, key: &ReadKey, outcome: Outcome, now_ms: f64) -> bool {
        let Some(unit) = self.0.iter_mut().find(|unit| unit.key == *key) else {
            return false;
        };
        let mouse = outcome.mouse.ok();
        // Without an answer now, the version read on this connection stays.
        let receiver = outcome.receiver.or_else(|| unit.receiver.clone());
        if (&mouse, &receiver) == (&unit.mouse, &unit.receiver) {
            return false;
        }
        (unit.mouse, unit.receiver) = (mouse, receiver);
        unit.read_at_ms = now_ms;
        unit.revision += 1;
        true
    }

    pub fn snapshot(&self, id: &DeviceId, generation: u32) -> Option<DexSnapshot> {
        let unit = self
            .0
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
            save: DexSave::Idle,
            adjustable: false,
            change_failed: false,
        })
    }

    /// Battery of the unit, for the desktop notifications.
    pub fn battery(&self, device: &DeviceSnapshot) -> Option<AstroBattery> {
        self.unit(device)?.battery()
    }

    fn unit(&self, device: &DeviceSnapshot) -> Option<&Unit> {
        self.0.iter().find(|unit| {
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
}
