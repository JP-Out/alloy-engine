pub mod astro;
pub mod dex;
pub mod inventory;
pub mod keyboard;
pub mod notification;
pub mod operations;
pub mod safety;
pub mod settings;
pub mod update;
pub mod vata;
pub mod window;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceId(String);

impl DeviceId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn from_verified_key(key: &str) -> Option<Self> {
        let valid = (1..=96).contains(&key.len())
            && key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');

        valid.then(|| Self(key.to_owned()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceModel {
    AstroA50Gen4PcXbox,
    RedragonVataProAbnt2,
    LogitechSuperlight2Dex,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Connected,
    Disconnected,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceTransport {
    Wireless,
    Usb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityOrigin {
    Hardware,
    System,
    Alloy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityId {
    Battery,
    LightingEffect,
    GamePlayback,
    ChatPlayback,
    Microphone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Available,
    TemporarilyUnavailable,
    Disconnected,
    Unknown,
    CommunicationFailure,
    NotSupported,
    NotImplemented,
    PermissionDenied,
    InconclusiveIdentity,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CapabilityValue {
    BatteryPercent(u8),
    LightingEffect(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: CapabilityId,
    pub origin: CapabilityOrigin,
    pub evidence: CapabilityEvidence,
    pub freshness: ValueFreshness,
    pub availability: Availability,
    pub can_read: bool,
    pub can_write: bool,
    pub value: Option<CapabilityValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSnapshot {
    pub id: DeviceId,
    pub model: DeviceModel,
    pub display_name: String,
    pub connection: ConnectionState,
    pub headset: Option<ConnectionState>,
    /// REF-064: the A50 base was just connected and the first reading waits for it.
    pub connecting: bool,
    /// REF-068: a failed exchange closed this USB connection. Only reconnecting the
    /// base releases it.
    pub usb_blocked: bool,
    pub battery_power: Option<astro::BatteryPower>,
    pub recognition: Recognition,
    pub access: TransportAccess,
    pub persistent_identity: bool,
    pub transport: DeviceTransport,
    pub generation: u32,
    pub hid_generation: Option<u32>,
    pub revision: u32,
    pub capabilities: Vec<Capability>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SimulationScenario {
    Present,
    Absent,
    Unavailable,
    CommunicationFailure,
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InventorySource {
    Simulation,
    System,
}

pub const CONTRACT_VERSION: u16 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InventorySnapshot {
    pub contract_version: u16,
    pub source: InventorySource,
    pub scenario: Option<SimulationScenario>,
    pub discovery: DiscoveryState,
    pub revision: u32,
    pub devices: Vec<DeviceSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryState {
    Initializing,
    Searching,
    Available,
    Empty,
    Degraded,
    Failed,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Recognition {
    Recognized,
    Inconclusive,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TransportAccess {
    Unknown,
    PermittedByMetadata,
    PermissionDenied,
    Missing,
    Simulated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityEvidence {
    Bench,
    Platform,
    Simulation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ValueFreshness {
    Missing,
    Current,
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    Unknown,
    Available,
    Unavailable,
    PermissionDenied,
    NotImplemented,
    Simulated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AudioRole {
    GamePlayback,
    ChatPlayback,
    Microphone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AudioEndpoint {
    pub id: DeviceId,
    pub generation: u32,
    pub role: AudioRole,
    pub active_route_observed: bool,
    pub route_availability: ServiceStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionServices {
    pub contract_version: u16,
    pub pipewire: ServiceStatus,
    pub wireplumber: ServiceStatus,
    pub notifications: ServiceStatus,
    pub tray: ServiceStatus,
    pub appearance: ServiceStatus,
    pub autostart: ServiceStatus,
    pub graphical_session: ServiceStatus,
    pub audio_endpoints: Vec<AudioEndpoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidValue,
    StaleRevision,
    StorageFailure,
    IncompatibleSchema,
    /// The preferences database was written by a newer version and was kept intact.
    NewerDatabase,
    /// The copy required before a migration failed, so the migration was refused.
    BackupFailure,
    SimulationFailure,
    PlatformUnavailable,
    FileFailure,
    /// The autostart entry of the session could not be written or removed.
    AutostartFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: ErrorCode,
    pub retryable: bool,
}

impl From<ErrorCode> for CommandError {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            retryable: matches!(
                code,
                ErrorCode::StaleRevision
                    | ErrorCode::StorageFailure
                    | ErrorCode::SimulationFailure
                    | ErrorCode::AutostartFailure
            ),
        }
    }
}

pub fn decode_request<T: serde::de::DeserializeOwned>(
    value: serde_json::Value,
) -> Result<T, CommandError> {
    serde_json::from_value(value).map_err(|_| ErrorCode::InvalidValue.into())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ThemePreference {
    pub theme: Theme,
    pub revision: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeUpdate {
    pub theme: Theme,
    pub expected_revision: u32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum HomeView {
    #[default]
    Grid,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HomeViewPreference {
    pub view: HomeView,
    pub revision: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HomeViewUpdate {
    pub view: HomeView,
    pub expected_revision: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn verified_keys_are_opaque_printable_identifiers() {
        let id = DeviceId::from_verified_key("sim-astro-a50-01").unwrap();
        assert_eq!(serde_json::to_value(id).unwrap(), "sim-astro-a50-01");
        assert!(DeviceId::from_verified_key("/dev/hidraw3").is_none());
        assert!(DeviceId::from_verified_key("").is_none());
    }

    #[test]
    fn preference_uses_stable_json_and_validates_input() {
        let update = ThemeUpdate {
            theme: Theme::Light,
            expected_revision: 7,
        };
        let json = json!({ "theme": "light", "expectedRevision": 7 });
        assert_eq!(serde_json::to_value(update).unwrap(), json);
        assert_eq!(decode_request::<ThemeUpdate>(json), Ok(update));

        for invalid in [
            json!({ "theme": "blue", "expectedRevision": 7 }),
            json!({ "theme": "dark", "expectedRevision": -1 }),
            json!({ "theme": "dark", "expectedRevision": 4_294_967_296_u64 }),
            json!({ "theme": "dark", "expectedRevision": 7, "ignored": true }),
        ] {
            assert_eq!(
                decode_request::<ThemeUpdate>(invalid),
                Err(ErrorCode::InvalidValue.into())
            );
        }
    }

    #[test]
    fn home_view_update_has_a_narrow_wire_format() {
        let update = HomeViewUpdate {
            view: HomeView::List,
            expected_revision: 4,
        };
        let payload = json!({"view": "list", "expectedRevision": 4});
        assert_eq!(serde_json::to_value(update).unwrap(), payload);
        assert_eq!(decode_request::<HomeViewUpdate>(payload), Ok(update));
        for invalid in [
            json!({"view": "gallery", "expectedRevision": 4}),
            json!({"view": "grid", "expectedRevision": -1}),
            json!({"view": "grid", "expectedRevision": 4, "theme": "dark"}),
        ] {
            assert_eq!(
                decode_request::<HomeViewUpdate>(invalid),
                Err(ErrorCode::InvalidValue.into())
            );
        }
    }

    #[test]
    fn snapshot_preserves_an_explicitly_missing_value() {
        let capability = Capability {
            id: CapabilityId::Battery,
            origin: CapabilityOrigin::Hardware,
            evidence: CapabilityEvidence::Bench,
            freshness: ValueFreshness::Missing,
            availability: Availability::TemporarilyUnavailable,
            can_read: false,
            can_write: false,
            value: None,
        };
        let serialized = serde_json::to_value(capability).unwrap();
        assert_eq!(serialized["value"], serde_json::Value::Null);
        assert_eq!(serialized["availability"], "temporarily_unavailable");
        assert_eq!(serialized["canWrite"], false);
        assert_eq!(
            serde_json::to_value(CommandError::from(ErrorCode::IncompatibleSchema)).unwrap(),
            json!({ "code": "incompatible_schema", "retryable": false }),
        );
    }
}
