//! Only the fingerprinted A50 configuration interface can be opened here.

use crate::platform::linux::safety::DeviceGuard;
use std::{
    fs::{self, File, Metadata},
    io::{self, Read, Write},
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use alloy_core::{
    astro::{
        protocol::{REPORT_SIZE, Request},
        transport::{Context, Gates, ReportIo},
    },
    operations::OperationError,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{Access, AtFlags, CWD, FlockOperation, Mode, OFlags, accessat, flock, open},
    io::Errno,
};

use super::{
    super::sysfs::{DirectoryWitness, UsbWitness},
    sysfs::descriptor_hash,
};
use crate::inventory::catalog::ASTRO_DESCRIPTOR;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NodePath {
    pub usb: PathBuf,
    pub hid: PathBuf,
    pub raw: PathBuf,
    pub hid_token: String,
}

#[derive(PartialEq, Eq)]
struct NodeStamp {
    filesystem: u64,
    inode: u64,
    node: u64,
    ctime: (i64, i64),
}

impl NodeStamp {
    fn from_metadata(meta: Metadata) -> Option<Self> {
        meta.file_type().is_char_device().then(|| Self {
            filesystem: meta.dev(),
            inode: meta.ino(),
            node: meta.rdev(),
            ctime: (meta.ctime(), meta.ctime_nsec()),
        })
    }
}

/// Atributos que um nó precisa manter durante toda a sessão.
pub(super) struct NodeSpec {
    pub vendor: &'static str,
    pub product: &'static str,
    pub bcd: &'static str,
    pub interface: &'static str,
    pub descriptor: [u8; 32],
}

const ASTRO_NODE: NodeSpec = NodeSpec {
    vendor: "9886",
    product: "002c",
    bcd: "0000",
    interface: "06",
    descriptor: ASTRO_DESCRIPTOR,
};

pub(super) struct VerifiedNode {
    spec: &'static NodeSpec,
    usb: PathBuf,
    usb_token: String,
    usb_directory: DirectoryWitness,
    hid: PathBuf,
    hid_directory: DirectoryWitness,
    raw: PathBuf,
    stamp: NodeStamp,
}

impl VerifiedNode {
    pub(super) fn pin(
        paths: NodePath,
        usb_token: String,
        hid_token: &str,
        spec: &'static NodeSpec,
    ) -> Option<Self> {
        let NodePath { usb, hid, raw, .. } = paths;
        let name = raw.file_name()?.to_str()?;
        let index = name.strip_prefix("hidraw")?;
        if raw.parent()? != Path::new("/dev")
            || index.is_empty()
            || !index.bytes().all(|byte| byte.is_ascii_digit())
            || !hid.starts_with(&usb)
        {
            return None;
        }
        let usb_directory = DirectoryWitness::open(&usb)?;
        let hid_directory = DirectoryWitness::open(&hid)?;
        let stamp = NodeStamp::from_metadata(fs::symlink_metadata(&raw).ok()?)?;
        let metadata = hid.metadata().ok()?;
        if format!(
            "{}:{}:{}:{}:{}",
            metadata.dev(),
            metadata.ino(),
            stamp.inode,
            stamp.ctime.0,
            stamp.ctime.1
        ) != hid_token
        {
            return None;
        }
        let verified = Self {
            spec,
            usb,
            usb_token,
            usb_directory,
            hid,
            hid_directory,
            raw,
            stamp,
        };
        verified.matches().then_some(verified)
    }

    pub(super) fn raw(&self) -> &Path {
        &self.raw
    }

    fn matches(&self) -> bool {
        let Ok(usb) = udev::Device::from_syspath(&self.usb) else {
            return false;
        };
        let attr = |key, expected: &str| {
            usb.attribute_value(key)
                .is_some_and(|value| value == expected)
        };
        self.usb_directory.matches(&self.usb)
            && attr("idVendor", self.spec.vendor)
            && attr("idProduct", self.spec.product)
            && attr("bcdDevice", self.spec.bcd)
            && configured_interface(&self.hid, &self.usb, self.spec.interface)
            && UsbWitness::open(&usb).is_some_and(|witness| witness.token == self.usb_token)
            && self.hid_directory.matches(&self.hid)
            && descriptor_hash(&self.hid).as_ref() == Some(&self.spec.descriptor)
            && fs::symlink_metadata(&self.raw)
                .ok()
                .and_then(NodeStamp::from_metadata)
                .as_ref()
                == Some(&self.stamp)
    }

    pub(super) fn matches_fd(&self, file: &File) -> bool {
        self.matches()
            && file
                .metadata()
                .ok()
                .and_then(NodeStamp::from_metadata)
                .as_ref()
                == Some(&self.stamp)
    }
}

fn configured_interface(hid: &Path, usb: &Path, number: &str) -> bool {
    udev::Device::from_syspath(hid)
        .ok()
        .and_then(|device| {
            device
                .parent_with_subsystem_devtype("usb", "usb_interface")
                .ok()
                .flatten()
        })
        .is_some_and(|interface| {
            interface.syspath().parent() == Some(usb)
                && interface
                    .attribute_value("bInterfaceNumber")
                    .is_some_and(|value| value == number)
        })
}

pub(super) struct HidRaw {
    node: VerifiedNode,
    context: Context,
    handle: Option<File>,
    authorized: Box<dyn Fn(Option<Request>) -> bool + Send>,
    gates: Gates,
    check: HeadsetCheck,
    /// Size and first byte of what came in place of a whole report.
    other: Option<(usize, u8)>,
    /// The shared device lock, held for the whole session and released with it.
    _guard: Option<DeviceGuard>,
}

/// The questions to the base after a reading of the headset without a valid answer. Whoever
/// asked for that reading may be gone by then, with the window hidden or the application
/// closing. What was already sent still has to be explained, or it blocks the connection.
#[derive(Default)]
struct HeadsetCheck {
    /// The last report sent was a reading of the headset.
    unanswered: bool,
    left: u8,
}

impl HeadsetCheck {
    /// Only follows a reading of the headset without a valid answer: `HidSession` closes, or
    /// sends something else, in every other case.
    fn missed(&mut self) {
        self.left = if std::mem::take(&mut self.unanswered) {
            3
        } else {
            0
        };
    }

    /// The same questions once more, after the base answered them.
    fn again(&mut self) {
        self.left = 3;
    }

    fn takes(&mut self, request: Request) -> bool {
        self.unanswered = false;
        let taken = self.left > 0 && matches!(request, Request::BaseMajor | Request::Status);
        self.left = if taken { self.left - 1 } else { 0 };
        taken
    }

    fn sent(&mut self, request: Request) {
        self.unanswered = request.reads_headset();
    }
}

impl HidRaw {
    pub(super) fn open(
        paths: NodePath,
        usb_token: String,
        hid_token: &str,
        context: Context,
        gates: Gates,
        guard: Option<DeviceGuard>,
        authorized: impl Fn(Option<Request>) -> bool + Send + 'static,
    ) -> Result<Self, OperationError> {
        if !gates.read || !authorized(None) || rustix::process::geteuid().as_raw() == 0 {
            return Err(OperationError::NotAuthorized);
        }
        let node = VerifiedNode::pin(paths, usb_token, hid_token, &ASTRO_NODE)
            .ok_or(OperationError::Stale)?;
        // hidraw GETs are sent as output reports, so read-only access is insufficient.
        let fd = open(
            &node.raw,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map_err(|error| operation_error(error.into()))?;
        let file = File::from(fd);
        flock(&file, FlockOperation::NonBlockingLockExclusive).map_err(|error| {
            if error == Errno::WOULDBLOCK {
                OperationError::Full
            } else {
                operation_error(error.into())
            }
        })?;
        if !authorized(None) || !node.matches_fd(&file) {
            return Err(OperationError::Stale);
        }
        Ok(Self {
            node,
            context,
            handle: Some(file),
            authorized: Box::new(authorized),
            gates,
            check: HeadsetCheck::default(),
            other: None,
            _guard: guard,
        })
    }
}

impl HidRaw {
    fn transfer(
        &mut self,
        expected: &Context,
        request: Request,
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError> {
        let checking = self.check.takes(request);
        if !self.gates.allows(request) || !checking && !(self.authorized)(Some(request)) {
            return Err(OperationError::NotAuthorized);
        }
        let report = request.encode()?;
        let mut file = self.handle.as_ref().ok_or(OperationError::Disconnected)?;
        if *expected != self.context {
            return Err(OperationError::Stale);
        }
        accessat(
            CWD,
            &self.node.raw,
            Access::READ_OK | Access::WRITE_OK,
            AtFlags::EACCESS,
        )
        .map_err(|error| operation_error(error.into()))?;
        if !self.node.matches_fd(file) {
            return Err(OperationError::Stale);
        }
        if Instant::now() >= deadline {
            return Err(OperationError::Timeout);
        }

        let mut response = [0; REPORT_SIZE + 1];
        match file.read(&mut response) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Ok(0) => return Err(OperationError::Disconnected),
            Ok(_) => return Err(OperationError::Partial),
            Err(error) => return Err(operation_error(error)),
        }
        if !checking && !(self.authorized)(Some(request)) {
            return Err(OperationError::NotAuthorized);
        }
        if file.write(&report).map_err(operation_error)? != REPORT_SIZE {
            return Err(OperationError::Partial);
        }
        self.check.sent(request);

        loop {
            let wait = deadline
                .checked_duration_since(Instant::now())
                .ok_or(OperationError::Timeout)?;
            let timeout = Timespec {
                tv_sec: wait.as_secs() as i64,
                tv_nsec: wait.subsec_nanos().into(),
            };
            let mut ready = [PollFd::new(file, PollFlags::IN)];
            match poll(&mut ready, Some(&timeout)) {
                Ok(0) => return Err(OperationError::Timeout),
                Ok(_)
                    if ready[0]
                        .revents()
                        .intersects(PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL) =>
                {
                    return Err(OperationError::Disconnected);
                }
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(error) => return Err(operation_error(error.into())),
            }
            match file.read(&mut response) {
                Ok(REPORT_SIZE) if self.node.matches_fd(file) => {
                    return response[..REPORT_SIZE]
                        .try_into()
                        .map_err(|_| OperationError::Malformed);
                }
                Ok(0) => return Err(OperationError::Disconnected),
                Ok(REPORT_SIZE) => return Err(OperationError::Partial),
                Ok(size) => {
                    self.other = Some((size, response[0]));
                    return Err(OperationError::Malformed);
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(error) => {
                    return Err(match operation_error(error) {
                        OperationError::PermissionDenied => OperationError::Partial,
                        error => error,
                    });
                }
            }
        }
    }
}

impl ReportIo for HidRaw {
    fn exchange(
        &mut self,
        expected: &Context,
        request: Request,
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError> {
        self.transfer(expected, request, deadline)
            .inspect_err(|error| {
                if *error == OperationError::Timeout {
                    self.check.missed();
                }
                // Base and headset answer different queries: the name tells which one
                // is missing. Writes may carry a name typed by the user.
                if *error == OperationError::Timeout && !request.modifies() {
                    eprintln!("Consulta ao ASTRO sem resposta: {request:?}");
                }
            })
    }

    fn rejected(&mut self) -> Option<(usize, u8)> {
        self.check.missed();
        self.other.take()
    }

    fn pause(&mut self, wait: Duration) {
        thread::sleep(wait);
        // What was sent still has to be explained, also after the view is gone.
        self.check.again();
    }

    fn close(&mut self) {
        self.handle.take();
    }
}

fn operation_error(error: io::Error) -> OperationError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => OperationError::PermissionDenied,
        io::ErrorKind::TimedOut => OperationError::Timeout,
        io::ErrorKind::WouldBlock => OperationError::Partial,
        _ => OperationError::Disconnected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::DeviceId;

    #[test]
    fn permission_to_open_is_checked_before_touching_the_supplied_path() {
        let result = HidRaw::open(
            NodePath {
                usb: "/invalid-usb".into(),
                hid: "/invalid-hid".into(),
                raw: "/nonexistent".into(),
                hid_token: "fixture".into(),
            },
            "fixture".into(),
            "fixture",
            Context {
                device: DeviceId::from_verified_key("test-unit").unwrap(),
                usb_generation: 1,
                hid_generation: 1,
            },
            Gates::READ_ONLY,
            None,
            |_| false,
        );
        assert_eq!(result.err(), Some(OperationError::NotAuthorized));
    }

    #[test]
    fn only_the_check_of_an_unanswered_reading_outlives_the_view() {
        let base = [Request::BaseMajor, Request::Status, Request::BaseMajor];
        let after = |request: Request| {
            let mut check = HeadsetCheck::default();
            assert!(!check.takes(request));
            check.sent(request);
            check.missed();
            check
        };
        let mut check = after(Request::LiveBalance);
        for request in base {
            assert!(check.takes(request));
            check.sent(request);
        }
        assert!(!check.takes(Request::Status), "só as três perguntas");
        // A base that still says "on" is asked once more, also without the view.
        check.again();
        assert!(base.into_iter().all(|request| check.takes(request)));
        assert!(!check.takes(Request::Status));
        // Another reading of the headset still needs the view, and ends the check.
        let mut check = after(Request::Battery);
        assert!(!check.takes(Request::Battery));
        assert!(!check.takes(Request::Status));
        // A silent base or write gives nothing, nor does a reading that was answered.
        assert!(!after(Request::Status).takes(Request::BaseMajor));
        assert!(!after(Request::SetAlerts(10)).takes(Request::BaseMajor));
        let mut check = HeadsetCheck::default();
        check.takes(Request::Battery);
        check.sent(Request::Battery);
        assert!(!check.takes(Request::Status));
        // Out of time before it was sent: nothing is in flight.
        let mut check = HeadsetCheck::default();
        check.takes(Request::Battery);
        check.missed();
        assert!(!check.takes(Request::BaseMajor));
    }
}
