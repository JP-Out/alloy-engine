//! Shared physical safety (06.6.2): one root of quarantines and recovery records
//! per user, common to every release channel, and one lock per device for every
//! physical operation.
//!
//! The root comes from the account database for the real UID and the lock
//! directory from the same UID. No environment variable redirects either one.
//! Reading a record confers no hardware authority: it can only block.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ffi::{CStr, OsStr},
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{
            ffi::OsStrExt,
            fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        },
    },
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
    time::{SystemTime, UNIX_EPOCH},
};

use alloy_core::safety::{PhysicalSafety, ReleaseChannel, SafetyFailure};
use rustix::{
    fs::{FileType, FlockOperation, Mode, OFlags, flock, fstat, fsync, mkdirat, open, openat},
    io::Errno,
};

pub(crate) const BLOCKED: &str = "astro-usb-blocked";
pub(crate) const RECOVERY: &str = "astro-eq-recovery";
/// Identifier whose legacy `astro-usb-blocked/` old binaries read (D1).
pub(crate) const STABLE_IDENTIFIER: &str = "com.alloyengine.desktop";
const DEV_IDENTIFIER: &str = "com.alloyengine.desktop.dev";
/// Backup of the pre-release profile (D6). Read only if it exists.
const BACKUP_IDENTIFIER: &str = "com.alloyengine.desktop.pre-v0.1.0";
const MARKER: &str = "import-marker.json";
/// Suffix of a legacy copy whose name already exists in the root with other bytes.
const CONFLICT: &str = ".conflict-";
const MAX_RECORD: u64 = 1 << 20;

static CHANNEL: OnceLock<ReleaseChannel> = OnceLock::new();

/// Records the channel of this process, derived from its identifier.
pub(crate) fn set_process_channel(channel: ReleaseChannel) {
    let _ = CHANNEL.set(channel);
}

fn channel() -> ReleaseChannel {
    CHANNEL.get().copied().unwrap_or(ReleaseChannel::Stable)
}

/// Channel recorded in new records for audit. Never used to select a directory.
pub(crate) fn process_channel() -> &'static str {
    CHANNEL.get().map_or("unknown", |channel| channel.as_str())
}

/// The USB token only identifies a connection within one boot.
pub(crate) fn boot_id() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map(|id| id.trim().to_owned())
        .ok()
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        .unwrap_or_else(|| "unknown-boot".to_owned())
}

/// Boot time in milliseconds, or 0 when unknown so every record counts as current.
fn boot_time_ms() -> u64 {
    fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|stat| {
            stat.lines()
                .find_map(|line| line.strip_prefix("btime ")?.trim().parse::<u64>().ok())
        })
        .map_or(0, |seconds| seconds.saturating_mul(1000))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn errno_failure(error: Errno) -> SafetyFailure {
    match error {
        Errno::LOOP | Errno::NOTDIR | Errno::MLINK => SafetyFailure::SymbolicLink,
        Errno::ACCESS | Errno::PERM => SafetyFailure::Permissions,
        _ => SafetyFailure::Storage,
    }
}

fn io_failure(error: io::Error) -> SafetyFailure {
    error.raw_os_error().map_or(SafetyFailure::Storage, |code| {
        errno_failure(Errno::from_raw_os_error(code))
    })
}

/// The process must run as an ordinary user with matching real and effective UIDs.
fn real_uid() -> Result<u32, SafetyFailure> {
    let real = rustix::process::getuid().as_raw();
    let effective = rustix::process::geteuid().as_raw();
    if effective == 0 || real != effective {
        return Err(SafetyFailure::Privileges);
    }
    Ok(real)
}

/// Home directory of `uid` in the account database (`getpwuid_r`). Ignores
/// `HOME`, `XDG_*` and every other variable.
pub(crate) fn account_home(uid: u32) -> Result<PathBuf, SafetyFailure> {
    let mut buffer = vec![0_u8; 4096];
    loop {
        // SAFETY: `passwd` is plain data; zero is a valid initial value.
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result = std::ptr::null_mut();
        // SAFETY: every pointer is valid for the call and the buffer length is exact.
        let status = unsafe {
            libc::getpwuid_r(
                uid,
                &mut entry,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                &mut result,
            )
        };
        if status == libc::ERANGE && buffer.len() < 1 << 20 {
            buffer.resize(buffer.len() * 2, 0);
            continue;
        }
        if status != 0 || result.is_null() || entry.pw_dir.is_null() {
            return Err(SafetyFailure::Account);
        }
        // SAFETY: `pw_dir` points into `buffer`, NUL-terminated by getpwuid_r.
        let directory = unsafe { CStr::from_ptr(entry.pw_dir) };
        let path = PathBuf::from(OsStr::from_bytes(directory.to_bytes()));
        return if path.is_absolute() {
            Ok(path)
        } else {
            Err(SafetyFailure::Account)
        };
    }
}

fn check_directory(fd: &OwnedFd, uid: u32, forbidden: u32) -> Result<(), SafetyFailure> {
    let stat = fstat(fd).map_err(|_| SafetyFailure::Storage)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
        return Err(SafetyFailure::SymbolicLink);
    }
    if stat.st_uid != uid {
        return Err(SafetyFailure::Ownership);
    }
    if stat.st_mode & forbidden != 0 {
        return Err(SafetyFailure::Permissions);
    }
    Ok(())
}

/// Opens one real directory below `parent`, creating it with 0700 when absent.
/// A symbolic link is never followed.
fn open_child(parent: &OwnedFd, name: &str) -> Result<OwnedFd, SafetyFailure> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    match openat(parent, name, flags, Mode::empty()) {
        Ok(fd) => Ok(fd),
        Err(Errno::NOENT) => {
            match mkdirat(parent, name, Mode::from_raw_mode(0o700)) {
                Ok(()) | Err(Errno::EXIST) => {}
                Err(error) => return Err(errno_failure(error)),
            }
            fsync(parent).map_err(|_| SafetyFailure::Storage)?;
            openat(parent, name, flags, Mode::empty()).map_err(errno_failure)
        }
        Err(error) => Err(errno_failure(error)),
    }
}

/// Validates `<home>/.local/state/alloy-engine/hardware` (D2). An existing
/// permission is never corrected: a divergence is a failure.
pub(crate) fn open_root(home: &Path, uid: u32) -> Result<PathBuf, SafetyFailure> {
    let home_fd = open(
        home,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| match error {
        Errno::NOENT | Errno::NOTDIR => SafetyFailure::Account,
        error => errno_failure(error),
    })?;
    check_directory(&home_fd, uid, 0o022)?;
    let mut parent = home_fd;
    let mut path = home.to_path_buf();
    for (name, private) in [
        (".local", false),
        ("state", false),
        ("alloy-engine", true),
        ("hardware", true),
    ] {
        let child = open_child(&parent, name)?;
        if private {
            check_directory(&child, uid, 0o077)?;
        }
        path.push(name);
        parent = child;
    }
    Ok(path)
}

/// Validates `<runtime>/alloy-engine`, where `<runtime>` is `/run/user/<uid>`.
/// Never falls back to `/tmp` or another directory.
fn open_runtime(runtime: &Path, uid: u32) -> Result<OwnedFd, SafetyFailure> {
    let failure = |_| SafetyFailure::RuntimeDirectory;
    let base = open(
        runtime,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| SafetyFailure::RuntimeDirectory)?;
    check_directory(&base, uid, 0o077).map_err(failure)?;
    let directory = open_child(&base, "alloy-engine").map_err(failure)?;
    check_directory(&directory, uid, 0o077).map_err(failure)?;
    Ok(directory)
}

/// A private subdirectory of the validated root, created with 0700.
fn private_subdir(root: &Path, name: &str, uid: u32) -> Result<PathBuf, SafetyFailure> {
    let directory = root.join(name);
    match fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .map_err(|error| error.kind())
    {
        Ok(()) => File::open(root)
            .and_then(|root| root.sync_all())
            .map_err(io_failure)?,
        Err(io::ErrorKind::AlreadyExists) => {}
        Err(_) => return Err(SafetyFailure::Storage),
    }
    let metadata = directory.symlink_metadata().map_err(io_failure)?;
    if !metadata.is_dir() {
        return Err(SafetyFailure::SymbolicLink);
    }
    if metadata.uid() != uid {
        return Err(SafetyFailure::Ownership);
    }
    if metadata.mode() & 0o077 != 0 {
        return Err(SafetyFailure::Permissions);
    }
    Ok(directory)
}

/// Reads one regular record of `uid` without following a symbolic link.
fn read_record(path: &Path, uid: u32) -> Result<Vec<u8>, SafetyFailure> {
    let file = File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .map_err(io_failure)?;
    let metadata = file.metadata().map_err(io_failure)?;
    if !metadata.is_file() {
        return Err(SafetyFailure::SymbolicLink);
    }
    if metadata.uid() != uid {
        return Err(SafetyFailure::Ownership);
    }
    if metadata.len() > MAX_RECORD {
        return Err(SafetyFailure::UnreadableRecord);
    }
    let mut bytes = Vec::new();
    file.take(MAX_RECORD + 1)
        .read_to_end(&mut bytes)
        .map_err(io_failure)?;
    Ok(bytes)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blocked,
    Recovery,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Blocked, Self::Recovery];

    fn directory(self) -> &'static str {
        match self {
            Self::Blocked => BLOCKED,
            Self::Recovery => RECOVERY,
        }
    }

    /// Accepts only the names this and earlier versions write.
    fn valid_name(self, name: &str) -> bool {
        match self {
            Self::Blocked => name.split_once('_').is_some_and(|(boot, token)| {
                !boot.is_empty()
                    && !token.is_empty()
                    && boot.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && token.bytes().all(|b| b.is_ascii_digit() || b == b'-')
            }),
            Self::Recovery => name.strip_suffix(".json").is_some_and(|stem| {
                !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }),
        }
    }

    /// The parsed record, or `None` when this version cannot interpret it.
    fn interpret(self, bytes: &[u8]) -> Option<Option<serde_json::Value>> {
        match self {
            Self::Blocked => bytes.is_empty().then_some(None),
            Self::Recovery => {
                let value = serde_json::from_slice::<serde_json::Value>(bytes).ok()?;
                let known = match value.get("version")?.as_u64()? {
                    1 => value.get("original").is_some(),
                    2 => {
                        value.get("operation")?.as_str()? == "save_values"
                            && matches!(
                                value.get("state")?.as_str()?,
                                "pending" | "confirmed" | "aborted_before_send" | "indeterminate"
                            )
                    }
                    _ => false,
                };
                known.then_some(Some(value))
            }
        }
    }
}

/// The record name without the conflict suffix, which the root alone uses.
fn base_name(name: &str) -> (&str, bool) {
    match name.find(CONFLICT) {
        Some(index) => (&name[..index], true),
        None => (name, false),
    }
}

/// What the shared root says right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reread {
    /// USB tokens blocked during this boot.
    pub blocked: BTreeSet<String>,
    /// A `pending` SAVE_VALUES of this boot without an outcome blocks every save.
    pub save_blocked: bool,
    conflict: bool,
}

struct Scope<'a> {
    boot: &'a str,
    boot_time_ms: u64,
}

fn scan(root: &Path, uid: u32, scope: &Scope<'_>) -> Result<Reread, SafetyFailure> {
    let mut reread = Reread::default();
    let mut pending = BTreeSet::new();
    let mut resolved = BTreeSet::new();
    for kind in Kind::ALL {
        let directory = private_subdir(root, kind.directory(), uid)?;
        for entry in fs::read_dir(&directory).map_err(io_failure)? {
            let entry = entry.map_err(io_failure)?;
            let name = entry.file_name();
            let name = name.to_str().ok_or(SafetyFailure::UnreadableRecord)?;
            if name.starts_with('.') {
                // A temporary file of an interrupted write. Never a record.
                continue;
            }
            let (base, conflict) = base_name(name);
            reread.conflict |= conflict;
            if !kind.valid_name(base) {
                return Err(SafetyFailure::UnreadableRecord);
            }
            let bytes = read_record(&entry.path(), uid)?;
            let value = kind
                .interpret(&bytes)
                .ok_or(SafetyFailure::UnreadableRecord)?;
            match (kind, value) {
                (Kind::Blocked, _) => {
                    if let Some(token) = base
                        .split_once('_')
                        .filter(|(boot, _)| *boot == scope.boot)
                        .map(|(_, token)| token.replace('-', ":"))
                    {
                        reread.blocked.insert(token);
                    }
                }
                (Kind::Recovery, Some(value)) => {
                    if let Some(intent) = value.get("intent").and_then(|intent| intent.as_str()) {
                        resolved.insert(intent.to_owned());
                    }
                    let current = match value.get("boot").and_then(|boot| boot.as_str()) {
                        Some(boot) => boot == scope.boot,
                        None => value
                            .get("createdAtMs")
                            .and_then(|created| created.as_u64())
                            .is_none_or(|created| created >= scope.boot_time_ms),
                    };
                    if current && value.get("state").and_then(|s| s.as_str()) == Some("pending") {
                        pending.insert(base.to_owned());
                    }
                }
                (Kind::Recovery, None) => unreachable!("registro de recuperação sem conteúdo"),
            }
        }
    }
    reread.save_blocked = pending.difference(&resolved).next().is_some();
    Ok(reread)
}

/// Copies `bytes` to a new `directory/name` with `fsync` of the file and the
/// directory, then compares the copy byte by byte. `false` if the name appeared
/// meanwhile: the caller compares it again.
fn copy_verified(
    directory: &Path,
    name: &str,
    bytes: &[u8],
    uid: u32,
) -> Result<bool, SafetyFailure> {
    let target = directory.join(name);
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(io_failure)?;
    temporary.write_all(bytes).map_err(io_failure)?;
    temporary.as_file().sync_all().map_err(io_failure)?;
    match temporary.persist_noclobber(&target) {
        Ok(_) => {}
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(io_failure(error.error)),
    }
    File::open(directory)
        .and_then(|directory| directory.sync_all())
        .map_err(io_failure)?;
    if read_record(&target, uid)? != bytes {
        return Err(SafetyFailure::Storage);
    }
    Ok(true)
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportSummary {
    copied: u32,
    identical: u32,
    conflicts: u32,
    /// Blocks of this boot whose device lock another process held: the owner
    /// keeps the root up to date, and a later acquisition imports them.
    deferred: u32,
}

/// Places one legacy record in the root without ever replacing a different one.
/// Syncs an existing copy and its directory once per process. An earlier copy
/// may have been left after a failed `fsync`: it only counts once synced.
fn ensure_durable(path: &Path, durable: &Mutex<HashSet<PathBuf>>) -> Result<(), SafetyFailure> {
    if durable.lock().unwrap().contains(path) {
        return Ok(());
    }
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(io_failure)?;
    let directory = path.parent().ok_or(SafetyFailure::Storage)?;
    File::open(directory)
        .and_then(|directory| directory.sync_all())
        .map_err(io_failure)?;
    durable.lock().unwrap().insert(path.to_path_buf());
    Ok(())
}

fn import_record(
    directory: &Path,
    name: &str,
    bytes: &[u8],
    uid: u32,
    durable: &Mutex<HashSet<PathBuf>>,
    summary: &mut ImportSummary,
) -> Result<(), SafetyFailure> {
    for _ in 0..4 {
        let path = directory.join(name);
        match path.symlink_metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if copy_verified(directory, name, bytes, uid)? {
                    durable.lock().unwrap().insert(path);
                    summary.copied += 1;
                    return Ok(());
                }
                // Created meanwhile by another process: compare it.
                continue;
            }
            Err(error) => return Err(io_failure(error)),
            Ok(_) => {}
        }
        if read_record(&path, uid)? == bytes {
            ensure_durable(&path, durable)?;
            summary.identical += 1;
            return Ok(());
        }
        summary.conflicts += 1;
        let prefix = format!("{name}{CONFLICT}");
        for entry in fs::read_dir(directory).map_err(io_failure)? {
            let entry = entry.map_err(io_failure)?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|other| other.starts_with(&prefix))
                && read_record(&entry.path(), uid)? == bytes
            {
                return ensure_durable(&entry.path(), durable);
            }
        }
        let copy = format!("{prefix}{}", uuid::Uuid::new_v4());
        copy_verified(directory, &copy, bytes, uid)?;
        durable.lock().unwrap().insert(directory.join(copy));
        return Ok(());
    }
    Err(SafetyFailure::Storage)
}

/// Records sources, counts and result. Replaced on every import.
fn write_marker(
    root: &Path,
    sources: &[PathBuf],
    channel: ReleaseChannel,
    summary: &ImportSummary,
) -> Result<(), SafetyFailure> {
    let marker = serde_json::json!({
        "version": 1,
        "channel": channel.as_str(),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "completedAtMs": now_ms(),
        "sources": sources,
        "summary": summary,
        "result": if summary.conflicts == 0 { "ok" } else { "conflict" },
    });
    let mut temporary = tempfile::NamedTempFile::new_in(root).map_err(io_failure)?;
    serde_json::to_writer(temporary.as_file_mut(), &marker).map_err(|_| SafetyFailure::Storage)?;
    temporary.write_all(b"\n").map_err(io_failure)?;
    temporary.as_file().sync_all().map_err(io_failure)?;
    temporary
        .persist(root.join(MARKER))
        .map_err(|error| io_failure(error.error))?;
    File::open(root)
        .and_then(|root| root.sync_all())
        .map_err(io_failure)
}

/// Every directory the process reads besides the root.
pub(crate) struct Layout {
    pub home: PathBuf,
    /// `/run/user/<uid>` in production.
    pub runtime: PathBuf,
    pub uid: u32,
    /// Explicit legacy directories, each holding `astro-usb-blocked/` and
    /// `astro-eq-recovery/`. The application never searches for others.
    pub sources: Vec<PathBuf>,
    /// Legacy identifier directories where old binaries look for quarantines:
    /// the conventional one and, if redirected, the one of this process.
    pub mirrors: Vec<PathBuf>,
    pub boot: String,
    pub boot_time_ms: u64,
}

impl Layout {
    /// Legacy directories of every identifier in two bases: the parent of the
    /// data directory of this process, which `XDG_DATA_HOME` may redirect, and
    /// the conventional `<home>/.local/share` of the account database.
    pub(crate) fn legacy(data_dir: &Path, home: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut sources = vec![data_dir.to_path_buf()];
        let mut mirrors = Vec::new();
        let conventional = home.join(".local/share");
        let bases = [data_dir.parent(), Some(conventional.as_path())];
        for base in bases.into_iter().flatten() {
            for identifier in [STABLE_IDENTIFIER, DEV_IDENTIFIER, BACKUP_IDENTIFIER] {
                let directory = base.join(identifier);
                if !sources.contains(&directory) {
                    sources.push(directory);
                }
            }
            let mirror = base.join(STABLE_IDENTIFIER);
            if !mirrors.contains(&mirror) {
                mirrors.push(mirror);
            }
        }
        (sources, mirrors)
    }
}

/// Why a physical operation may not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Preparing, failed or never prepared.
    Unavailable(PhysicalSafety),
    InUse(Option<ReleaseChannel>),
    /// The shared root blocks this connection.
    Quarantined,
}

struct Held {
    /// The open lock file. Closing it releases the `flock`; it is never unlinked.
    _file: File,
}

/// Ownership of one device for physical operations. Dropping the last guard of
/// the process releases the lock.
#[derive(Clone)]
pub(crate) struct DeviceGuard(#[allow(dead_code)] Arc<Held>);

struct Inner {
    status: PhysicalSafety,
    root: Option<PathBuf>,
    reread: Reread,
}

pub(crate) struct HardwareSafety {
    channel: ReleaseChannel,
    layout: Result<Layout, SafetyFailure>,
    inner: Mutex<Inner>,
    locks: Mutex<HashMap<String, Weak<Held>>>,
    /// Root records already synced by this process.
    durable: Mutex<HashSet<PathBuf>>,
}

impl HardwareSafety {
    /// Resolves the layout of the real UID. `data_dir` is the data directory of
    /// this identifier, the base of the legacy directories.
    pub(crate) fn new(data_dir: Option<&Path>) -> Arc<Self> {
        let layout = real_uid().and_then(|uid| {
            let home = account_home(uid)?;
            let (sources, mirrors) = Layout::legacy(data_dir.ok_or(SafetyFailure::Storage)?, &home);
            Ok(Layout {
                home,
                runtime: PathBuf::from(format!("/run/user/{uid}")),
                uid,
                sources,
                mirrors,
                boot: boot_id(),
                boot_time_ms: boot_time_ms(),
            })
        });
        Arc::new(Self::with_layout(channel(), layout))
    }

    pub(crate) fn with_layout(
        channel: ReleaseChannel,
        layout: Result<Layout, SafetyFailure>,
    ) -> Self {
        Self {
            channel,
            layout,
            inner: Mutex::new(Inner {
                status: PhysicalSafety::NotRequired,
                root: None,
                reread: Reread::default(),
            }),
            locks: Mutex::new(HashMap::new()),
            durable: Mutex::new(HashSet::new()),
        }
    }

    pub(crate) fn status(&self) -> PhysicalSafety {
        self.inner.lock().unwrap().status
    }

    /// Validates the root, imports the legacy records and rereads the root. Runs
    /// on opening and on an explicit retry, never in a loop.
    pub(crate) fn prepare(&self) -> PhysicalSafety {
        self.inner.lock().unwrap().status = PhysicalSafety::Preparing;
        self.apply(self.refresh())
    }

    /// Explicit retry of a failed preparation.
    pub(crate) fn retry(&self) -> PhysicalSafety {
        match self.status() {
            PhysicalSafety::Failed { .. } => self.prepare(),
            status => status,
        }
    }

    fn apply(&self, result: Result<(PathBuf, Reread), SafetyFailure>) -> PhysicalSafety {
        let mut inner = self.inner.lock().unwrap();
        match result {
            Ok((root, reread)) => {
                inner.root = Some(root);
                inner.reread = reread;
                inner.status = PhysicalSafety::Ready;
            }
            Err(reason) => {
                if let Err(error) = &self.layout {
                    eprintln!("Raiz de segurança física indisponível: {error:?}");
                }
                eprintln!("Segurança física recusada: {reason:?}");
                inner.root = None;
                inner.status = PhysicalSafety::Failed { reason };
            }
        }
        inner.status
    }

    fn refresh(&self) -> Result<(PathBuf, Reread), SafetyFailure> {
        let layout = self.layout.as_ref().map_err(|error| *error)?;
        let root = open_root(&layout.home, layout.uid)?;
        self.import(&root)?;
        let reread = scan(
            &root,
            layout.uid,
            &Scope {
                boot: &layout.boot,
                boot_time_ms: layout.boot_time_ms,
            },
        )?;
        if reread.conflict {
            return Err(SafetyFailure::ImportConflict);
        }
        Ok((root, reread))
    }

    /// The validated root, only while every check passed.
    pub(crate) fn root(&self) -> Option<PathBuf> {
        let inner = self.inner.lock().unwrap();
        inner
            .status
            .permits_physical()
            .then(|| inner.root.clone())?
    }

    pub(crate) fn mirrors(&self) -> Vec<PathBuf> {
        self.layout
            .as_ref()
            .map_or_else(|_| Vec::new(), |layout| layout.mirrors.clone())
    }

    /// Copies every legacy record still absent from the root (D6). The
    /// originals stay where they are. A block of this boot is copied only while
    /// this process holds the lock of its device, so it never races the owner
    /// that arms and lifts it (root before mirror, mirror before root).
    fn import(&self, root: &Path) -> Result<ImportSummary, SafetyFailure> {
        let layout = self.layout.as_ref().map_err(|error| *error)?;
        let uid = layout.uid;
        let mut summary = ImportSummary::default();
        for source in &layout.sources {
            for kind in Kind::ALL {
                let directory = source.join(kind.directory());
                match directory.symlink_metadata() {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(io_failure(error)),
                    Ok(metadata) if !metadata.is_dir() => {
                        return Err(SafetyFailure::SymbolicLink);
                    }
                    Ok(metadata) if metadata.uid() != uid => {
                        return Err(SafetyFailure::Ownership);
                    }
                    Ok(_) => {}
                }
                let target = private_subdir(root, kind.directory(), uid)?;
                for entry in fs::read_dir(&directory).map_err(io_failure)? {
                    let entry = entry.map_err(io_failure)?;
                    let name = entry.file_name();
                    let name = name.to_str().ok_or(SafetyFailure::UnreadableRecord)?;
                    if name.starts_with('.') {
                        continue;
                    }
                    if !kind.valid_name(name) {
                        return Err(SafetyFailure::UnreadableRecord);
                    }
                    let _hold = match (kind, name.split_once('_')) {
                        (Kind::Blocked, Some((boot, token))) if boot == layout.boot => {
                            match self.hold(layout, &format!("device-{boot}-{token}")) {
                                Ok(guard) => Some(guard),
                                Err(Refusal::InUse(_)) => {
                                    summary.deferred += 1;
                                    continue;
                                }
                                Err(Refusal::Unavailable(PhysicalSafety::Failed { reason })) => {
                                    return Err(reason);
                                }
                                Err(_) => return Err(SafetyFailure::RuntimeDirectory),
                            }
                        }
                        _ => None,
                    };
                    // Listed and read under the lock of its device.
                    let bytes = match read_record(&entry.path(), uid) {
                        Err(SafetyFailure::Storage) if !entry.path().exists() => continue,
                        result => result?,
                    };
                    kind.interpret(&bytes)
                        .ok_or(SafetyFailure::UnreadableRecord)?;
                    import_record(&target, name, &bytes, uid, &self.durable, &mut summary)?;
                }
            }
        }
        write_marker(root, &layout.sources, self.channel, &summary)?;
        Ok(summary)
    }

    /// The lock of one device for this process, shared by its threads.
    fn hold(&self, layout: &Layout, stem: &str) -> Result<DeviceGuard, Refusal> {
        let mut locks = self.locks.lock().unwrap();
        if let Some(held) = locks.get(stem).and_then(Weak::upgrade) {
            return Ok(DeviceGuard(held));
        }
        let held = Arc::new(self.lock(layout, stem)?);
        locks.retain(|_, held| held.strong_count() > 0);
        locks.insert(stem.to_owned(), Arc::downgrade(&held));
        Ok(DeviceGuard(held))
    }

    pub(crate) fn reread(&self) -> Reread {
        self.inner.lock().unwrap().reread.clone()
    }

    /// Takes the device lock, then rereads the root and the legacy records before
    /// any physical operation. A failure releases the lock without operating.
    pub(crate) fn acquire(&self, usb_token: &str) -> Result<DeviceGuard, Refusal> {
        let status = self.status();
        if !status.permits_physical() {
            return Err(Refusal::Unavailable(status));
        }
        let layout = self
            .layout
            .as_ref()
            .map_err(|_| Refusal::Unavailable(status))?;
        if usb_token.is_empty() || !usb_token.bytes().all(|b| b.is_ascii_digit() || b == b':') {
            return Err(Refusal::Quarantined);
        }
        let stem = format!("device-{}-{}", layout.boot, usb_token.replace(':', "-"));
        let guard = self.hold(layout, &stem).inspect_err(|refusal| {
            if let Refusal::Unavailable(state) = refusal {
                self.inner.lock().unwrap().status = *state;
            }
        })?;
        let status = self.apply(self.refresh());
        if !status.permits_physical() {
            return Err(Refusal::Unavailable(status));
        }
        if self.reread().blocked.contains(usb_token) {
            return Err(Refusal::Quarantined);
        }
        Ok(guard)
    }

    fn lock(&self, layout: &Layout, stem: &str) -> Result<Held, Refusal> {
        let failed = |reason| Refusal::Unavailable(PhysicalSafety::Failed { reason });
        let directory = open_runtime(&layout.runtime, layout.uid).map_err(failed)?;
        // O_CREAT without O_TRUNC or O_EXCL: an existing lock file keeps its inode.
        let fd = openat(
            &directory,
            format!("{stem}.lock"),
            OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|_| failed(SafetyFailure::RuntimeDirectory))?;
        let stat = fstat(&fd).map_err(|_| failed(SafetyFailure::RuntimeDirectory))?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
            || stat.st_uid != layout.uid
        {
            return Err(failed(SafetyFailure::RuntimeDirectory));
        }
        let file = File::from(fd);
        let mut attempts = 0;
        loop {
            match flock(&file, FlockOperation::NonBlockingLockExclusive) {
                Ok(()) => break,
                Err(Errno::WOULDBLOCK) => {
                    let (channel, pid) = owner(&layout.runtime, stem, layout.uid);
                    // A child forked by this process keeps the description of a
                    // lock just released here until its exec closes it. Only this
                    // process can be the owner then: wait for the exec briefly.
                    if pid == Some(std::process::id()) && attempts < 40 {
                        attempts += 1;
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        continue;
                    }
                    return Err(Refusal::InUse(channel));
                }
                Err(_) => return Err(failed(SafetyFailure::RuntimeDirectory)),
            }
        }
        // Informative only, never a proof of ownership.
        let owner = serde_json::json!({
            "channel": self.channel,
            "appVersion": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
        });
        let directory = layout.runtime.join("alloy-engine");
        let written = tempfile::NamedTempFile::new_in(&directory).and_then(|mut temporary| {
            serde_json::to_writer(temporary.as_file_mut(), &owner)?;
            temporary
                .persist(directory.join(format!("{stem}.owner")))
                .map_err(|error| error.error)
                .map(drop)
        });
        if let Err(error) = written {
            eprintln!("Dono da trava do dispositivo não registrado: {error}");
        }
        Ok(Held { _file: file })
    }
}

/// Channel and PID of the last lock owner, for the interface message and the
/// fork window only. Never a proof of ownership.
fn owner(runtime: &Path, stem: &str, uid: u32) -> (Option<ReleaseChannel>, Option<u32>) {
    let value = read_record(
        &runtime.join("alloy-engine").join(format!("{stem}.owner")),
        uid,
    )
    .ok()
    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    let Some(value) = value else {
        return (None, None);
    };
    (
        value
            .get("channel")
            .and_then(|channel| serde_json::from_value(channel.clone()).ok()),
        value
            .get("pid")
            .and_then(serde_json::Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok()),
    )
}

/// A safety instance over a temporary home, runtime and data directory.
#[cfg(test)]
pub(crate) fn test_safety(
    base: &Path,
    channel: ReleaseChannel,
    identifier: &str,
) -> HardwareSafety {
    let home = base.join("home");
    let runtime = base.join("run");
    for directory in [&home, &runtime] {
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(directory)
            .unwrap();
    }
    let (sources, mirrors) = Layout::legacy(&base.join("data").join(identifier), &home);
    HardwareSafety::with_layout(
        channel,
        Ok(Layout {
            home,
            runtime,
            uid: rustix::process::getuid().as_raw(),
            sources,
            mirrors,
            boot: boot_id(),
            boot_time_ms: 1_000,
        }),
    )
}

#[cfg(test)]
#[path = "safety/tests.rs"]
mod tests;
