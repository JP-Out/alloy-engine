//! Desktop notifications of the real inventory (REF-026).
//!
//! A thread judges each publication with the policies of the core and sends the
//! content to `org.freedesktop.Notifications`. The session service owns the
//! appearance. Nothing here writes to a device.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::RecvTimeoutError,
    },
    time::{Duration, Instant},
};

use alloy_core::{
    InventorySource, ValueFreshness,
    astro::notification::{BatteryDelivery, BatteryObservation, EpisodeCheckpoint},
    notification::{ConnectionWatch, FailureWatch, Message, Notice, Urgency},
    settings::{BatteryEpisode, PreferenceOwner, SettingsSnapshot},
};
use gtk::{gio, glib, prelude::*};
use tauri::{AppHandle, Manager};

use crate::{
    channel::ChannelIdentity,
    commands::Preferences,
    inventory::{HeadsetView, Inventory, NoticeView},
};

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// The call may start a service activated by D-Bus.
const CALL_TIMEOUT_MS: i32 = 5_000;
/// Another attempt to read the preferences after a local storage failure.
const STORE_RETRY: Duration = Duration::from_secs(30);
/// Notifications whose click is still awaited. Old ones only inform.
const TRACKED: usize = 32;

/// The main window has the focus. A failure is then shown by the window itself.
static WINDOW_IN_USE: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_window_in_use(focused: bool) {
    WINDOW_IN_USE.store(focused, Ordering::Release);
}

/// Local preferences and episodes. `None` or `false` on a storage failure.
trait Ledger {
    fn settings(&self) -> Option<SettingsSnapshot>;
    fn episode(&self, owner: &PreferenceOwner) -> Option<BatteryEpisode>;
    fn save_episode(&self, owner: &PreferenceOwner, episode: BatteryEpisode) -> bool;
}

/// The session service. `true` only when it accepted the notification.
trait Service {
    fn deliver(&mut self, message: &Message) -> bool;
}

/// One battery sample, compared whole: a sample is judged only once.
type Sample = (alloy_core::DeviceId, HeadsetView);

struct Battery {
    owner: PreferenceOwner,
    delivery: BatteryDelivery,
    judged: Option<Sample>,
}

#[derive(Default)]
struct Engine {
    connection: ConnectionWatch,
    failure: FailureWatch,
    batteries: Vec<Battery>,
}

impl Engine {
    /// Judges one publication. Returns when it must run again without a change.
    fn step(
        &mut self,
        view: &NoticeView,
        ledger: &impl Ledger,
        service: &mut impl Service,
        window_in_use: bool,
        now: Instant,
    ) -> Option<Instant> {
        // Without the preferences nothing is judged: no type is known to be on.
        let Some(settings) = ledger.settings() else {
            return now.checked_add(STORE_RETRY);
        };
        let english = super::super::language_is_english(settings.settings.language);
        let mut send = |notice: Notice, owner: &PreferenceOwner, display_name: &str| {
            let name = settings.owned_by(owner).0.unwrap_or(display_name);
            service.deliver(&notice.message(name, english))
        };
        let identified = |id: &alloy_core::DeviceId| {
            let device = view.devices.iter().find(|device| device.id == *id)?;
            Some((PreferenceOwner::of(device)?, device.display_name.as_str()))
        };

        // The base advances with the preference off, so turning it on later
        // announces only what happens from then on.
        for change in self.connection.observe(view.discovery, &view.devices, now) {
            if settings.settings.alert_connection {
                let notice = if change.connected {
                    Notice::Connected
                } else {
                    Notice::Disconnected
                };
                send(notice, &change.owner, &change.display_name);
            }
        }

        let links: Vec<_> = view
            .headsets
            .iter()
            .map(|unit| (unit.device.clone(), unit.link))
            .collect();
        let allowed = settings.settings.alert_communication && !window_in_use;
        for id in self.failure.observe(&links, allowed, now) {
            let accepted = identified(&id).is_some_and(|(owner, display_name)| {
                send(Notice::CommunicationError, &owner, display_name)
            });
            self.failure.resolve(&id, accepted, now);
        }

        for (owner, display_name, unit) in batteries(view) {
            let index = match self.batteries.iter().position(|item| item.owner == owner) {
                Some(index) => index,
                None => {
                    // An unreadable episode could repeat an alert already given.
                    let Some(episode) = ledger.episode(&owner) else {
                        continue;
                    };
                    self.batteries.push(Battery {
                        owner: owner.clone(),
                        delivery: BatteryDelivery::with_episode(episode),
                        judged: None,
                    });
                    self.batteries.len() - 1
                }
            };
            let entry = &mut self.batteries[index];
            let sample = (unit.device.clone(), unit.clone());
            if entry.judged.as_ref() != Some(&sample)
                && let Some(battery) = unit.battery
            {
                entry.judged = Some(sample);
                let observation = BatteryObservation {
                    source: InventorySource::System,
                    owner: Some(&owner),
                    authorized: true,
                    settings: &settings.settings,
                    preference: settings.owned_by(&owner).1,
                    headset: unit.headset,
                    battery,
                    now,
                };
                if let Some(delivery) = entry.delivery.observe(observation) {
                    let notice = Notice::LowBattery {
                        percent: battery.percent,
                    };
                    let accepted = send(notice, &owner, display_name);
                    entry.delivery.resolve(&delivery, accepted, now);
                }
            }
        }
        // Kept until stored: a failed write is tried again on the next step.
        for entry in &mut self.batteries {
            if let Some(checkpoint) = entry.delivery.checkpoint() {
                let EpisodeCheckpoint { episode, .. } = checkpoint;
                if ledger.save_episode(&entry.owner, episode) {
                    entry.delivery.saved(checkpoint);
                }
            }
        }

        self.connection
            .deadline()
            .into_iter()
            .chain(self.failure.deadline())
            .min()
    }
}

/// The battery to judge for each owner. Identical units share the episode of
/// their model, so the lowest one in use decides: the charge of the other must
/// not rearm its alert.
fn batteries(view: &NoticeView) -> Vec<(PreferenceOwner, &str, &HeadsetView)> {
    let mut chosen: Vec<(PreferenceOwner, &str, &HeadsetView)> = Vec::new();
    let rank = |unit: &HeadsetView| {
        unit.battery.map_or((2, 0), |battery| {
            let in_use = battery.freshness == ValueFreshness::Current
                && battery.power == alloy_core::astro::BatteryPower::Discharging;
            (u8::from(!in_use), battery.percent)
        })
    };
    for unit in &view.headsets {
        let Some(device) = view.devices.iter().find(|device| device.id == unit.device) else {
            continue;
        };
        let Some(owner) = PreferenceOwner::of(device) else {
            continue;
        };
        match chosen.iter_mut().find(|(known, ..)| *known == owner) {
            Some(entry) if rank(unit) < rank(entry.2) => entry.2 = unit,
            Some(_) => {}
            None => chosen.push((owner, &device.display_name, unit)),
        }
    }
    chosen
}

struct Store(AppHandle);

impl Ledger for Store {
    fn settings(&self) -> Option<SettingsSnapshot> {
        self.0
            .state::<Preferences>()
            .access(|store| store.settings())
    }

    fn episode(&self, owner: &PreferenceOwner) -> Option<BatteryEpisode> {
        self.0
            .state::<Preferences>()
            .access(|store| store.battery_episode(owner))
    }

    fn save_episode(&self, owner: &PreferenceOwner, episode: BatteryEpisode) -> bool {
        self.0
            .state::<Preferences>()
            .access(|store| store.save_battery_episode(owner, episode))
            .is_some()
    }
}

/// Starts the notifications of a real inventory. Runs on the main thread, whose
/// loop receives the clicks.
pub(crate) fn start(app: &AppHandle) {
    let inventory = app.state::<Inventory>();
    let Some(wakes) = inventory.notices() else {
        return;
    };
    if let Some(settings) = Store(app.clone()).settings() {
        inventory.set_monitoring(settings.monitors_headset());
    }
    let opener = app.clone();
    watch_clicks(move |token| super::reveal_main_window(&opener, &token));
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("alloy-notices".into())
        .spawn(move || run(&app, &wakes));
    if let Err(error) = spawned {
        eprintln!("Notificações do sistema não iniciadas: {error}");
    }
}

fn run(app: &AppHandle, wakes: &std::sync::mpsc::Receiver<()>) {
    let store = Store(app.clone());
    let mut service = Session {
        identity: crate::channel::current(),
        report: |delivered| {
            let (level, code) = if delivered {
                ("info", "delivery_restored")
            } else {
                ("warning", "delivery_failed")
            };
            let _ = app
                .state::<Preferences>()
                .access(|store| store.record(level, "notifications", code));
        },
        failing: false,
    };
    let mut engine = Engine::default();
    let mut seen: Option<NoticeView> = None;
    let mut deadline: Option<Instant> = None;
    loop {
        let view = app.state::<Inventory>().notice_view();
        let now = Instant::now();
        // Audio and other publications wake too, without anything to judge.
        if seen.as_ref() != Some(&view) || deadline.is_some_and(|at| now >= at) {
            let in_use = WINDOW_IN_USE.load(Ordering::Acquire);
            deadline = engine.step(&view, &store, &mut service, in_use, now);
            seen = Some(view);
        }
        let wait = match deadline {
            Some(at) => wakes.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => wakes.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if wait == Err(RecvTimeoutError::Disconnected) {
            break;
        }
    }
}

struct Session<R: Fn(bool)> {
    identity: ChannelIdentity,
    /// Told when the deliveries start to fail and when they work again.
    report: R,
    failing: bool,
}

impl<R: Fn(bool)> Service for Session<R> {
    fn deliver(&mut self, message: &Message) -> bool {
        let result = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
            .and_then(|bus| notify(&bus, self.identity, message));
        let accepted = result.is_ok();
        if accepted == self.failing {
            self.failing = !accepted;
            (self.report)(accepted);
        }
        if let Err(error) = result {
            eprintln!("Notificação não entregue: {error}");
        }
        accepted
    }
}

fn call(
    bus: &gio::DBusConnection,
    method: &str,
    parameters: Option<&glib::Variant>,
) -> Result<glib::Variant, glib::Error> {
    bus.call_sync(
        Some(SERVICE),
        PATH,
        SERVICE,
        method,
        parameters,
        None,
        gio::DBusCallFlags::NONE,
        CALL_TIMEOUT_MS,
        gio::Cancellable::NONE,
    )
}

/// Notifications sent by this process and the activation token of the click.
static SENT: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// Sends one notification. The capabilities are read each time because the
/// service can be replaced during the session.
fn notify(
    bus: &gio::DBusConnection,
    identity: ChannelIdentity,
    message: &Message,
) -> Result<u32, glib::Error> {
    let capabilities: Vec<String> = call(bus, "GetCapabilities", None)?
        .try_child_get(0)
        .ok()
        .flatten()
        .unwrap_or_default();
    let reply = call(
        bus,
        "Notify",
        Some(&payload(identity, message, &capabilities)),
    )?;
    let id = reply
        .try_child_get::<u32>(0)
        .ok()
        .flatten()
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::InvalidData, "resposta sem ID"))?;
    let mut sent = SENT.lock().unwrap();
    sent.retain(|(known, _)| *known != id);
    if sent.len() == TRACKED {
        sent.remove(0);
    }
    sent.push((id, String::new()));
    Ok(id)
}

fn payload(identity: ChannelIdentity, message: &Message, capabilities: &[String]) -> glib::Variant {
    let has = |name: &str| capabilities.iter().any(|capability| capability == name);
    // The default action is the click on the notification, not a button.
    let actions: Vec<&str> = if has("actions") {
        vec!["default", message.action]
    } else {
        Vec::new()
    };
    let body = if has("body-markup") {
        glib::markup_escape_text(&message.body).to_string()
    } else {
        message.body.clone()
    };
    let icon = icon(message.notice);
    let (width, height) = (icon.width() as i32, icon.height() as i32);
    let image = (
        width,
        height,
        width * 4,
        true,
        8_i32,
        4_i32,
        icon.rgba().to_vec(),
    );
    let urgency: u8 = match message.urgency {
        Urgency::Low => 0,
        Urgency::Critical => 2,
    };
    let hints = HashMap::from([
        ("urgency", urgency.to_variant()),
        ("category", message.category.to_variant()),
        ("desktop-entry", identity.identifier.to_variant()),
        ("image-data", image.to_variant()),
    ]);
    (
        identity.name,
        0_u32,
        // Installed by the package with the 03B symbol.
        identity.identifier,
        message.summary,
        body,
        actions,
        hints,
        -1_i32,
    )
        .to_variant()
}

/// Lucide icon of the type on the tile of the prototype
/// (`scripts/notification-icons.mjs`).
fn icon(notice: Notice) -> tauri::image::Image<'static> {
    match notice {
        Notice::LowBattery { .. } => {
            tauri::include_image!("icons/notifications/battery-low.png")
        }
        Notice::Connected => tauri::include_image!("icons/notifications/plug.png"),
        Notice::Disconnected => tauri::include_image!("icons/notifications/unplug.png"),
        Notice::CommunicationError => {
            tauri::include_image!("icons/notifications/triangle-alert.png")
        }
    }
}

/// Opens the window on a click in a notification of this process. The signals
/// arrive on the main context of the caller, for every client of the service.
fn watch_clicks(open: impl Fn(String) + 'static) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    watch_clicks_on(&bus, open);
}

fn watch_clicks_on(bus: &gio::DBusConnection, open: impl Fn(String) + 'static) {
    // The subscription lives as long as the process.
    #[allow(deprecated)]
    let _ = bus.signal_subscribe(
        Some(SERVICE),
        Some(SERVICE),
        None,
        Some(PATH),
        None,
        gio::DBusSignalFlags::NONE,
        move |_, _, _, _, signal, parameters| {
            if let Some(token) = clicked(&mut SENT.lock().unwrap(), signal, parameters) {
                open(token);
            }
        },
    );
}

/// Follows the notifications sent. Returns the activation token, or an empty
/// one, when the default action of one of them was invoked.
fn clicked(
    sent: &mut Vec<(u32, String)>,
    signal: &str,
    parameters: &glib::Variant,
) -> Option<String> {
    let id: u32 = parameters.try_child_get(0).ok().flatten()?;
    let index = sent.iter().position(|(known, _)| *known == id)?;
    let text = || parameters.try_child_get::<String>(1).ok().flatten();
    match signal {
        // Sent right before the action by services of the version 1.2.
        "ActivationToken" => {
            sent[index].1 = text()?;
            None
        }
        "ActionInvoked" if text()? == "default" => Some(std::mem::take(&mut sent[index].1)),
        "NotificationClosed" => {
            sent.remove(index);
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeSet,
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        rc::Rc,
    };

    use alloy_core::{
        DeviceModel, DeviceSnapshot, DiscoveryState, Recognition, TransportAccess,
        astro::{
            AstroBattery, BatteryPower, HeadsetState,
            notification::{CONFIRM_AFTER, CONFIRM_READINGS},
        },
        inventory::{Observation, Scan, Supervisor},
        notification::{CONNECTION_SETTLE, FAILURE_PERSISTS, LinkState},
        settings::{BatteryPreference, GlobalSettings, Language, ModelPreference},
    };

    use super::*;
    use crate::channel::STABLE;

    struct Memory {
        settings: RefCell<Option<SettingsSnapshot>>,
        episodes: RefCell<Vec<(PreferenceOwner, BatteryEpisode)>>,
        writable: Cell<bool>,
    }

    impl Ledger for Memory {
        fn settings(&self) -> Option<SettingsSnapshot> {
            self.settings.borrow().clone()
        }

        fn episode(&self, owner: &PreferenceOwner) -> Option<BatteryEpisode> {
            Some(
                self.episodes
                    .borrow()
                    .iter()
                    .find(|(known, _)| known == owner)
                    .map(|(_, episode)| *episode)
                    .unwrap_or_default(),
            )
        }

        fn save_episode(&self, owner: &PreferenceOwner, episode: BatteryEpisode) -> bool {
            if self.writable.get() {
                let mut episodes = self.episodes.borrow_mut();
                episodes.retain(|(known, _)| known != owner);
                episodes.push((owner.clone(), episode));
            }
            self.writable.get()
        }
    }

    impl Memory {
        fn new(change: impl FnOnce(&mut GlobalSettings)) -> Self {
            let mut settings = GlobalSettings {
                language: Language::Portuguese,
                alert_battery: true,
                alert_connection: true,
                alert_communication: true,
                ..GlobalSettings::default()
            };
            change(&mut settings);
            Self {
                settings: RefCell::new(Some(SettingsSnapshot {
                    settings,
                    revision: 0,
                    devices: Vec::new(),
                    custom_order: Vec::new(),
                    session_route: None,
                    models: Vec::new(),
                })),
                episodes: RefCell::default(),
                writable: Cell::new(true),
            }
        }

        fn change(&self, change: impl FnOnce(&mut SettingsSnapshot)) {
            change(self.settings.borrow_mut().as_mut().unwrap());
        }
    }

    #[derive(Default)]
    struct Outbox {
        refuse: bool,
        sent: Vec<Message>,
    }

    impl Service for Outbox {
        fn deliver(&mut self, message: &Message) -> bool {
            if !self.refuse {
                self.sent.push(message.clone());
            }
            !self.refuse
        }
    }

    impl Outbox {
        fn take(&mut self) -> Vec<(&'static str, String)> {
            std::mem::take(&mut self.sent)
                .into_iter()
                .map(|message| (message.summary, message.body))
                .collect()
        }
    }

    fn scan(supervisor: &mut Supervisor, keys: &[&str]) -> Vec<DeviceSnapshot> {
        let observed: Vec<_> = keys
            .iter()
            .map(|key| Observation {
                key: (*key).into(),
                incarnation: Some("1".into()),
                hid_incarnation: Some("hid".into()),
                model: DeviceModel::AstroA50Gen4PcXbox,
                recognition: Recognition::Recognized,
                access: TransportAccess::PermittedByMetadata,
            })
            .collect();
        let present = keys.iter().map(|key| (*key).into()).collect();
        supervisor.reconcile(Scan { observed, present }, &BTreeSet::new(), true)
    }

    fn view(devices: Vec<DeviceSnapshot>, headsets: Vec<HeadsetView>) -> NoticeView {
        NoticeView {
            discovery: DiscoveryState::Available,
            devices,
            headsets,
        }
    }

    fn headset(device: &DeviceSnapshot, percent: u8, power: BatteryPower, at: f64) -> HeadsetView {
        HeadsetView {
            device: device.id.clone(),
            headset: if power == BatteryPower::Discharging {
                HeadsetState::On
            } else {
                HeadsetState::Docked
            },
            battery: Some(AstroBattery {
                percent,
                power,
                freshness: ValueFreshness::Current,
                observed_at_ms: at,
            }),
            link: LinkState::Healthy,
        }
    }

    const LOW: &str = "Bateria baixa";

    /// Times of the readings that confirm a charge, after `now`.
    fn confirming(now: &mut Instant) -> Vec<Instant> {
        let start = *now;
        *now += CONFIRM_AFTER * 2;
        (0..u32::from(CONFIRM_READINGS))
            .map(|step| start + CONFIRM_AFTER * step / (u32::from(CONFIRM_READINGS) - 1))
            .collect()
    }

    #[test]
    fn a_low_battery_is_announced_once_per_episode_even_after_a_restart() {
        use BatteryPower::{Charging, Discharging};
        let mut now = Instant::now();
        let ledger = Memory::new(|_| {});
        let mut outbox = Outbox::default();
        let mut engine = Engine::default();
        let devices = scan(&mut Supervisor::new("a".into()), &["1-4"]);
        let mut feed = |engine: &mut Engine, devices: &[DeviceSnapshot], percent, power, at| {
            for (index, now) in confirming(&mut now).into_iter().enumerate() {
                let at = at + index as f64 / 10.0;
                let view = view(
                    devices.to_vec(),
                    vec![headset(&devices[0], percent, power, at)],
                );
                engine.step(&view, &ledger, &mut outbox, true, now);
            }
            outbox.take()
        };
        assert!(feed(&mut engine, &devices, 21, Discharging, 1.0).is_empty());
        assert_eq!(
            feed(&mut engine, &devices, 20, Discharging, 2.0),
            [(LOW, format!("{} · 20% restantes", devices[0].display_name))]
        );
        assert!(feed(&mut engine, &devices, 15, Discharging, 3.0).is_empty());

        // Restart and reconnection: another process and another session ID.
        let mut engine = Engine::default();
        let again = scan(&mut Supervisor::new("b".into()), &["1-5"]);
        assert_ne!(devices[0].id, again[0].id);
        assert!(feed(&mut engine, &again, 14, Discharging, 4.0).is_empty());
        assert!(feed(&mut engine, &again, 14, Charging, 5.0).is_empty());
        assert_eq!(feed(&mut engine, &again, 14, Discharging, 6.0).len(), 1);
    }

    #[test]
    fn publishing_the_same_reading_again_does_not_confirm_a_low_battery() {
        let start = Instant::now();
        let ledger = Memory::new(|_| {});
        let mut outbox = Outbox::default();
        let mut engine = Engine::default();
        let devices = scan(&mut Supervisor::new("a".into()), &["1-4"]);
        let mut feed = |at: f64, after: Duration| {
            let unit = headset(&devices[0], 5, BatteryPower::Discharging, at);
            let view = view(devices.clone(), vec![unit]);
            engine.step(&view, &ledger, &mut outbox, false, start + after);
            outbox.take().len()
        };
        for times in 0..6 {
            assert_eq!(feed(1.0, CONFIRM_AFTER * times), 0);
        }
        assert_eq!(feed(2.0, CONFIRM_AFTER * 6), 0);
        assert_eq!(feed(3.0, CONFIRM_AFTER * 7), 1);
    }

    #[test]
    fn the_battery_policy_of_the_model_and_the_global_switch_are_respected() {
        let mut now = Instant::now();
        let ledger = Memory::new(|settings| settings.alert_battery = false);
        let model = |battery| ModelPreference {
            model: DeviceModel::AstroA50Gen4PcXbox,
            custom_name: Some("Fone <da> sala".into()),
            battery,
            keyboard: Default::default(),
            highlight_keys: false,
            appearance: None,
            picture: None,
        };
        let mut outbox = Outbox::default();
        let mut engine = Engine::default();
        let devices = scan(&mut Supervisor::new("a".into()), &["1-4"]);
        let mut feed = |percent, at| {
            for (index, now) in confirming(&mut now).into_iter().enumerate() {
                let at = at + index as f64 / 10.0;
                let unit = headset(&devices[0], percent, BatteryPower::Discharging, at);
                let view = view(devices.clone(), vec![unit]);
                engine.step(&view, &ledger, &mut outbox, false, now);
            }
            outbox.take()
        };
        assert!(feed(5, 1.0).is_empty());
        ledger.change(|snapshot| {
            snapshot.settings.alert_battery = true;
            snapshot.models = vec![model(BatteryPreference::Disabled)];
        });
        assert!(feed(5, 2.0).is_empty());
        ledger.change(|snapshot| snapshot.models = vec![model(BatteryPreference::Custom(10))]);
        assert!(feed(11, 3.0).is_empty());
        assert_eq!(
            feed(10, 4.0),
            [(LOW, "Fone <da> sala · 10% restantes".into())]
        );
    }

    #[test]
    fn a_refused_low_battery_is_retried_later_and_a_failed_record_is_kept() {
        let start = Instant::now();
        let ledger = Memory::new(|_| {});
        ledger.writable.set(false);
        let mut outbox = Outbox {
            refuse: true,
            ..Outbox::default()
        };
        let mut engine = Engine::default();
        let devices = scan(&mut Supervisor::new("a".into()), &["1-4"]);
        let mut feed = |outbox: &mut Outbox, at: u64| {
            let unit = headset(&devices[0], 9, BatteryPower::Discharging, at as f64);
            let view = view(devices.clone(), vec![unit]);
            engine.step(
                &view,
                &ledger,
                outbox,
                false,
                start + Duration::from_secs(at),
            );
            outbox.take().len()
        };
        assert_eq!(feed(&mut outbox, 0), 0);
        assert_eq!(feed(&mut outbox, 150), 0);
        assert_eq!(feed(&mut outbox, 300), 0);
        outbox.refuse = false;
        assert_eq!(feed(&mut outbox, 345), 0);
        assert_eq!(feed(&mut outbox, 390), 1);
        assert!(ledger.episodes.borrow().is_empty());
        ledger.writable.set(true);
        assert_eq!(feed(&mut outbox, 435), 0);
        assert_eq!(ledger.episodes.borrow().len(), 1);
    }

    #[test]
    fn the_charged_unit_of_a_pair_does_not_repeat_the_alert_of_the_other() {
        let now = Instant::now();
        let ledger = Memory::new(|_| {});
        let mut outbox = Outbox::default();
        let mut engine = Engine::default();
        let devices = scan(&mut Supervisor::new("a".into()), &["1-4", "1-5"]);
        for at in 0..4 {
            let at = f64::from(at);
            let units = vec![
                headset(&devices[0], 90, BatteryPower::Discharging, at),
                headset(&devices[1], 10, BatteryPower::Discharging, at),
            ];
            engine.step(
                &view(devices.clone(), units),
                &ledger,
                &mut outbox,
                false,
                now + CONFIRM_AFTER * at as u32,
            );
        }
        assert_eq!(outbox.take().len(), 1);
    }

    #[test]
    fn connections_follow_the_preference_and_its_return_announces_nothing_old() {
        let mut now = Instant::now();
        let ledger = Memory::new(|settings| settings.alert_connection = false);
        let mut outbox = Outbox::default();
        let mut engine = Engine::default();
        let mut supervisor = Supervisor::new("a".into());
        let mut settle = |keys: &[&str]| {
            let view = view(scan(&mut supervisor, keys), Vec::new());
            let deadline = engine.step(&view, &ledger, &mut outbox, true, now);
            now += CONNECTION_SETTLE;
            assert_eq!(engine.step(&view, &ledger, &mut outbox, true, now), None);
            (deadline.is_some(), outbox.take())
        };
        assert_eq!(settle(&["1-4"]), (false, vec![]));
        assert_eq!(settle(&[]), (true, vec![]));
        ledger.change(|snapshot| snapshot.settings.alert_connection = true);
        assert_eq!(settle(&[]), (false, vec![]));
        let name = DeviceModel::AstroA50Gen4PcXbox.display_name();
        assert_eq!(
            settle(&["1-4"]),
            (true, vec![("Dispositivo conectado", name.into())])
        );
        ledger.change(|snapshot| snapshot.settings.language = Language::English);
        assert_eq!(
            settle(&[]),
            (true, vec![("Device disconnected", name.into())])
        );
    }

    #[test]
    fn a_failure_is_announced_only_out_of_the_window() {
        for (in_use, enabled, expected) in [(false, true, 1), (true, true, 0), (false, false, 0)] {
            let now = Instant::now();
            let ledger = Memory::new(|settings| settings.alert_communication = enabled);
            let mut outbox = Outbox::default();
            let mut engine = Engine::default();
            let devices = scan(&mut Supervisor::new("a".into()), &["1-4"]);
            let failing = HeadsetView {
                device: devices[0].id.clone(),
                headset: HeadsetState::Unknown,
                battery: None,
                link: LinkState::Failing,
            };
            let view = view(devices, vec![failing]);
            let due = engine.step(&view, &ledger, &mut outbox, in_use, now);
            assert_eq!(due, Some(now + FAILURE_PERSISTS));
            let later = now + FAILURE_PERSISTS;
            assert_eq!(
                engine.step(&view, &ledger, &mut outbox, in_use, later),
                None
            );
            engine.step(&view, &ledger, &mut outbox, false, later);
            assert_eq!(outbox.take().len(), expected);
        }
    }

    #[test]
    fn unreadable_preferences_send_nothing_and_are_tried_again() {
        let now = Instant::now();
        let ledger = Memory::new(|_| {});
        ledger.settings.replace(None);
        let mut outbox = Outbox::default();
        let devices = scan(&mut Supervisor::new("a".into()), &["1-4"]);
        let unit = headset(&devices[0], 5, BatteryPower::Discharging, 1.0);
        let view = view(devices, vec![unit]);
        let next = Engine::default().step(&view, &ledger, &mut outbox, false, now);
        assert_eq!(next, Some(now + STORE_RETRY));
        assert!(outbox.take().is_empty());
    }

    #[test]
    fn simulated_data_never_reaches_the_session() {
        let demo = Inventory::new(Some(alloy_core::SimulationScenario::Present), true, None);
        assert!(demo.notices().is_none());
    }

    #[test]
    fn only_the_default_action_of_a_known_notification_opens_the_window() {
        let mut sent = vec![(7, String::new())];
        let pair = |id: u32, text: &str| (id, text).to_variant();
        assert_eq!(
            clicked(&mut sent, "ActionInvoked", &pair(8, "default")),
            None
        );
        assert_eq!(clicked(&mut sent, "ActionInvoked", &pair(7, "other")), None);
        assert_eq!(
            clicked(&mut sent, "ActivationToken", &pair(7, "token")),
            None
        );
        assert_eq!(
            clicked(&mut sent, "ActionInvoked", &pair(7, "default")),
            Some("token".into())
        );
        clicked(
            &mut sent,
            "NotificationClosed",
            &(7_u32, 2_u32).to_variant(),
        );
        assert!(sent.is_empty());
        assert_eq!(clicked(&mut sent, "ActionInvoked", &().to_variant()), None);
    }

    /// Private bus: the tests never notify the session of the user. Without
    /// service directories, it also never activates the notification server
    /// installed on the machine, as the standard session configuration would.
    struct Bus(Child, String);

    const BUS_CONFIG: &str = r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
      "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
    <busconfig>
      <type>session</type>
      <listen>unix:tmpdir=/tmp</listen>
      <policy context="default">
        <allow send_destination="*" eavesdrop="true"/>
        <allow eavesdrop="true"/>
        <allow own="*"/>
      </policy>
    </busconfig>"#;

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    impl Bus {
        fn start() -> Self {
            // Lido pelo daemon antes de publicar o endereço.
            let config = tempfile::NamedTempFile::new().unwrap();
            std::fs::write(config.path(), BUS_CONFIG).unwrap();
            let mut child = Command::new("dbus-daemon")
                .arg(format!("--config-file={}", config.path().display()))
                .args(["--nofork", "--nopidfile", "--print-address=1"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("dbus-daemon é necessário para as regressões de notificação");
            let mut address = String::new();
            BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut address)
                .unwrap();
            Self(child, address.trim().to_owned())
        }

        fn connect(&self) -> gio::DBusConnection {
            connect(&self.1)
        }
    }

    fn connect(address: &str) -> gio::DBusConnection {
        gio::DBusConnection::for_address_sync(
            address,
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .unwrap()
    }

    const SERVER: &str = r#"<node><interface name="org.freedesktop.Notifications">
      <method name="GetCapabilities"><arg type="as" direction="out"/></method>
      <method name="Notify">
        <arg type="s" direction="in"/><arg type="u" direction="in"/>
        <arg type="s" direction="in"/><arg type="s" direction="in"/>
        <arg type="s" direction="in"/><arg type="as" direction="in"/>
        <arg type="a{sv}" direction="in"/><arg type="i" direction="in"/>
        <arg type="u" direction="out"/>
      </method>
    </interface></node>"#;

    /// Exchanges one notification with a server of the freedesktop interface,
    /// in another connection, and returns what the server received.
    fn exchange(capabilities: &'static [&'static str]) -> (glib::Variant, Vec<String>) {
        let bus = Bus::start();
        let address = bus.1.clone();
        let (ready, started) = std::sync::mpsc::channel();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let (received, notified) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let context = glib::MainContext::new();
            context
                .with_thread_default(|| {
                    let connection = connect(&address);
                    let node = gio::DBusNodeInfo::for_xml(SERVER).unwrap();
                    connection
                        .register_object(PATH, &node.lookup_interface(SERVICE).unwrap())
                        .method_call(move |connection, _, _, _, method, parameters, invocation| {
                            if method == "GetCapabilities" {
                                invocation.return_value(Some(&(capabilities,).to_variant()));
                                return;
                            }
                            invocation.return_value(Some(&(41_u32,).to_variant()));
                            received.send(parameters).unwrap();
                            for (signal, text) in [
                                ("ActivationToken", "token-41"),
                                ("ActionInvoked", "default"),
                            ] {
                                connection
                                    .emit_signal(
                                        None,
                                        PATH,
                                        SERVICE,
                                        signal,
                                        Some(&(41_u32, text).to_variant()),
                                    )
                                    .unwrap();
                            }
                        })
                        .build()
                        .unwrap();
                    connection
                        .call_sync(
                            Some("org.freedesktop.DBus"),
                            "/org/freedesktop/DBus",
                            "org.freedesktop.DBus",
                            "RequestName",
                            Some(&(SERVICE, 4_u32).to_variant()),
                            None,
                            gio::DBusCallFlags::NONE,
                            2_000,
                            gio::Cancellable::NONE,
                        )
                        .unwrap();
                    ready.send(()).unwrap();
                    while stopped.try_recv().is_err() {
                        context.iteration(false);
                        std::thread::sleep(Duration::from_millis(2));
                    }
                })
                .unwrap();
        });
        started.recv().unwrap();

        let context = glib::MainContext::new();
        let opened = Rc::new(RefCell::new(Vec::new()));
        let parameters = context
            .with_thread_default(|| {
                let client = bus.connect();
                let opens = opened.clone();
                watch_clicks_on(&client, move |token| opens.borrow_mut().push(token));
                let message = Notice::LowBattery { percent: 15 }.message("Fone <b>&", false);
                assert_eq!(notify(&client, STABLE, &message).unwrap(), 41);
                let limit = Instant::now() + Duration::from_secs(2);
                while opened.borrow().is_empty() && Instant::now() < limit {
                    context.iteration(false);
                    std::thread::sleep(Duration::from_millis(2));
                }
                notified.recv().unwrap()
            })
            .unwrap();
        stop.send(()).unwrap();
        server.join().unwrap();
        let opened = opened.borrow().clone();
        (parameters, opened)
    }

    #[test]
    fn the_session_service_receives_the_approved_content_and_the_click_opens_the_window() {
        let (sent, opened) = exchange(&["actions", "body", "body-markup"]);
        assert_eq!(sent.type_().as_str(), "(susssasa{sv}i)");
        let text = |index| sent.child_value(index).get::<String>().unwrap();
        assert_eq!(text(0), "Alloy Engine");
        assert_eq!(text(2), "com.alloyengine.desktop");
        assert_eq!(text(3), "Bateria baixa");
        assert_eq!(text(4), "Fone &lt;b&gt;&amp; · 15% restantes");
        assert_eq!(
            sent.child_value(5).get::<Vec<String>>().unwrap(),
            ["default", "Abrir"]
        );
        let hints: HashMap<String, glib::Variant> = sent.child_value(6).get().unwrap();
        assert_eq!(hints["urgency"].get::<u8>(), Some(2));
        assert_eq!(hints["category"].get::<String>().unwrap(), "device");
        assert_eq!(hints["image-data"].type_().as_str(), "(iiibiiay)");
        assert_eq!(sent.child_value(7).get::<i32>(), Some(-1));
        assert_eq!(opened, ["token-41"]);
    }

    #[test]
    fn without_actions_or_markup_the_notification_only_informs() {
        let message = Notice::Connected.message("Fone & base", true);
        let sent = payload(STABLE, &message, &["body".into()]);
        assert_eq!(sent.child_value(4).get::<String>().unwrap(), "Fone & base");
        assert!(sent.child_value(5).get::<Vec<String>>().unwrap().is_empty());
    }

    #[test]
    fn a_missing_service_is_a_failure_and_never_a_delivery() {
        let bus = Bus::start();
        let message = Notice::Connected.message("ASTRO A50", false);
        assert!(notify(&bus.connect(), STABLE, &message).is_err());
    }

    /// Shows the four types in both languages on the real desktop, without any
    /// device: `cargo test -p alloy-engine approved_samples -- --ignored`.
    #[test]
    #[ignore = "envia oito notificações de exemplo ao serviço da sessão atual"]
    fn approved_samples_on_the_current_session() {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
        for english in [false, true] {
            for (notice, name) in [
                (Notice::LowBattery { percent: 15 }, "ASTRO A50"),
                (Notice::Connected, "Redragon VATA PRO"),
                (Notice::Disconnected, "ASTRO A50"),
                (Notice::CommunicationError, "ASTRO A50"),
            ] {
                notify(&bus, STABLE, &notice.message(name, english)).unwrap();
            }
        }
    }
}
