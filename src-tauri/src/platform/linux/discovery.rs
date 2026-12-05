//! Passive USB/HID metadata. Only sysfs attributes and udev are read.

mod sysfs;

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

use alloy_core::{DiscoveryState, inventory::Supervisor};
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
    _audio: Option<audio::Observer>,
}

impl Worker {
    pub fn start(shared: Arc<Mutex<Published>>, automatic: bool) -> Option<Self> {
        let (wake, incoming) = UnixStream::pair().ok()?;
        wake.set_nonblocking(true).ok()?;
        incoming.set_nonblocking(true).ok()?;
        let signals = Arc::new(Signal {
            automatic: AtomicBool::new(automatic),
            ..Signal::default()
        });
        let targets = UsbTargets::default();
        let thread = {
            let signals = signals.clone();
            let shared = shared.clone();
            let targets = targets.clone();
            thread::Builder::new()
                .name("alloy-udev".into())
                .spawn(move || run(incoming, signals, shared, targets))
                .ok()?
        };
        let audio = audio::Observer::start(shared, targets);
        Some(Self {
            signals,
            wake,
            thread: Some(thread),
            _audio: audio,
        })
    }

    fn notify(&self) {
        let _ = (&self.wake).write(&[1]);
    }

    pub fn refresh(&self) {
        self.signals.manual.store(true, Ordering::Release);
        self.notify();
    }

    pub fn set_automatic(&self, automatic: bool) {
        if self.signals.automatic.swap(automatic, Ordering::AcqRel) != automatic {
            self.notify();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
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
    latest: BTreeMap<String, u64>,
    consumed: usize,
}

impl Batch {
    fn record(&mut self, key: String, sequence: u64, removal: bool) {
        let latest = self.latest.entry(key.clone()).or_default();
        if sequence <= *latest {
            return;
        }
        *latest = sequence;
        if removal {
            self.invalidated.insert(key);
        }
    }

    fn drain(&mut self, socket: &udev::MonitorSocket) -> bool {
        for event in socket.iter().take(MAX_EVENTS) {
            self.consumed += 1;
            if self.consumed > MAX_EVENTS {
                return false;
            }
            // USB removal and unbind immediately invalidate the entire connection.
            // Child changes trigger a scan and do not themselves remove the parent.
            let usb_parent = event.subsystem().is_some_and(|value| value == "usb")
                && event.devtype().is_some_and(|value| value == "usb_device");
            if usb_parent && let Some(key) = event.syspath().to_str() {
                let removal = matches!(
                    event.event_type(),
                    udev::EventType::Remove | udev::EventType::Unbind
                );
                self.record(key.into(), event.sequence_number(), removal);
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
) {
    let mut supervisor = Supervisor::new(uuid::Uuid::new_v4().simple().to_string());
    let mut socket = monitor().ok();
    let mut continuity_lost = false;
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
        let accept_new = initial
            || signals.manual.swap(false, Ordering::AcqRel)
            || signals.automatic.load(Ordering::Acquire);
        initial = false;
        match sysfs::enumerate() {
            Ok(observations) => {
                let devices = supervisor.reconcile(
                    observations,
                    &batch.invalidated,
                    accept_new,
                    continuity_lost,
                );
                targets.replace(&supervisor);
                let status = if socket.is_none() {
                    DiscoveryState::Degraded
                } else if devices
                    .iter()
                    .all(|d| d.connection == alloy_core::ConnectionState::Disconnected)
                {
                    DiscoveryState::Empty
                } else {
                    DiscoveryState::Available
                };
                shared.lock().unwrap().replace(status, devices);
                batch.invalidated.clear();
                continuity_lost = false;
            }
            Err(_) => {
                targets.clear();
                shared
                    .lock()
                    .unwrap()
                    .replace(DiscoveryState::Failed, Vec::new());
                continuity_lost = true;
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
        batch.record("candidate".into(), 10, true);
        batch.invalidated.clear();
        batch.record("candidate".into(), 11, false);
        batch.record("candidate".into(), 10, true);
        batch.record("candidate".into(), 11, true);
        assert!(batch.invalidated.is_empty());
        batch.record("candidate".into(), 12, true);
        assert!(batch.invalidated.contains("candidate"));
    }
}
