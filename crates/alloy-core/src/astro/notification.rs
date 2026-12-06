//! Session-side delivery policy. Persistent episode ownership belongs to the caller.

use std::time::{Duration, Instant};

use crate::{
    DeviceId, InventorySource,
    settings::{BatteryEpisode, BatteryPreference, GlobalSettings},
};

use super::{AstroBattery, HeadsetState};

const RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: u32,
    pub device: DeviceId,
    pub threshold: u8,
}

#[derive(Debug, Default)]
pub struct BatteryDelivery {
    episode: BatteryEpisode,
    in_flight: Option<Delivery>,
    retry_after: Option<Instant>,
    sequence: u32,
}

impl BatteryDelivery {
    pub fn with_episode(episode: BatteryEpisode) -> Self {
        Self {
            episode,
            ..Self::default()
        }
    }

    pub fn episode(&self) -> BatteryEpisode {
        self.episode
    }

    pub fn observe(&mut self, observation: BatteryObservation<'_>) -> Option<Delivery> {
        let BatteryObservation {
            source,
            persistent_device,
            authorized,
            settings,
            preference,
            headset,
            battery,
            now,
        } = observation;
        if source != InventorySource::System || !authorized {
            return None;
        }
        let device = persistent_device?;
        let threshold = preference.threshold(settings);
        if !self
            .episode
            .eligible(battery.notification_sample(headset), threshold)
            || self.in_flight.is_some()
            || self.retry_after.is_some_and(|next| now < next)
        {
            return None;
        }
        let threshold = threshold?;
        self.sequence = self.sequence.checked_add(1)?;
        let delivery = Delivery {
            id: self.sequence,
            device: device.clone(),
            threshold,
        };
        self.in_flight = Some(delivery.clone());
        Some(delivery)
    }

    /// A stale callback cannot accept another delivery. The caller persists the
    /// returned episode only after the desktop service confirms acceptance.
    pub fn resolve(
        &mut self,
        delivery: &Delivery,
        accepted: bool,
        now: Instant,
    ) -> Option<BatteryEpisode> {
        if self.in_flight.as_ref() != Some(delivery) {
            return None;
        }
        self.in_flight = None;
        if accepted {
            self.episode.accepted(delivery.threshold);
            self.retry_after = None;
            Some(self.episode)
        } else {
            self.retry_after = now.checked_add(RETRY_AFTER);
            None
        }
    }
}

pub struct BatteryObservation<'a> {
    pub source: InventorySource,
    pub persistent_device: Option<&'a DeviceId>,
    pub authorized: bool,
    pub settings: &'a GlobalSettings,
    pub preference: BatteryPreference,
    pub headset: HeadsetState,
    pub battery: AstroBattery,
    pub now: Instant,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ValueFreshness, astro::BatteryPower};

    #[test]
    fn delivery_requires_authority_and_survives_failure_and_reloads() {
        let current = Instant::now();
        let settings = GlobalSettings {
            alert_battery: true,
            ..GlobalSettings::default()
        };
        let suspended = GlobalSettings {
            alert_battery: false,
            ..settings.clone()
        };
        let id = DeviceId::from_verified_key("verified-fixture").unwrap();
        let mut guard = BatteryDelivery::default();
        let battery = AstroBattery {
            percent: 5,
            power: BatteryPower::Discharging,
            freshness: ValueFreshness::Current,
            observed_at_ms: 6000.0,
        };
        let observation =
            |settings, source, persistent_device, authorized, battery, now| BatteryObservation {
                source,
                persistent_device,
                authorized,
                settings,
                preference: BatteryPreference::Global,
                headset: HeadsetState::On,
                battery,
                now,
            };
        assert!(
            guard
                .observe(observation(
                    &settings,
                    InventorySource::Simulation,
                    Some(&id),
                    true,
                    battery,
                    current
                ))
                .is_none()
        );
        assert!(
            guard
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    None,
                    true,
                    battery,
                    current
                ))
                .is_none()
        );
        assert!(
            guard
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    Some(&id),
                    false,
                    battery,
                    current
                ))
                .is_none()
        );
        let first = guard
            .observe(observation(
                &settings,
                InventorySource::System,
                Some(&id),
                true,
                battery,
                current,
            ))
            .unwrap();
        assert!(
            guard
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    Some(&id),
                    true,
                    battery,
                    current
                ))
                .is_none()
        );
        assert!(guard.resolve(&first, false, current).is_none());
        assert!(
            guard
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    Some(&id),
                    true,
                    battery,
                    current
                ))
                .is_none()
        );
        let later = current + RETRY_AFTER;
        let second = guard
            .observe(observation(
                &settings,
                InventorySource::System,
                Some(&id),
                true,
                battery,
                later,
            ))
            .unwrap();
        assert!(guard.resolve(&first, true, later).is_none());
        let persisted = guard.resolve(&second, true, later).unwrap();
        let mut restored = BatteryDelivery::with_episode(persisted);
        assert!(
            restored
                .observe(observation(
                    &suspended,
                    InventorySource::System,
                    Some(&id),
                    true,
                    battery,
                    later
                ))
                .is_none()
        );
        assert!(
            restored
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    Some(&id),
                    true,
                    battery,
                    later
                ))
                .is_none()
        );
        let recovered = AstroBattery {
            percent: 25,
            ..battery
        };
        assert!(
            restored
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    Some(&id),
                    true,
                    recovered,
                    later
                ))
                .is_none()
        );
        assert!(
            restored
                .observe(observation(
                    &settings,
                    InventorySource::System,
                    Some(&id),
                    true,
                    battery,
                    later
                ))
                .is_some()
        );
    }
}
