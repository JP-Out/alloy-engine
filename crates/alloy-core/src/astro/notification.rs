//! Session-side delivery policy. Persistent episode ownership belongs to the caller.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use crate::{
    InventorySource,
    settings::{BatteryEpisode, BatteryPreference, GlobalSettings, PreferenceOwner},
};

use super::{AstroBattery, HeadsetState};

const RETRY_AFTER: Duration = Duration::from_secs(60);
static DELIVERY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn next_revision() -> Option<u64> {
    DELIVERY_SEQUENCE
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .ok()
        .map(|previous| previous + 1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: u64,
    /// The unit with a persistent identity or, without one, its model.
    pub owner: PreferenceOwner,
    pub threshold: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpisodeCheckpoint {
    pub revision: u64,
    pub episode: BatteryEpisode,
}

#[derive(Debug, Default)]
pub struct BatteryDelivery {
    episode: BatteryEpisode,
    owner: Option<PreferenceOwner>,
    in_flight: Option<Delivery>,
    retry_after: Option<Instant>,
    checkpoint: Option<EpisodeCheckpoint>,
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

    pub fn checkpoint(&self) -> Option<EpisodeCheckpoint> {
        self.checkpoint
    }

    pub fn saved(&mut self, checkpoint: EpisodeCheckpoint) {
        if self.checkpoint == Some(checkpoint) {
            self.checkpoint = None;
        }
    }

    fn mark_checkpoint(&mut self) {
        if let Some(revision) = next_revision() {
            self.checkpoint = Some(EpisodeCheckpoint {
                revision,
                episode: self.episode,
            });
        }
    }

    pub fn observe(&mut self, observation: BatteryObservation<'_>) -> Option<Delivery> {
        let BatteryObservation {
            source,
            owner,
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
        let owner = owner?;
        if self.owner.as_ref().is_some_and(|known| known != owner) {
            return None;
        }
        self.owner.get_or_insert_with(|| owner.clone());
        let threshold = preference.threshold(settings);
        let sample = battery.notification_sample(headset);
        if self.in_flight.as_ref().is_some_and(|delivery| {
            sample.recent
                && sample.connected
                && (sample.charging == Some(true)
                    || (sample.charging == Some(false)
                        && sample.percent.is_some_and(|percent| {
                            percent <= 100 && percent >= delivery.threshold.saturating_add(5)
                        })))
        }) {
            self.in_flight = None;
        }
        let before = self.episode;
        let eligible = self.episode.eligible(sample, threshold);
        if self.episode != before {
            self.mark_checkpoint();
        }
        if !eligible || self.in_flight.is_some() || self.retry_after.is_some_and(|next| now < next)
        {
            return None;
        }
        let threshold = threshold?;
        let delivery = Delivery {
            id: next_revision()?,
            owner: owner.clone(),
            threshold,
        };
        self.in_flight = Some(delivery.clone());
        Some(delivery)
    }

    /// A stale callback cannot accept another delivery. A checkpoint becomes
    /// pending on delivery acceptance or recovery, until the store confirms it.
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
            self.mark_checkpoint();
            Some(self.episode)
        } else {
            self.retry_after = now.checked_add(RETRY_AFTER);
            None
        }
    }
}

pub struct BatteryObservation<'a> {
    pub source: InventorySource,
    /// Key of the episode. `None` without a recognized model: no alert.
    pub owner: Option<&'a PreferenceOwner>,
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
    use crate::{DeviceModel, ValueFreshness, astro::BatteryPower};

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
        // A real unit without a unique identifier is deduplicated by its model.
        let id = PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox);
        let mut guard = BatteryDelivery::default();
        let battery = AstroBattery {
            percent: 5,
            power: BatteryPower::Discharging,
            freshness: ValueFreshness::Current,
            observed_at_ms: 6000.0,
        };
        let observation = |settings, source, owner, authorized, battery, now| BatteryObservation {
            source,
            owner,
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
        let accepted = guard.checkpoint().unwrap();
        assert_eq!(accepted.episode, persisted);
        guard.saved(accepted);
        assert!(guard.checkpoint().is_none());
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
        let rearmed = restored.checkpoint().unwrap();
        assert_ne!(rearmed.revision, accepted.revision);
        restored.saved(accepted);
        assert_eq!(restored.checkpoint(), Some(rearmed));
        let serialized = serde_json::to_vec(&rearmed.episode).unwrap();
        let mut restarted =
            BatteryDelivery::with_episode(serde_json::from_slice(&serialized).unwrap());
        let next = restarted
            .observe(observation(
                &settings,
                InventorySource::System,
                Some(&id),
                true,
                battery,
                later,
            ))
            .unwrap();
        assert!(restarted.resolve(&second, true, later).is_none());
        assert!(restarted.resolve(&next, true, later).is_some());
    }
}
