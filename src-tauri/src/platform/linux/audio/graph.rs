use std::{collections::BTreeMap, path::PathBuf};

use alloy_core::{AudioEndpoint, AudioRole, DeviceId, ServiceStatus};
use pipewire::spa::{
    pod::Pod,
    sys,
    utils::{Id, dict::DictRef},
};

use super::Connections;
use crate::{
    inventory::AudioState,
    platform::linux::sysfs::{DirectoryWitness, UsbWitness},
};

#[derive(Default)]
pub(super) struct Graph {
    pub(super) clients: BTreeMap<u32, bool>,
    cards: BTreeMap<u32, Card>,
    nodes: BTreeMap<u32, Node>,
    card_instances: BTreeMap<u32, u64>,
    instance: u64,
    needs_recheck: bool,
    associations: BTreeMap<u32, Association>,
    pub(super) routes: BTreeMap<(u32, u32), Route>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Card {
    alsa_index: u32,
}

#[derive(Clone, Copy)]
pub(super) struct Endpoint {
    card: u32,
    role: AudioRole,
    profile_device: Option<u32>,
}

#[derive(Clone, Copy)]
pub(super) struct Route {
    profile_device: u32,
    input: bool,
    availability: ServiceStatus,
}

pub(super) fn route(pod: &Pod) -> Option<Route> {
    let object = pod.as_object().ok()?;
    let field = |key| Some(object.find_prop(Id(key))?.value());
    let direction = field(sys::SPA_PARAM_ROUTE_direction)?.get_id().ok()?.0;
    let input = match direction {
        sys::SPA_DIRECTION_INPUT => true,
        sys::SPA_DIRECTION_OUTPUT => false,
        _ => return None,
    };
    let availability = field(sys::SPA_PARAM_ROUTE_available)
        .and_then(|value| value.get_id().ok())
        .map_or(ServiceStatus::Unknown, |id| match id.0 {
            sys::SPA_PARAM_AVAILABILITY_yes => ServiceStatus::Available,
            sys::SPA_PARAM_AVAILABILITY_no => ServiceStatus::Unavailable,
            _ => ServiceStatus::Unknown,
        });
    Some(Route {
        profile_device: field(sys::SPA_PARAM_ROUTE_device)?
            .get_int()
            .ok()?
            .try_into()
            .ok()?,
        input,
        availability,
    })
}

struct Node {
    endpoint: Option<Endpoint>,
    // A node can only describe the card object that was present when it was associated.
    card: Option<(u32, u64)>,
}

enum Association {
    Anchored {
        witness: AlsaWitness,
        owner: Option<DeviceId>,
    },
    Retired,
}

struct AlsaWitness {
    card: DirectoryWitness,
    usb_path: String,
    usb: UsbWitness,
}

impl AlsaWitness {
    fn same_connection(&self, other: &Self) -> bool {
        self.card.id == other.card.id
            && self.usb_path == other.usb_path
            && self.usb.token == other.usb.token
            && self.usb.directory.id == other.usb.directory.id
    }
}

impl Graph {
    pub(super) fn register_card(&mut self, id: u32) {
        self.instance += 1;
        self.card_instances.insert(id, self.instance);
    }

    pub(super) fn update_card(&mut self, id: u32, new: Option<Card>) -> bool {
        self.observe_card(id, new, alsa_witness)
    }

    fn observe_card(
        &mut self,
        id: u32,
        new: Option<Card>,
        resolve: impl FnOnce(u32) -> Option<AlsaWitness>,
    ) -> bool {
        let Some(new) = new else {
            if self.cards.remove(&id).is_some() {
                self.retire_card(id);
            }
            return false;
        };
        match self.cards.insert(id, new) {
            Some(prior) if prior != new => self.retire_card(id),
            None if !self.associations.contains_key(&id) => {
                let association = resolve(new.alsa_index).map_or(Association::Retired, |witness| {
                    Association::Anchored {
                        witness,
                        owner: None,
                    }
                });
                let observed = matches!(association, Association::Anchored { .. });
                self.associations.insert(id, association);
                return observed;
            }
            _ => {}
        }
        false
    }

    fn retire_card(&mut self, id: u32) {
        self.associations.insert(id, Association::Retired);
        self.routes.retain(|&(card, _), _| card != id);
    }

    pub(super) fn update_node(&mut self, id: u32, observed: Option<Endpoint>) {
        let initial_card = observed.as_ref().and_then(|endpoint| {
            self.card_instances
                .get(&endpoint.card)
                .map(|&instance| (endpoint.card, instance))
        });
        if observed.is_none() && !self.nodes.contains_key(&id) {
            return;
        }
        let node = self.nodes.entry(id).or_insert(Node {
            endpoint: None,
            card: initial_card,
        });
        // Even if an old node updates after a card ID is reused, do not follow the new object.
        node.endpoint = observed.filter(|_| initial_card.is_some() && node.card == initial_card);
    }

    pub(super) fn can_observe_routes(&self, id: u32) -> bool {
        matches!(
            self.associations.get(&id),
            Some(Association::Anchored { .. })
        )
    }

    pub(super) fn remove(&mut self, id: u32) {
        self.clients.remove(&id);
        self.nodes.remove(&id);
        self.cards.remove(&id);
        self.card_instances.remove(&id);
        self.associations.remove(&id);
        self.routes.retain(|&(card, _), _| card != id);
    }

    pub(super) fn current_snapshot(&mut self, targets: &Connections) -> (AudioState, bool) {
        let snapshot = self.snapshot(targets, alsa_witness);
        (snapshot, self.needs_recheck)
    }

    fn snapshot(
        &mut self,
        targets: &Connections,
        resolve: impl Fn(u32) -> Option<AlsaWitness>,
    ) -> AudioState {
        let mut confirmed = BTreeMap::new();
        self.needs_recheck = false;
        for (&id, card) in &self.cards {
            let Some(Association::Anchored { witness, owner }) = self.associations.get_mut(&id)
            else {
                continue;
            };
            let Some(target) = targets
                .get(&witness.usb_path)
                .filter(|target| target.incarnation == witness.usb.token)
            else {
                continue;
            };
            if owner.as_ref().is_some_and(|bound| *bound != target.id) {
                self.associations.insert(id, Association::Retired);
                continue;
            }
            let Some(current) = resolve(card.alsa_index) else {
                self.needs_recheck = true;
                continue;
            };
            if !witness.same_connection(&current) {
                self.associations.insert(id, Association::Retired);
                continue;
            }
            *owner = Some(target.id.clone());
            confirmed.insert(id, (target.id.clone(), target.generation));
        }
        let mut endpoints = Vec::new();
        for (device, generation) in confirmed.values() {
            for role in [
                AudioRole::GamePlayback,
                AudioRole::ChatPlayback,
                AudioRole::Microphone,
            ] {
                let mut matches = self.nodes.values().filter_map(|node| {
                    let (card, instance) = node.card?;
                    let endpoint = node.endpoint.as_ref()?;
                    (self.card_instances.get(&card) == Some(&instance)
                        && confirmed
                            .get(&card)
                            .is_some_and(|(id, current)| id == device && current == generation)
                        && endpoint.role == role)
                        .then_some(endpoint)
                });
                let Some(node) = matches.next() else { continue };
                if matches.next().is_some()
                    || endpoints.iter().any(|endpoint: &AudioEndpoint| {
                        endpoint.id == *device && endpoint.role == role
                    })
                {
                    continue;
                }
                let mut routes = self.routes.iter().filter_map(|(&(card, _), route)| {
                    (card == node.card
                        && Some(route.profile_device) == node.profile_device
                        && route.input == (role == AudioRole::Microphone))
                        .then_some(route)
                });
                let active = routes.next().filter(|_| routes.next().is_none());
                endpoints.push(AudioEndpoint {
                    id: device.clone(),
                    generation: *generation,
                    role,
                    active_route_observed: active.is_some(),
                    route_availability: active
                        .map_or(ServiceStatus::Unknown, |route| route.availability),
                });
            }
        }
        AudioState {
            pipewire: Some(ServiceStatus::Available),
            wireplumber: Some(if self.clients.values().any(|&seen| seen) {
                ServiceStatus::Available
            } else {
                ServiceStatus::Unknown
            }),
            endpoints,
        }
    }
}

fn alsa_witness(alsa_index: u32) -> Option<AlsaWitness> {
    let path = PathBuf::from(format!("/sys/class/sound/card{alsa_index}"));
    let card = DirectoryWitness::open(&path)?;
    let parent = std::fs::canonicalize(path.join("device")).ok()?;
    let device = udev::Device::from_syspath(&parent).ok()?;
    let usb = device
        .parent_with_subsystem_devtype("usb", "usb_device")
        .ok()??;
    let usb_path = usb.syspath().to_str()?.to_owned();
    let usb = UsbWitness::open(&usb)?;
    card.matches(&path).then_some(AlsaWitness {
        card,
        usb_path,
        usb,
    })
}

pub(super) fn card(props: &DictRef) -> Option<Card> {
    let hex = |key| u16::from_str_radix(props.get(key)?.trim_start_matches("0x"), 16).ok();
    (props.get("device.api") == Some("alsa")
        && props.get("device.bus") == Some("usb")
        && hex("device.vendor.id") == Some(0x9886)
        && hex("device.product.id") == Some(0x002c))
    .then(|| {
        props
            .get("api.alsa.card")?
            .parse()
            .ok()
            .map(|alsa_index| Card { alsa_index })
    })
    .flatten()
}

pub(super) fn endpoint(props: &DictRef) -> Option<Endpoint> {
    if props.get("device.api") != Some("alsa") || props.get("stream.monitor") == Some("true") {
        return None;
    }
    let role = match (props.get("media.class")?, props.get("device.profile.name")?) {
        ("Audio/Sink", "stereo-game") => AudioRole::GamePlayback,
        ("Audio/Sink", "stereo-chat") => AudioRole::ChatPlayback,
        ("Audio/Source", "mono-chat") => AudioRole::Microphone,
        _ => return None,
    };
    Some(Endpoint {
        card: props.get("device.id")?.parse().ok()?,
        role,
        profile_device: props
            .get("card.profile.device")
            .and_then(|index| index.parse().ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::{
        ConnectionState, DeviceModel, Recognition, TransportAccess,
        inventory::{Observation, Scan, Supervisor},
    };
    use std::{collections::BTreeSet, fs, path::Path};

    fn witness(root: &Path, token: &str) -> Option<AlsaWitness> {
        Some(AlsaWitness {
            card: DirectoryWitness::open(&root.join("card"))?,
            usb_path: "port".into(),
            usb: UsbWitness {
                token: token.into(),
                directory: DirectoryWitness::open(&root.join("usb"))?,
            },
        })
    }

    fn test_directories() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for path in ["card", "usb"] {
            fs::create_dir(root.path().join(path)).unwrap();
        }
        root
    }

    fn register(graph: &mut Graph, root: &Path, token: &str) {
        graph.register_card(10);
        assert!(graph.observe_card(10, Some(Card { alsa_index: 0 }), |_| witness(root, token)));
        for (offset, (role, input)) in [
            (AudioRole::GamePlayback, false),
            (AudioRole::ChatPlayback, false),
            (AudioRole::Microphone, true),
        ]
        .into_iter()
        .enumerate()
        {
            let index = u32::try_from(offset).unwrap();
            graph.update_node(
                11 + index,
                Some(Endpoint {
                    card: 10,
                    role,
                    profile_device: Some(index),
                }),
            );
            graph.routes.insert(
                (10, index),
                Route {
                    profile_device: index,
                    input,
                    availability: ServiceStatus::Unknown,
                },
            );
        }
    }

    fn scan(token: &str, access: TransportAccess) -> Scan {
        Scan {
            present: BTreeSet::from(["port".into()]),
            observed: vec![Observation {
                key: "port".into(),
                incarnation: Some(token.into()),
                hid_incarnation: Some("hid".into()),
                model: DeviceModel::AstroA50Gen4PcXbox,
                recognition: Recognition::Recognized,
                access,
            }],
        }
    }

    #[test]
    fn acl_and_revalidated_monitor_gap_recover_all_roles_without_new_pipewire_objects() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_| witness(root.path(), "usb-a");
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        let denied = TransportAccess::PermissionDenied;
        let initial = supervisor
            .reconcile(scan("usb-a", denied), &events, true)
            .remove(0);
        let first = graph.snapshot(&supervisor.astro_sessions(), resolve);
        assert_eq!(first.endpoints.len(), 3);
        assert!(
            first
                .endpoints
                .iter()
                .all(|endpoint| endpoint.active_route_observed)
        );
        for access in [TransportAccess::PermittedByMetadata, denied] {
            supervisor.reconcile(scan("usb-a", access), &events, false);
            assert_eq!(graph.snapshot(&supervisor.astro_sessions(), resolve), first);
        }

        supervisor.suspend();
        assert_eq!(supervisor.devices()[0].connection, ConnectionState::Unknown);
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), resolve)
                .endpoints
                .is_empty()
        );
        let again = supervisor
            .reconcile(scan("usb-a", denied), &events, false)
            .remove(0);
        assert_ne!(again.generation, initial.generation);
        // ALSA evidence can also be briefly unavailable while the graph stays alive.
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), |_| None)
                .endpoints
                .is_empty()
        );
        assert!(graph.needs_recheck);
        let recovered = graph.snapshot(&supervisor.astro_sessions(), resolve);
        assert!(!graph.needs_recheck);
        assert_eq!(recovered.endpoints.len(), 3);
        assert!(
            recovered
                .endpoints
                .iter()
                .all(|endpoint| endpoint.id == initial.id
                    && endpoint.generation == again.generation
                    && endpoint.active_route_observed)
        );
    }

    #[test]
    fn reused_alsa_index_and_usb_port_cannot_inherit_the_old_graph() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        let denied = TransportAccess::PermissionDenied;
        let initial = supervisor
            .reconcile(scan("usb-a", denied), &events, true)
            .remove(0);
        assert_eq!(
            graph
                .snapshot(&supervisor.astro_sessions(), |_| witness(
                    root.path(),
                    "usb-a"
                ))
                .endpoints
                .len(),
            3
        );

        supervisor.reconcile(Scan::default(), &events, false);
        for path in ["card", "usb"] {
            let path = root.path().join(path);
            fs::remove_dir(&path).unwrap();
            fs::create_dir(&path).unwrap();
        }
        let replacement = supervisor
            .reconcile(scan("usb-b", denied), &events, true)
            .remove(0);
        assert_ne!(replacement.id, initial.id);
        let resolve = |_| witness(root.path(), "usb-b");
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), resolve)
                .endpoints
                .is_empty()
        );

        graph.remove(10);
        graph.register_card(10);
        assert!(graph.observe_card(10, Some(Card { alsa_index: 0 }), resolve));
        // A late property event from the old node still refers to the reused card ID.
        graph.update_node(
            11,
            Some(Endpoint {
                card: 10,
                role: AudioRole::GamePlayback,
                profile_device: Some(0),
            }),
        );
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), resolve)
                .endpoints
                .is_empty()
        );
        graph.remove(11);
        graph.update_node(
            11,
            Some(Endpoint {
                card: 10,
                role: AudioRole::GamePlayback,
                profile_device: Some(0),
            }),
        );
        let endpoints = graph
            .snapshot(&supervisor.astro_sessions(), resolve)
            .endpoints;
        assert_eq!(endpoints.len(), 1);
        assert_eq!(endpoints[0].id, replacement.id);
        assert!(!endpoints[0].active_route_observed);
        graph.update_node(
            16,
            Some(Endpoint {
                card: 10,
                role: AudioRole::GamePlayback,
                profile_device: Some(0),
            }),
        );
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), resolve)
                .endpoints
                .is_empty()
        );
    }

    #[test]
    fn an_unpublished_old_card_cannot_bind_to_already_reused_kernel_coordinates() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let mut supervisor = Supervisor::new("test".into());
        let events = BTreeSet::new();
        supervisor.reconcile(scan("usb-b", TransportAccess::Unknown), &events, true);
        let resolve = |_| witness(root.path(), "usb-b");
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), resolve)
                .endpoints
                .is_empty()
        );
    }
    #[test]
    fn recreated_alsa_card_at_the_same_index_invalidates_only_the_old_graph_card() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let mut supervisor = Supervisor::new("test".into());
        let denied = TransportAccess::PermissionDenied;
        supervisor.reconcile(scan("usb-a", denied), &BTreeSet::new(), true);
        let targets = supervisor.astro_sessions();
        let resolve = |_| witness(root.path(), "usb-a");
        assert_eq!(graph.snapshot(&targets, resolve).endpoints.len(), 3);
        fs::remove_dir(root.path().join("card")).unwrap();
        fs::create_dir(root.path().join("card")).unwrap();
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
        assert!(!graph.can_observe_routes(10));
        assert_eq!(supervisor.astro_sessions(), targets);
    }
}
