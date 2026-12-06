//! Opt-in A50 read bench. This module is excluded from desktop builds.

use std::{
    collections::BTreeSet,
    fs::{self, File, Metadata},
    io::{self, Read, Write},
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    time::Instant,
};

use alloy_core::{
    astro::{
        protocol::{Bank, REPORT_SIZE, Reply, Request},
        transport::{Context, Gates, HidSession, ReportIo},
    },
    inventory::Supervisor,
    operations::OperationError,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{Mode, OFlags, open},
};

use super::{
    super::sysfs::{DirectoryWitness, UsbWitness},
    sysfs::{Scanner, descriptor_hash},
};
use crate::inventory::catalog::ASTRO_DESCRIPTOR;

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

struct VerifiedNode {
    usb: PathBuf,
    usb_token: String,
    usb_directory: DirectoryWitness,
    hid: PathBuf,
    hid_directory: DirectoryWitness,
    raw: PathBuf,
    stamp: NodeStamp,
}

impl VerifiedNode {
    fn pin(
        usb: PathBuf,
        hid: PathBuf,
        raw: PathBuf,
        usb_token: String,
        hid_token: &str,
    ) -> Option<Self> {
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

    fn matches(&self) -> bool {
        self.usb_directory.matches(&self.usb)
            && udev::Device::from_syspath(&self.usb)
                .ok()
                .and_then(|device| UsbWitness::open(&device))
                .is_some_and(|witness| witness.token == self.usb_token)
            && self.hid_directory.matches(&self.hid)
            && descriptor_hash(&self.hid).as_ref() == Some(&ASTRO_DESCRIPTOR)
            && fs::symlink_metadata(&self.raw)
                .ok()
                .and_then(NodeStamp::from_metadata)
                .as_ref()
                == Some(&self.stamp)
    }

    fn matches_fd(&self, file: &File) -> bool {
        self.matches()
            && file
                .metadata()
                .ok()
                .and_then(NodeStamp::from_metadata)
                .as_ref()
                == Some(&self.stamp)
    }
}

struct HidRawReadBench {
    node: VerifiedNode,
    context: Context,
    handle: Option<File>,
}

impl HidRawReadBench {
    fn open(node: VerifiedNode, context: Context) -> Result<Self, OperationError> {
        if !node.matches() {
            return Err(OperationError::Stale);
        }
        // The interface requires writes for GET requests. This adapter refuses every SET.
        let fd = open(
            &node.raw,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map_err(|error| operation_error(error.into()))?;
        let file = File::from(fd);
        if !node.matches_fd(&file) {
            return Err(OperationError::Stale);
        }
        Ok(Self {
            node,
            context,
            handle: Some(file),
        })
    }
}

impl ReportIo for HidRawReadBench {
    fn exchange(
        &mut self,
        expected: &Context,
        report: &[u8; REPORT_SIZE],
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError> {
        // The typed protocol is in the core. Defense in depth limits this bench to exact read codes
        // even if a caller gives the generic session permission to encode setters.
        if !matches!(
            report[1],
            0x03 | 0x54 | 0x55 | 0x68 | 0x6a | 0x7a | 0x7c | 0xd6 | 0xda
        ) || (report[1] == 0x68 && report[3] != 5)
        {
            return Err(OperationError::NotAuthorized);
        }
        let mut file = self.handle.as_ref().ok_or(OperationError::Disconnected)?;
        if *expected != self.context || !self.node.matches_fd(file) {
            return Err(OperationError::Stale);
        }
        if Instant::now() >= deadline {
            return Err(OperationError::Timeout);
        }

        let mut response = [0; REPORT_SIZE + 1];
        match file.read(&mut response) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Ok(0) => return Err(OperationError::Disconnected),
            Ok(_) => return Err(OperationError::Stale),
            Err(error) => return Err(operation_error(error)),
        }
        if file.write(report).map_err(operation_error)? != REPORT_SIZE {
            return Err(OperationError::Partial);
        }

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
                Ok(REPORT_SIZE) => return Err(OperationError::Stale),
                Ok(_) => return Err(OperationError::Malformed),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(error) => return Err(operation_error(error)),
            }
        }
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

#[test]
#[ignore = "Gate B: transmite GET aos dispositivos reais; exige autorização específica"]
fn authorized_astro_hid_read() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_BENCH_READ").as_deref(),
        Ok("approved-read-only")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let mut scanner = Scanner::default();
    let scan = scanner.enumerate().expect("metadados USB indisponíveis");
    assert_eq!(
        scanner.astro_bench_targets.len(),
        1,
        "esperada uma única unidade ASTRO verificada"
    );
    let (usb, hid, raw) = scanner.astro_bench_targets.pop().unwrap();
    let key = usb.to_str().expect("caminho do USB");
    let expected_hid = scan
        .observed
        .iter()
        .find(|entry| entry.key == key)
        .and_then(|entry| entry.hid_incarnation.clone())
        .expect("instância HID observada");
    let mut supervisor = Supervisor::new("astro-read-bench".into());
    let devices = supervisor.reconcile(scan, &BTreeSet::new(), true);
    let target = supervisor
        .astro_sessions()
        .remove(key)
        .expect("conexão do A50");
    let device = devices
        .iter()
        .find(|device| device.id == target.id)
        .unwrap();
    let context = Context {
        device: target.id,
        usb_generation: target.generation,
        hid_generation: device.hid_generation.expect("geração HID"),
    };
    let node = VerifiedNode::pin(usb, hid, raw, target.incarnation, &expected_hid)
        .expect("evidências do nó não conferem");
    let transport = HidRawReadBench::open(node, context.clone()).expect("abertura recusada");
    let mut session = HidSession::new(context.clone(), transport);
    let gates = Gates {
        read: true,
        ..Gates::default()
    };
    let mut read =
        |request| session.transact(&context, gates, request, Instant::now(), Instant::now);
    for request in [Request::BaseMajor, Request::BaseMinor] {
        println!("{request:?}: {:?}", read(request).expect("versão da base"));
    }
    let Reply::Status(headset) = read(Request::Status).expect("estado do A50") else {
        panic!("tipo de resposta inesperado")
    };
    println!("Estado do headset: {headset:?}");
    if headset.permits_battery() {
        for request in [
            Request::HeadsetMajor,
            Request::HeadsetMinor,
            Request::Battery,
            Request::Sidetone,
            Request::NoiseGate,
            Request::AlertVolume(Bank::Active),
            Request::AlertVolume(Bank::Saved),
        ] {
            println!("{request:?}: {:?}", read(request).expect("consulta ASTRO"));
        }
    }
}
