pub mod audio;
pub mod live_balance;
pub mod notification;
pub mod protocol;
pub mod settings_save;
pub mod telemetry;
pub mod transport;

use crate::{AudioRole, Availability, DeviceId, InventorySource, ValueFreshness};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use ts_rs::TS;

pub const BATTERY_MAX_AGE: Duration = Duration::from_secs(60);

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AstroActivity {
    #[default]
    Hidden,
    Home,
    Equalizer {
        id: DeviceId,
        generation: u32,
    },
    Device {
        id: DeviceId,
        generation: u32,
        controls: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AstroMeterFrame {
    Waiting,
    Level { dbfs: f64, clipped: bool },
    Stopped,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum HeadsetState {
    On,
    Docked,
    Off,
    Unknown,
}

impl HeadsetState {
    pub fn permits_battery(self) -> bool {
        matches!(self, Self::On | Self::Docked)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BatteryPower {
    Charging,
    Discharging,
    Docked,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AstroBattery {
    pub percent: u8,
    pub power: BatteryPower,
    pub freshness: ValueFreshness,
    pub observed_at_ms: f64,
}

/// Monotonic receipt time controls expiration. The wall clock is for display only.
#[derive(Debug, Clone, Copy)]
pub struct BatteryReading {
    percent: u8,
    charging: bool,
    generation: u32,
    received: Instant,
    observed_at_ms: f64,
    continuous: bool,
}

impl BatteryReading {
    pub fn new(
        percent: u8,
        charging: bool,
        generation: u32,
        received: Instant,
        observed_at_ms: f64,
    ) -> Option<Self> {
        (percent <= 100 && observed_at_ms.is_finite() && observed_at_ms >= 0.0).then_some(Self {
            percent,
            charging,
            generation,
            received,
            observed_at_ms,
            continuous: true,
        })
    }

    pub fn invalidate(&mut self) {
        self.continuous = false;
    }

    pub fn expires_at(self) -> Option<Instant> {
        self.continuous
            .then(|| {
                self.received
                    .checked_add(BATTERY_MAX_AGE + Duration::from_nanos(1))
            })
            .flatten()
    }

    pub fn classify(
        self,
        current_generation: Option<u32>,
        headset: HeadsetState,
        now: Instant,
    ) -> AstroBattery {
        let current = self.continuous
            && current_generation == Some(self.generation)
            && headset.permits_battery()
            && now
                .checked_duration_since(self.received)
                .is_some_and(|age| age <= BATTERY_MAX_AGE);
        let power = match (current, headset, self.charging) {
            (true, HeadsetState::On, false) => BatteryPower::Discharging,
            (true, HeadsetState::Docked, true) => BatteryPower::Charging,
            (true, HeadsetState::Docked, false) => BatteryPower::Docked,
            // A charging flag without docking confirmation is inconclusive.
            _ => BatteryPower::Unknown,
        };
        AstroBattery {
            percent: self.percent,
            power,
            freshness: if current {
                ValueFreshness::Current
            } else {
                ValueFreshness::Stale
            },
            observed_at_ms: self.observed_at_ms,
        }
    }
}

impl AstroBattery {
    pub fn notification_sample(self, headset: HeadsetState) -> crate::settings::BatterySample {
        crate::settings::BatterySample {
            recent: self.freshness == ValueFreshness::Current,
            connected: headset.permits_battery(),
            charging: match self.power {
                BatteryPower::Charging => Some(true),
                BatteryPower::Discharging => Some(false),
                BatteryPower::Docked | BatteryPower::Unknown => None,
            },
            percent: Some(self.percent),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NoiseGate {
    Streaming,
    Night,
    Home,
    Tournament,
}

impl NoiseGate {
    pub fn from_wire(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::Streaming,
            1 => Self::Night,
            2 => Self::Home,
            3 => Self::Tournament,
            _ => return None,
        })
    }

    pub(crate) fn wire(self) -> u8 {
        match self {
            Self::Streaming => 0,
            Self::Night => 1,
            Self::Home => 2,
            Self::Tournament => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NativePercent {
    pub active: u8,
    pub saved: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NativeNoiseGate {
    pub active: NoiseGate,
    pub saved: NoiseGate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareReading {
    pub version: String,
    pub freshness: ValueFreshness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AstroAccess {
    pub availability: Availability,
    pub can_write: bool,
}

impl AstroAccess {
    pub const fn unavailable(availability: Availability) -> Self {
        Self {
            availability,
            can_write: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AstroAudioRoute {
    pub role: AudioRole,
    // Opaque within the observer. Independent of USB/HID revisions.
    pub instance: u32,
    pub revision: u32,
    pub channels: Option<Vec<f64>>,
    pub reference_percent: Option<f64>,
    pub muted: Option<bool>,
    pub access: AstroAccess,
    pub mute_access: AstroAccess,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AstroSnapshot {
    pub contract_version: u16,
    pub source: InventorySource,
    pub id: DeviceId,
    pub generation: u32,
    pub hid_generation: Option<u32>,
    pub revision: u32,
    pub confirmed_operation_id: Option<u32>,
    pub headset: HeadsetState,
    /// REF-064: the base was just connected and the first reading waits for it.
    pub connecting: bool,
    pub usb_port: Option<String>,
    /// ID USB (`vvvv:pppp`) com que o catálogo reconheceu a unidade conectada;
    /// `None` sem sessão física, como a porta (REF-044).
    pub usb_id: Option<String>,
    pub base_firmware: Option<FirmwareReading>,
    pub headset_firmware: Option<FirmwareReading>,
    pub battery: Option<AstroBattery>,
    pub hid_access: AstroAccess,
    pub sidetone: Option<NativePercent>,
    pub noise_gate: Option<NativeNoiseGate>,
    pub alerts: Option<NativePercent>,
    pub routes: Vec<AstroAudioRoute>,
    /// What is heard: the balance of the computer added to the one of the headset.
    pub balance: Option<i16>,
    /// REF-088: position set by the buttons of the headset, when it is read.
    pub headset_balance: Option<i16>,
    pub balance_reset_external: bool,
    pub audio_availability: Availability,
    pub meter_available: bool,
    /// REF-047: the headset output that is the system default output, when
    /// observed; `None` when it is another output or unknown.
    pub default_playback: Option<AudioRole>,
    pub sidetone_access: AstroAccess,
    pub noise_gate_access: AstroAccess,
    pub alerts_access: AstroAccess,
    /// The release grants the native writes, but the base and current headset
    /// firmware read on this instance are not the validated pair (Stable, D7).
    pub firmware_unvalidated: bool,
    /// REF-058: headset settings not saved yet, or how their save ended.
    pub settings_save: Option<settings_save::SettingsSave>,
    pub physical_safety: crate::safety::PhysicalSafety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AstroIntent {
    RouteGain {
        role: AudioRole,
        instance: u32,
        revision: u32,
        percent: u8,
    },
    MicMute {
        instance: u32,
        revision: u32,
        muted: bool,
    },
    Balance {
        game_instance: u32,
        chat_instance: u32,
        position: i16,
    },
    Sidetone {
        percent: u8,
    },
    NoiseGate {
        preset: NoiseGate,
    },
    Alerts {
        percent: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AstroOperation {
    pub contract_version: u16,
    pub id: DeviceId,
    pub generation: u32,
    pub hid_generation: Option<u32>,
    pub revision: u32,
    pub operation_id: u32,
    pub intent: AstroIntent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AstroOutcome {
    Confirmed,
    Rejected,
    Conflict,
    Partial,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AstroResult {
    pub operation_id: u32,
    pub outcome: AstroOutcome,
    pub snapshot: Option<AstroSnapshot>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_battery_is_never_current_when_off_disconnected_or_expired() {
        let now = Instant::now();
        let sample = BatteryReading::new(99, false, 3, now, 9000.0).unwrap();
        assert_eq!(
            sample.classify(Some(3), HeadsetState::On, now).power,
            BatteryPower::Discharging
        );
        for (generation, headset, time) in [
            (Some(3), HeadsetState::Off, now),
            (Some(3), HeadsetState::Unknown, now),
            (None, HeadsetState::On, now),
            (Some(4), HeadsetState::Docked, now),
            (Some(3), HeadsetState::On, now + Duration::from_secs(61)),
        ] {
            let state = sample.classify(generation, headset, time);
            assert_eq!(state.percent, 99);
            assert_eq!(state.freshness, ValueFreshness::Stale);
            assert!(!state.notification_sample(headset).recent);
        }
        assert_eq!(
            sample
                .classify(Some(3), HeadsetState::On, now + BATTERY_MAX_AGE)
                .freshness,
            ValueFreshness::Current
        );
        assert!(BatteryReading::new(101, false, 3, now, 9000.0).is_none());
    }

    #[test]
    fn contradictory_power_cannot_qualify_for_a_notification() {
        let now = Instant::now();
        let sample = BatteryReading::new(5, true, 3, now, 9000.0).unwrap();
        let mut episode = crate::settings::BatteryEpisode::default();
        for (headset, power) in [
            (HeadsetState::On, BatteryPower::Unknown),
            (HeadsetState::Docked, BatteryPower::Charging),
        ] {
            let battery = sample.classify(Some(3), headset, now);
            assert_eq!(battery.power, power);
            assert!(!episode.eligible(battery.notification_sample(headset), Some(20)));
        }
    }
}

pub mod equalizer;
