use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::{
    Availability, CONTRACT_VERSION, Capability, CapabilityEvidence, CapabilityId, CapabilityOrigin,
    ConnectionState, DeviceId, DeviceModel, DeviceSnapshot, DeviceTransport, DiscoveryState,
    InventorySnapshot, InventorySource, Recognition, TransportAccess, ValueFreshness,
    settings::DevicePage,
};

impl DeviceModel {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::AstroA50Gen4PcXbox => "ASTRO A50 Wireless Gen 4 PC/Xbox",
            Self::RedragonVataProAbnt2 => "Redragon VATA PRO K580RGB-PRO ABNT2",
            Self::Unknown => "Dispositivo USB",
        }
    }

    pub fn allows_page(self, page: DevicePage) -> bool {
        use DevicePage::*;
        matches!(
            (self, page),
            (Self::AstroA50Gen4PcXbox, Controls | Settings)
                | (Self::RedragonVataProAbnt2, Lighting | Settings)
        )
    }

    pub fn supports_preferences(self, battery: bool, keyboard: bool) -> bool {
        self != Self::Unknown
            && (!battery || self == Self::AstroA50Gen4PcXbox)
            && (!keyboard || self == Self::RedragonVataProAbnt2)
    }
}

/// Internal connection evidence. Key and incarnation are transient and never serialized.
#[derive(Debug, Clone)]
pub struct Observation {
    pub key: String,
    pub incarnation: String,
    pub model: DeviceModel,
    pub recognition: Recognition,
    pub access: TransportAccess,
}

pub fn system_snapshot(discovery: DiscoveryState) -> InventorySnapshot {
    InventorySnapshot {
        contract_version: CONTRACT_VERSION,
        source: InventorySource::System,
        scenario: None,
        discovery,
        revision: 0,
        devices: Vec::new(),
    }
}

struct Session {
    incarnation: String,
    snapshot: DeviceSnapshot,
}

pub struct Supervisor {
    namespace: String,
    sequence: u32,
    sessions: BTreeMap<String, Session>,
    disconnected: VecDeque<(String, DeviceSnapshot)>,
}

impl Supervisor {
    pub fn new(namespace: String) -> Self {
        Self {
            namespace,
            sequence: 0,
            sessions: BTreeMap::new(),
            disconnected: VecDeque::new(),
        }
    }

    /// Accept one complete enumeration, aggregating interfaces upstream by their common parent.
    /// Loss of the monitor invalidates surviving contexts before a fresh scan.
    pub fn reconcile(
        &mut self,
        observed: Vec<Observation>,
        invalidated: &BTreeSet<String>,
        accept_new: bool,
        continuity_lost: bool,
    ) -> Vec<DeviceSnapshot> {
        let keys: BTreeSet<_> = observed.iter().map(|item| item.key.as_str()).collect();
        let mut removed = Vec::new();
        self.sessions.retain(|key, session| {
            let present = keys.contains(key.as_str());
            let keep = present && !continuity_lost && !invalidated.contains(key);
            if !keep && session.snapshot.recognition == Recognition::Recognized {
                removed.push((key.clone(), session.snapshot.clone()));
            }
            keep
        });

        for item in observed {
            if let Some(current) = self.sessions.get_mut(&item.key) {
                if current.incarnation == item.incarnation
                    && current.snapshot.model == item.model
                    && current.snapshot.recognition == item.recognition
                {
                    if current.snapshot.access != item.access {
                        self.sequence = self
                            .sequence
                            .checked_add(1)
                            .expect("geração de conexão esgotada");
                        current.snapshot.generation = self.sequence;
                        current.snapshot.revision = self.sequence;
                        current.snapshot.access = item.access;
                        current.snapshot.capabilities =
                            capabilities(item.model, item.access, false);
                    }
                    continue;
                }
                if current.snapshot.recognition == Recognition::Recognized {
                    removed.push((item.key.clone(), current.snapshot.clone()));
                }
                self.sessions.remove(&item.key);
            }
            if !accept_new {
                continue;
            }
            self.sequence = self
                .sequence
                .checked_add(1)
                .expect("geração de conexão esgotada");
            let id =
                DeviceId::from_verified_key(&format!("live-{}-{}", self.namespace, self.sequence))
                    .expect("namespace interno de sessão");
            let astro = item.model == DeviceModel::AstroA50Gen4PcXbox;
            self.sessions.insert(
                item.key,
                Session {
                    incarnation: item.incarnation,
                    snapshot: DeviceSnapshot {
                        id,
                        model: item.model,
                        display_name: item.model.display_name().into(),
                        connection: ConnectionState::Connected,
                        headset: astro.then_some(ConnectionState::Unknown),
                        recognition: item.recognition,
                        access: item.access,
                        persistent_identity: false,
                        transport: if astro {
                            DeviceTransport::Wireless
                        } else {
                            DeviceTransport::Usb
                        },
                        generation: self.sequence,
                        revision: self.sequence,
                        capabilities: capabilities(item.model, item.access, false),
                    },
                },
            );
        }
        for (key, mut prior) in removed {
            prior.connection = ConnectionState::Disconnected;
            prior.access = TransportAccess::Missing;
            prior.capabilities = capabilities(prior.model, TransportAccess::Missing, true);
            prior.revision = prior.revision.saturating_add(1);
            self.disconnected.push_back((key, prior));
        }
        // Retain only a bounded, process-local history of distinct unresolved physical units.
        self.disconnected
            .retain(|(key, _)| !self.sessions.contains_key(key));
        while self.disconnected.len() > 16 {
            self.disconnected.pop_front();
        }
        self.devices()
    }

    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        self.sessions
            .values()
            .map(|session| session.snapshot.clone())
            .chain(self.disconnected.iter().map(|(_, device)| device.clone()))
            .collect()
    }

    pub fn astro_sessions(&self) -> BTreeMap<String, (DeviceId, u32)> {
        self.sessions
            .iter()
            .filter(|(_, session)| session.snapshot.model == DeviceModel::AstroA50Gen4PcXbox)
            .map(|(key, session)| {
                (
                    key.clone(),
                    (session.snapshot.id.clone(), session.snapshot.generation),
                )
            })
            .collect()
    }
}

fn capabilities(
    model: DeviceModel,
    access: TransportAccess,
    disconnected: bool,
) -> Vec<Capability> {
    let ids: &[_] = match model {
        DeviceModel::AstroA50Gen4PcXbox => &[
            CapabilityId::Battery,
            CapabilityId::GamePlayback,
            CapabilityId::ChatPlayback,
            CapabilityId::Microphone,
        ],
        DeviceModel::RedragonVataProAbnt2 => &[CapabilityId::LightingEffect],
        DeviceModel::Unknown => &[],
    };
    ids.iter()
        .map(|&id| {
            let system = matches!(
                id,
                CapabilityId::GamePlayback | CapabilityId::ChatPlayback | CapabilityId::Microphone
            );
            let availability = if disconnected {
                Availability::Disconnected
            } else if !system && access == TransportAccess::PermissionDenied {
                Availability::PermissionDenied
            } else {
                Availability::NotImplemented
            };
            Capability {
                id,
                origin: if system {
                    CapabilityOrigin::System
                } else {
                    CapabilityOrigin::Hardware
                },
                evidence: if system {
                    CapabilityEvidence::Platform
                } else {
                    CapabilityEvidence::Bench
                },
                freshness: ValueFreshness::Missing,
                availability,
                can_read: false,
                can_write: false,
                value: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(key: &str, incarnation: &str) -> Observation {
        Observation {
            key: key.into(),
            incarnation: incarnation.into(),
            model: DeviceModel::AstroA50Gen4PcXbox,
            recognition: Recognition::Recognized,
            access: TransportAccess::Unknown,
        }
    }

    #[test]
    fn indistinguishable_units_have_distinct_temporary_identities() {
        let mut supervisor = Supervisor::new("test".into());
        let devices = supervisor.reconcile(
            vec![device("a", "1"), device("b", "1")],
            &BTreeSet::new(),
            true,
            false,
        );
        assert_ne!(devices[0].id, devices[1].id);
        assert!(devices.iter().all(
            |item| !item.persistent_identity && item.headset == Some(ConnectionState::Unknown)
        ));
        assert!(
            devices
                .iter()
                .flat_map(|item| &item.capabilities)
                .all(|item| !item.can_read && !item.can_write && item.value.is_none())
        );
    }

    #[test]
    fn removal_is_honored_with_detection_off_and_manual_scan_assigns_new_generation() {
        let mut supervisor = Supervisor::new("test".into());
        let no_events = BTreeSet::new();
        let first = supervisor
            .reconcile(vec![device("a", "1")], &no_events, true, false)
            .remove(0);
        let removed = supervisor.reconcile(
            vec![device("a", "2")],
            &BTreeSet::from(["a".into()]),
            false,
            false,
        );
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].connection, ConnectionState::Disconnected);
        assert!(!supervisor.astro_sessions().contains_key("a"));
        let second = supervisor
            .reconcile(vec![device("a", "2")], &no_events, true, false)
            .remove(0);
        assert_ne!(first.id, second.id);
        assert!(first.generation < second.generation);
    }

    #[test]
    fn duplicate_scans_are_idempotent_and_loss_of_continuity_forces_a_new_context() {
        let mut supervisor = Supervisor::new("test".into());
        let no_events = BTreeSet::new();
        let scan = vec![device("a", "1"), device("a", "1")];
        let first = supervisor.reconcile(scan.clone(), &no_events, true, false);
        assert_eq!(first.len(), 1);
        assert_eq!(
            supervisor.reconcile(scan.clone(), &no_events, true, false),
            first
        );
        let after = supervisor.reconcile(scan, &no_events, true, true);
        assert_ne!(after[0].id, first[0].id);
    }

    #[test]
    fn permission_recovery_changes_generation_without_claiming_can_read() {
        let mut supervisor = Supervisor::new("test".into());
        let mut candidate = device("a", "1");
        candidate.access = TransportAccess::PermissionDenied;
        let first = supervisor
            .reconcile(vec![candidate.clone()], &BTreeSet::new(), true, false)
            .remove(0);
        assert_eq!(
            first.capabilities[0].availability,
            Availability::PermissionDenied
        );
        candidate.access = TransportAccess::PermittedByMetadata;
        let next = supervisor
            .reconcile(vec![candidate], &BTreeSet::new(), true, false)
            .remove(0);
        assert_eq!(next.id, first.id);
        assert!(next.generation > first.generation);
        assert_eq!(
            next.capabilities[0].availability,
            Availability::NotImplemented
        );
        assert!(!next.capabilities[0].can_read);
    }
}
