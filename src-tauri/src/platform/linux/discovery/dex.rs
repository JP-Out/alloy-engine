//! Reading, live adjustment and save of the Logitech DEX, by cable or through
//! its receiver (REF-050).
//!
//! The node is opened only during one reading or one gesture, after the same checks as the
//! other devices (USB IDs, revision, control interface, report descriptor and
//! the inode of the `hidraw`). What is sent comes only from
//! `alloy_core::dex::hidpp`. The memory of the mouse changes only in a save
//! asked by the person, inside the transaction of [`super::dex_save`].
//! Movement and buttons travel on other interfaces, never opened here.

use std::{
    collections::{BTreeMap, VecDeque},
    fs::File,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime},
};

use alloy_core::{
    DeviceId,
    dex::{
        self, DexIntent, DexLink, DexSave, DexSettings,
        hidpp::{
            Drafts, Failure, LONG_SIZE, Reply, ReportIo, Request, Saved, adjust_mouse,
            paired_with_dex, read_mouse, receiver_firmware,
        },
        session::SaveGate,
    },
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{FlockOperation, Mode, OFlags, flock, open},
    io::Errno,
};

use super::a50_hid::{NodePath, NodeSpec, VerifiedNode};
use crate::{
    inventory::{Published, dex::board::Outcome, vata::ReadKey},
    platform::linux::safety::{DeviceGuard, HardwareSafety, PREPARATION_WAIT, Refusal},
};

/// Limit of each exchange, the one used on the bench.
const EXCHANGE_TIMEOUT: Duration = Duration::from_millis(1_200);
/// The same for each part of a write, which must not be left halfway.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// The end of the process waits for a save that already started.
static NEVER: AtomicBool = AtomicBool::new(false);
/// How often a wait looks for the end of the process.
const STOP_CHECK: Duration = Duration::from_millis(100);
/// Reports of other origins tolerated in one exchange.
const MAX_FOREIGN_REPORTS: usize = 512;
/// How long a new connection is asked again soon: the mouse takes a few
/// seconds to come back to a receiver that was just plugged in.
const SETTLE: Duration = Duration::from_secs(20);

static CABLE_NODE: NodeSpec = NodeSpec {
    vendor: "046d",
    product: "c0a0",
    bcd: "3703",
    interface: "02",
    descriptor: dex::DESCRIPTOR_SHA256,
};
static RECEIVER_NODE: NodeSpec = NodeSpec {
    vendor: "046d",
    product: "c54d",
    bcd: "1404",
    interface: "02",
    descriptor: dex::DESCRIPTOR_SHA256,
};

/// Whether each receiver is paired with a DEX, by the token of its HID node.
/// The scanner recognizes a receiver only with this answer.
pub(super) type Pairings = Arc<Mutex<BTreeMap<String, bool>>>;

/// An end of the DEX that the scanner saw and the reader may open.
#[derive(Debug, Clone)]
pub(super) struct DexUnit {
    pub key: String,
    pub link: DexLink,
    pub path: NodePath,
    pub usb_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    /// `None` for a receiver that has not said which mouse it has.
    pub key: Option<ReadKey>,
    pub link: DexLink,
    pub path: NodePath,
    pub usb_token: String,
}

/// A gesture accepted by the inventory. Dropping it tells who waits that
/// its outcome was published, or that it will never be.
struct Gesture {
    key: ReadKey,
    action: Action,
    _done: mpsc::Sender<()>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Action {
    Adjust(DexIntent),
    /// Only from "Gravar no mouse".
    Save,
}

enum Job {
    Read(Target, Instant),
    Act(Target, Instant, Gesture),
}

#[derive(Default)]
struct Queue {
    gestures: VecDeque<Gesture>,
    targets: Vec<Planned>,
    /// The mouse on the open screen, read more often.
    watched: Option<DeviceId>,
    /// Home is in view and shows whether each mouse answers.
    home: bool,
}

struct Planned {
    target: Target,
    /// The time of its next reading.
    due: Instant,
    connected_at: Instant,
    /// The last reading failed, and another one may still work.
    failing: bool,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    stop: AtomicBool,
}

#[derive(Clone)]
pub(super) struct Handle {
    shared: Arc<Shared>,
    pub(super) pairings: Pairings,
}

pub(super) struct Reader {
    pub(super) handle: Handle,
    thread: Option<JoinHandle<()>>,
}

impl Reader {
    /// `rescan` wakes the discovery when a receiver says which mouse it has.
    pub(super) fn start(
        published: Arc<Mutex<Published>>,
        safety: Option<Arc<HardwareSafety>>,
        rescan: UnixStream,
        gate: SaveGate,
    ) -> Option<Self> {
        let handle = Handle {
            shared: Arc::default(),
            pairings: Pairings::default(),
        };
        let worker = handle.clone();
        let thread = thread::Builder::new()
            .name("alloy-dex-read".into())
            .spawn(move || run(&worker, &published, safety.as_deref(), &rescan, gate))
            .ok()?;
        Some(Self {
            handle,
            thread: Some(thread),
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        {
            let _queue = self.handle.shared.queue.lock().unwrap();
            self.handle.shared.stop.store(true, Ordering::Release);
            self.handle.shared.wake.notify_one();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Handle {
    /// The readable targets of the last scan. A new one is read at once.
    pub(super) fn replace(&self, targets: Vec<Target>) {
        self.pairings
            .lock()
            .unwrap()
            .retain(|token, _| targets.iter().any(|target| target.path.hid_token == *token));
        self.shared.queue.lock().unwrap().replace(targets);
        self.shared.wake.notify_one();
    }

    /// Reads every mouse now, asked by the person on Home.
    pub(super) fn refresh_all(&self) {
        self.shared.queue.lock().unwrap().refresh_where(|_| true);
        self.shared.wake.notify_one();
    }

    /// Home came into view or left it. A mouse that did not answer is read now.
    pub(super) fn set_home(&self, home: bool) {
        let mut queue = self.shared.queue.lock().unwrap();
        if home && !queue.home {
            queue.refresh_where(|planned| planned.failing);
        }
        queue.home = home;
        self.shared.wake.notify_one();
    }

    /// Reads this mouse now.
    pub(super) fn refresh(&self, id: &DeviceId) {
        self.shared.queue.lock().unwrap().refresh(id);
        self.shared.wake.notify_one();
    }

    /// Applies one gesture before the next reading. The receiver ends when the
    /// outcome is published.
    pub(super) fn act(&self, key: ReadKey, action: Action) -> mpsc::Receiver<()> {
        let (done, outcome) = mpsc::channel();
        let mut queue = self.shared.queue.lock().unwrap();
        // The worker looks at `stop` with the queue locked before it ends.
        if !self.shared.stop.load(Ordering::Acquire) {
            queue.gestures.push_back(Gesture {
                key,
                action,
                _done: done,
            });
            self.shared.wake.notify_one();
        }
        outcome
    }

    /// Opens or closes the screen of a mouse. Opening reads it now.
    pub(super) fn watch(&self, id: Option<DeviceId>) {
        let mut queue = self.shared.queue.lock().unwrap();
        if let Some(id) = &id {
            queue.refresh(id);
        }
        queue.watched = id;
        self.shared.wake.notify_one();
    }
}

impl Queue {
    fn replace(&mut self, targets: Vec<Target>) {
        let mut known = std::mem::take(&mut self.targets);
        self.targets = targets
            .into_iter()
            .map(
                |target| match known.iter().position(|other| other.target == target) {
                    Some(index) => known.swap_remove(index),
                    None => {
                        let now = Instant::now();
                        Planned {
                            target,
                            due: now,
                            connected_at: now,
                            failing: false,
                        }
                    }
                },
            )
            .collect();
    }

    /// What to do now. A gesture for a connection that ended is dropped.
    fn next(&mut self, now: Instant) -> Option<Job> {
        while let Some(gesture) = self.gestures.pop_front() {
            let target = self
                .targets
                .iter()
                .find(|planned| planned.target.key.as_ref() == Some(&gesture.key));
            if let Some(Planned { target, due, .. }) = target {
                return Some(Job::Act(target.clone(), *due, gesture));
            }
        }
        let Planned { target, due, .. } = self.targets.iter().min_by_key(|planned| planned.due)?;
        (*due <= now).then(|| Job::Read(target.clone(), *due))
    }

    fn refresh(&mut self, id: &DeviceId) {
        self.refresh_where(|planned| planned.target.key.as_ref().is_some_and(|key| key.id == *id));
    }

    fn refresh_where(&mut self, chosen: impl Fn(&Planned) -> bool) {
        for planned in &mut self.targets {
            if chosen(planned) {
                planned.due = Instant::now();
            }
        }
    }

    /// Schedules the next reading, unless one was asked during this one.
    fn finished(&mut self, target: &Target, started_due: Instant, failure: Option<Failure>) {
        let watched = target
            .key
            .as_ref()
            .is_some_and(|key| self.watched.as_ref() == Some(&key.id));
        let Some(planned) = self
            .targets
            .iter_mut()
            .find(|planned| planned.target == *target)
        else {
            return;
        };
        planned.failing = failure.is_some_and(|failure| failure != Failure::Blocked);
        if planned.due == started_due {
            let now = Instant::now();
            let new = now.duration_since(planned.connected_at) < SETTLE;
            planned.due = now + pause(new, watched, self.home, failure);
        }
    }
}

/// How long to wait for the next reading. A sleeping mouse says nothing when it
/// wakes up, so a view that shows the lack of an answer asks again soon.
fn pause(new: bool, watched: bool, home: bool, failure: Option<Failure>) -> Duration {
    Duration::from_secs(match failure {
        // Only plugging it in again helps, and that is another target.
        Some(Failure::Blocked) => 300,
        Some(_) if new => 1,
        Some(Failure::Busy) => 2,
        Some(_) if watched || home => 5,
        Some(_) => 60,
        None if watched => 30,
        None => 300,
    })
}

fn run(
    handle: &Handle,
    published: &Mutex<Published>,
    safety: Option<&HardwareSafety>,
    rescan: &UnixStream,
    gate: SaveGate,
) {
    let shared = &handle.shared;
    let mut reported = None;
    let mut drafts = Drafts::new(gate);
    let mut noted = String::new();
    loop {
        let job = {
            let mut queue = shared.queue.lock().unwrap();
            loop {
                if shared.stop.load(Ordering::Acquire) {
                    // Nobody keeps waiting for a gesture that will not happen.
                    queue.gestures.clear();
                    return;
                }
                let now = Instant::now();
                if let Some(job) = queue.next(now) {
                    break job;
                }
                queue = match queue.targets.iter().map(|planned| planned.due).min() {
                    Some(due) => {
                        let wait = due.saturating_duration_since(now);
                        shared.wake.wait_timeout(queue, wait).unwrap().0
                    }
                    None => shared.wake.wait(queue).unwrap(),
                };
            }
        };
        let (target, due, gesture) = match job {
            Job::Read(target, due) => (target, due, None),
            Job::Act(target, due, gesture) => {
                let ended = match gesture.action {
                    Action::Adjust(intent) => Ended::Adjusted(
                        Hidraw::open(&target, safety, &shared.stop, &mut noted)
                            .and_then(|mut node| {
                                adjust_mouse(&mut node, target.link, &mut drafts, intent)
                            })
                            .inspect_err(|failure| {
                                eprintln!("Ajuste do mouse DEX não aplicado: {failure:?}");
                            })
                            .ok(),
                    ),
                    Action::Save => Ended::Saved(
                        save(&target, safety, &mut noted, &mut drafts).unwrap_or_else(|failure| {
                            eprintln!("Gravação no mouse DEX não feita: {failure:?}");
                            Saved {
                                save: if failure == Failure::LowBattery {
                                    DexSave::LowBattery
                                } else {
                                    DexSave::Failed
                                },
                                settings: None,
                            }
                        }),
                    ),
                };
                if ended.is_final() {
                    if ended.unconfirmed() {
                        // Nothing else is sent to it until it is plugged in again.
                        let mut queue = shared.queue.lock().unwrap();
                        queue.finished(&target, due, Some(Failure::Blocked));
                    }
                    ended.publish(published, &gesture.key);
                    continue;
                }
                // Only a reading says what is in use now.
                (target, due, Some((gesture, ended)))
            }
        };
        let outcome = read(&target, safety, &shared.stop, &mut noted, &mut drafts);
        if shared.stop.load(Ordering::Acquire) {
            continue;
        }
        let failure = match &outcome {
            Reading::Paired(_) => None,
            Reading::Mouse(outcome) => outcome.mouse.as_ref().err().copied(),
            Reading::Failed(failure) => Some(*failure),
        };
        // Sleeping is not a failure. The rest helps a bench report, once each.
        let unusual = failure.filter(|failure| *failure != Failure::Unanswered);
        if unusual != reported {
            if let Some(failure) = unusual {
                eprintln!("Leitura do mouse DEX não concluída: {failure:?}");
            }
            reported = unusual;
        }
        shared.queue.lock().unwrap().finished(&target, due, failure);
        match (outcome, target.key) {
            (Reading::Paired(paired), _) => {
                let previous = handle
                    .pairings
                    .lock()
                    .unwrap()
                    .insert(target.path.hid_token, paired);
                if previous != Some(paired) {
                    let _ = (&*rescan).write(&[1]);
                }
            }
            (Reading::Mouse(outcome), Some(key)) => publish(published, &key, outcome),
            (Reading::Failed(failure), Some(key)) => publish(
                published,
                &key,
                Outcome {
                    receiver: None,
                    mouse: Err(failure),
                },
            ),
            (_, None) => {}
        }
        if let Some((gesture, ended)) = gesture {
            ended.publish(published, &gesture.key);
        }
    }
}

/// How a gesture ended.
enum Ended {
    /// With the values that the mouse confirmed, or not applied.
    Adjusted(Option<DexSettings>),
    Saved(Saved),
}

impl Ended {
    fn unconfirmed(&self) -> bool {
        matches!(self, Self::Saved(saved) if saved.save == DexSave::Unconfirmed)
    }

    /// Nothing is left to read before showing it.
    fn is_final(&self) -> bool {
        let (Self::Adjusted(settings) | Self::Saved(Saved { settings, .. })) = self;
        settings.is_some() || self.unconfirmed()
    }

    fn publish(self, published: &Mutex<Published>, key: &ReadKey) {
        let mut published = published.lock().unwrap();
        match self {
            Self::Adjusted(settings) => published.dex_adjusted(key, settings),
            Self::Saved(saved) => published.dex_saved(key, saved.save, saved.settings),
        }
    }
}

/// Once started, the save goes on even if the process is ending.
fn save(
    target: &Target,
    safety: Option<&HardwareSafety>,
    noted: &mut String,
    drafts: &mut Drafts,
) -> Result<Saved, Failure> {
    let node = Hidraw::open(target, safety, &NEVER, noted)?;
    let safety = safety.ok_or(Failure::Busy)?;
    super::dex_save::save(node, target.link, drafts, safety, &target.usb_token)
}

fn publish(published: &Mutex<Published>, key: &ReadKey, outcome: Outcome) {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0.0, |now| now.as_millis() as f64);
    published.lock().unwrap().dex_complete(key, outcome, now);
}

enum Reading {
    /// Which mouse the receiver has, when that is what was missing or changed.
    Paired(bool),
    Mouse(Outcome),
    /// Nothing answered: the node did not open or the receiver failed.
    Failed(Failure),
}

fn read(
    target: &Target,
    safety: Option<&HardwareSafety>,
    stop: &AtomicBool,
    noted: &mut String,
    drafts: &mut Drafts,
) -> Reading {
    let mut node = match Hidraw::open(target, safety, stop, noted) {
        Ok(node) => node,
        Err(failure) => return Reading::Failed(failure),
    };
    read_unit(&mut node, target.link, target.key.is_some(), drafts)
}

fn read_unit(
    io: &mut impl ReportIo,
    link: DexLink,
    recognized: bool,
    drafts: &mut Drafts,
) -> Reading {
    let receiver = match link {
        DexLink::Cable => None,
        DexLink::Receiver => match paired_with_dex(io) {
            Err(failure) => return Reading::Failed(failure),
            Ok(paired) if !paired || !recognized => return Reading::Paired(paired),
            Ok(_) => match receiver_firmware(io) {
                Err(failure) => return Reading::Failed(failure),
                Ok(version) => Some(version),
            },
        },
    };
    // One lost answer over the air is not a mouse that went to sleep.
    let mouse = match read_mouse(io, link, drafts) {
        Err(Failure::Unanswered) => read_mouse(io, link, drafts),
        other => other,
    };
    Reading::Mouse(Outcome { receiver, mouse })
}

/// The verified control interface, open for one reading or one gesture.
struct Hidraw<'a> {
    node: VerifiedNode,
    file: File,
    stop: &'a AtomicBool,
    /// The last unexpected answers reported, so that a repeated reading does
    /// not say the same again.
    noted: &'a mut String,
    _guard: DeviceGuard,
}

fn failure(error: Errno) -> Failure {
    match error {
        Errno::ACCESS | Errno::PERM => Failure::PermissionDenied,
        Errno::NODEV | Errno::NOENT | Errno::NXIO | Errno::PIPE | Errno::SHUTDOWN => {
            Failure::Disconnected
        }
        _ => Failure::Io,
    }
}

fn io_failure(error: io::Error) -> Failure {
    error
        .raw_os_error()
        .map_or(Failure::Io, |code| failure(Errno::from_raw_os_error(code)))
}

impl<'a> Hidraw<'a> {
    fn open(
        target: &Target,
        safety: Option<&HardwareSafety>,
        stop: &'a AtomicBool,
        noted: &'a mut String,
    ) -> Result<Self, Failure> {
        // Never as root: the access comes from the rule of the package.
        if rustix::process::geteuid().as_raw() == 0 {
            return Err(Failure::PermissionDenied);
        }
        // Shared by Stable and Development. Opened with the session, the
        // application waits for the preparation instead of calling it busy.
        let guard = safety
            .ok_or(Failure::Busy)?
            .acquire_prepared(&target.usb_token, PREPARATION_WAIT, || {
                stop.load(Ordering::Acquire)
            })
            .map_err(|refusal| match refusal {
                Refusal::Quarantined => Failure::Blocked,
                Refusal::InUse(_) | Refusal::Unavailable(_) => Failure::Busy,
            })?;
        let node = VerifiedNode::pin(
            target.path.clone(),
            target.usb_token.clone(),
            &target.path.hid_token,
            match target.link {
                DexLink::Cable => &CABLE_NODE,
                DexLink::Receiver => &RECEIVER_NODE,
            },
        )
        .ok_or(Failure::Disconnected)?;
        // A query is an output report, so reading also needs the write access.
        let file = File::from(
            open(
                node.raw(),
                OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .map_err(failure)?,
        );
        flock(&file, FlockOperation::NonBlockingLockExclusive).map_err(|error| {
            if error == Errno::WOULDBLOCK {
                Failure::Busy
            } else {
                failure(error)
            }
        })?;
        if !node.matches_fd(&file) {
            return Err(Failure::Disconnected);
        }
        Ok(Self {
            node,
            file,
            stop,
            noted,
            _guard: guard,
        })
    }
}

impl ReportIo for Hidraw<'_> {
    fn exchange(&mut self, request: &Request) -> Result<Reply, Failure> {
        if !self.node.matches_fd(&self.file) {
            return Err(Failure::Disconnected);
        }
        let timeout = if request.writes_memory() {
            WRITE_TIMEOUT
        } else {
            EXCHANGE_TIMEOUT
        };
        exchange(&self.file, request, timeout, self.stop)
    }

    fn pause(&mut self, time: Duration) {
        thread::sleep(time);
    }

    fn note(&mut self, answers: String) {
        if *self.noted != answers {
            eprintln!("Resposta inesperada do mouse DEX: {answers}");
            *self.noted = answers;
        }
    }
}

/// Sends the request once and returns its answer. Any other report is ignored.
fn exchange(
    mut file: &File,
    request: &Request,
    timeout: Duration,
    stop: &AtomicBool,
) -> Result<Reply, Failure> {
    let deadline = Instant::now() + timeout;
    match file.write(request.bytes()) {
        Ok(length) if length == request.bytes().len() => {}
        Ok(_) => return Err(Failure::Io),
        Err(error) => return Err(io_failure(error)),
    }
    let mut buffer = [0; LONG_SIZE + 1];
    let mut foreign = 0;
    while foreign <= MAX_FOREIGN_REPORTS {
        let wait = deadline
            .checked_duration_since(Instant::now())
            .filter(|_| !stop.load(Ordering::Acquire))
            .ok_or(Failure::Unanswered)?
            .min(STOP_CHECK);
        let wait = Timespec {
            tv_sec: 0,
            tv_nsec: wait.subsec_nanos().into(),
        };
        let mut ready = [PollFd::new(file, PollFlags::IN)];
        match poll(&mut ready, Some(&wait)) {
            Ok(0) | Err(Errno::INTR) => continue,
            Ok(_) if !ready[0].revents().contains(PollFlags::IN) => {
                return Err(Failure::Disconnected);
            }
            Ok(_) => {}
            Err(error) => return Err(failure(error)),
        }
        match file.read(&mut buffer) {
            Ok(0) => return Err(Failure::Disconnected),
            Ok(length) => match request.answer(&buffer[..length]) {
                Some(outcome) => return outcome,
                None => foreign += 1,
            },
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => return Err(io_failure(error)),
        }
    }
    Err(Failure::Io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::{fd::OwnedFd, unix::net::UnixDatagram};

    fn target(key: Option<u32>) -> Target {
        Target {
            key: key.map(|generation| ReadKey {
                id: DeviceId::from_verified_key("mouse").unwrap(),
                generation,
                hid_generation: generation,
            }),
            link: DexLink::Receiver,
            path: NodePath {
                usb: "/invalid-usb".into(),
                hid: "/invalid-hid".into(),
                raw: "/nonexistent".into(),
                hid_token: "1:2:3:4:5".into(),
            },
            usb_token: "3:5:21:4242".into(),
        }
    }

    /// The first thing asked to a receiver, and what the bench got back.
    fn pairing_request() -> Request {
        struct Capture(Option<Request>);
        impl ReportIo for Capture {
            fn exchange(&mut self, request: &Request) -> Result<Reply, Failure> {
                self.0 = Some(*request);
                Err(Failure::Unanswered)
            }

            fn pause(&mut self, _: Duration) {}
        }
        let mut capture = Capture(None);
        let _ = paired_with_dex(&mut capture);
        capture.0.unwrap()
    }

    fn pairing_answer() -> [u8; LONG_SIZE] {
        let mut report = [0; LONG_SIZE];
        report[..9].copy_from_slice(&[0x11, 0xff, 0x83, 0xb5, 0x20, 0, 0, 0x40, 0xb8]);
        report
    }

    fn node() -> (UnixDatagram, File) {
        let (device, node) = UnixDatagram::pair().unwrap();
        node.set_nonblocking(true).unwrap();
        (device, File::from(OwnedFd::from(node)))
    }

    #[test]
    fn an_exchange_skips_foreign_reports_and_sends_once() {
        let (device, node) = node();
        device.send(&[0x11, 0x01, 0x41, 0x0c, 0]).unwrap();
        device.send(&[0x10, 0x01, 0x41, 0x0c, 0, 0, 0]).unwrap();
        device.send(&pairing_answer()).unwrap();
        let request = pairing_request();
        let running = AtomicBool::new(false);
        let reply = exchange(&node, &request, EXCHANGE_TIMEOUT, &running).unwrap();
        assert_eq!(reply[3..5], [0x40, 0xb8]);
        let mut sent = [0; 32];
        assert_eq!(device.recv(&mut sent).unwrap(), request.bytes().len());
        assert_eq!(&sent[..7], request.bytes());
        device.set_nonblocking(true).unwrap();
        assert!(device.recv(&mut sent).is_err(), "o pedido não é repetido");
    }

    #[test]
    fn an_exchange_ends_with_the_time_the_process_or_the_device() {
        let request = pairing_request();
        let limit = Duration::from_millis(30);
        let (device, silent) = node();
        let running = AtomicBool::new(false);
        let result = exchange(&silent, &request, limit, &running);
        assert_eq!(result, Err(Failure::Unanswered));
        let started = Instant::now();
        let result = exchange(&silent, &request, EXCHANGE_TIMEOUT, &AtomicBool::new(true));
        assert_eq!(result, Err(Failure::Unanswered));
        assert!(started.elapsed() < STOP_CHECK);
        drop(device);
        assert!(exchange(&silent, &request, limit, &running).is_err());
    }

    #[test]
    fn a_reading_asked_during_another_is_not_lost() {
        let mut queue = Queue::default();
        let mouse = target(Some(1));
        queue.replace(vec![mouse.clone()]);
        let started = queue.targets[0].due;
        queue.finished(&mouse, started, None);
        assert!(queue.targets[0].due > Instant::now() + Duration::from_secs(200));
        // The same target in the next scan keeps its time.
        queue.replace(vec![mouse.clone()]);
        assert!(queue.targets[0].due > Instant::now() + Duration::from_secs(200));

        thread::sleep(Duration::from_millis(1));
        queue.refresh(&mouse.key.as_ref().unwrap().id);
        let asked = queue.targets[0].due;
        queue.finished(&mouse, started, None);
        assert_eq!(queue.targets[0].due, asked);
        // A new connection is read at once.
        queue.finished(&mouse, asked, None);
        queue.replace(vec![target(Some(2))]);
        assert!(queue.targets[0].due <= Instant::now());
    }

    /// The mouse takes seconds to come back to a receiver that was plugged in
    /// again, and Home showed "Sem resposta" until the reading of the next minute.
    #[test]
    fn a_mouse_that_was_just_connected_is_asked_again_soon() {
        let mut queue = Queue::default();
        let mouse = target(Some(1));
        let wait = |queue: &mut Queue, failure| {
            let due = queue.targets[0].due;
            queue.finished(&mouse, due, failure);
            queue.targets[0]
                .due
                .duration_since(Instant::now())
                .as_secs_f32()
        };
        let silent = Some(Failure::Unanswered);
        queue.replace(vec![mouse.clone()]);
        assert!(wait(&mut queue, silent) <= 1.0);
        // Another scan of the same connection does not start the time again.
        queue.targets[0].connected_at -= SETTLE;
        queue.replace(vec![mouse.clone()]);
        assert!(wait(&mut queue, silent) > 50.0);
        // Home shows the state, so it does not wait a minute either.
        queue.home = true;
        assert!(wait(&mut queue, silent) <= 5.0);
        assert!(wait(&mut queue, None) > 200.0);
        // A closed connection is never asked soon.
        queue.targets[0].connected_at = Instant::now();
        assert!(wait(&mut queue, Some(Failure::Blocked)) > 200.0);
    }

    #[test]
    fn home_reads_a_mouse_that_did_not_answer_and_its_button_reads_every_one() {
        let handle = Handle {
            shared: Arc::default(),
            pairings: Pairings::default(),
        };
        let mouse = target(Some(1));
        handle.replace(vec![mouse.clone()]);
        let finish = |failure| {
            let mut queue = handle.shared.queue.lock().unwrap();
            queue.targets[0].connected_at = Instant::now() - SETTLE;
            let due = queue.targets[0].due;
            queue.finished(&mouse, due, failure);
        };
        let waiting = || {
            let queue = handle.shared.queue.lock().unwrap();
            queue.targets[0].due > Instant::now()
        };
        finish(Some(Failure::Unanswered));
        assert!(waiting());
        handle.set_home(true);
        assert!(!waiting());
        // Coming back to Home does not read a mouse that answered, nor a
        // connection that was closed for safety.
        for quiet in [None, Some(Failure::Blocked)] {
            handle.set_home(false);
            finish(quiet);
            handle.set_home(true);
            assert!(waiting());
        }
        handle.refresh_all();
        assert!(!waiting());
    }

    const FASTER: Action = Action::Adjust(DexIntent::Dpi {
        level: 0,
        x: 850,
        y: 850,
    });

    #[test]
    fn a_gesture_comes_before_a_reading_and_ends_with_its_connection() {
        let handle = Handle {
            shared: Arc::default(),
            pairings: Pairings::default(),
        };
        let mouse = target(Some(1));
        let old = target(Some(0)).key.unwrap();
        handle.replace(vec![mouse.clone()]);
        let lost = handle.act(old, FASTER);
        let waiting = handle.act(mouse.key.clone().unwrap(), Action::Save);
        let job = handle.shared.queue.lock().unwrap().next(Instant::now());
        assert_eq!(lost.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        assert_eq!(waiting.try_recv(), Err(mpsc::TryRecvError::Empty));
        assert!(matches!(&job, Some(Job::Act(to, ..)) if *to == mouse));
        drop(job);
        assert_eq!(waiting.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        let next = handle.shared.queue.lock().unwrap().next(Instant::now());
        assert!(matches!(next, Some(Job::Read(..))));
        // After the end, nobody waits.
        handle.shared.stop.store(true, Ordering::Release);
        let late = handle.act(mouse.key.unwrap(), FASTER);
        assert_eq!(late.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }

    #[test]
    fn a_receiver_is_only_asked_for_its_mouse_until_it_is_recognized() {
        struct Receiver([u8; 2], usize);
        impl ReportIo for Receiver {
            fn exchange(&mut self, request: &Request) -> Result<Reply, Failure> {
                self.1 += 1;
                assert_eq!(request, &pairing_request());
                let mut report = pairing_answer();
                report[7..9].copy_from_slice(&self.0);
                request.answer(&report).unwrap()
            }

            fn pause(&mut self, _: Duration) {
                panic!("nenhum modo muda numa leitura");
            }
        }
        for (wireless_id, recognized, expected) in [
            ([0x40, 0xb8], false, true),
            ([0x40, 0xa9], false, false),
            ([0x40, 0xa9], true, false),
        ] {
            let mut receiver = Receiver(wireless_id, 0);
            let mut drafts = Drafts::default();
            let reading = read_unit(&mut receiver, DexLink::Receiver, recognized, &mut drafts);
            assert!(matches!(reading, Reading::Paired(paired) if paired == expected));
            assert_eq!(receiver.1, 1);
        }
    }

    #[test]
    fn nothing_is_opened_without_the_lock_or_an_unverified_path() {
        use crate::platform::linux::safety::{STABLE_IDENTIFIER, test_safety};
        use alloy_core::safety::{PhysicalSafety, ReleaseChannel};
        let running = AtomicBool::new(false);
        let failure = |safety: Option<&HardwareSafety>| match read(
            &target(Some(1)),
            safety,
            &running,
            &mut String::new(),
            &mut Drafts::default(),
        ) {
            Reading::Failed(failure) => failure,
            _ => panic!("leitura de um nó inexistente"),
        };
        if rustix::process::geteuid().as_raw() == 0 {
            assert_eq!(failure(None), Failure::PermissionDenied);
            return;
        }
        assert_eq!(failure(None), Failure::Busy);
        let dir = tempfile::tempdir().unwrap();
        let stable = test_safety(dir.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        let dev = test_safety(
            dir.path(),
            ReleaseChannel::Development,
            "com.alloyengine.desktop.dev",
        );
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        // REF-081: a preparation still to begin or in progress is waited for, not
        // reported.
        thread::scope(|scope| {
            let reading = scope.spawn(|| failure(Some(&dev)));
            thread::sleep(Duration::from_millis(100));
            assert!(!reading.is_finished(), "antes de começar");
            dev.begin_preparation();
            thread::sleep(Duration::from_millis(100));
            assert!(!reading.is_finished(), "durante");
            assert_eq!(dev.prepare(), PhysicalSafety::Ready);
            assert_eq!(reading.join().unwrap(), Failure::Disconnected);
        });
        let held = stable.acquire("3:5:21:4242").unwrap();
        assert_eq!(failure(Some(&dev)), Failure::Busy);
        drop(held);
        assert_eq!(failure(Some(&dev)), Failure::Disconnected);
    }
}
