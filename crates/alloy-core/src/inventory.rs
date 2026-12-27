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
            Self::LogitechSuperlight2Dex => "Logitech G PRO X SUPERLIGHT 2 DEX",
            Self::Unknown => "Dispositivo USB",
        }
    }

    pub fn allows_page(self, page: DevicePage) -> bool {
        use DevicePage::*;
        matches!(
            (self, page),
            (Self::AstroA50Gen4PcXbox, Controls | Equalizer | Settings)
                | (Self::RedragonVataProAbnt2, Lighting | Settings)
                | (Self::LogitechSuperlight2Dex, Controls | Settings)
        )
    }

    pub fn supports_preferences(self, battery: bool, keyboard: bool) -> bool {
        self != Self::Unknown
            && (!battery
                || matches!(
                    self,
                    Self::AstroA50Gen4PcXbox | Self::LogitechSuperlight2Dex
                ))
            && (!keyboard || self == Self::RedragonVataProAbnt2)
    }
}

/// Internal connection evidence. Key and incarnation are transient and never serialized.
#[derive(Debug, Clone)]
pub struct Observation {
    pub key: String,
    pub incarnation: Option<String>,
    pub hid_incarnation: Option<String>,
    pub model: DeviceModel,
    pub recognition: Recognition,
    pub access: TransportAccess,
}

#[derive(Default)]
pub struct Scan {
    pub observed: Vec<Observation>,
    pub present: BTreeSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioTarget {
    pub incarnation: String,
    pub id: DeviceId,
    pub generation: u32,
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
    hid_incarnation: Option<String>,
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

    /// A monitor gap withdraws the active contexts, but does not assert physical removal.
    pub fn suspend(&mut self) {
        for session in self.sessions.values_mut() {
            session.suspend(&mut self.sequence);
        }
    }

    pub fn suspend_connections(&mut self, keys: &BTreeSet<String>) {
        for key in keys {
            if let Some(session) = self.sessions.get_mut(key) {
                session.suspend(&mut self.sequence);
            }
        }
    }

    pub fn confirm_removals(&mut self, keys: &BTreeSet<String>) {
        for key in keys {
            if let Some(session) = self.sessions.remove(key) {
                self.remember_disconnected(key.clone(), session);
            }
        }
    }

    fn remember_disconnected(&mut self, key: String, mut session: Session) {
        if session.snapshot.recognition != Recognition::Recognized {
            return;
        }
        session.snapshot.connection = ConnectionState::Disconnected;
        session.snapshot.hid_generation = None;
        session.snapshot.access = TransportAccess::Missing;
        session.snapshot.capabilities = capabilities(
            session.snapshot.model,
            TransportAccess::Missing,
            ConnectionState::Disconnected,
        );
        session.snapshot.revision = next(&mut self.sequence);
        self.disconnected.push_back((key, session.snapshot));
        if self.disconnected.len() > 16 {
            self.disconnected.pop_front();
        }
    }

    pub fn reconcile(
        &mut self,
        scan: Scan,
        invalidated: &BTreeSet<String>,
        accept_new: bool,
    ) -> Vec<DeviceSnapshot> {
        let mut observed: BTreeMap<_, _> = scan
            .observed
            .into_iter()
            .map(|item| (item.key.clone(), item))
            .collect();
        for (key, mut session) in std::mem::take(&mut self.sessions) {
            let current = observed.get(&key);
            if invalidated.contains(&key)
                || !scan.present.contains(&key)
                || current
                    .and_then(|item| item.incarnation.as_ref())
                    .is_some_and(|token| *token != session.incarnation)
            {
                self.remember_disconnected(key, session);
                continue;
            }

            if let Some(item) = observed.remove(&key) {
                if item.incarnation.is_some() && session.compatible(&item) {
                    session.confirm(item, &mut self.sequence);
                } else {
                    session.suspend(&mut self.sequence);
                }
            } else {
                session.suspend(&mut self.sequence);
            }
            self.sessions.insert(key, session);
        }

        if accept_new {
            for (key, item) in observed {
                let Some(incarnation) = item.incarnation else {
                    continue;
                };
                let generation = next(&mut self.sequence);
                let id =
                    DeviceId::from_verified_key(&format!("live-{}-{}", self.namespace, generation))
                        .expect("namespace interno de sessão");
                let astro = item.model == DeviceModel::AstroA50Gen4PcXbox;
                self.sessions.insert(
                    key,
                    Session {
                        incarnation,
                        hid_incarnation: item.hid_incarnation,
                        snapshot: DeviceSnapshot {
                            id,
                            model: item.model,
                            display_name: item.model.display_name().into(),
                            connection: ConnectionState::Connected,
                            headset: astro.then_some(ConnectionState::Unknown),
                            connecting: false,
                            usb_blocked: false,
                            battery_power: None,
                            recognition: item.recognition,
                            access: item.access,
                            persistent_identity: false,
                            transport: if astro {
                                DeviceTransport::Wireless
                            } else {
                                DeviceTransport::Usb
                            },
                            generation,
                            hid_generation: (item.recognition == Recognition::Recognized)
                                .then_some(generation),
                            revision: generation,
                            capabilities: capabilities(
                                item.model,
                                item.access,
                                ConnectionState::Connected,
                            ),
                        },
                    },
                );
            }
        }

        // The DEX comes back on another USB path when it changes between the
        // cable and the receiver: it is the same mouse, not a missing one.
        let dex = |device: &DeviceSnapshot| device.model == DeviceModel::LogitechSuperlight2Dex;
        let dex_present = self.sessions.values().any(|session| dex(&session.snapshot));
        self.disconnected.retain(|(key, device)| {
            !self.sessions.contains_key(key) && !(dex_present && dex(device))
        });
        self.devices()
    }

    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        self.sessions
            .values()
            .map(|session| session.snapshot.clone())
            .chain(self.disconnected.iter().map(|(_, device)| device.clone()))
            .collect()
    }

    pub fn astro_sessions(&self) -> BTreeMap<String, AudioTarget> {
        self.sessions_of(DeviceModel::AstroA50Gen4PcXbox)
    }

    /// Connected sessions of one model, by USB key, with the USB incarnation.
    pub fn sessions_of(&self, model: DeviceModel) -> BTreeMap<String, AudioTarget> {
        self.sessions
            .iter()
            .filter(|(_, session)| {
                session.snapshot.model == model
                    && session.snapshot.connection == ConnectionState::Connected
            })
            .map(|(key, session)| {
                (
                    key.clone(),
                    AudioTarget {
                        incarnation: session.incarnation.clone(),
                        id: session.snapshot.id.clone(),
                        generation: session.snapshot.generation,
                    },
                )
            })
            .collect()
    }
}

fn next(sequence: &mut u32) -> u32 {
    *sequence = sequence
        .checked_add(1)
        .expect("geração de conexão esgotada");
    *sequence
}

impl Session {
    fn compatible(&self, item: &Observation) -> bool {
        self.snapshot.recognition != Recognition::Recognized
            || item.recognition == Recognition::Inconclusive
            || item.model == self.snapshot.model && item.recognition == Recognition::Recognized
    }

    fn suspend(&mut self, sequence: &mut u32) {
        if self.snapshot.connection == ConnectionState::Unknown {
            return;
        }
        self.snapshot.connection = ConnectionState::Unknown;
        self.snapshot.access = TransportAccess::Unknown;
        self.snapshot.generation = next(sequence);
        self.snapshot.hid_generation = None;
        self.snapshot.revision = self.snapshot.generation;
        self.snapshot.capabilities = capabilities(
            self.snapshot.model,
            self.snapshot.access,
            ConnectionState::Unknown,
        );
    }

    fn confirm(&mut self, item: Observation, sequence: &mut u32) {
        let snapshot = &mut self.snapshot;
        let classification_changed = snapshot.recognition != Recognition::Recognized
            && (snapshot.model != item.model || snapshot.recognition != item.recognition);
        if classification_changed {
            snapshot.model = item.model;
            snapshot.display_name = item.model.display_name().into();
            snapshot.recognition = item.recognition;
            if item.model == DeviceModel::AstroA50Gen4PcXbox {
                snapshot.headset = Some(ConnectionState::Unknown);
                snapshot.transport = DeviceTransport::Wireless;
            }
        }
        if snapshot.connection != ConnectionState::Connected
            || snapshot.access != item.access
            || snapshot.hid_generation.is_some() && self.hid_incarnation != item.hid_incarnation
            || classification_changed
        {
            snapshot.revision = next(sequence);
            snapshot.hid_generation =
                (snapshot.recognition == Recognition::Recognized).then_some(snapshot.revision);
        }
        snapshot.connection = ConnectionState::Connected;
        snapshot.access = item.access;
        snapshot.capabilities =
            capabilities(snapshot.model, item.access, ConnectionState::Connected);
        self.hid_incarnation = item.hid_incarnation;
    }
}

fn capabilities(
    model: DeviceModel,
    access: TransportAccess,
    connection: ConnectionState,
) -> Vec<Capability> {
    let ids: &[_] = match model {
        DeviceModel::AstroA50Gen4PcXbox => &[
            CapabilityId::Battery,
            CapabilityId::GamePlayback,
            CapabilityId::ChatPlayback,
            CapabilityId::Microphone,
        ],
        DeviceModel::RedragonVataProAbnt2 => &[CapabilityId::LightingEffect],
        DeviceModel::LogitechSuperlight2Dex => &[CapabilityId::Battery],
        DeviceModel::Unknown => &[],
    };
    ids.iter()
        .map(|&id| {
            let system = matches!(
                id,
                CapabilityId::GamePlayback | CapabilityId::ChatPlayback | CapabilityId::Microphone
            );
            let availability = if connection == ConnectionState::Disconnected {
                Availability::Disconnected
            } else if connection == ConnectionState::Unknown {
                Availability::Unknown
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
            incarnation: Some(incarnation.into()),
            hid_incarnation: Some("hid".into()),
            model: DeviceModel::AstroA50Gen4PcXbox,
            recognition: Recognition::Recognized,
            access: TransportAccess::Unknown,
        }
    }

    fn scan(observed: Vec<Observation>) -> Scan {
        let present = observed.iter().map(|item| item.key.clone()).collect();
        Scan { observed, present }
    }

    #[test]
    fn each_model_accepts_the_preferences_its_settings_offer() {
        for (model, battery, keyboard) in [
            (DeviceModel::AstroA50Gen4PcXbox, true, false),
            (DeviceModel::RedragonVataProAbnt2, false, true),
            (DeviceModel::LogitechSuperlight2Dex, true, false),
            (DeviceModel::Unknown, false, false),
        ] {
            assert_eq!(
                model.supports_preferences(true, false),
                battery,
                "{model:?}"
            );
            assert_eq!(
                model.supports_preferences(false, true),
                keyboard,
                "{model:?}"
            );
        }
    }

    #[test]
    fn the_mouse_that_changes_between_cable_and_receiver_is_one_device() {
        let dex = |key: &str| Observation {
            model: DeviceModel::LogitechSuperlight2Dex,
            ..device(key, key)
        };
        let mut supervisor = Supervisor::new("test".into());
        let removed = BTreeSet::new();
        let headset = device("a50", "1");
        supervisor.reconcile(scan(vec![dex("receiver"), headset.clone()]), &removed, true);
        let devices = supervisor.reconcile(scan(vec![dex("cable")]), &removed, true);
        let states: Vec<_> = devices
            .iter()
            .map(|device| (device.model, device.connection))
            .collect();
        // Another model that left is still remembered.
        assert_eq!(
            states,
            [
                (
                    DeviceModel::LogitechSuperlight2Dex,
                    ConnectionState::Connected
                ),
                (
                    DeviceModel::AstroA50Gen4PcXbox,
                    ConnectionState::Disconnected
                ),
            ]
        );
        let devices = supervisor.reconcile(scan(Vec::new()), &removed, true);
        assert_eq!(devices.len(), 2);
        assert!(
            devices
                .iter()
                .all(|device| device.connection == ConnectionState::Disconnected)
        );
    }

    #[test]
    fn indistinguishable_units_have_distinct_temporary_identities() {
        let mut supervisor = Supervisor::new("test".into());
        let devices = supervisor.reconcile(
            scan(vec![device("a", "1"), device("b", "1")]),
            &BTreeSet::new(),
            true,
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
            .reconcile(scan(vec![device("a", "1")]), &no_events, true)
            .remove(0);
        let removed = supervisor.reconcile(
            scan(vec![device("a", "2")]),
            &BTreeSet::from(["a".into()]),
            false,
        );
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].connection, ConnectionState::Disconnected);
        assert!(!supervisor.astro_sessions().contains_key("a"));
        let second = supervisor
            .reconcile(scan(vec![device("a", "2")]), &no_events, true)
            .remove(0);
        assert_ne!(first.id, second.id);
        assert!(first.generation < second.generation);
    }

    #[test]
    fn duplicate_scans_are_idempotent_and_loss_of_continuity_forces_a_new_context() {
        let mut supervisor = Supervisor::new("test".into());
        let no_events = BTreeSet::new();
        let duplicate = vec![device("a", "1"), device("a", "1")];
        let first = supervisor.reconcile(scan(duplicate.clone()), &no_events, true);
        assert_eq!(first.len(), 1);
        assert_eq!(
            supervisor.reconcile(scan(duplicate.clone()), &no_events, true),
            first
        );
        supervisor.suspend();
        let after = supervisor.reconcile(scan(duplicate), &no_events, false);
        assert_eq!(after[0].id, first[0].id);
        assert!(after[0].generation > first[0].generation);
    }

    #[test]
    fn permission_recovery_changes_generation_without_claiming_can_read() {
        let mut supervisor = Supervisor::new("test".into());
        let mut candidate = device("a", "1");
        candidate.access = TransportAccess::PermissionDenied;
        let first = supervisor
            .reconcile(scan(vec![candidate.clone()]), &BTreeSet::new(), true)
            .remove(0);
        assert_eq!(
            first.capabilities[0].availability,
            Availability::PermissionDenied
        );
        let target = supervisor.astro_sessions();
        candidate.access = TransportAccess::PermittedByMetadata;
        let next = supervisor
            .reconcile(scan(vec![candidate.clone()]), &BTreeSet::new(), true)
            .remove(0);
        assert_eq!(next.id, first.id);
        assert_eq!(next.generation, first.generation);
        assert!(next.hid_generation > first.hid_generation);
        assert_eq!(
            next.capabilities[0].availability,
            Availability::NotImplemented
        );
        assert!(!next.capabilities[0].can_read);
        assert_eq!(supervisor.astro_sessions(), target);
        candidate.access = TransportAccess::PermissionDenied;
        let denied = supervisor
            .reconcile(scan(vec![candidate]), &BTreeSet::new(), false)
            .remove(0);
        assert_eq!(denied.generation, first.generation);
        assert!(denied.hid_generation > next.hid_generation);
        assert_eq!(supervisor.astro_sessions(), target);
    }
    #[test]
    fn hid_reenumeration_and_missing_fingerprint_do_not_break_verified_usb_audio() {
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        let mut observation = device("a", "usb-1");
        let before = supervisor
            .reconcile(scan(vec![observation.clone()]), &events, true)
            .remove(0);
        let target = supervisor.astro_sessions();
        observation.hid_incarnation = None;
        observation.recognition = Recognition::Inconclusive;
        observation.model = DeviceModel::Unknown;
        let pending = supervisor
            .reconcile(scan(vec![observation]), &events, false)
            .remove(0);
        assert_eq!(pending.connection, ConnectionState::Connected);
        assert_eq!(pending.model, before.model);
        assert_eq!(pending.generation, before.generation);
        assert!(pending.hid_generation > before.hid_generation);
        assert_eq!(supervisor.astro_sessions(), target);

        let mut recovered = device("a", "usb-1");
        recovered.hid_incarnation = Some("hid-2".into());
        let after = supervisor
            .reconcile(scan(vec![recovered]), &events, false)
            .remove(0);
        assert!(after.hid_generation > pending.hid_generation);
        assert_eq!(supervisor.astro_sessions(), target);
    }

    #[test]
    fn recovery_with_detection_off_revalidates_known_units_and_keeps_new_units_out() {
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        let known = [
            device("a", "usb-a"),
            device("b", "usb-b"),
            device("c", "usb-c"),
        ];
        let before = supervisor.reconcile(scan(known.to_vec()), &events, true);
        supervisor.suspend();
        let uncertain = supervisor.devices();
        assert!(uncertain.iter().all(
            |item| item.connection == ConnectionState::Unknown && item.hid_generation.is_none()
        ));
        assert!(supervisor.astro_sessions().is_empty());
        supervisor.suspend();
        assert_eq!(supervisor.devices(), uncertain);

        let mut unreadable = known[1].clone();
        unreadable.incarnation = None;
        let mut arrivals = vec![known[0].clone(), unreadable, device("d", "usb-d")];
        let after = supervisor.reconcile(scan(arrivals.clone()), &events, false);
        assert_eq!(after.len(), 3);
        assert_eq!(after[0].id, before[0].id);
        assert_eq!(after[0].connection, ConnectionState::Connected);
        assert_eq!(after[0].generation, uncertain[0].generation);
        assert!(after[0].generation > before[0].generation);
        assert!(after[0].hid_generation > before[0].hid_generation);
        assert_eq!(after[1].id, before[1].id);
        assert_eq!(after[1].connection, ConnectionState::Unknown);
        assert_eq!(after[2].id, before[2].id);
        assert_eq!(after[2].connection, ConnectionState::Disconnected);
        assert!(!supervisor.astro_sessions().contains_key("d"));

        arrivals[1] = known[1].clone();
        let recovered = supervisor.reconcile(scan(arrivals.clone()), &events, false);
        assert_eq!(recovered[1].connection, ConnectionState::Connected);
        assert_eq!(recovered[1].id, before[1].id);
        assert_eq!(recovered[1].generation, uncertain[1].generation);
        assert!(!supervisor.astro_sessions().contains_key("d"));
        supervisor.reconcile(scan(arrivals), &events, true);
        assert!(supervisor.astro_sessions().contains_key("d"));
    }

    #[test]
    fn replacement_at_a_known_port_during_monitor_gap_needs_manual_admission() {
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        let first = supervisor
            .reconcile(scan(vec![device("usb", "old")]), &events, true)
            .remove(0);
        supervisor.suspend();
        let replacement = vec![device("usb", "distinct-new")];
        let after = supervisor.reconcile(scan(replacement.clone()), &events, false);
        assert_eq!(after[0].id, first.id);
        assert_eq!(after[0].connection, ConnectionState::Disconnected);
        assert!(supervisor.astro_sessions().is_empty());
        let admitted = supervisor.reconcile(scan(replacement), &events, true);
        assert_eq!(admitted.len(), 1);
        assert_ne!(admitted[0].id, first.id);
        assert!(!admitted[0].persistent_identity);
    }

    // REF-020: sem identificador único, as preferências seguem o modelo. O ID
    // de sessão muda na reconexão e na troca de porta; a preferência, não.
    fn named(devices: &[DeviceSnapshot]) -> Vec<(DeviceId, Option<String>)> {
        use crate::settings::{ModelPreference, SettingsSnapshot, project_model_preferences};
        let mut snapshot = SettingsSnapshot {
            settings: Default::default(),
            revision: 0,
            devices: Vec::new(),
            custom_order: Vec::new(),
            session_route: None,
            models: vec![ModelPreference {
                model: DeviceModel::AstroA50Gen4PcXbox,
                custom_name: Some("Fone do João".into()),
                battery: Default::default(),
                keyboard: Default::default(),
                highlight_keys: true,
                appearance: None,
                picture: None,
            }],
        };
        project_model_preferences(&mut snapshot, devices);
        snapshot
            .devices
            .into_iter()
            .map(|item| {
                assert_eq!(item.highlight_keys, item.custom_name.is_some());
                (item.id, item.custom_name)
            })
            .collect()
    }

    #[test]
    fn model_preferences_follow_reconnection_and_port_changes_without_identity() {
        use crate::settings::{PreferenceOwner, PreferenceScope};
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        let first = supervisor
            .reconcile(scan(vec![device("usb-1-1", "a")]), &events, true)
            .remove(0);
        assert_eq!(
            PreferenceOwner::of(&first),
            Some(PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox))
        );
        assert_eq!(
            named(std::slice::from_ref(&first)),
            vec![(first.id.clone(), Some("Fone do João".into()))]
        );

        // Remoção e reconexão em outra porta: outro ID de sessão, mesmo modelo.
        supervisor.reconcile(scan(Vec::new()), &events, true);
        let moved: Vec<_> = supervisor
            .reconcile(scan(vec![device("usb-2-3", "b")]), &events, true)
            .into_iter()
            .filter(|item| item.connection == ConnectionState::Connected)
            .collect();
        assert_eq!(moved.len(), 1);
        assert_ne!(moved[0].id, first.id);
        assert!(
            !moved[0].persistent_identity,
            "nenhuma identidade é presumida"
        );
        assert_eq!(
            named(&moved),
            vec![(moved[0].id.clone(), Some("Fone do João".into()))]
        );
        let mut snapshot = crate::settings::SettingsSnapshot {
            settings: Default::default(),
            revision: 0,
            devices: Vec::new(),
            custom_order: Vec::new(),
            session_route: None,
            models: Vec::new(),
        };
        crate::settings::project_model_preferences(&mut snapshot, &moved);
        assert_eq!(snapshot.devices[0].scope, PreferenceScope::Model);
    }

    #[test]
    fn identical_units_share_model_preferences() {
        let mut supervisor = Supervisor::new("test".into());
        let devices = supervisor.reconcile(
            scan(vec![device("usb-1", "1"), device("usb-2", "2")]),
            &BTreeSet::new(),
            true,
        );
        assert_ne!(devices[0].id, devices[1].id);
        let names = named(&devices);
        assert_eq!(names.len(), 2);
        assert!(
            names
                .iter()
                .all(|(_, name)| name.as_deref() == Some("Fone do João"))
        );
    }

    #[test]
    fn preferences_need_a_recognized_catalog_model() {
        use crate::settings::PreferenceOwner;
        let mut supervisor = Supervisor::new("test".into());
        let mut inconclusive = device("usb-1", "1");
        inconclusive.recognition = Recognition::Inconclusive;
        let mut unknown = device("usb-2", "2");
        unknown.model = DeviceModel::Unknown;
        let devices =
            supervisor.reconcile(scan(vec![inconclusive, unknown]), &BTreeSet::new(), true);
        assert!(
            devices
                .iter()
                .all(|item| PreferenceOwner::of(item).is_none())
        );
        assert!(named(&devices).is_empty());
        let mut persistent = devices[0].clone();
        persistent.persistent_identity = true;
        persistent.model = DeviceModel::RedragonVataProAbnt2;
        assert_eq!(
            PreferenceOwner::of(&persistent),
            None,
            "identidade persistente não dispensa o reconhecimento"
        );
        persistent.recognition = Recognition::Recognized;
        assert_eq!(
            PreferenceOwner::of(&persistent),
            Some(PreferenceOwner::Unit(persistent.id.clone()))
        );
    }
}
