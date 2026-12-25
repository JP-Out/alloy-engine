use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use alloy_core::{
    AudioEndpoint, AudioRole, Availability, DeviceId, ServiceStatus,
    astro::{
        AstroAccess, AstroAudioRoute,
        audio::{RouteReading, peak, valid_channels},
    },
};
use pipewire::{
    node::NodeChangeMask,
    spa::{
        pod::Pod,
        sys,
        utils::{Id, dict::DictRef},
    },
};

use super::Connections;
use crate::{
    inventory::{AudioReading, AudioState},
    platform::linux::sysfs::{DirectoryWitness, UsbWitness},
};

#[derive(Default)]
pub(super) struct Graph {
    pub(super) clients: BTreeMap<u32, bool>,
    cards: BTreeMap<u32, Card>,
    profiles: BTreeMap<u32, u32>,
    nodes: BTreeMap<u32, Node>,
    links: BTreeMap<u32, (u32, u32)>,
    unclassified_links: BTreeSet<u32>,
    card_instances: BTreeMap<u32, u64>,
    instance: u64,
    needs_recheck: bool,
    associations: BTreeMap<u32, Association>,
    route_requests: BTreeSet<u32>,
    registry_had_removal: bool,
    routes: BTreeMap<(u32, u32, bool), Route>,
    /// `node.name` of each observed node, compared only with the system default.
    names: BTreeMap<u32, String>,
    /// REF-047: the `default` metadata object and its `default.audio.sink`
    /// (a `node.name`). Never used to associate nodes with the headset.
    default_metadata: Option<u32>,
    default_sink: Option<String>,
}

#[derive(Clone)]
pub(super) struct Card {
    alsa_index: u32,
    bus_path: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Endpoint {
    card: u32,
    alsa_index: Option<u32>,
    role: AudioRole,
    profile_device: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Route {
    index: Option<u32>,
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
        index: field(sys::SPA_PARAM_ROUTE_index)
            .and_then(|value| value.get_int().ok())
            .and_then(|value| value.try_into().ok()),
        profile_device: field(sys::SPA_PARAM_ROUTE_device)?
            .get_int()
            .ok()?
            .try_into()
            .ok()?,
        input,
        availability,
    })
}

pub(super) fn profile_index(pod: &Pod) -> Option<u32> {
    pod.as_object()
        .ok()?
        .find_prop(Id(sys::SPA_PARAM_PROFILE_index))?
        .value()
        .get_int()
        .ok()?
        .try_into()
        .ok()
}

struct Node {
    registered_with: u64,
    endpoint: Option<Endpoint>,
    binding: NodeBinding,
    levels: Option<Levels>,
    last_nonzero: Option<Vec<f64>>,
    observation: Option<ObservedNode>,
}

impl Node {
    fn invalidate_levels(&mut self, _reason: &'static str) {
        #[cfg(test)]
        if self
            .observation
            .as_ref()
            .is_some_and(|observed| observed.context.role == AudioRole::Microphone)
            && std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").is_ok()
        {
            eprintln!("readback: observation invalidated ({_reason})");
        }
        self.observation = None;
        self.levels = None;
        self.last_nonzero = None;
    }
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Levels {
    channels: Option<Vec<f64>>,
    muted: Option<bool>,
}

impl Levels {
    pub(super) fn as_reading(&self, instance: u32, revision: u32) -> Option<RouteReading> {
        Some(RouteReading {
            instance,
            revision,
            gains: self.channels.clone()?,
            muted: self.muted?,
        })
    }
}

pub(super) fn levels(pod: &Pod) -> Option<Levels> {
    let object = pod.as_object().ok()?;
    let channels = object
        .find_prop(Id(sys::SPA_PROP_channelVolumes))
        .and_then(|field| linear_channels(field.value()));
    let muted = object
        .find_prop(Id(sys::SPA_PROP_mute))
        .and_then(|field| field.value().get_bool().ok());
    (channels.is_some() || muted.is_some()).then_some(Levels { channels, muted })
}

fn linear_channels(pod: &Pod) -> Option<Vec<f64>> {
    // as_bytes() omits external eight-byte padding. A mono pod has a four-byte
    // tail, so feeding it to a deserializer for padded POD streams loses the value.
    let raw = pod.as_bytes();
    let array_type = u32::from_ne_bytes(raw.get(4..8)?.try_into().ok()?);
    let value_size = u32::from_ne_bytes(raw.get(8..12)?.try_into().ok()?);
    let value_type = u32::from_ne_bytes(raw.get(12..16)?.try_into().ok()?);
    let payload = raw.get(16..)?;
    if array_type != sys::SPA_TYPE_Array
        || value_type != sys::SPA_TYPE_Float
        || value_size != 4
        || !(4..=256).contains(&payload.len())
        || !payload.len().is_multiple_of(4)
    {
        return None;
    }
    let values: Vec<f64> = payload
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f64::from(f32::from_ne_bytes(*bytes)))
        .collect();
    valid_channels(&values).then_some(values)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct NodeContext {
    generation: u32,
    card: u32,
    role: AudioRole,
    route: Option<u32>,
    profile_device: Option<u32>,
    active: bool,
}

struct ObservedNode {
    context: NodeContext,
    instance: u32,
    revision: u32,
}

static AUDIO_INSTANCE: AtomicU32 = AtomicU32::new(0);

fn next_instance() -> u32 {
    AUDIO_INSTANCE
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |previous| {
            previous.checked_add(1)
        })
        .expect("identidades de áudio esgotadas")
        + 1
}

enum NodeBinding {
    Unobserved,
    Pending {
        card: u32,
        witness: Option<DirectoryWitness>,
    },
    Bound {
        card: u32,
        instance: u64,
    },
    Retired,
}

enum Association {
    Pending(InitialEvidence),
    Anchored {
        witness: AlsaWitness,
        owner: Option<DeviceId>,
    },
    Retired,
}

#[derive(Default)]
struct InitialEvidence {
    card: Option<DirectoryWitness>,
    usb: Option<UsbLocation>,
}

impl InitialEvidence {
    fn available(&self) -> bool {
        self.card.is_some() || self.usb.is_some()
    }

    fn confirms(&self, current: &AlsaWitness) -> bool {
        self.available()
            && self
                .card
                .as_ref()
                .is_none_or(|card| card.id == current.card.id)
            && self.usb.as_ref().is_none_or(|usb| {
                usb.path == current.usb_path
                    && usb.witness.token == current.usb.token
                    && usb.witness.directory.id == current.usb.directory.id
            })
    }
}

struct UsbLocation {
    path: String,
    witness: UsbWitness,
    bus_path: Option<String>,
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

    pub(super) fn update_card(&mut self, id: u32, new: Option<Card>) {
        self.observe_card(id, new, initial_association);
    }

    fn observe_card(
        &mut self,
        id: u32,
        new: Option<Card>,
        probe: impl FnOnce(&Card) -> Association,
    ) -> bool {
        let Some(mut new) = new else {
            if self.cards.remove(&id).is_some() {
                self.retire_card(id);
            }
            return false;
        };
        match self.cards.get(&id) {
            Some(prior) => {
                let conflicting_path = prior
                    .bus_path
                    .as_ref()
                    .zip(new.bus_path.as_ref())
                    .is_some_and(|(initial, latest)| initial != latest);
                if prior.alsa_index != new.alsa_index || conflicting_path {
                    self.retire_card(id);
                } else if new.bus_path.is_none() {
                    new.bus_path.clone_from(&prior.bus_path);
                }
            }
            None if !self.associations.contains_key(&id) => {
                let association = probe(&new);
                let observed = matches!(association, Association::Anchored { .. });
                if observed {
                    self.route_requests.insert(id);
                }
                self.associations.insert(id, association);
                self.cards.insert(id, new);
                return observed;
            }
            _ => {}
        }
        self.cards.insert(id, new);
        false
    }

    fn retire_card(&mut self, id: u32) {
        self.associations.insert(id, Association::Retired);
        self.route_requests.remove(&id);
        self.routes.retain(|&(card, _, _), _| card != id);
    }

    /// The card announced new params: its profile and routes must be read again.
    pub(super) fn request_routes(&mut self, id: u32) {
        if self.can_observe_routes(id) {
            self.route_requests.insert(id);
        }
    }

    pub(super) fn take_route_requests(&mut self) -> BTreeSet<u32> {
        let mut requests = std::mem::take(&mut self.route_requests);
        requests.retain(|&id| self.can_observe_routes(id));
        requests
    }

    pub(super) fn finish_initial_registry(&mut self) {
        // A synchronized, uninterrupted initial registry may list a node before its card.
        // Only nodes still waiting for their first properties can use the complete view.
        if !self.registry_had_removal {
            for node in self.nodes.values_mut() {
                if matches!(node.binding, NodeBinding::Unobserved) {
                    node.registered_with = self.instance;
                }
            }
        }
    }

    pub(super) fn register_node(&mut self, id: u32) {
        self.nodes.entry(id).or_insert(Node {
            registered_with: self.instance,
            endpoint: None,
            binding: NodeBinding::Unobserved,
            levels: None,
            last_nonzero: None,
            observation: None,
        });
    }

    pub(super) fn register_link(&mut self, id: u32, props: Option<&DictRef>) {
        if let Some(ends) = props.and_then(|props| {
            let output = props.get("link.output.node")?.parse().ok()?;
            let input = props.get("link.input.node")?.parse().ok()?;
            Some((output, input))
        }) {
            self.unclassified_links.remove(&id);
            self.links.insert(id, ends);
        } else {
            self.links.remove(&id);
            self.unclassified_links.insert(id);
        }
    }

    pub(super) fn has_links(&self, node: u32) -> bool {
        !self.unclassified_links.is_empty()
            || self
                .links
                .values()
                .any(|&(output, input)| node == output || node == input)
    }

    pub(super) fn capture_link(&self, source: u32, capture: u32) -> Option<bool> {
        if !self.unclassified_links.is_empty() {
            return None;
        }
        let mut connected = false;
        for &(output, input) in self.links.values() {
            if [source, capture].contains(&output) || [source, capture].contains(&input) {
                if output != source || input != capture || connected {
                    return None;
                }
                connected = true;
            }
        }
        Some(connected)
    }

    pub(super) fn update_node(&mut self, id: u32, observed: Option<Endpoint>) {
        self.observe_node(id, observed, alsa_directory);
    }

    pub(super) fn update_node_info(
        &mut self,
        id: u32,
        changes: NodeChangeMask,
        props: Option<&DictRef>,
    ) {
        if changes.contains(NodeChangeMask::PROPS) {
            self.update_node(id, props.and_then(endpoint));
            self.update_node_name(id, props.and_then(|props| props.get("node.name")));
        }
    }

    pub(super) fn update_node_name(&mut self, id: u32, name: Option<&str>) {
        match name {
            Some(name) => self.names.insert(id, name.to_owned()),
            None => self.names.remove(&id),
        };
    }

    /// REF-047: starts following a new `default` metadata object; its
    /// properties arrive next, so the previous default is no longer known.
    pub(super) fn watch_default_metadata(&mut self, id: u32) {
        self.default_metadata = Some(id);
        self.default_sink = None;
    }

    /// A `property` event of the `default` metadata on the core subject. A
    /// missing key removes every property; a missing value removes the key.
    pub(super) fn update_default_metadata(&mut self, key: Option<&str>, value: Option<&str>) {
        match key {
            None => self.default_sink = None,
            Some("default.audio.sink") => self.default_sink = value.and_then(default_sink_name),
            Some(_) => {}
        }
    }

    fn observe_node(
        &mut self,
        id: u32,
        observed: Option<Endpoint>,
        pin_alsa: impl FnOnce(u32) -> Option<DirectoryWitness>,
    ) {
        self.register_node(id);
        let node = self.nodes.get_mut(&id).expect("nó registrado");
        if observed != node.endpoint {
            node.invalidate_levels("endpoint-properties");
        }
        let Some(endpoint) = observed else {
            node.endpoint = None;
            return;
        };
        let current_instance = self.card_instances.get(&endpoint.card).copied();
        match &node.binding {
            NodeBinding::Unobserved => {
                node.binding = match current_instance {
                    Some(instance) if instance <= node.registered_with => NodeBinding::Bound {
                        card: endpoint.card,
                        instance,
                    },
                    // A node arriving before its card can only recover with a separate kernel
                    // reference taken before the card was seen. Never pin a late replacement.
                    instance => NodeBinding::Pending {
                        card: endpoint.card,
                        witness: instance
                            .is_none()
                            .then(|| endpoint.alsa_index.and_then(pin_alsa))
                            .flatten(),
                    },
                };
            }
            NodeBinding::Pending { card, .. } if *card != endpoint.card => {
                node.binding = NodeBinding::Retired;
            }
            NodeBinding::Bound { card, instance }
                if *card != endpoint.card || Some(*instance) != current_instance =>
            {
                node.binding = NodeBinding::Retired;
            }
            _ => {}
        }
        node.endpoint = (!matches!(node.binding, NodeBinding::Retired)).then_some(endpoint);
    }

    pub(super) fn update_levels(&mut self, id: u32, instance: u32, levels: Option<Levels>) {
        let Some(node) = self.nodes.get_mut(&id) else {
            return;
        };
        if let Some(observation) = &mut node.observation
            && observation.context.active
            && observation.instance == instance
        {
            // A Props notification can carry just one changed property.
            // Carry the other field only within this verified observation.
            let levels = levels.map(|mut next| {
                if let Some(previous) = &node.levels {
                    if next.channels.is_none() {
                        next.channels.clone_from(&previous.channels);
                    }
                    next.muted = next.muted.or(previous.muted);
                }
                next
            });
            if node.levels == levels {
                return;
            }
            observation.revision = observation
                .revision
                .checked_add(1)
                .expect("revisão de nó de áudio esgotada");
            node.levels = levels;
            if let Some(channels) = node
                .levels
                .as_ref()
                .and_then(|level| level.channels.as_ref())
                && peak(channels) > 0.0
            {
                node.last_nonzero = Some(channels.clone());
            }
        }
    }

    pub(super) fn active_level_instances(&self) -> impl Iterator<Item = (u32, u32)> {
        self.nodes.iter().filter_map(|(&id, node)| {
            let observation = node.observation.as_ref()?;
            observation
                .context
                .active
                .then_some((id, observation.instance))
        })
    }

    pub(super) fn confirmed_levels(&self, id: u32, instance: u32) -> Option<RouteReading> {
        let node = self.nodes.get(&id)?;
        let observation = node.observation.as_ref()?;
        if !observation.context.active || observation.instance != instance {
            return None;
        }
        node.levels
            .as_ref()?
            .as_reading(instance, observation.revision)
    }

    pub(super) fn microphone_unmuted(&self, id: u32, instance: u32) -> bool {
        self.nodes.get(&id).is_some_and(|node| {
            node.observation.as_ref().is_some_and(|observed| {
                observed.context.active
                    && observed.context.role == AudioRole::Microphone
                    && observed.instance == instance
            }) && node.levels.as_ref().is_some_and(|levels| {
                levels.muted == Some(false)
                    && levels
                        .channels
                        .as_ref()
                        .is_some_and(|channels| channels.len() == 1)
            })
        })
    }

    #[cfg(test)]
    pub(super) fn add_virtual_test_source(&mut self, id: u32, instance: u32) {
        self.register_node(id);
        let node = self.nodes.get_mut(&id).unwrap();
        node.observation = Some(ObservedNode {
            context: NodeContext {
                generation: 1,
                card: 0,
                role: AudioRole::Microphone,
                route: Some(0),
                profile_device: Some(0),
                active: true,
            },
            instance,
            revision: 1,
        });
        node.levels = Some(Levels {
            channels: Some(vec![1.0]),
            muted: Some(false),
        });
    }

    pub(super) fn invalidate_level_instance(&mut self, id: u32, instance: u32) {
        if let Some(node) = self.nodes.get_mut(&id)
            && node
                .observation
                .as_ref()
                .is_some_and(|observation| observation.instance == instance)
        {
            node.invalidate_levels("failed-readback");
        }
    }

    pub(super) fn update_route(&mut self, card: u32, route: Option<Route>) {
        let Some(route) = route else {
            // Sem o POD, o ordinal da enumeração não identifica a rota removida.
            self.profile_changed(card);
            return;
        };
        let key = (card, route.profile_device, route.input);
        let previous = self.routes.insert(key, route);
        let context = |route: Route| {
            (
                route.index,
                route.availability == ServiceStatus::Unavailable,
            )
        };
        if previous.map(context) == Some(context(route)) {
            return;
        }
        for node in self.nodes.values_mut() {
            if node.endpoint.is_some_and(|endpoint| {
                endpoint.card == card
                    && Some(route.profile_device) == endpoint.profile_device
                    && route.input == (endpoint.role == AudioRole::Microphone)
            }) {
                node.invalidate_levels("route-properties");
            }
        }
    }

    pub(super) fn profile_changed(&mut self, card: u32) {
        self.routes.retain(|&(id, _, _), _| id != card);
        for node in self
            .nodes
            .values_mut()
            .filter(|node| node.endpoint.is_some_and(|endpoint| endpoint.card == card))
        {
            node.invalidate_levels("card-profile-or-missing-route");
        }
    }

    pub(super) fn observe_profile(&mut self, card: u32, profile: Option<u32>) -> bool {
        if let Some(index) = profile {
            if self.profiles.insert(card, index) == Some(index) {
                return false;
            }
        } else {
            self.profiles.remove(&card);
        }
        self.profile_changed(card);
        true
    }

    pub(super) fn can_observe_routes(&self, id: u32) -> bool {
        matches!(
            self.associations.get(&id),
            Some(Association::Anchored { .. })
        )
    }

    pub(super) fn remove(&mut self, id: u32) {
        self.registry_had_removal = true;
        self.clients.remove(&id);
        self.nodes.remove(&id);
        self.names.remove(&id);
        if self.default_metadata == Some(id) {
            self.default_metadata = None;
            self.default_sink = None;
        }
        self.links.remove(&id);
        self.unclassified_links.remove(&id);
        self.cards.remove(&id);
        self.profiles.remove(&id);
        self.card_instances.remove(&id);
        self.associations.remove(&id);
        self.route_requests.remove(&id);
        self.routes.retain(|&(card, _, _), _| card != id);
        for node in self.nodes.values_mut() {
            if matches!(node.binding, NodeBinding::Pending { card, .. } | NodeBinding::Bound { card, .. } if card == id)
            {
                node.binding = NodeBinding::Retired;
                node.endpoint = None;
                node.invalidate_levels("removed-card");
            }
        }
    }

    pub(super) fn current_snapshot(&mut self, targets: &Connections) -> (AudioState, bool) {
        let snapshot = self.snapshot(targets, current_witness);
        (snapshot, self.needs_recheck)
    }

    fn snapshot(
        &mut self,
        targets: &Connections,
        resolve: impl Fn(&Card) -> Option<AlsaWitness>,
    ) -> AudioState {
        let mut confirmed = BTreeMap::new();
        self.needs_recheck = false;
        for (&id, card) in &self.cards {
            let Some(association) = self.associations.get_mut(&id) else {
                continue;
            };
            match association {
                Association::Anchored { witness, owner } => {
                    let Some(target) = targets
                        .get(&witness.usb_path)
                        .filter(|target| target.incarnation == witness.usb.token)
                    else {
                        continue;
                    };
                    if owner.as_ref().is_some_and(|bound| *bound != target.id) {
                        *association = Association::Retired;
                        continue;
                    }
                    let Some(current) = resolve(card) else {
                        self.needs_recheck = true;
                        continue;
                    };
                    if !witness.same_connection(&current) {
                        *association = Association::Retired;
                        continue;
                    }
                    *owner = Some(target.id.clone());
                    confirmed.insert(id, (target.id.clone(), target.generation));
                }
                Association::Pending(evidence) if evidence.available() && !targets.is_empty() => {
                    let Some(current) = resolve(card) else {
                        self.needs_recheck = true;
                        continue;
                    };
                    if !evidence.confirms(&current) {
                        *association = Association::Retired;
                        continue;
                    }
                    let Some(target) = targets
                        .get(&current.usb_path)
                        .filter(|target| target.incarnation == current.usb.token)
                    else {
                        continue;
                    };
                    confirmed.insert(id, (target.id.clone(), target.generation));
                    self.route_requests.insert(id);
                    *association = Association::Anchored {
                        witness: current,
                        owner: Some(target.id.clone()),
                    };
                }
                Association::Pending(_) | Association::Retired => {}
            }
        }
        for &id in confirmed.keys() {
            if let Some(Association::Anchored { witness, .. }) = self.associations.get(&id) {
                reconcile_nodes(
                    &mut self.nodes,
                    id,
                    self.card_instances.get(&id).copied(),
                    witness,
                );
            }
        }
        let mut endpoints = Vec::new();
        let mut desired = BTreeMap::new();
        let owners: BTreeMap<_, _> = confirmed
            .values()
            .map(|(id, generation)| (id.as_str(), (id, generation)))
            .collect();
        for (device, generation) in owners.into_values() {
            for role in [
                AudioRole::GamePlayback,
                AudioRole::ChatPlayback,
                AudioRole::Microphone,
            ] {
                let mut matches = self.nodes.iter().filter_map(|(&id, node)| {
                    let NodeBinding::Bound { card, instance } = node.binding else {
                        return None;
                    };
                    let endpoint = node.endpoint.as_ref()?;
                    (self.card_instances.get(&card) == Some(&instance)
                        && endpoint.alsa_index.is_none_or(|index| {
                            self.cards
                                .get(&card)
                                .is_some_and(|alsa| alsa.alsa_index == index)
                        })
                        && confirmed
                            .get(&card)
                            .is_some_and(|(id, current)| id == device && current == generation)
                        && endpoint.role == role)
                        .then_some((id, endpoint))
                });
                let Some((node_id, node)) = matches.next() else {
                    continue;
                };
                if matches.next().is_some()
                    || endpoints.iter().any(|endpoint: &AudioEndpoint| {
                        endpoint.id == *device && endpoint.role == role
                    })
                {
                    continue;
                }
                let active = node.profile_device.and_then(|profile_device| {
                    self.routes
                        .get(&(node.card, profile_device, role == AudioRole::Microphone))
                });
                desired.insert(
                    node_id,
                    (
                        device.clone(),
                        NodeContext {
                            generation: *generation,
                            card: node.card,
                            role,
                            route: active.and_then(|route| route.index),
                            profile_device: node.profile_device,
                            active: active.is_some_and(|route| {
                                route.availability != ServiceStatus::Unavailable
                            }),
                        },
                    ),
                );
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
        let mut levels = Vec::new();
        for (&id, node) in &mut self.nodes {
            let Some((device, context)) = desired.remove(&id) else {
                node.invalidate_levels("no-matching-endpoint");
                continue;
            };
            if !node
                .observation
                .as_ref()
                .is_some_and(|observation| observation.context == context)
            {
                node.observation = Some(ObservedNode {
                    context,
                    instance: next_instance(),
                    revision: 1,
                });
                node.levels = None;
                node.last_nonzero = None;
            }
            let Some(observation) = &node.observation else {
                continue;
            };
            let params = node.levels.as_ref();
            levels.push(AudioReading {
                id: device,
                generation: context.generation,
                writable: false,
                system_default: context.role != AudioRole::Microphone
                    && self
                        .default_sink
                        .as_ref()
                        .is_some_and(|sink| self.names.get(&id) == Some(sink)),
                #[cfg(test)]
                idle: self.unclassified_links.is_empty()
                    && !self
                        .links
                        .values()
                        .any(|&(out, input)| out == id || input == id),
                last_nonzero: node.last_nonzero.clone(),
                node: None,
                route: AstroAudioRoute {
                    role: context.role,
                    instance: observation.instance,
                    revision: observation.revision,
                    channels: params.and_then(|p| p.channels.clone()),
                    reference_percent: params
                        .and_then(|p| p.channels.as_deref())
                        .map(|values| peak(values) * 100.0),
                    muted: params.and_then(|p| p.muted),
                    access: AstroAccess::unavailable(if params.is_some() {
                        Availability::Available
                    } else {
                        Availability::TemporarilyUnavailable
                    }),
                    mute_access: AstroAccess::unavailable(
                        if params.and_then(|p| p.muted).is_some() {
                            Availability::Available
                        } else {
                            Availability::TemporarilyUnavailable
                        },
                    ),
                },
            });
        }
        AudioState {
            pipewire: Some(ServiceStatus::Available),
            wireplumber: Some(if self.clients.values().any(|&seen| seen) {
                ServiceStatus::Available
            } else {
                ServiceStatus::Unknown
            }),
            endpoints,
            levels,
        }
    }
}

fn reconcile_nodes(
    nodes: &mut BTreeMap<u32, Node>,
    card: u32,
    instance: Option<u64>,
    witness: &AlsaWitness,
) {
    let Some(instance) = instance else { return };
    for node in nodes.values_mut() {
        if let NodeBinding::Pending {
            card: expected,
            witness: Some(early_alsa),
        } = &node.binding
            && *expected == card
            && node.endpoint.is_some()
        {
            node.binding = if early_alsa.id == witness.card.id {
                NodeBinding::Bound { card, instance }
            } else {
                NodeBinding::Retired
            };
        }
    }
}

fn alsa_path(index: u32) -> PathBuf {
    PathBuf::from(format!("/sys/class/sound/card{index}"))
}

fn alsa_directory(index: u32) -> Option<DirectoryWitness> {
    DirectoryWitness::open(&alsa_path(index))
}

fn usb_location(interface: &udev::Device) -> Option<UsbLocation> {
    let usb = interface
        .parent_with_subsystem_devtype("usb", "usb_device")
        .ok()??;
    let path = usb.syspath().to_str()?.to_owned();
    let witness = UsbWitness::open(&usb)?;
    let bus_path = interface
        .property_value("ID_PATH")
        .and_then(|value| value.to_str())
        .map(str::to_owned);
    Some(UsbLocation {
        path,
        witness,
        bus_path,
    })
}

fn usb_for_alsa(index: u32, alsa: &DirectoryWitness) -> Option<UsbLocation> {
    let path = alsa_path(index);
    let parent = std::fs::canonicalize(path.join("device")).ok()?;
    let interface = udev::Device::from_syspath(&parent).ok()?;
    let usb = usb_location(&interface)?;
    alsa.matches(&path).then_some(usb)
}

fn usb_at_bus_path(path: &str) -> Option<UsbLocation> {
    let mut enumerator = udev::Enumerator::new().ok()?;
    enumerator.match_subsystem("usb").ok()?;
    enumerator.match_property("ID_PATH", path).ok()?;
    let devices = enumerator.scan_devices().ok()?;
    let mut interfaces = devices.filter(|interface| {
        interface
            .devtype()
            .is_some_and(|value| value == "usb_interface")
            && interface
                .property_value("ID_PATH")
                .is_some_and(|value| value == path)
    });
    let interface = interfaces.next()?;
    if interfaces.next().is_some() {
        return None;
    }
    usb_location(&interface)
}

fn bus_matches(card: &Card, location: &UsbLocation) -> bool {
    card.bus_path
        .as_ref()
        .is_none_or(|expected| location.bus_path.as_ref() == Some(expected))
}

fn anchor(card: DirectoryWitness, usb: UsbLocation) -> AlsaWitness {
    AlsaWitness {
        card,
        usb_path: usb.path,
        usb: usb.witness,
    }
}

fn current_witness(card: &Card) -> Option<AlsaWitness> {
    let alsa = alsa_directory(card.alsa_index)?;
    let usb = usb_for_alsa(card.alsa_index, &alsa)?;
    bus_matches(card, &usb).then(|| anchor(alsa, usb))
}

fn initial_association(card: &Card) -> Association {
    let mut alsa = alsa_directory(card.alsa_index);
    if let Some(location) = alsa
        .as_ref()
        .and_then(|pin| usb_for_alsa(card.alsa_index, pin))
    {
        if bus_matches(card, &location) {
            return Association::Anchored {
                witness: anchor(alsa.expect("diretório observado"), location),
                owner: None,
            };
        }
        if location.bus_path.is_some() {
            // A different known port already occupies this ALSA index.
            alsa = None;
        }
    }
    let usb = card.bus_path.as_deref().and_then(usb_at_bus_path);
    Association::Pending(InitialEvidence { card: alsa, usb })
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
            .map(|alsa_index| Card {
                alsa_index,
                bus_path: props.get("device.bus-path").map(str::to_owned),
            })
    })
    .flatten()
}

/// `default.audio.sink` holds `{"name": "<node.name>"}` (type `Spa:String:JSON`).
fn default_sink_name(value: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(value).ok()?;
    value.get("name")?.as_str().map(str::to_owned)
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
        alsa_index: props
            .get("api.alsa.path")
            .and_then(|path| path.strip_prefix("hw:")?.split(',').next()?.parse().ok()),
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

    fn fixture_card() -> Card {
        Card {
            alsa_index: 0,
            bus_path: None,
        }
    }

    fn anchored(root: &Path, token: &str) -> Association {
        Association::Anchored {
            witness: witness(root, token).expect("fixture completa"),
            owner: None,
        }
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
        assert!(graph.observe_card(10, Some(fixture_card()), |_| anchored(root, token)));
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
                    alsa_index: Some(0),
                    role,
                    profile_device: Some(index),
                }),
            );
            graph.routes.insert(
                (10, index, input),
                Route {
                    index: Some(index),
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
    fn mono_and_stereo_channel_arrays_do_not_require_padding_in_the_pod_slice() {
        use pipewire::spa::pod::{Value, ValueArray, serialize::PodSerializer};
        use std::io::Cursor;
        for (input, output) in [
            (vec![1.0_f32], Some(vec![1.0])),
            (vec![1.25_f32, 0.0], Some(vec![1.25, 0.0])),
            (vec![-1.0_f32], None),
            (vec![f32::NAN], None),
        ] {
            let (data, _) = PodSerializer::serialize(
                Cursor::new(Vec::new()),
                &Value::ValueArray(ValueArray::Float(input)),
            )
            .unwrap();
            let padding_safe = data.into_inner();
            assert_eq!(
                linear_channels(Pod::from_bytes(&padding_safe).unwrap()),
                output
            );
        }
    }

    fn game_levels(amount: f64) -> Option<Levels> {
        Some(Levels {
            channels: Some(vec![amount, 0.90]),
            muted: Some(false),
        })
    }

    #[test]
    fn a_partial_props_change_keeps_the_other_field_only_in_the_same_observation() {
        let root = test_directories();
        let mut graph = Graph::default();
        assert!(graph.observe_profile(10, Some(0)));
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let targets = targets_for("usb-a");
        let instance = graph.snapshot(&targets, resolve).levels[0].route.instance;
        graph.update_levels(11, instance, game_levels(1.0));
        let gain = Some(Levels {
            channels: Some(vec![0.99, 0.891]),
            muted: None,
        });
        graph.update_levels(11, instance, gain.clone());
        assert_eq!(
            graph
                .confirmed_levels(11, instance)
                .map(|level| (level.gains, level.muted)),
            Some((vec![0.99, 0.891], false)),
        );
        assert!(!graph.observe_profile(10, Some(0)));
        assert!(graph.confirmed_levels(11, instance).is_some());

        assert!(graph.observe_profile(10, Some(1)));
        graph.update_route(
            10,
            Some(Route {
                index: Some(0),
                profile_device: 0,
                input: false,
                availability: ServiceStatus::Available,
            }),
        );
        let replacement = graph.snapshot(&targets, resolve).levels[0].route.instance;
        assert_ne!(replacement, instance);
        graph.update_levels(11, instance, game_levels(1.0));
        graph.update_levels(11, replacement, gain);
        assert!(graph.confirmed_levels(11, replacement).is_none());
    }

    #[test]
    fn capture_requires_the_only_link_to_be_the_expected_source_to_the_owned_stream() {
        let mut graph = Graph::default();
        assert_eq!(graph.capture_link(11, 20), Some(false));
        graph.links.insert(1, (11, 20));
        assert_eq!(graph.capture_link(11, 20), Some(true));
        graph.links.insert(2, (11, 21));
        assert_eq!(graph.capture_link(11, 20), None);
        graph.remove(2);
        graph.links.insert(3, (12, 20));
        assert_eq!(graph.capture_link(11, 20), None);
        graph.remove(3);
        graph.register_link(4, None);
        assert_eq!(graph.capture_link(11, 20), None);
        graph.remove(4);
        graph.remove(1);
        assert_eq!(graph.capture_link(11, 20), Some(false));
    }

    #[test]
    fn late_props_are_rejected_after_a_profile_change_and_reused_node_id() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let targets = targets_for("usb-a");
        let initial = graph.snapshot(&targets, resolve).levels.remove(0).route;
        assert_eq!(initial.channels, None);
        assert_eq!(
            graph.active_level_instances().next(),
            Some((11, initial.instance))
        );
        graph.update_levels(11, initial.instance, game_levels(1.20));
        let observed = graph.snapshot(&targets, resolve).levels.remove(0).route;
        assert_eq!(observed.instance, initial.instance);
        assert!(observed.revision > initial.revision);
        assert_eq!(observed.reference_percent, Some(120.0));
        assert_eq!(observed.muted, Some(false));
        assert!(!observed.access.can_write);

        graph.profile_changed(10);
        graph.update_route(
            10,
            Some(Route {
                index: Some(0),
                profile_device: 0,
                input: false,
                availability: ServiceStatus::Available,
            }),
        );
        let changed = graph.snapshot(&targets, resolve).levels.remove(0).route;
        assert_ne!(changed.instance, initial.instance);
        graph.update_levels(11, initial.instance, game_levels(1.20));
        assert_eq!(graph.snapshot(&targets, resolve).levels[0].route, changed);
        assert_eq!(changed.channels, None);
        graph.update_levels(11, changed.instance, game_levels(0.95));
        assert_eq!(
            graph.snapshot(&targets, resolve).levels[0]
                .route
                .reference_percent,
            Some(95.0)
        );

        graph.remove(11);
        graph.register_node(11);
        graph.update_node(
            11,
            Some(Endpoint {
                profile_device: Some(0),
                ..game_node()
            }),
        );
        let replacement = graph.snapshot(&targets, resolve).levels.remove(0).route;
        assert_ne!(replacement.instance, changed.instance);
        graph.update_levels(11, changed.instance, game_levels(0.95));
        assert_eq!(
            graph.snapshot(&targets, resolve).levels[0].route,
            replacement
        );
        graph.update_levels(11, replacement.instance, game_levels(1.0));
        assert_eq!(
            graph.snapshot(&targets, resolve).levels[0]
                .route
                .reference_percent,
            Some(100.0)
        );
    }

    #[test]
    fn a_node_params_event_does_not_replace_registered_endpoint_properties() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let targets = targets_for("usb-a");
        let initial = graph.snapshot(&targets, resolve);
        let instance = initial.levels[2].route.instance;
        graph.update_levels(
            13,
            instance,
            Some(Levels {
                channels: Some(vec![1.0]),
                muted: Some(false),
            }),
        );
        let empty = pipewire::properties::properties! { "node.latency" => "256/16000" };
        graph.update_node_info(13, NodeChangeMask::PARAMS, Some(empty.dict()));
        graph.update_node_info(13, NodeChangeMask::STATE, None);
        let after = graph.snapshot(&targets, resolve);
        assert_eq!(after.levels[2].route.instance, instance);
        assert!(graph.microphone_unmuted(13, instance));

        graph.update_node_info(13, NodeChangeMask::PROPS, Some(empty.dict()));
        let after = graph.snapshot(&targets, resolve);
        assert!(
            after
                .levels
                .iter()
                .all(|reading| reading.route.role != AudioRole::Microphone)
        );
        assert!(!graph.microphone_unmuted(13, instance));
    }

    #[test]
    fn the_system_default_output_marks_only_the_headset_playback_node_with_that_name() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        for (id, name) in [
            (11, "a50.stereo-game"),
            (12, "a50.stereo-chat"),
            (13, "a50.mono-chat"),
        ] {
            graph.update_node_name(id, Some(name));
        }
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let targets = targets_for("usb-a");
        let defaults = |graph: &mut Graph| {
            graph
                .snapshot(&targets, resolve)
                .levels
                .iter()
                .filter(|reading| reading.system_default)
                .map(|reading| reading.route.role)
                .collect::<Vec<_>>()
        };
        let sink = |name: &str| format!(r#"{{"name":"{name}"}}"#);
        assert!(
            defaults(&mut graph).is_empty(),
            "sem metadado, nada é marcado"
        );

        graph.watch_default_metadata(40);
        graph.update_default_metadata(Some("default.audio.sink"), Some(&sink("a50.stereo-chat")));
        assert_eq!(defaults(&mut graph), [AudioRole::ChatPlayback]);
        // Only the effective default counts, not the configured one.
        graph.update_default_metadata(
            Some("default.configured.audio.sink"),
            Some(&sink("a50.stereo-game")),
        );
        assert_eq!(defaults(&mut graph), [AudioRole::ChatPlayback]);
        graph.update_default_metadata(Some("default.audio.sink"), Some(&sink("a50.stereo-game")));
        assert_eq!(defaults(&mut graph), [AudioRole::GamePlayback]);

        for value in [
            Some(sink("a50.mono-chat")),
            Some(sink("alsa_output.pci-0000_00_1f.3.analog-stereo")),
            Some("a50.stereo-chat".into()),
            None,
        ] {
            graph.update_default_metadata(
                Some("default.audio.sink"),
                Some(&sink("a50.stereo-chat")),
            );
            graph.update_default_metadata(Some("default.audio.sink"), value.as_deref());
            assert!(defaults(&mut graph).is_empty(), "{value:?}");
        }

        let chat = |graph: &mut Graph| {
            graph.update_default_metadata(
                Some("default.audio.sink"),
                Some(&sink("a50.stereo-chat")),
            );
        };
        chat(&mut graph);
        graph.update_default_metadata(None, None);
        assert!(
            defaults(&mut graph).is_empty(),
            "todas as propriedades removidas"
        );
        chat(&mut graph);
        graph.update_node_name(12, Some("a50.renamed"));
        assert!(defaults(&mut graph).is_empty(), "o nó mudou de nome");
        graph.update_node_name(12, Some("a50.stereo-chat"));
        assert_eq!(defaults(&mut graph), [AudioRole::ChatPlayback]);
        graph.remove(40);
        assert!(
            defaults(&mut graph).is_empty(),
            "o objeto de metadados saiu"
        );
    }

    #[test]
    fn a_route_refresh_keeps_all_instances_until_an_actual_destination_changes() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let targets = targets_for("usb-a");
        let initial = graph.snapshot(&targets, resolve);
        let microphone = graph.routes[&(10, 2, true)];
        // The same destination can be returned as the only param in a subscription update.
        graph.update_route(10, Some(microphone));
        graph.update_route(
            10,
            Some(Route {
                availability: ServiceStatus::Available,
                ..microphone
            }),
        );
        let updated = graph.snapshot(&targets, resolve);
        assert_eq!(updated.levels, initial.levels);

        graph.update_route(
            10,
            Some(Route {
                index: Some(9),
                ..microphone
            }),
        );
        let reconnected = graph.snapshot(&targets, resolve);
        assert_eq!(reconnected.levels[..2], initial.levels[..2]);
        assert_ne!(
            reconnected.levels[2].route.instance,
            initial.levels[2].route.instance
        );
    }

    #[test]
    fn late_props_are_rejected_after_a_route_changes_and_returns_in_one_batch() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let targets = targets_for("usb-a");
        let initial = graph.snapshot(&targets, resolve).levels.remove(0).route;
        let first_route = graph.routes[&(10, 0, false)];
        graph.update_route(10, Some(first_route));
        assert_eq!(graph.snapshot(&targets, resolve).levels[0].route, initial);
        graph.update_route(10, None);
        graph.update_route(10, Some(first_route));
        let changed = graph.snapshot(&targets, resolve).levels.remove(0).route;
        assert_ne!(changed.instance, initial.instance);
        graph.update_levels(11, initial.instance, game_levels(1.20));
        assert_eq!(graph.snapshot(&targets, resolve).levels[0].route, changed);
        graph.update_levels(11, changed.instance, game_levels(1.05));
        assert_eq!(
            graph.snapshot(&targets, resolve).levels[0]
                .route
                .reference_percent,
            Some(105.0)
        );
    }

    #[test]
    fn acl_and_revalidated_monitor_gap_recover_all_roles_without_new_pipewire_objects() {
        let root = test_directories();
        let mut graph = Graph::default();
        register(&mut graph, root.path(), "usb-a");
        let resolve = |_: &Card| witness(root.path(), "usb-a");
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
        let old = &first.levels[0].route;
        let new = &recovered.levels[0].route;
        assert_ne!(new.instance, old.instance);
        graph.update_levels(11, old.instance, game_levels(1.20));
        assert_eq!(
            graph.snapshot(&supervisor.astro_sessions(), resolve).levels[0].route,
            *new
        );
        graph.update_levels(11, new.instance, game_levels(0.95));
        assert_eq!(
            graph.snapshot(&supervisor.astro_sessions(), resolve).levels[0]
                .route
                .reference_percent,
            Some(95.0),
        );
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
        let resolve = |_: &Card| witness(root.path(), "usb-b");
        assert!(
            graph
                .snapshot(&supervisor.astro_sessions(), resolve)
                .endpoints
                .is_empty()
        );

        graph.remove(10);
        graph.register_card(10);
        assert!(graph.observe_card(10, Some(fixture_card()), |_| anchored(root.path(), "usb-b")));
        // A late property event from the old node still refers to the reused card ID.
        graph.update_node(
            11,
            Some(Endpoint {
                card: 10,
                alsa_index: Some(0),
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
                alsa_index: Some(0),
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
                alsa_index: Some(0),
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
        let resolve = |_: &Card| witness(root.path(), "usb-b");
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
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        assert_eq!(graph.snapshot(&targets, resolve).endpoints.len(), 3);
        fs::remove_dir(root.path().join("card")).unwrap();
        fs::create_dir(root.path().join("card")).unwrap();
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
        assert!(!graph.can_observe_routes(10));
        assert_eq!(supervisor.astro_sessions(), targets);
    }
    fn game_node() -> Endpoint {
        Endpoint {
            card: 10,
            alsa_index: Some(0),
            role: AudioRole::GamePlayback,
            profile_device: Some(4),
        }
    }

    fn targets_for(token: &str) -> Connections {
        let mut supervisor = Supervisor::new("test".into());
        supervisor.reconcile(
            scan(token, TransportAccess::Unknown),
            &BTreeSet::new(),
            true,
        );
        supervisor.astro_sessions()
    }

    #[test]
    fn incomplete_first_card_observation_recovers_and_requests_fresh_routes_once() {
        let root = test_directories();
        let targets = targets_for("usb-a");
        let mut graph = Graph::default();
        graph.register_card(10);
        assert!(
            !graph.observe_card(10, Some(fixture_card()), |_| Association::Pending(
                InitialEvidence {
                    card: DirectoryWitness::open(&root.path().join("card")),
                    usb: None,
                }
            ))
        );
        graph.update_node(11, Some(game_node()));
        assert!(graph.snapshot(&targets, |_| None).endpoints.is_empty());
        assert!(graph.needs_recheck);
        assert!(graph.take_route_requests().is_empty());
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        let recovered = graph.snapshot(&targets, resolve);
        assert_eq!(recovered.endpoints.len(), 1);
        assert!(!recovered.endpoints[0].active_route_observed);
        assert_eq!(graph.take_route_requests(), BTreeSet::from([10]));
        assert!(graph.can_observe_routes(10));
        graph.routes.insert(
            (10, 4, false),
            Route {
                index: Some(0),
                profile_device: 4,
                input: false,
                availability: ServiceStatus::Available,
            },
        );
        assert!(graph.snapshot(&targets, resolve).endpoints[0].active_route_observed);
        assert!(graph.take_route_requests().is_empty());

        // WirePlumber turns the profile on after the card is known, and only announces it.
        graph.request_routes(10);
        assert_eq!(graph.take_route_requests(), BTreeSet::from([10]));
        graph.request_routes(10);
        graph.remove(10);
        graph.request_routes(10);
        assert!(graph.take_route_requests().is_empty());
    }

    #[test]
    fn a_retained_usb_witness_allows_first_binding_when_the_alsa_directory_arrives() {
        let root = test_directories();
        fs::remove_dir(root.path().join("card")).unwrap();
        let targets = targets_for("usb-a");
        let mut graph = Graph::default();
        graph.register_card(10);
        graph.observe_card(10, Some(fixture_card()), |_| {
            Association::Pending(InitialEvidence {
                card: None,
                usb: Some(UsbLocation {
                    path: "port".into(),
                    bus_path: Some("interface".into()),
                    witness: UsbWitness {
                        token: "usb-a".into(),
                        directory: DirectoryWitness::open(&root.path().join("usb")).unwrap(),
                    },
                }),
            })
        });
        graph.update_node(11, Some(game_node()));
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
        fs::create_dir(root.path().join("card")).unwrap();
        assert_eq!(graph.snapshot(&targets, resolve).endpoints.len(), 1);
        assert_eq!(graph.take_route_requests(), BTreeSet::from([10]));
    }

    #[test]
    fn missing_initial_evidence_never_upgrades_by_matching_numbers_alone() {
        let root = test_directories();
        let targets = targets_for("usb-a");
        let mut graph = Graph::default();
        graph.register_card(10);
        graph.observe_card(10, Some(fixture_card()), |_| {
            Association::Pending(InitialEvidence::default())
        });
        graph.update_node(11, Some(game_node()));
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
        assert!(matches!(
            graph.associations.get(&10),
            Some(Association::Pending(_))
        ));
        graph.observe_card(10, Some(fixture_card()), |_| anchored(root.path(), "usb-a"));
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
        assert!(graph.take_route_requests().is_empty());
    }

    #[test]
    fn pending_card_retires_if_the_usb_port_and_alsa_index_have_been_reused() {
        let root = test_directories();
        let mut graph = Graph::default();
        let previous = witness(root.path(), "usb-a").unwrap();
        graph.register_card(10);
        graph.observe_card(10, Some(fixture_card()), |_| {
            Association::Pending(InitialEvidence {
                card: Some(previous.card),
                usb: Some(UsbLocation {
                    path: previous.usb_path,
                    witness: previous.usb,
                    bus_path: None,
                }),
            })
        });
        graph.update_node(11, Some(game_node()));
        for name in ["card", "usb"] {
            fs::remove_dir(root.path().join(name)).unwrap();
            fs::create_dir(root.path().join(name)).unwrap();
        }
        let current = targets_for("usb-b");
        assert!(
            graph
                .snapshot(&current, |_| witness(root.path(), "usb-b"))
                .endpoints
                .is_empty()
        );
        assert!(matches!(
            graph.associations.get(&10),
            Some(Association::Retired)
        ));
        assert!(graph.take_route_requests().is_empty());
    }

    #[test]
    fn a_node_arriving_before_its_card_recovers_with_its_early_alsa_witness() {
        let root = test_directories();
        let targets = targets_for("usb-a");
        let mut graph = Graph::default();
        graph.observe_node(11, Some(game_node()), |_| {
            DirectoryWitness::open(&root.path().join("card"))
        });
        assert!(graph.snapshot(&targets, |_| None).endpoints.is_empty());

        graph.register_card(10);
        graph.observe_card(10, Some(fixture_card()), |_| anchored(root.path(), "usb-a"));
        let resolve = |_: &Card| witness(root.path(), "usb-a");
        assert_eq!(graph.snapshot(&targets, resolve).endpoints.len(), 1);
        assert!(matches!(
            graph.nodes[&11].binding,
            NodeBinding::Bound { card: 10, .. }
        ));
    }

    #[test]
    fn a_pending_node_cannot_inherit_a_replacement_card_with_the_same_ids() {
        let root = test_directories();
        let targets = targets_for("usb-a");
        let mut graph = Graph::default();
        graph.observe_node(11, Some(game_node()), |_| {
            DirectoryWitness::open(&root.path().join("card"))
        });
        graph.register_card(10);
        graph.remove(10);
        graph.register_card(10);
        graph.observe_card(10, Some(fixture_card()), |_| anchored(root.path(), "usb-a"));
        graph.update_node(11, Some(game_node()));
        assert!(
            graph
                .snapshot(&targets, |_| witness(root.path(), "usb-a"))
                .endpoints
                .is_empty()
        );
        assert!(matches!(graph.nodes[&11].binding, NodeBinding::Retired));
    }

    #[test]
    fn initial_registry_orders_late_node_properties_only_if_the_view_is_uninterrupted() {
        let root = test_directories();
        let targets = targets_for("usb-a");
        for interrupted in [false, true] {
            let mut graph = Graph::default();
            graph.register_node(11);
            if interrupted {
                graph.remove(10);
            }
            graph.register_card(10);
            graph.observe_card(10, Some(fixture_card()), |_| anchored(root.path(), "usb-a"));
            graph.finish_initial_registry();
            graph.update_node(11, Some(game_node()));
            assert_eq!(
                graph
                    .snapshot(&targets, |_| witness(root.path(), "usb-a"))
                    .endpoints
                    .len(),
                usize::from(!interrupted),
            );
        }
    }
    #[test]
    fn late_bus_metadata_can_refine_pending_evidence_but_conflicts_retire_it() {
        let root = test_directories();
        let targets = targets_for("usb-a");
        let mut graph = Graph::default();
        graph.register_card(10);
        graph.observe_card(10, Some(fixture_card()), |_| {
            Association::Pending(InitialEvidence {
                card: DirectoryWitness::open(&root.path().join("card")),
                usb: None,
            })
        });
        graph.update_node(11, Some(game_node()));
        let describe = |path: &str| Card {
            alsa_index: 0,
            bus_path: Some(path.into()),
        };
        graph.observe_card(10, Some(describe("interface-a")), |_| {
            panic!("preservar a evidência inicial")
        });
        graph.observe_card(10, Some(fixture_card()), |_| {
            panic!("preservar a evidência inicial")
        });
        assert_eq!(graph.cards[&10].bus_path.as_deref(), Some("interface-a"));
        assert_eq!(
            graph
                .snapshot(&targets, |_| witness(root.path(), "usb-a"))
                .endpoints
                .len(),
            1
        );

        graph.observe_card(10, Some(describe("interface-b")), |_| {
            panic!("objeto já vinculado")
        });
        assert!(
            graph
                .snapshot(&targets, |_| witness(root.path(), "usb-a"))
                .endpoints
                .is_empty()
        );
        assert!(matches!(
            graph.associations.get(&10),
            Some(Association::Retired)
        ));
    }
}
