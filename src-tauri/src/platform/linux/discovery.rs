//! Passive USB/HID metadata. Only sysfs attributes and udev are read.

mod a50_backup;
mod a50_edit;
mod a50_hid;
pub(crate) use a50_edit::Edit as NativeEdit;
mod a50_memory;
mod a50_preview;
mod a50_quiet;
mod a50_read;
pub(crate) use a50_memory::MemoryRequest;
use a50_read::MemoryResult;
mod dex;
mod dex_save;
mod sysfs;
mod vata;
mod vata_write;

#[cfg(test)]
mod a50_bench;

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    os::unix::net::UnixStream,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use a50_read::{ReadTargets, Reader};
use alloy_core::astro::AstroActivity;
use alloy_core::dex::session::SaveGate;
use alloy_core::{ConnectionState, DeviceSnapshot, DiscoveryState, inventory::Supervisor};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
};

use super::audio::{self, UsbTargets};
use crate::inventory::Published;

const RECOVERY: Timespec = Timespec {
    tv_sec: 30,
    tv_nsec: 0,
};
const COALESCE: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 90_000_000,
};
const MAX_EVENTS: usize = 256;

#[derive(Default)]
struct Signal {
    automatic: AtomicBool,
    manual: AtomicBool,
    stop: AtomicBool,
}

pub struct Worker {
    signals: Arc<Signal>,
    wake: UnixStream,
    thread: Option<JoinHandle<()>>,
    audio: Option<audio::Observer>,
    astro: Option<Reader>,
    vata: Option<vata::Reader>,
    dex: Option<dex::Reader>,
}

impl Worker {
    pub fn start(
        shared: Arc<Mutex<Published>>,
        automatic: bool,
        safety: Option<Arc<super::safety::HardwareSafety>>,
    ) -> Option<Self> {
        let (wake, incoming) = UnixStream::pair().ok()?;
        wake.set_nonblocking(true).ok()?;
        incoming.set_nonblocking(true).ok()?;
        let signals = Arc::new(Signal {
            automatic: AtomicBool::new(automatic),
            ..Signal::default()
        });
        let targets = UsbTargets::default();
        let dex_safety = safety.clone();
        let vata = cfg!(not(test))
            .then(|| {
                vata::Reader::start(
                    shared.clone(),
                    safety.clone(),
                    crate::capabilities::process().vata_read,
                )
            })
            .flatten();
        let astro = (cfg!(not(test)) && crate::capabilities::process().hid_read)
            .then(|| Reader::start(shared.clone(), safety))
            .flatten();
        let dex = (cfg!(not(test)) && crate::capabilities::process().dex_read)
            .then(|| {
                let rescan = wake.try_clone().ok()?;
                let gate = if crate::capabilities::process().dex_save {
                    SaveGate::Released
                } else {
                    SaveGate::Closed
                };
                dex::Reader::start(shared.clone(), dex_safety, rescan, gate)
            })
            .flatten();
        let thread = {
            let signals = signals.clone();
            let shared = shared.clone();
            let targets = targets.clone();
            let astro = astro.as_ref().map(|reader| reader.targets.clone());
            let vata = vata.as_ref().map(|reader| reader.handle.clone());
            let dex = dex.as_ref().map(|reader| reader.handle.clone());
            thread::Builder::new()
                .name("alloy-udev".into())
                .spawn(move || run(incoming, signals, shared, targets, astro, vata, dex))
                .ok()?
        };
        let audio = audio::Observer::start(shared, targets);
        Some(Self {
            signals,
            wake,
            thread: Some(thread),
            audio,
            astro,
            vata,
            dex,
        })
    }

    fn notify(&self) {
        let _ = (&self.wake).write(&[1]);
    }

    pub fn refresh(&self) {
        self.signals.manual.store(true, Ordering::Release);
        self.notify();
        if let Some(reader) = &self.dex {
            reader.handle.refresh_all();
        }
    }

    pub fn set_automatic(&self, automatic: bool) {
        if self.signals.automatic.swap(automatic, Ordering::AcqRel) != automatic {
            self.notify();
        }
    }

    pub fn set_astro_activity(&self, activity: AstroActivity) {
        if let Some(reader) = &self.dex {
            reader.handle.set_home(activity == AstroActivity::Home);
        }
        if let Some(reader) = self.astro.as_ref() {
            reader.targets.set_activity(activity);
        }
    }

    /// Keeps the sparse telemetry of the headset without an open view.
    pub fn set_monitoring(&self, monitoring: bool) {
        if let Some(reader) = self.astro.as_ref() {
            reader.targets.set_monitoring(monitoring);
        }
    }

    /// To call when the physical safety ends its preparation: a reader that found
    /// it unfinished reads now (REF-081). The other readers wait by themselves.
    pub fn on_prepared(&self) -> impl FnOnce() + Send + 'static {
        let astro = self.astro.as_ref().map(|reader| reader.targets.clone());
        move || {
            if let Some(targets) = astro {
                targets.wake();
            }
        }
    }

    /// Explicit retry after the device was found in use by another process.
    pub fn retry_astro(&self) {
        if let Some(reader) = self.astro.as_ref() {
            reader.targets.retry();
        }
    }

    /// The HID reader is enabled for this process.
    pub fn reads_astro(&self) -> bool {
        self.astro.is_some()
    }

    /// The VATA reader opens the device node (not the bench fixture).
    pub fn reads_vata(&self) -> bool {
        self.vata.is_some()
            && matches!(
                crate::capabilities::process().vata_read,
                crate::inventory::vata::ReadMode::Device | crate::inventory::vata::ReadMode::Helper
            )
    }

    /// The reader of the DEX opens the device node.
    pub fn reads_dex(&self) -> bool {
        self.dex.is_some()
    }

    pub fn refresh_dex(&self, id: &alloy_core::DeviceId) {
        if let Some(reader) = &self.dex {
            reader.handle.refresh(id);
        }
    }

    /// Applies one gesture on the mouse. `None` without a reader; the receiver
    /// ends when the outcome is published.
    pub fn adjust_dex(
        &self,
        key: crate::inventory::vata::ReadKey,
        intent: alloy_core::dex::DexIntent,
    ) -> Option<std::sync::mpsc::Receiver<()>> {
        let action = dex::Action::Adjust(intent);
        Some(self.dex.as_ref()?.handle.act(key, action))
    }

    /// Saves what is pending in the memory of the mouse, as [`Self::adjust_dex`].
    pub fn save_dex(
        &self,
        key: crate::inventory::vata::ReadKey,
    ) -> Option<std::sync::mpsc::Receiver<()>> {
        Some(self.dex.as_ref()?.handle.act(key, dex::Action::Save))
    }

    /// The mouse on the open screen, or none.
    pub fn watch_dex(&self, id: Option<alloy_core::DeviceId>) {
        if let Some(reader) = &self.dex {
            reader.handle.watch(id);
        }
    }

    /// Queues one validated VATA intent. `Err` gives it back when this
    /// process has no writer; `Ok` carries an intent it replaced.
    pub fn apply_vata(
        &self,
        job: crate::inventory::vata::ApplyJob,
    ) -> Result<Option<crate::inventory::vata::ApplyJob>, Box<crate::inventory::vata::ApplyJob>>
    {
        match &self.vata {
            Some(reader) => Ok(reader.handle.apply(job)),
            None => Err(Box::new(job)),
        }
    }

    /// Queues one VATA reading. False when this process has no reader.
    pub fn read_vata(&self, key: crate::inventory::vata::ReadKey) -> bool {
        self.vata
            .as_ref()
            .map(|reader| reader.handle.submit(key))
            .is_some()
    }

    pub fn native_gates(&self) -> alloy_core::astro::transport::Gates {
        self.astro
            .as_ref()
            .map_or(Default::default(), |reader| reader.gates)
    }

    pub fn queue_native(
        &self,
        edit: NativeEdit,
    ) -> Option<std::sync::mpsc::Receiver<alloy_core::astro::AstroOutcome>> {
        self.astro.as_ref()?.submit(edit)
    }

    pub(crate) fn save_settings(
        &self,
        context: alloy_core::astro::transport::Context,
        accepted: Vec<alloy_core::astro::equalizer::save_preflight::PendingNative>,
    ) {
        if let Some(reader) = self.astro.as_ref() {
            reader.save_settings(context, accepted);
        }
    }

    pub fn postpone_settings_save(&self) {
        if let Some(reader) = self.astro.as_ref() {
            reader.postpone_settings_save();
        }
    }

    pub(crate) fn eq_memory(
        &self,
        context: alloy_core::astro::transport::Context,
        request: MemoryRequest,
    ) -> Option<std::sync::mpsc::Receiver<MemoryResult>> {
        self.astro.as_ref()?.eq_memory(context, request)
    }

    pub fn meter(&self) -> Option<Arc<audio::meter::Control>> {
        self.audio.as_ref().map(audio::Observer::meter)
    }

    pub fn audio_writer(&self) -> Option<audio::writer::Sender> {
        self.audio.as_ref().map(audio::Observer::writer)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // First, while the discovery still vouches for the connection: a preview
        // in progress gives the slot its bands back before the exit (REF-060).
        drop(self.astro.take());
        self.signals.stop.store(true, Ordering::Release);
        self.notify();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn monitor() -> std::io::Result<udev::MonitorSocket> {
    udev::MonitorBuilder::new()?
        .match_subsystem("usb")?
        .match_subsystem("hid")?
        .match_subsystem("hidraw")?
        .listen()
}

#[derive(Default)]
struct Batch {
    invalidated: BTreeSet<String>,
    uncertain: BTreeSet<String>,
    latest: BTreeMap<String, u64>,
    consumed: usize,
}

impl Batch {
    fn record(&mut self, key: String, sequence: u64, event: udev::EventType) {
        let latest = self.latest.entry(key.clone()).or_default();
        if sequence <= *latest {
            return;
        }
        *latest = sequence;
        match event {
            udev::EventType::Remove => {
                self.invalidated.insert(key);
            }
            udev::EventType::Unbind => {
                self.uncertain.insert(key);
            }
            _ => {}
        }
    }

    fn drain(&mut self, socket: &udev::MonitorSocket) -> bool {
        for event in socket.iter().take(MAX_EVENTS) {
            self.consumed += 1;
            if self.consumed > MAX_EVENTS {
                return false;
            }
            // A parent removal confirms disconnection. Unbind invalidates continuity.
            // Child changes call for a scan without retiring the USB parent.
            let usb_parent = event.subsystem().is_some_and(|value| value == "usb")
                && event.devtype().is_some_and(|value| value == "usb_device");
            if usb_parent && let Some(key) = event.syspath().to_str() {
                self.record(key.into(), event.sequence_number(), event.event_type());
            }
        }
        self.consumed < MAX_EVENTS
    }
}

fn run(
    mut incoming: UnixStream,
    signals: Arc<Signal>,
    shared: Arc<Mutex<Published>>,
    targets: UsbTargets,
    astro: Option<ReadTargets>,
    vata: Option<vata::Handle>,
    dex: Option<dex::Handle>,
) {
    let mut supervisor = Supervisor::new(uuid::Uuid::new_v4().simple().to_string());
    let mut socket = monitor().ok();
    let mut continuity_lost = false;
    let mut scanner = sysfs::Scanner::new(dex.as_ref().map(|dex| dex.pairings.clone()));
    shared
        .lock()
        .unwrap()
        .replace(DiscoveryState::Searching, Vec::new());
    let mut initial = true;
    let mut batch = Batch::default();
    loop {
        if signals.stop.load(Ordering::Acquire) {
            break;
        }
        supervisor.confirm_removals(&batch.invalidated);
        if continuity_lost || !batch.uncertain.is_empty() {
            if let Some(astro) = &astro {
                astro.clear();
            }
            if continuity_lost {
                supervisor.suspend();
                continuity_lost = false;
            } else {
                supervisor.suspend_connections(&batch.uncertain);
            }
            shared
                .lock()
                .unwrap()
                .replace(DiscoveryState::Degraded, supervisor.devices());
            targets.replace(&supervisor);
            batch.uncertain.clear();
        }

        let manual = signals.manual.swap(false, Ordering::AcqRel);
        let accept_new = initial || manual || signals.automatic.load(Ordering::Acquire);
        match scanner.enumerate() {
            Ok(scan) => {
                let devices = supervisor.reconcile(scan, &batch.invalidated, accept_new);
                let status = discovery_state(socket.is_some(), &devices);
                let astro_devices = astro.as_ref().map(|_| devices.clone());
                let (observations, vata_targets) =
                    vata_view(&scanner.vata_units, &supervisor, &devices);
                let (mice, dex_targets) = dex_view(&scanner.dex_units, &supervisor, &devices);
                let rereads = {
                    let mut state = shared.lock().unwrap();
                    state.dex_observe(mice);
                    state.update_astro_ports(&supervisor);
                    state.replace(status, devices);
                    state.vata_observe(observations)
                };
                if let Some(dex) = &dex {
                    dex.replace(dex_targets);
                }
                if let Some(vata) = &vata {
                    vata.replace(vata_targets);
                    for key in rereads {
                        vata.submit(key);
                    }
                } else {
                    let mut state = shared.lock().unwrap();
                    for key in rereads {
                        state.vata_complete(
                            &key,
                            crate::inventory::vata::Outcome::Read(Err(
                                alloy_core::vata::reading::ReadFailure::Stale,
                            )),
                        );
                    }
                }
                if let (Some(astro), Some(devices)) = (&astro, astro_devices) {
                    astro.replace(&scanner.astro_targets, &supervisor, &devices);
                }
                targets.replace(&supervisor);
                initial = false;
                batch.invalidated.clear();
            }
            Err(_) => {
                if let Some(astro) = &astro {
                    astro.clear();
                }
                supervisor.suspend();
                shared
                    .lock()
                    .unwrap()
                    .replace(DiscoveryState::Failed, supervisor.devices());
                targets.replace(&supervisor);
            }
        }

        batch.consumed = 0;
        // A coarse reconciliation recovers lost netlink messages and ACL-only changes.
        let readiness = wait(&incoming, socket.as_ref(), &RECOVERY);
        match readiness {
            Ok((true, _)) => {
                let _ = incoming.read(&mut [0; 256]);
            }
            Ok((false, _)) | Err(Errno::INTR) => {}
            Err(_) => {
                continuity_lost = true;
                socket = None;
            }
        }
        if signals.stop.load(Ordering::Acquire) {
            break;
        }
        if let Some(current) = &socket {
            if readiness.is_ok_and(|(_, events)| {
                events.intersects(PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL)
            }) {
                socket = None;
                continuity_lost = true;
            } else if readiness.is_ok_and(|(_, events)| events.contains(PollFlags::IN)) {
                // Coalesce a burst without delaying the worker indefinitely.
                let mut intact = batch.drain(current);
                if intact && wait(&incoming, None, &COALESCE).is_ok() {
                    intact = batch.drain(current);
                }
                if !intact {
                    socket = None;
                    continuity_lost = true;
                }
            }
        } else if let Ok(restarted) = monitor() {
            socket = Some(restarted);
        }
        if batch.latest.len() > 1024 {
            // Bounding the anti-replay map also bounds work across long sessions.
            batch.latest.clear();
        }
    }
    targets.clear();
}

/// Identity of each recognized VATA session and the readable targets. Units
/// that are suspended are inconclusive; removed ones are disconnected.
fn vata_view(
    units: &[vata::VataUnit],
    supervisor: &Supervisor,
    devices: &[DeviceSnapshot],
) -> (Vec<crate::inventory::vata::Observation>, Vec<vata::Target>) {
    use alloy_core::{DeviceModel, vata::identity::IdentityVerdict};
    let sessions = supervisor.sessions_of(DeviceModel::RedragonVataProAbnt2);
    let mut targets = Vec::new();
    let observations = devices
        .iter()
        .filter(|device| device.model == DeviceModel::RedragonVataProAbnt2)
        .map(|device| {
            let session = sessions.iter().find(|(_, target)| {
                target.id == device.id && target.generation == device.generation
            });
            let unit = session.and_then(|(key, _)| units.iter().find(|unit| unit.key == *key));
            if let (Some((_, session)), Some(unit), Some(hid_generation)) =
                (session, unit, device.hid_generation)
                && let Some(path) = &unit.path
            {
                targets.push(vata::Target {
                    key: crate::inventory::vata::ReadKey {
                        id: device.id.clone(),
                        generation: device.generation,
                        hid_generation,
                    },
                    path: path.clone(),
                    usb_token: session.incarnation.clone(),
                });
            }
            let connected = device.connection != ConnectionState::Disconnected;
            crate::inventory::vata::Observation {
                id: device.id.clone(),
                generation: device.generation,
                hid_generation: device.hid_generation,
                connected,
                unit: match unit {
                    Some(unit) if device.connection == ConnectionState::Connected => unit.verdict,
                    _ => IdentityVerdict::Inconclusive,
                },
                revision: unit.and_then(|unit| unit.revision),
                interface: unit.and_then(|unit| unit.interface),
                collection: unit.is_some_and(|unit| unit.collection),
                fingerprint: unit.is_some_and(|unit| unit.fingerprint),
                port: unit.and_then(|unit| unit.port.clone()),
                accessible: unit.is_some_and(|unit| unit.accessible),
            }
        })
        .collect();
    (observations, targets)
}

/// The recognized DEX sessions and what the reader may open now, including the
/// receivers that have not said which mouse they have.
fn dex_view(
    units: &[dex::DexUnit],
    supervisor: &Supervisor,
    devices: &[DeviceSnapshot],
) -> (
    Vec<(crate::inventory::vata::ReadKey, alloy_core::dex::DexLink)>,
    Vec<dex::Target>,
) {
    let sessions = supervisor.sessions_of(alloy_core::DeviceModel::LogitechSuperlight2Dex);
    let targets: Vec<_> = units
        .iter()
        .map(|unit| {
            let session = sessions
                .get(&unit.key)
                .filter(|session| session.incarnation == unit.usb_token);
            let key = session.and_then(|session| {
                let device = devices.iter().find(|device| device.id == session.id)?;
                Some(crate::inventory::vata::ReadKey {
                    id: device.id.clone(),
                    generation: device.generation,
                    hid_generation: device.hid_generation?,
                })
            });
            dex::Target {
                key,
                link: unit.link,
                path: unit.path.clone(),
                usb_token: unit.usb_token.clone(),
            }
        })
        .collect();
    let mice = targets
        .iter()
        .filter_map(|target| Some((target.key.clone()?, target.link)))
        .collect();
    (mice, targets)
}

fn discovery_state(monitor_available: bool, devices: &[DeviceSnapshot]) -> DiscoveryState {
    if !monitor_available
        || devices
            .iter()
            .any(|device| device.connection == ConnectionState::Unknown)
    {
        DiscoveryState::Degraded
    } else if devices
        .iter()
        .any(|device| device.connection == ConnectionState::Connected)
    {
        DiscoveryState::Available
    } else {
        DiscoveryState::Empty
    }
}

fn wait(
    wake: &UnixStream,
    monitor: Option<&udev::MonitorSocket>,
    timeout: &Timespec,
) -> Result<(bool, PollFlags), Errno> {
    let input = PollFd::new(wake, PollFlags::IN);
    if let Some(socket) = monitor {
        let mut fds = [input, PollFd::new(socket, PollFlags::IN)];
        poll(&mut fds, Some(timeout))?;
        Ok((!fds[0].revents().is_empty(), fds[1].revents()))
    } else {
        let mut fds = [input];
        poll(&mut fds, Some(timeout))?;
        Ok((!fds[0].revents().is_empty(), PollFlags::empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_duplicates_do_not_retire_a_reconciled_connection() {
        let mut batch = Batch::default();
        batch.record("candidate".into(), 10, udev::EventType::Remove);
        batch.invalidated.clear();
        batch.record("candidate".into(), 11, udev::EventType::Add);
        batch.record("candidate".into(), 10, udev::EventType::Remove);
        batch.record("candidate".into(), 11, udev::EventType::Remove);
        assert!(batch.invalidated.is_empty());
        batch.record("candidate".into(), 12, udev::EventType::Remove);
        assert!(batch.invalidated.contains("candidate"));
    }
    #[test]
    fn unbind_is_uncertainty_and_only_a_remove_marks_confirmed_disconnection() {
        let mut batch = Batch::default();
        batch.record("candidate".into(), 10, udev::EventType::Unbind);
        assert!(batch.uncertain.contains("candidate"));
        assert!(batch.invalidated.is_empty());
        batch.record("candidate".into(), 11, udev::EventType::Remove);
        assert!(batch.invalidated.contains("candidate"));
    }
}
