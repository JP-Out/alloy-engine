//! Session-side delivery policy. Persistent episode ownership belongs to the caller.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use crate::{
    InventorySource,
    settings::{BatteryEpisode, BatteryPreference, BatterySample, GlobalSettings, PreferenceOwner},
};

use super::{AstroBattery, HeadsetState};

const RETRY_AFTER: Duration = Duration::from_secs(60);
/// The charge a device reports can swing by tens of points within minutes, so
/// one reading neither announces a low battery nor ends its episode.
pub const CONFIRM_AFTER: Duration = Duration::from_secs(5 * 60);
pub const CONFIRM_READINGS: u8 = 3;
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

/// Readings on one side of a limit, waiting to be believed.
#[derive(Debug)]
struct Run {
    limit: u8,
    since: Instant,
    readings: u8,
    /// The last reading was on the other side.
    interrupted: bool,
}

impl Run {
    /// Counts one more reading and tells whether the side is confirmed.
    fn extend(run: &mut Option<Self>, limit: u8, now: Instant) -> bool {
        let run = match run {
            Some(run) if run.limit == limit => run,
            _ => run.insert(Self {
                limit,
                since: now,
                readings: 0,
                interrupted: false,
            }),
        };
        run.interrupted = false;
        run.readings = run.readings.saturating_add(1);
        run.readings >= CONFIRM_READINGS
            && now.saturating_duration_since(run.since) >= CONFIRM_AFTER
    }

    /// One reading on the other side is forgiven, two in a row are not: a
    /// charge that is really low must not wait forever for a steady reading.
    fn interrupt(run: &mut Option<Self>) {
        if let Some(known) = run {
            if known.interrupted {
                *run = None;
            } else {
                known.interrupted = true;
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct BatteryDelivery {
    episode: BatteryEpisode,
    owner: Option<PreferenceOwner>,
    in_flight: Option<Delivery>,
    retry_after: Option<Instant>,
    checkpoint: Option<EpisodeCheckpoint>,
    low: Option<Run>,
    recovery: Option<Run>,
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
        if !self.believes(sample, threshold, now) {
            return None;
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

    /// Whether the episode may judge this sample. A reported charge counts at
    /// once; a percentage only after `CONFIRM_READINGS` over `CONFIRM_AFTER`.
    /// Silence neither counts nor starts over: a mouse sleeps between uses.
    fn believes(&mut self, sample: BatterySample, threshold: Option<u8>, now: Instant) -> bool {
        if !sample.recent || !sample.connected {
            return false;
        }
        let percent = match (sample.charging, sample.percent) {
            (Some(true), _) => {
                self.low = None;
                self.recovery = None;
                return true;
            }
            (Some(false), Some(percent)) if percent <= 100 => percent,
            _ => return false,
        };
        // Strict, so that a swinging charge does not repeat the notice.
        let recovered = if self.episode.recovers(percent) {
            Run::extend(&mut self.recovery, 0, now)
        } else {
            self.recovery = None;
            false
        };
        let low = match threshold {
            Some(limit) if percent <= limit => Run::extend(&mut self.low, limit, now),
            Some(_) => {
                Run::interrupt(&mut self.low);
                false
            }
            None => {
                self.low = None;
                false
            }
        };
        // Below the raised limit and above the old one, both can be true.
        recovered || (low && !self.episode.recovers(percent))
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
        let start = Instant::now();
        let current = start + CONFIRM_AFTER;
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
        for _ in 1..CONFIRM_READINGS {
            assert!(
                guard
                    .observe(observation(
                        &settings,
                        InventorySource::System,
                        Some(&id),
                        true,
                        battery,
                        start
                    ))
                    .is_none()
            );
        }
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
        for minutes in [0, 3, 6] {
            assert!(restored.checkpoint().is_none());
            assert!(
                restored
                    .observe(observation(
                        &settings,
                        InventorySource::System,
                        Some(&id),
                        true,
                        recovered,
                        later + Duration::from_secs(minutes * 60)
                    ))
                    .is_none()
            );
        }
        let rearmed = restored.checkpoint().unwrap();
        assert_ne!(rearmed.revision, accepted.revision);
        restored.saved(accepted);
        assert_eq!(restored.checkpoint(), Some(rearmed));
        let serialized = serde_json::to_vec(&rearmed.episode).unwrap();
        let mut restarted =
            BatteryDelivery::with_episode(serde_json::from_slice(&serialized).unwrap());
        for minutes in [0, 3] {
            assert!(
                restarted
                    .observe(observation(
                        &settings,
                        InventorySource::System,
                        Some(&id),
                        true,
                        battery,
                        later + Duration::from_secs(minutes * 60)
                    ))
                    .is_none()
            );
        }
        let later = later + Duration::from_secs(6 * 60);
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

    /// Feeds one reading per step and returns the steps that announced.
    fn announced(guard: &mut BatteryDelivery, step: Duration, readings: &[u8]) -> Vec<usize> {
        let settings = GlobalSettings {
            alert_battery: true,
            battery_threshold: 50,
            ..GlobalSettings::default()
        };
        let owner = PreferenceOwner::Model(DeviceModel::LogitechSuperlight2Dex);
        let start = Instant::now();
        let mut steps = Vec::new();
        for (index, percent) in readings.iter().enumerate() {
            let now = start + step * index as u32;
            let delivery = guard.observe(BatteryObservation {
                source: InventorySource::System,
                owner: Some(&owner),
                authorized: true,
                settings: &settings,
                preference: BatteryPreference::Global,
                headset: HeadsetState::On,
                battery: AstroBattery {
                    percent: *percent,
                    power: BatteryPower::Discharging,
                    freshness: ValueFreshness::Current,
                    observed_at_ms: 0.0,
                },
                now,
            });
            if let Some(delivery) = delivery {
                guard.resolve(&delivery, true, now);
                steps.push(index);
            }
        }
        steps
    }

    const EVERY_30_S: Duration = Duration::from_secs(30);
    const EVERY_5_MIN: Duration = Duration::from_secs(300);

    #[test]
    fn a_charge_that_swings_is_not_a_low_battery() {
        // Measured on the DEX, 26/12/2026: 65%, 50% and 36% in 2 min 30 s.
        let swing = [65, 65, 65, 50, 50, 36, 36, 65, 65, 65, 65, 65, 65, 65];
        let mut guard = BatteryDelivery::default();
        assert!(announced(&mut guard, EVERY_30_S, &swing).is_empty());
        // Many readings in a short time and few in a long one are not enough.
        let mut guard = BatteryDelivery::default();
        assert!(announced(&mut guard, EVERY_30_S, &[36; 10]).is_empty());
        let mut guard = BatteryDelivery::default();
        assert!(announced(&mut guard, EVERY_5_MIN, &[36, 36, 65, 65, 36, 36]).is_empty());
    }

    #[test]
    fn a_battery_that_is_really_low_is_announced_once() {
        // The A50 answers every 45 s and the mouse in the background every 5 min.
        for (step, expected) in [
            (EVERY_30_S, 10),
            (Duration::from_secs(45), 7),
            (EVERY_5_MIN, 2),
        ] {
            let mut guard = BatteryDelivery::default();
            assert_eq!(announced(&mut guard, step, &[15; 40]), [expected]);
        }
        // Isolated high readings delay nothing, whatever their number.
        let mut guard = BatteryDelivery::default();
        let noisy: Vec<u8> = (0..60)
            .map(|step| if step % 2 == 0 { 15 } else { 60 })
            .collect();
        assert_eq!(announced(&mut guard, EVERY_30_S, &noisy), [10]);
    }

    #[test]
    fn only_a_steady_rise_ends_an_announced_episode() {
        let mut guard = BatteryDelivery::default();
        assert_eq!(announced(&mut guard, EVERY_5_MIN, &[15; 3]), [2]);
        assert!(announced(&mut guard, EVERY_5_MIN, &[60, 60, 15, 60, 15, 15, 15]).is_empty());
        // Charged with the Alloy closed, and low again much later.
        assert_eq!(
            announced(&mut guard, EVERY_5_MIN, &[90, 90, 90, 40, 40, 40]),
            [5]
        );
    }
}
