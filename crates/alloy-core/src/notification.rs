//! Policy and content of the desktop notifications (REF-026). Pure: the caller
//! supplies the clock, the preferences and the delivery to the session service.
//! Low battery has its own episode policy in `astro::notification`.

use std::time::{Duration, Instant};

use crate::{
    ConnectionState, DeviceId, DeviceSnapshot, DiscoveryState, Recognition,
    settings::PreferenceOwner,
};

/// A connection change is announced only after it stays the same for this long,
/// so a brief USB reenumeration (or the resume of the system) says nothing.
pub const CONNECTION_SETTLE: Duration = Duration::from_secs(3);
/// A communication failure has to persist before it deserves attention.
pub const FAILURE_PERSISTS: Duration = Duration::from_secs(10);
const FAILURE_RETRY: Duration = Duration::from_secs(60);
const FAILURE_ATTEMPTS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    LowBattery { percent: u8 },
    Connected,
    Disconnected,
    CommunicationError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Critical,
}

/// What the Alloy supplies; the session service owns the appearance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub notice: Notice,
    pub summary: &'static str,
    /// Plain text. Escaping for services with markup belongs to the platform.
    pub body: String,
    pub urgency: Urgency,
    pub category: &'static str,
    /// Name of the default action: the click that opens the Alloy.
    pub action: &'static str,
}

impl Notice {
    pub fn message(self, name: &str, english: bool) -> Message {
        let pick = |portuguese, in_english| if english { in_english } else { portuguese };
        let (summary, body, urgency, category) = match self {
            Self::LowBattery { percent } => (
                pick("Bateria baixa", "Low battery"),
                format!("{name} · {percent}% {}", pick("restantes", "left")),
                Urgency::Critical,
                "device",
            ),
            Self::Connected => (
                pick("Dispositivo conectado", "Device connected"),
                name.to_owned(),
                Urgency::Low,
                "device.added",
            ),
            Self::Disconnected => (
                pick("Dispositivo desconectado", "Device disconnected"),
                name.to_owned(),
                Urgency::Low,
                "device.removed",
            ),
            Self::CommunicationError => (
                pick("Erro de comunicação", "Communication error"),
                format!(
                    "{name} {}",
                    pick(
                        "não está respondendo. Reconecte a base.",
                        "is not responding. Reconnect the base station."
                    )
                ),
                Urgency::Critical,
                "device.error",
            ),
        };
        Message {
            notice: self,
            summary,
            body,
            urgency,
            category,
            action: pick("Abrir", "Open"),
        }
    }
}

/// A settled change of the devices of one owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionChange {
    pub owner: PreferenceOwner,
    pub connected: bool,
    /// Catalog name, for an owner without a custom one.
    pub display_name: String,
}

#[derive(Debug)]
struct Presence {
    owner: PreferenceOwner,
    display_name: String,
    announced: usize,
    pending: Option<(usize, Instant)>,
}

/// Announces confirmed connections and disconnections. Units without a
/// persistent identity get a new session ID on each connection, so presence is
/// counted per preference owner (the unit or the model), never per session ID.
#[derive(Debug, Default)]
pub struct ConnectionWatch {
    based: bool,
    presences: Vec<Presence>,
    /// Connected at the first enumeration, but not recognized yet: a late
    /// recognition is not a new connection.
    unrecognized: Vec<DeviceId>,
}

impl ConnectionWatch {
    pub fn observe(
        &mut self,
        discovery: DiscoveryState,
        devices: &[DeviceSnapshot],
        now: Instant,
    ) -> Vec<ConnectionChange> {
        if !matches!(
            discovery,
            DiscoveryState::Available | DiscoveryState::Empty | DiscoveryState::Degraded
        ) {
            // Nothing is confirmed while searching or after a failed search.
            for presence in &mut self.presences {
                presence.pending = None;
            }
            return Vec::new();
        }
        for device in devices {
            if let Some(owner) = PreferenceOwner::of(device)
                && !self.presences.iter().any(|known| known.owner == owner)
            {
                self.presences.push(Presence {
                    owner,
                    display_name: device.display_name.clone(),
                    announced: 0,
                    pending: None,
                });
            }
        }
        if !self.based {
            self.unrecognized = devices
                .iter()
                .filter(|device| {
                    device.recognition != Recognition::Recognized
                        && device.connection != ConnectionState::Disconnected
                })
                .map(|device| device.id.clone())
                .collect();
        }
        let mut changes = Vec::new();
        for presence in &mut self.presences {
            let mut connected = 0;
            let mut uncertain = 0;
            for device in devices
                .iter()
                .filter(|device| PreferenceOwner::of(device).as_ref() == Some(&presence.owner))
            {
                if let Some(index) = self.unrecognized.iter().position(|id| *id == device.id) {
                    self.unrecognized.swap_remove(index);
                    presence.announced += 1;
                }
                match device.connection {
                    ConnectionState::Connected => connected += 1,
                    ConnectionState::Unknown => uncertain += 1,
                    ConnectionState::Disconnected => {}
                }
            }
            if !self.based {
                presence.announced = connected + uncertain;
                continue;
            }
            // An inconclusive unit confirms neither a removal nor a return.
            if uncertain > 0 || connected == presence.announced {
                presence.pending = None;
                continue;
            }
            match presence.pending {
                Some((count, since)) if count == connected => {
                    if now.saturating_duration_since(since) >= CONNECTION_SETTLE {
                        changes.push(ConnectionChange {
                            owner: presence.owner.clone(),
                            connected: connected > presence.announced,
                            display_name: presence.display_name.clone(),
                        });
                        presence.announced = connected;
                        presence.pending = None;
                    }
                }
                _ => presence.pending = Some((connected, now)),
            }
        }
        self.based = true;
        changes
    }

    /// When a pending change settles, if nothing else happens before.
    pub fn deadline(&self) -> Option<Instant> {
        self.presences
            .iter()
            .filter_map(|presence| presence.pending)
            .filter_map(|(_, since)| since.checked_add(CONNECTION_SETTLE))
            .min()
    }
}

/// Communication with a connected unit, as the adapter reported it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    Healthy,
    Failing,
    /// No conclusion: neither starts nor ends an episode.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailureStage {
    Waiting(Instant),
    Retry {
        attempts: u8,
        at: Instant,
    },
    /// Delivered, or left to the feedback of the window. Silent until recovery.
    Handled,
}

/// One notification per persistent communication failure. A new episode needs a
/// confirmed recovery or a new connection (another session ID).
#[derive(Debug, Default)]
pub struct FailureWatch {
    episodes: Vec<(DeviceId, FailureStage)>,
}

impl FailureWatch {
    /// `allowed`: the preference is on and the window is not in use.
    pub fn observe(
        &mut self,
        links: &[(DeviceId, LinkState)],
        allowed: bool,
        now: Instant,
    ) -> Vec<DeviceId> {
        self.episodes.retain(|(id, _)| {
            links
                .iter()
                .any(|(device, link)| device == id && *link != LinkState::Healthy)
        });
        for (id, link) in links {
            if *link == LinkState::Failing && !self.episodes.iter().any(|(known, _)| known == id) {
                self.episodes.push((id.clone(), FailureStage::Waiting(now)));
            }
        }
        let mut due = Vec::new();
        for (id, stage) in &mut self.episodes {
            let ready = match *stage {
                FailureStage::Waiting(since) => {
                    now.saturating_duration_since(since) >= FAILURE_PERSISTS
                }
                FailureStage::Retry { at, .. } => now >= at,
                FailureStage::Handled => false,
            };
            if !ready {
                continue;
            }
            if allowed {
                due.push(id.clone());
            } else {
                *stage = FailureStage::Handled;
            }
        }
        due
    }

    /// Outcome of a delivery requested by `observe`.
    pub fn resolve(&mut self, id: &DeviceId, accepted: bool, now: Instant) {
        let Some((_, stage)) = self.episodes.iter_mut().find(|(known, _)| known == id) else {
            return;
        };
        let attempts = match *stage {
            FailureStage::Retry { attempts, .. } => attempts,
            _ => 0,
        } + 1;
        *stage = match now.checked_add(FAILURE_RETRY) {
            Some(at) if !accepted && attempts < FAILURE_ATTEMPTS => {
                FailureStage::Retry { attempts, at }
            }
            _ => FailureStage::Handled,
        };
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.episodes
            .iter()
            .filter_map(|(_, stage)| match *stage {
                FailureStage::Waiting(since) => since.checked_add(FAILURE_PERSISTS),
                FailureStage::Retry { at, .. } => Some(at),
                FailureStage::Handled => None,
            })
            .min()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::{
        DeviceModel, TransportAccess,
        inventory::{Observation, Scan, Supervisor},
    };

    const AVAILABLE: DiscoveryState = DiscoveryState::Available;

    fn unit(key: &str, incarnation: &str, recognition: Recognition) -> Observation {
        Observation {
            key: key.into(),
            incarnation: Some(incarnation.into()),
            hid_incarnation: Some("hid".into()),
            model: if recognition == Recognition::Recognized {
                DeviceModel::AstroA50Gen4PcXbox
            } else {
                DeviceModel::Unknown
            },
            recognition,
            access: TransportAccess::PermittedByMetadata,
        }
    }

    fn reconcile(supervisor: &mut Supervisor, observed: Vec<Observation>) -> Vec<DeviceSnapshot> {
        let present = observed.iter().map(|item| item.key.clone()).collect();
        supervisor.reconcile(Scan { observed, present }, &BTreeSet::new(), true)
    }

    fn a50(incarnation: &str) -> Observation {
        unit("a", incarnation, Recognition::Recognized)
    }

    #[test]
    fn messages_match_the_approved_content() {
        for (notice, english, summary, body, urgency, category) in [
            (
                Notice::LowBattery { percent: 15 },
                false,
                "Bateria baixa",
                "ASTRO A50 · 15% restantes",
                Urgency::Critical,
                "device",
            ),
            (
                Notice::LowBattery { percent: 15 },
                true,
                "Low battery",
                "ASTRO A50 · 15% left",
                Urgency::Critical,
                "device",
            ),
            (
                Notice::Connected,
                false,
                "Dispositivo conectado",
                "ASTRO A50",
                Urgency::Low,
                "device.added",
            ),
            (
                Notice::Disconnected,
                true,
                "Device disconnected",
                "ASTRO A50",
                Urgency::Low,
                "device.removed",
            ),
            (
                Notice::CommunicationError,
                false,
                "Erro de comunicação",
                "ASTRO A50 não está respondendo. Reconecte a base.",
                Urgency::Critical,
                "device.error",
            ),
            (
                Notice::CommunicationError,
                true,
                "Communication error",
                "ASTRO A50 is not responding. Reconnect the base station.",
                Urgency::Critical,
                "device.error",
            ),
        ] {
            let message = notice.message("ASTRO A50", english);
            assert_eq!(
                (
                    message.summary,
                    message.body.as_str(),
                    message.urgency,
                    message.category
                ),
                (summary, body, urgency, category)
            );
        }
    }

    #[test]
    fn the_first_enumeration_is_silent_and_settled_changes_are_announced_once() {
        let start = Instant::now();
        let mut supervisor = Supervisor::new("test".into());
        let mut watch = ConnectionWatch::default();
        // The worker publishes an empty search before the first scan.
        assert!(
            watch
                .observe(DiscoveryState::Searching, &[], start)
                .is_empty()
        );
        let first = reconcile(&mut supervisor, vec![a50("1")]);
        assert!(watch.observe(AVAILABLE, &first, start).is_empty());
        assert_eq!(watch.deadline(), None);

        let gone = reconcile(&mut supervisor, vec![]);
        assert!(
            watch
                .observe(DiscoveryState::Empty, &gone, start)
                .is_empty()
        );
        let settled = watch.deadline().unwrap();
        assert_eq!(settled, start + CONNECTION_SETTLE);
        let changes = watch.observe(DiscoveryState::Empty, &gone, settled);
        assert_eq!(changes.len(), 1);
        assert!(!changes[0].connected);
        assert!(
            watch
                .observe(DiscoveryState::Empty, &gone, settled + CONNECTION_SETTLE)
                .is_empty()
        );

        let back = reconcile(&mut supervisor, vec![a50("2")]);
        assert!(watch.observe(AVAILABLE, &back, settled).is_empty());
        let changes = watch.observe(AVAILABLE, &back, settled + CONNECTION_SETTLE);
        assert!(changes.len() == 1 && changes[0].connected);
        assert_eq!(watch.deadline(), None);
    }

    #[test]
    fn a_brief_reenumeration_and_an_inconclusive_unit_say_nothing() {
        let start = Instant::now();
        let mut supervisor = Supervisor::new("test".into());
        let mut watch = ConnectionWatch::default();
        let first = reconcile(&mut supervisor, vec![a50("1")]);
        watch.observe(AVAILABLE, &first, start);
        let gone = reconcile(&mut supervisor, vec![]);
        watch.observe(DiscoveryState::Empty, &gone, start);
        // Another session ID, inside the settling time.
        let back = reconcile(&mut supervisor, vec![a50("2")]);
        assert_ne!(first[0].id, back[0].id);
        watch.observe(AVAILABLE, &back, start + Duration::from_secs(1));
        assert_eq!(watch.deadline(), None);

        supervisor.suspend();
        let later = start + Duration::from_secs(60);
        for now in [later, later + CONNECTION_SETTLE] {
            let changes = watch.observe(DiscoveryState::Degraded, &supervisor.devices(), now);
            assert!(changes.is_empty());
        }
        let confirmed = reconcile(&mut supervisor, vec![a50("2")]);
        let after = later + CONNECTION_SETTLE * 2;
        for now in [after, after + CONNECTION_SETTLE] {
            assert!(watch.observe(AVAILABLE, &confirmed, now).is_empty());
        }
    }

    #[test]
    fn a_search_restarts_the_settling_instead_of_confirming_it() {
        let start = Instant::now();
        let mut supervisor = Supervisor::new("test".into());
        let mut watch = ConnectionWatch::default();
        let first = reconcile(&mut supervisor, vec![a50("1")]);
        watch.observe(AVAILABLE, &first, start);
        let gone = reconcile(&mut supervisor, vec![]);
        watch.observe(DiscoveryState::Empty, &gone, start);
        let late = start + CONNECTION_SETTLE * 2;
        assert!(
            watch
                .observe(DiscoveryState::Searching, &gone, late)
                .is_empty()
        );
        assert_eq!(watch.deadline(), None);
        assert!(watch.observe(DiscoveryState::Empty, &gone, late).is_empty());
        assert_eq!(
            watch
                .observe(DiscoveryState::Empty, &gone, late + CONNECTION_SETTLE)
                .len(),
            1
        );
    }

    #[test]
    fn a_late_recognition_of_a_unit_already_present_is_not_a_connection() {
        let start = Instant::now();
        let mut supervisor = Supervisor::new("test".into());
        let mut watch = ConnectionWatch::default();
        let pending = reconcile(
            &mut supervisor,
            vec![unit("a", "1", Recognition::Inconclusive)],
        );
        watch.observe(AVAILABLE, &pending, start);
        let recognized = reconcile(&mut supervisor, vec![a50("1")]);
        assert_eq!(pending[0].id, recognized[0].id);
        for now in [start, start + CONNECTION_SETTLE] {
            assert!(watch.observe(AVAILABLE, &recognized, now).is_empty());
        }
        // Its removal is still announced.
        let gone = reconcile(&mut supervisor, vec![]);
        watch.observe(DiscoveryState::Empty, &gone, start);
        assert_eq!(
            watch
                .observe(DiscoveryState::Empty, &gone, start + CONNECTION_SETTLE)
                .len(),
            1
        );
    }

    #[test]
    fn identical_units_are_counted_and_do_not_hide_each_other() {
        let start = Instant::now();
        let mut supervisor = Supervisor::new("test".into());
        let mut watch = ConnectionWatch::default();
        let other = || unit("b", "1", Recognition::Recognized);
        let both = reconcile(&mut supervisor, vec![a50("1"), other()]);
        watch.observe(AVAILABLE, &both, start);
        let one = reconcile(&mut supervisor, vec![other()]);
        watch.observe(AVAILABLE, &one, start);
        let changes = watch.observe(AVAILABLE, &one, start + CONNECTION_SETTLE);
        assert!(changes.len() == 1 && !changes[0].connected);
    }

    fn link(state: LinkState) -> Vec<(DeviceId, LinkState)> {
        vec![(DeviceId::from_verified_key("a50").unwrap(), state)]
    }

    #[test]
    fn a_failure_must_persist_and_is_announced_once_per_episode() {
        let start = Instant::now();
        let failing = link(LinkState::Failing);
        let mut watch = FailureWatch::default();
        assert!(watch.observe(&failing, true, start).is_empty());
        let due = watch.deadline().unwrap();
        // A transient failure ends with the recovery.
        watch.observe(&link(LinkState::Healthy), true, start);
        assert_eq!(watch.deadline(), None);

        watch.observe(&failing, true, start);
        assert_eq!(
            watch.observe(&failing, true, due),
            vec![failing[0].0.clone()]
        );
        watch.resolve(&failing[0].0, true, due);
        assert_eq!(watch.deadline(), None);
        // A gap without a conclusion is the same episode.
        watch.observe(&link(LinkState::Unknown), true, due);
        let later = due + FAILURE_PERSISTS * 10;
        assert!(watch.observe(&failing, true, later).is_empty());
        // A recovery, or a new connection, starts another one.
        watch.observe(&link(LinkState::Healthy), true, later);
        watch.observe(&failing, true, later);
        assert_eq!(
            watch
                .observe(&failing, true, later + FAILURE_PERSISTS)
                .len(),
            1
        );
        watch.observe(&[], true, later);
        assert_eq!(watch.deadline(), None);
    }

    #[test]
    fn a_failure_seen_in_the_window_or_with_the_preference_off_stays_silent() {
        let start = Instant::now();
        let failing = link(LinkState::Failing);
        let mut watch = FailureWatch::default();
        watch.observe(&failing, false, start);
        let due = start + FAILURE_PERSISTS;
        assert!(watch.observe(&failing, false, due).is_empty());
        assert!(watch.observe(&failing, true, due).is_empty());
        assert_eq!(watch.deadline(), None);
    }

    #[test]
    fn a_refused_delivery_is_retried_a_bounded_number_of_times() {
        let mut now = Instant::now();
        let failing = link(LinkState::Failing);
        let mut watch = FailureWatch::default();
        watch.observe(&failing, true, now);
        let mut attempts = 0;
        while let Some(next) = watch.deadline() {
            assert!(next > now);
            now = next;
            for id in watch.observe(&failing, true, now) {
                attempts += 1;
                watch.resolve(&id, false, now);
            }
        }
        assert_eq!(attempts, FAILURE_ATTEMPTS);
    }
}
