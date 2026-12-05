use alloy_core::{
    Availability, CONTRACT_VERSION, Capability, CapabilityId, CapabilityOrigin, CapabilityValue,
    CommandError, ConnectionState, DeviceId, DeviceModel, DeviceSnapshot, DeviceTransport,
    ErrorCode, InventorySnapshot, InventorySource, SimulationScenario,
};

const ASTRO_ID: &str = "sim-astro-a50-01";
const VATA_ID: &str = "sim-vata-pro-01";

pub fn known_device(id: &DeviceId) -> bool {
    [ASTRO_ID, VATA_ID].contains(&id.as_str())
}

pub fn supports_preferences(id: &DeviceId, battery: bool, keyboard: bool) -> bool {
    (!battery || id.as_str() == ASTRO_ID) && (!keyboard || id.as_str() == VATA_ID)
}

pub fn allows_page(id: &DeviceId, view: alloy_core::settings::DevicePage) -> bool {
    use alloy_core::settings::DevicePage::*;
    matches!(
        (id.as_str(), view),
        (ASTRO_ID, Controls | Settings) | (VATA_ID, Lighting | Settings)
    )
}

pub fn snapshot(scenario: SimulationScenario) -> Result<InventorySnapshot, CommandError> {
    use SimulationScenario::*;

    let devices = match scenario {
        Present => vec![astro(Availability::Available), redragon(true)],
        Absent => vec![],
        Unavailable => vec![astro(Availability::TemporarilyUnavailable), redragon(false)],
        CommunicationFailure => vec![astro(Availability::CommunicationFailure), redragon(true)],
        Failure => return Err(ErrorCode::SimulationFailure.into()),
    };

    Ok(InventorySnapshot {
        contract_version: CONTRACT_VERSION,
        source: InventorySource::Simulation,
        scenario,
        revision: 1,
        devices,
    })
}

fn astro(availability: Availability) -> DeviceSnapshot {
    let telemetry_available = availability == Availability::Available;
    DeviceSnapshot {
        id: DeviceId::from_verified_key(ASTRO_ID).expect("chave conhecida da fixture"),
        model: DeviceModel::AstroA50Gen4PcXbox,
        display_name: "ASTRO A50 Wireless Gen 4 PC/Xbox".into(),
        connection: ConnectionState::Connected,
        transport: DeviceTransport::Wireless,
        generation: 1,
        revision: 1,
        capabilities: vec![Capability {
            id: CapabilityId::Battery,
            origin: CapabilityOrigin::Hardware,
            availability,
            can_read: telemetry_available,
            can_write: false,
            value: telemetry_available.then_some(CapabilityValue::BatteryPercent(76)),
        }],
    }
}

fn redragon(connected: bool) -> DeviceSnapshot {
    DeviceSnapshot {
        id: DeviceId::from_verified_key(VATA_ID).expect("chave conhecida da fixture"),
        model: DeviceModel::RedragonVataProAbnt2,
        display_name: "Redragon VATA PRO K580RGB-PRO ABNT2".into(),
        connection: if connected {
            ConnectionState::Connected
        } else {
            ConnectionState::Disconnected
        },
        transport: DeviceTransport::Usb,
        generation: 1,
        revision: 1,
        capabilities: vec![Capability {
            id: CapabilityId::LightingEffect,
            origin: CapabilityOrigin::Hardware,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios_keep_identity_and_separate_disconnection_from_unavailability() {
        let present = snapshot(SimulationScenario::Present).unwrap();
        let unavailable = snapshot(SimulationScenario::Unavailable).unwrap();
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
        let failure = snapshot(SimulationScenario::CommunicationFailure).unwrap();
        assert_eq!(
            failure.devices[0].capabilities[0].availability,
            Availability::CommunicationFailure
        );
        assert_eq!(failure.devices[1].connection, ConnectionState::Connected);
        assert!(
            snapshot(SimulationScenario::Absent)
                .unwrap()
                .devices
                .is_empty()
        );
    }
}
