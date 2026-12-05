use std::collections::BTreeMap;

use alloy_core::{AudioEndpoint, AudioRole, DeviceId, ServiceStatus};
use pipewire::spa::{
    pod::Pod,
    sys,
    utils::{Id, dict::DictRef},
};

use super::Connections;
use crate::inventory::AudioState;

#[derive(Default)]
pub(super) struct Graph {
    pub(super) clients: BTreeMap<u32, bool>,
    pub(super) cards: BTreeMap<u32, Card>,
    pub(super) nodes: BTreeMap<u32, Endpoint>,
    pub(super) associations: BTreeMap<u32, Association>,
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

pub(super) enum Association {
    Bound(DeviceId, u32),
    Retired,
}

impl Graph {
    pub(super) fn remove(&mut self, id: u32) {
        self.clients.remove(&id);
        self.nodes.remove(&id);
        if self.cards.remove(&id).is_some() {
            self.nodes.retain(|_, node| node.card != id);
        }
        self.associations.remove(&id);
        self.routes.retain(|&(card, _), _| card != id);
    }

    pub(super) fn snapshot(
        &mut self,
        targets: &Connections,
        usb_path: impl Fn(u32) -> Option<String>,
    ) -> AudioState {
        let mut confirmed = BTreeMap::new();
        for (&id, card) in &self.cards {
            let resolved = usb_path(card.alsa_index).and_then(|path| targets.get(&path));
            match self.associations.get_mut(&id) {
                Some(Association::Bound(bound, generation)) => {
                    if resolved == Some(&((*bound).clone(), *generation)) {
                        confirmed.insert(id, (bound.clone(), *generation));
                    } else {
                        self.associations.insert(id, Association::Retired);
                    }
                }
                None => {
                    if let Some((device, generation)) = resolved {
                        self.associations
                            .insert(id, Association::Bound(device.clone(), *generation));
                        confirmed.insert(id, (device.clone(), *generation));
                    }
                }
                Some(Association::Retired) => {}
            }
        }
        let mut endpoints = Vec::new();
        for (device, generation) in confirmed.values() {
            for role in [
                AudioRole::GamePlayback,
                AudioRole::ChatPlayback,
                AudioRole::Microphone,
            ] {
                let mut matches = self.nodes.values().filter(|node| {
                    confirmed
                        .get(&node.card)
                        .is_some_and(|(id, current)| id == device && current == generation)
                        && node.role == role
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

pub(super) fn usb_path(alsa_index: u32) -> Option<String> {
    let alsa = std::fs::canonicalize(format!("/sys/class/sound/card{alsa_index}/device")).ok()?;
    let device = udev::Device::from_syspath(&alsa).ok()?;
    let usb = device
        .parent_with_subsystem_devtype("usb", "usb_device")
        .ok()??;
    usb.syspath().to_str().map(str::to_owned)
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

    #[test]
    fn recreated_audio_objects_require_current_usb_generation_and_unambiguous_role() {
        let device = DeviceId::from_verified_key("live-fixture-1").unwrap();
        let mut targets = BTreeMap::from([("usb".into(), (device.clone(), 1))]);
        let mut graph = Graph::default();
        assert!(graph.snapshot(&targets, |_| None).endpoints.is_empty());
        graph.cards.insert(10, Card { alsa_index: 0 });
        graph.nodes.insert(
            11,
            Endpoint {
                card: 10,
                role: AudioRole::GamePlayback,
                profile_device: Some(4),
            },
        );
        let resolve = |_| Some("usb".into());
        graph.routes.insert(
            (10, 0),
            Route {
                profile_device: 4,
                input: false,
                availability: ServiceStatus::Unavailable,
            },
        );
        let initial = graph.snapshot(&targets, resolve);
        assert!(initial.endpoints[0].active_route_observed);
        assert_eq!(
            initial.endpoints[0].route_availability,
            ServiceStatus::Unavailable
        );
        assert_eq!(graph.snapshot(&targets, resolve).endpoints[0].generation, 1);
        targets.insert("usb".into(), (device, 2));
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
        graph.remove(10);
        graph.cards.insert(10, Card { alsa_index: 0 });
        graph.nodes.insert(
            11,
            Endpoint {
                card: 10,
                role: AudioRole::GamePlayback,
                profile_device: Some(4),
            },
        );
        assert_eq!(graph.snapshot(&targets, resolve).endpoints[0].generation, 2);
        graph.nodes.insert(
            12,
            Endpoint {
                card: 10,
                role: AudioRole::GamePlayback,
                profile_device: Some(4),
            },
        );
        assert!(graph.snapshot(&targets, resolve).endpoints.is_empty());
    }
}
