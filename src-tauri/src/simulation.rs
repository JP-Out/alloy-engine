use alloy_core::{
    Availability, CONTRACT_VERSION, Capability, CapabilityEvidence, CapabilityId, CapabilityOrigin,
    CapabilityValue, ConnectionState, DeviceId, DeviceModel, DeviceSnapshot, DeviceTransport,
    DiscoveryState, InventorySnapshot, InventorySource, Recognition, SimulationScenario,
    TransportAccess, ValueFreshness,
};

const ASTRO_ID: &str = "sim-astro-a50-01";
const VATA_ID: &str = "sim-vata-pro-01";
const DEX_ID: &str = "sim-superlight2-dex-01";

pub const IDENTITIES: &[&str] = &[ASTRO_ID, VATA_ID, DEX_ID];

pub fn model(id: &DeviceId) -> Option<DeviceModel> {
    match id.as_str() {
        ASTRO_ID => Some(DeviceModel::AstroA50Gen4PcXbox),
        VATA_ID => Some(DeviceModel::RedragonVataProAbnt2),
        DEX_ID => Some(DeviceModel::LogitechSuperlight2Dex),
        _ => None,
    }
}

pub fn snapshot(scenario: SimulationScenario) -> InventorySnapshot {
    use SimulationScenario::*;

    let devices = match scenario {
        Present => vec![
            astro(Availability::Available),
            redragon(true),
            dex(Availability::Available),
        ],
        Absent => vec![],
        Unavailable => vec![
            astro(Availability::TemporarilyUnavailable),
            redragon(false),
            dex(Availability::TemporarilyUnavailable),
        ],
        CommunicationFailure => vec![
            astro(Availability::CommunicationFailure),
            redragon(true),
            dex(Availability::CommunicationFailure),
        ],
        Failure => vec![],
    };

    InventorySnapshot {
        contract_version: CONTRACT_VERSION,
        source: InventorySource::Simulation,
        scenario: Some(scenario),
        discovery: match scenario {
            Failure => DiscoveryState::Failed,
            Absent => DiscoveryState::Empty,
            _ => DiscoveryState::Available,
        },
        revision: 1,
        devices,
    }
}

fn astro(availability: Availability) -> DeviceSnapshot {
    DeviceSnapshot {
        id: DeviceId::from_verified_key(ASTRO_ID).expect("chave conhecida da fixture"),
        model: DeviceModel::AstroA50Gen4PcXbox,
        display_name: "ASTRO A50 Wireless Gen 4 PC/Xbox".into(),
        connection: ConnectionState::Connected,
        headset: Some(ConnectionState::Connected),
        connecting: false,
        usb_blocked: false,
        battery_power: None,
        recognition: Recognition::Recognized,
        access: TransportAccess::Simulated,
        persistent_identity: true,
        transport: DeviceTransport::Wireless,
        generation: 1,
        hid_generation: Some(1),
        revision: 1,
        capabilities: vec![battery(availability, 76)],
    }
}

fn redragon(connected: bool) -> DeviceSnapshot {
    DeviceSnapshot {
        id: DeviceId::from_verified_key(VATA_ID).expect("chave conhecida da fixture"),
        model: DeviceModel::RedragonVataProAbnt2,
        display_name: "Redragon VATA PRO K580RGB-PRO ABNT2".into(),
        headset: None,
        connecting: false,
        usb_blocked: false,
        battery_power: None,
        connection: if connected {
            ConnectionState::Connected
        } else {
            ConnectionState::Disconnected
        },
        recognition: Recognition::Recognized,
        access: TransportAccess::Simulated,
        persistent_identity: true,
        transport: DeviceTransport::Usb,
        generation: 1,
        hid_generation: connected.then_some(1),
        revision: 1,
        capabilities: vec![Capability {
            id: CapabilityId::LightingEffect,
            origin: CapabilityOrigin::Hardware,
            evidence: CapabilityEvidence::Simulation,
            freshness: if connected {
                ValueFreshness::Current
            } else {
                ValueFreshness::Missing
            },
            availability: if connected {
                Availability::Available
            } else {
                Availability::Disconnected
            },
            can_read: connected,
            can_write: false,
            value: connected.then(|| CapabilityValue::LightingEffect("Spectrum".into())),
        }],
    }
}

fn dex(availability: Availability) -> DeviceSnapshot {
    let answers = availability == Availability::Available;
    DeviceSnapshot {
        id: DeviceId::from_verified_key(DEX_ID).expect("chave conhecida da fixture"),
        model: DeviceModel::LogitechSuperlight2Dex,
        display_name: "Logitech G PRO X SUPERLIGHT 2 DEX".into(),
        connection: ConnectionState::Connected,
        connecting: false,
        usb_blocked: false,
        headset: Some(if answers {
            ConnectionState::Connected
        } else {
            ConnectionState::Unknown
        }),
        battery_power: None,
        recognition: Recognition::Recognized,
        access: TransportAccess::Simulated,
        persistent_identity: true,
        transport: DeviceTransport::Wireless,
        generation: 1,
        hid_generation: Some(1),
        revision: 1,
        capabilities: vec![battery(availability, 82)],
    }
}

fn battery(availability: Availability, percent: u8) -> Capability {
    let available = availability == Availability::Available;
    Capability {
        id: CapabilityId::Battery,
        origin: CapabilityOrigin::Hardware,
        evidence: CapabilityEvidence::Simulation,
        availability,
        freshness: if available {
            ValueFreshness::Current
        } else {
            ValueFreshness::Missing
        },
        can_read: available,
        can_write: false,
        value: available.then_some(CapabilityValue::BatteryPercent(percent)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios_keep_identity_and_separate_disconnection_from_unavailability() {
        let present = snapshot(SimulationScenario::Present);
        let unavailable = snapshot(SimulationScenario::Unavailable);
        assert_eq!(present.devices[0].id, unavailable.devices[0].id);
        assert_eq!(present.devices[1].id, unavailable.devices[1].id);
        assert_eq!(
            unavailable.devices[0].connection,
            ConnectionState::Connected
        );
        assert_eq!(
            unavailable.devices[0].capabilities[0].availability,
            Availability::TemporarilyUnavailable
        );
        assert_eq!(
            unavailable.devices[1].connection,
            ConnectionState::Disconnected
        );
        assert!(
            unavailable
                .devices
                .iter()
                .flat_map(|d| &d.capabilities)
                .all(|c| c.value.is_none() && !c.can_read && !c.can_write)
        );
        let failure = snapshot(SimulationScenario::CommunicationFailure);
        assert_eq!(
            failure.devices[0].capabilities[0].availability,
            Availability::CommunicationFailure
        );
        assert_eq!(failure.devices[1].connection, ConnectionState::Connected);
        assert!(snapshot(SimulationScenario::Absent).devices.is_empty());
    }
    #[test]
    fn inventory_v3_serializes_the_mode_and_preserves_simulated_values_and_failures() {
        let wire = serde_json::to_value(snapshot(SimulationScenario::Present)).unwrap();
        assert_eq!(wire["contractVersion"], CONTRACT_VERSION);
        assert_eq!(wire["source"], "simulation");
        assert_eq!(wire["scenario"], "present");
        assert_eq!(wire["devices"][0]["transport"], "wireless");
        assert_eq!(wire["devices"][1]["transport"], "usb");
        assert_eq!(
            wire["devices"][0]["capabilities"][0]["value"]["kind"],
            "battery_percent"
        );
        assert_eq!(wire["devices"][1]["capabilities"][0]["canWrite"], false);
        let failure = snapshot(SimulationScenario::Failure);
        assert_eq!(failure.discovery, DiscoveryState::Failed);
        assert!(failure.devices.is_empty());
    }
}
