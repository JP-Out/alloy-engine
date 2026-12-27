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
    io,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use alloy_core::safety::{PhysicalSafety, ReleaseChannel, SafetyFailure};
#[path = "safety/record_dir.rs"]
mod record_dir;
pub(crate) use record_dir::RecordDir;
#[path = "safety/block_log.rs"]
pub(crate) mod block_log;
use record_dir::Unsafe;

use rustix::{
    fs::{FileType, FlockOperation, Mode, OFlags, flock, fstat, fsync, mkdirat, open, openat},
    io::Errno,
};

/// How long a reading waits for the preparation before it is refused.
pub(crate) const PREPARATION_WAIT: Duration = Duration::from_secs(10);
pub(crate) const BLOCKED: &str = "astro-usb-blocked";
pub(crate) const RECOVERY: &str = "astro-eq-recovery";
/// Intents and outcomes of the VATA PRO lighting writes (07.5). A directory of
/// its own: earlier binaries never scan it, so they cannot misread it.
pub(crate) const VATA_RECOVERY: &str = "vata-recovery";
/// Backups and outcomes of the saves in the memory of the DEX. Never scanned:
/// what closes a connection is its block in [`BLOCKED`].
pub(crate) const DEX_RECOVERY: &str = "dex-recovery";
/// Identifier whose legacy `astro-usb-blocked/` old binaries read (D1).
pub(crate) const STABLE_IDENTIFIER: &str = crate::channel::STABLE.identifier;
const DEV_IDENTIFIER: &str = crate::channel::DEVELOPMENT.identifier;
/// Backup of the pre-release profile (D6). Read only if it exists.
const BACKUP_IDENTIFIER: &str = "com.alloyengine.desktop.pre-v0.1.0";
const MARKER: &str = "import-marker.json";
/// Suffix of a legacy copy whose name already exists in the root with other bytes.
const CONFLICT: &str = ".conflict-";
/// Suffix the user gives a conflict copy after inspecting it (A2): the root
/// record of the same name prevails and both versions stay for audit.
const RESOLVED: &str = ".resolved-";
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
    match Unsafe::of(&error) {
        Some(Unsafe::Type) => return SafetyFailure::SymbolicLink,
        Some(Unsafe::Ownership) => return SafetyFailure::Ownership,
        Some(Unsafe::Permissions) => return SafetyFailure::Permissions,
        Some(Unsafe::TooLarge) => return SafetyFailure::UnreadableRecord,
        None => {}
    }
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

/// Validates `<home>/.local/state/alloy-engine/hardware` (D2) and keeps its
/// descriptor: no later operation resolves the path again. An existing
/// permission is never corrected: a divergence is a failure.
pub(crate) fn open_root(home: &Path, uid: u32) -> Result<RecordDir, SafetyFailure> {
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
        parent = child;
    }
    RecordDir::from_fd(parent, uid, 0o077).map_err(io_failure)
}

/// Validates `<runtime>/alloy-engine`, where `<runtime>` is `/run/user/<uid>`.
/// Never falls back to `/tmp` or another directory.
fn open_runtime(runtime: &Path, uid: u32) -> Result<RecordDir, SafetyFailure> {
    let failure = |_| SafetyFailure::RuntimeDirectory;
    let base = open(
        runtime,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| SafetyFailure::RuntimeDirectory)?;
    check_directory(&base, uid, 0o077).map_err(failure)?;
    let directory = open_child(&base, "alloy-engine").map_err(failure)?;
    RecordDir::from_fd(directory, uid, 0o077).map_err(|_| SafetyFailure::RuntimeDirectory)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blocked,
    Recovery,
    VataRecovery,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Blocked, Self::Recovery, Self::VataRecovery];

    fn directory(self) -> &'static str {
        match self {
            Self::Blocked => BLOCKED,
            Self::Recovery => RECOVERY,
            Self::VataRecovery => VATA_RECOVERY,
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
            Self::Recovery | Self::VataRecovery => name.strip_suffix(".json").is_some_and(|stem| {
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
            Self::VataRecovery => {
                let value = serde_json::from_slice::<serde_json::Value>(bytes).ok()?;
                let known = value.get("version")?.as_u64()? == 1
                    && value.get("operation")?.as_str()? == "vata_lighting"
                    && matches!(
                        value.get("state")?.as_str()?,
                        "pending" | "confirmed" | "refused" | "unconfirmed"
                    );
                known.then_some(Some(value))
            }
        }
    }
}

/// How a root entry relates to the records written by the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    Record,
    /// A legacy version that differs from the root record of the same name.
    Conflict,
    /// A conflict copy the user inspected and kept for audit (A2). It still
    /// counts as a record: it can only block.
    Resolved,
}

/// The record name without the suffix of a conflict copy, which the root alone uses.
fn base_name(name: &str) -> (&str, Variant) {
    for (suffix, copy) in [(CONFLICT, Variant::Conflict), (RESOLVED, Variant::Resolved)] {
        if let Some(index) = name.find(suffix) {
            return (&name[..index], copy);
        }
    }
    (name, Variant::Record)
}

/// What the shared root says right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reread {
    /// USB tokens blocked during this boot, except blocks armed for an operation
    /// still in progress, by this process or by the one that holds the device.
    pub blocked: BTreeSet<String>,
    /// A `pending` SAVE_VALUES of this boot without an outcome blocks every save.
    pub save_blocked: bool,
    conflict: bool,
}

struct Scope<'a> {
    boot: &'a str,
    boot_time_ms: u64,
}

/// Reads a record that was just listed. The other channel lifts the block of a
/// finished write at any moment, and a lifted block closes nothing. Recovery
/// records are never removed, so a missing one is still a failure.
fn read_listed(
    directory: &RecordDir,
    kind: Kind,
    name: &str,
) -> Result<Option<Vec<u8>>, SafetyFailure> {
    match directory.read(name, MAX_RECORD) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if kind == Kind::Blocked && error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_failure(error)),
    }
}

/// Reads every record of the root. Runs under the records lock, so a block
/// armed by this process is either still armed (skipped) or settled.
fn scan(
    root: &RecordDir,
    scope: &Scope<'_>,
    armed: &HashSet<String>,
) -> Result<Reread, SafetyFailure> {
    let mut reread = Reread::default();
    let mut pending = BTreeSet::new();
    let mut resolved = BTreeSet::new();
    for kind in Kind::ALL {
        let directory = root.private_child(kind.directory()).map_err(io_failure)?;
        for name in directory.names().map_err(io_failure)? {
            if name.starts_with('.') {
                // A temporary file of an interrupted write. Never a record.
                continue;
            }
            let (base, copy) = base_name(&name);
            reread.conflict |= copy == Variant::Conflict;
            if !kind.valid_name(base) {
                return Err(SafetyFailure::UnreadableRecord);
            }
            let Some(bytes) = read_listed(&directory, kind, &name)? else {
                continue;
            };
            let value = kind
                .interpret(&bytes)
                .ok_or(SafetyFailure::UnreadableRecord)?;
            match (kind, value) {
                (Kind::Blocked, _) => {
                    if let Some(token) = base
                        .split_once('_')
                        .filter(|(boot, _)| *boot == scope.boot)
                        .map(|(_, token)| token.replace('-', ":"))
                        .filter(|token| !armed.contains(token))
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
                // Audit and recovery data only: the block of an unconfirmed
                // write is the `Blocked` record of its connection.
                (Kind::VataRecovery, _) => {}
            }
        }
    }
    reread.save_blocked = pending.difference(&resolved).next().is_some();
    Ok(reread)
}

/// One legacy record named in the import marker.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    source: PathBuf,
    kind: &'static str,
    name: String,
    /// The root entry that holds or matches it, when it differs from `name`.
    #[serde(skip_serializing_if = "Option::is_none")]
    copy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

/// What one import did with each legacy record (§2.5).
#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportReport {
    copied: Vec<Entry>,
    identical: Vec<Entry>,
    /// Differ from the root record of the same name: physical operations stay
    /// refused until the copy is inspected and resolved (A2).
    conflicts: Vec<Entry>,
    /// Differ, but their copy was resolved by the user. Kept for audit.
    resolved: Vec<Entry>,
    /// Blocks of this boot not copied now: the device lock belongs to another
    /// process, which keeps the root up to date, or this process armed it for
    /// an operation in progress. A later acquisition imports them.
    deferred: Vec<Entry>,
}

impl ImportReport {
    fn result(&self, failure: Option<SafetyFailure>) -> &'static str {
        if failure.is_some() {
            "failed"
        } else if !self.conflicts.is_empty() {
            "conflict"
        } else if !self.deferred.is_empty() {
            "deferred"
        } else {
            "ok"
        }
    }
}

fn record_key(kind: Kind, name: &str) -> String {
    format!("{}/{name}", kind.directory())
}

/// Syncs an existing root record and its directory once per process. An
/// earlier copy may have been left after a failed `fsync`: it only counts once
/// synced.
fn ensure_durable(
    directory: &RecordDir,
    kind: Kind,
    name: &str,
    durable: &Mutex<HashSet<String>>,
) -> Result<(), SafetyFailure> {
    let key = record_key(kind, name);
    if durable.lock().unwrap().contains(&key) {
        return Ok(());
    }
    directory.sync_entry(name).map_err(io_failure)?;
    directory.sync().map_err(io_failure)?;
    durable.lock().unwrap().insert(key);
    Ok(())
}

/// Publishes a new synced copy and compares it byte by byte. `false` if the
/// name appeared meanwhile: the caller compares it again.
fn copy_verified(directory: &RecordDir, name: &str, bytes: &[u8]) -> Result<bool, SafetyFailure> {
    if !directory.publish(name, bytes, false).map_err(io_failure)? {
        return Ok(false);
    }
    if directory.read(name, MAX_RECORD).map_err(io_failure)? != bytes {
        return Err(SafetyFailure::Storage);
    }
    Ok(true)
}

/// Places one legacy record in the root without ever replacing a different one.
fn import_record(
    target: &RecordDir,
    kind: Kind,
    mut entry: Entry,
    bytes: &[u8],
    durable: &Mutex<HashSet<String>>,
    report: &mut ImportReport,
) -> Result<(), SafetyFailure> {
    let name = entry.name.clone();
    for _ in 0..4 {
        if !target.contains(&name).map_err(io_failure)? {
            if copy_verified(target, &name, bytes)? {
                durable.lock().unwrap().insert(record_key(kind, &name));
                report.copied.push(entry);
                return Ok(());
            }
            // Created meanwhile by another process: compare it.
            continue;
        }
        if target.read(&name, MAX_RECORD).map_err(io_failure)? == bytes {
            ensure_durable(target, kind, &name, durable)?;
            report.identical.push(entry);
            return Ok(());
        }
        // An earlier import may have kept this version already.
        let conflict = format!("{name}{CONFLICT}");
        let settled = format!("{name}{RESOLVED}");
        for other in target.names().map_err(io_failure)? {
            let resolved = other.starts_with(&settled);
            if (resolved || other.starts_with(&conflict))
                && target.read(&other, MAX_RECORD).map_err(io_failure)? == bytes
            {
                ensure_durable(target, kind, &other, durable)?;
                entry.copy = Some(other);
                if resolved {
                    report.resolved.push(entry);
                } else {
                    report.conflicts.push(entry);
                }
                return Ok(());
            }
        }
        let copy = format!("{conflict}{}", uuid::Uuid::new_v4());
        if !copy_verified(target, &copy, bytes)? {
            return Err(SafetyFailure::Storage);
        }
        durable.lock().unwrap().insert(record_key(kind, &copy));
        entry.copy = Some(copy);
        report.conflicts.push(entry);
        return Ok(());
    }
    Err(SafetyFailure::Storage)
}

/// Records the sources, every legacy file and the result of the last import.
/// Rewritten (with its syncs) only when anything but the time changed, so a
/// repeated acquisition costs no `fsync`.
fn write_marker(
    root: &RecordDir,
    sources: &[PathBuf],
    channel: ReleaseChannel,
    report: &ImportReport,
    failure: Option<SafetyFailure>,
    durable: &Mutex<HashSet<String>>,
) -> Result<(), SafetyFailure> {
    let mut marker = serde_json::json!({
        "version": 2,
        "channel": channel.as_str(),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "sources": sources,
        "summary": {
            "copied": report.copied.len(),
            "identical": report.identical.len(),
            "conflicts": report.conflicts.len(),
            "resolved": report.resolved.len(),
            "deferred": report.deferred.len(),
        },
        "files": report,
        "result": report.result(failure),
    });
    if let Some(failure) = failure {
        marker["failure"] = serde_json::to_value(failure).unwrap_or_default();
    }
    let unchanged = root
        .read(MARKER, MAX_RECORD)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|mut previous| {
            previous.as_object_mut()?.remove("completedAtMs");
            Some(previous == marker)
        })
        .unwrap_or(false);
    let key = format!("{MARKER}-durable");
    if unchanged {
        // Identical content only skips the rewrite once it is durable: a
        // previous publish may have renamed it and failed to sync.
        if durable.lock().unwrap().contains(&key) {
            return Ok(());
        }
        root.sync_entry(MARKER).map_err(io_failure)?;
        root.sync().map_err(io_failure)?;
        durable.lock().unwrap().insert(key);
        return Ok(());
    }
    durable.lock().unwrap().remove(&key);
    marker["completedAtMs"] = now_ms().into();
    let mut bytes = serde_json::to_vec(&marker).map_err(|_| SafetyFailure::Storage)?;
    bytes.push(b'\n');
    root.publish(MARKER, &bytes, true).map_err(io_failure)?;
    durable.lock().unwrap().insert(key);
    Ok(())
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

impl DeviceGuard {
    /// Observes the lock without keeping it, for the regressions.
    #[cfg(test)]
    pub(crate) fn watch(&self) -> Weak<impl Sized + use<>> {
        Arc::downgrade(&self.0)
    }
}

struct Inner {
    status: PhysicalSafety,
    root: Option<Arc<RecordDir>>,
    reread: Reread,
}

pub(crate) struct HardwareSafety {
    channel: ReleaseChannel,
    layout: Result<Layout, SafetyFailure>,
    inner: Mutex<Inner>,
    locks: Mutex<HashMap<String, Weak<Held>>>,
    /// Root records already synced by this process.
    durable: Mutex<HashSet<String>>,
    /// The records lock of this process (A1). It holds the USB tokens whose
    /// block this process armed for an operation still in progress, and it
    /// serializes arming, lifting, importing and scanning between threads: the
    /// `flock` only excludes other processes.
    armed: Mutex<HashSet<String>>,
    /// Why connections were blocked, for the application records (REF-068).
    pub(crate) blocks: block_log::BlockLog,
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
            armed: Mutex::new(HashSet::new()),
            blocks: block_log::BlockLog::new(),
        }
    }

    pub(crate) fn status(&self) -> PhysicalSafety {
        self.inner.lock().unwrap().status
    }

    /// The preparation did not end yet. It is neither ready nor failed, so a
    /// device that was not read meanwhile has no failure to report (REF-081).
    pub(crate) fn starting(&self) -> bool {
        matches!(
            self.status(),
            PhysicalSafety::NotRequired | PhysicalSafety::Preparing
        )
    }

    /// Publishes the preparation before it runs in the background.
    pub(crate) fn begin_preparation(&self) {
        self.inner.lock().unwrap().status = PhysicalSafety::Preparing;
    }

    /// The preparation could not run: a failure to show, not an endless wait.
    pub(crate) fn abandon_preparation(&self) {
        self.inner.lock().unwrap().status = PhysicalSafety::Failed {
            reason: SafetyFailure::Storage,
        };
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

    fn apply(&self, result: Result<(RecordDir, Reread), SafetyFailure>) -> PhysicalSafety {
        let mut inner = self.inner.lock().unwrap();
        match result {
            Ok((root, reread)) => {
                inner.root = Some(Arc::new(root));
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

    fn refresh(&self) -> Result<(RecordDir, Reread), SafetyFailure> {
        let layout = self.layout.as_ref().map_err(|error| *error)?;
        let root = open_root(&layout.home, layout.uid)?;
        self.import(&root)?;
        let scope = Scope {
            boot: &layout.boot,
            boot_time_ms: layout.boot_time_ms,
        };
        let mut reread = scan(&root, &scope, &self.armed.lock().unwrap())?;
        reread.blocked = self.settled_blocks(std::mem::take(&mut reread.blocked), |armed| {
            scan(&root, &scope, armed).map(|again| again.blocked)
        })?;
        if reread.conflict {
            return Err(SafetyFailure::ImportConflict);
        }
        Ok((root, reread))
    }

    /// Leaves out the blocks that another process armed for a write in progress
    /// (REF-068). That process holds the device lock until its block is lifted or
    /// kept for good, and nothing here operates the device without the same lock and
    /// a new reread. With the lock free, a block that `relist` still finds is a
    /// quarantine.
    pub(crate) fn settled_blocks(
        &self,
        mut blocked: BTreeSet<String>,
        relist: impl Fn(&HashSet<String>) -> Result<BTreeSet<String>, SafetyFailure>,
    ) -> Result<BTreeSet<String>, SafetyFailure> {
        let layout = self.layout.as_ref().map_err(|error| *error)?;
        for token in blocked.clone() {
            let _hold = match self.hold(layout, &device_stem(layout, &token)) {
                Ok(guard) => guard,
                Err(Refusal::InUse(_)) => {
                    blocked.remove(&token);
                    continue;
                }
                Err(Refusal::Unavailable(PhysicalSafety::Failed { reason })) => {
                    return Err(reason);
                }
                Err(_) => return Err(SafetyFailure::RuntimeDirectory),
            };
            // The write may have ended between the first list and the lock.
            if !relist(&self.armed.lock().unwrap())?.contains(&token) {
                blocked.remove(&token);
            }
        }
        Ok(blocked)
    }

    /// The validated root, only while every check passed.
    pub(crate) fn root(&self) -> Option<Arc<RecordDir>> {
        let inner = self.inner.lock().unwrap();
        inner
            .status
            .permits_physical()
            .then(|| inner.root.clone())?
    }

    /// Where the root lives, for the regressions only: production code never
    /// resolves it again after `open_root`.
    #[cfg(test)]
    pub(crate) fn root_path(&self) -> PathBuf {
        let layout = self.layout.as_ref().unwrap();
        layout.home.join(".local/state/alloy-engine/hardware")
    }

    pub(crate) fn mirrors(&self) -> Vec<PathBuf> {
        self.layout
            .as_ref()
            .map_or_else(|_| Vec::new(), |layout| layout.mirrors.clone())
    }

    /// Arms the durable block of `usb_token` with `store` under the records
    /// lock. Until [`Self::settle`], a scan of this process skips it: it is the
    /// own operation in progress, not a quarantine. A failed `store` arms
    /// nothing and leaves whatever it wrote visible, so it can only block.
    pub(crate) fn arm<T>(
        &self,
        usb_token: &str,
        store: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        let mut armed = self.armed.lock().unwrap();
        let stored = store()?;
        armed.insert(usb_token.to_owned());
        Ok(stored)
    }

    /// Ends the operation armed for `usb_token`. `lift` removes its block after
    /// a clean end; without it, or if it fails, the block stays and every later
    /// scan reads it as a quarantine.
    pub(crate) fn settle(
        &self,
        usb_token: &str,
        lift: Option<&dyn Fn() -> io::Result<()>>,
    ) -> io::Result<()> {
        let mut armed = self.armed.lock().unwrap();
        armed.remove(usb_token);
        lift.map_or(Ok(()), |lift| lift())
    }

    /// Copies every legacy record still absent from the root (D6). The
    /// originals stay where they are. A block of this boot is copied only while
    /// this process holds the lock of its device and under the records lock, so
    /// it never races the thread or process that arms and lifts it (root before
    /// mirror, mirror before root). The marker names every file and the result,
    /// including a failure.
    fn import(&self, root: &RecordDir) -> Result<(), SafetyFailure> {
        let layout = self.layout.as_ref().map_err(|error| *error)?;
        let mut report = ImportReport::default();
        let result = self.import_into(layout, root, &mut report);
        let marked = write_marker(
            root,
            &layout.sources,
            self.channel,
            &report,
            result.err(),
            &self.durable,
        );
        result.and(marked)
    }

    fn import_into(
        &self,
        layout: &Layout,
        root: &RecordDir,
        report: &mut ImportReport,
    ) -> Result<(), SafetyFailure> {
        for source in &layout.sources {
            let base = match RecordDir::open(source, layout.uid) {
                Ok(base) => base,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(io_failure(error)),
            };
            for kind in Kind::ALL {
                let Some(directory) = base.child(kind.directory()).map_err(io_failure)? else {
                    continue;
                };
                let target = root.private_child(kind.directory()).map_err(io_failure)?;
                for name in directory.names().map_err(io_failure)? {
                    if name.starts_with('.') {
                        continue;
                    }
                    if !kind.valid_name(&name) {
                        return Err(SafetyFailure::UnreadableRecord);
                    }
                    let entry = |reason| Entry {
                        source: source.clone(),
                        kind: kind.directory(),
                        name: name.clone(),
                        copy: None,
                        reason,
                    };
                    let token = match (kind, name.split_once('_')) {
                        (Kind::Blocked, Some((boot, token))) if boot == layout.boot => {
                            Some(token.replace('-', ":"))
                        }
                        _ => None,
                    };
                    let _hold = match &token {
                        Some(token) => match self.hold(layout, &device_stem(layout, token)) {
                            Ok(guard) => Some(guard),
                            Err(Refusal::InUse(_)) => {
                                report.deferred.push(entry(Some("locked_elsewhere")));
                                continue;
                            }
                            Err(Refusal::Unavailable(PhysicalSafety::Failed { reason })) => {
                                return Err(reason);
                            }
                            Err(_) => return Err(SafetyFailure::RuntimeDirectory),
                        },
                        None => None,
                    };
                    // Listed, read and copied under the records lock.
                    let armed = self.armed.lock().unwrap();
                    if token.as_ref().is_some_and(|token| armed.contains(token)) {
                        report.deferred.push(entry(Some("armed_here")));
                        continue;
                    }
                    let bytes = match directory.read(&name, MAX_RECORD) {
                        // Lifted by its owner after the listing.
                        Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                        result => result.map_err(io_failure)?,
                    };
                    kind.interpret(&bytes)
                        .ok_or(SafetyFailure::UnreadableRecord)?;
                    import_record(&target, kind, entry(None), &bytes, &self.durable, report)?;
                    drop(armed);
                }
            }
        }
        Ok(())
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
    /// Blocks this process armed for an operation in progress are not read
    /// back as a quarantine (A1).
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
        let guard = self
            .hold(layout, &device_stem(layout, usb_token))
            .inspect_err(|refusal| {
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

    /// Like [`Self::acquire`], but waits for a preparation that did not end, or
    /// did not begin yet: opening the application with the device connected is not
    /// a refusal (REF-081).
    pub(crate) fn acquire_prepared(
        &self,
        usb_token: &str,
        limit: Duration,
        stopped: impl Fn() -> bool,
    ) -> Result<DeviceGuard, Refusal> {
        let started = Instant::now();
        loop {
            match self.acquire(usb_token) {
                Err(Refusal::Unavailable(
                    PhysicalSafety::NotRequired | PhysicalSafety::Preparing,
                )) if started.elapsed() < limit && !stopped() => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
    }

    fn lock(&self, layout: &Layout, stem: &str) -> Result<Held, Refusal> {
        let failed = |reason| Refusal::Unavailable(PhysicalSafety::Failed { reason });
        let directory = open_runtime(&layout.runtime, layout.uid).map_err(failed)?;
        let file = open_lock_file(&directory, stem, layout.uid).map_err(failed)?;
        let mut attempts = 0;
        loop {
            match flock(&file, FlockOperation::NonBlockingLockExclusive) {
                Ok(()) => break,
                Err(Errno::WOULDBLOCK) => {
                    let (channel, pid) = owner(&directory, stem);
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
        let written = serde_json::to_vec(&owner)
            .map_err(io::Error::from)
            .and_then(|bytes| directory.publish(&format!("{stem}.owner"), &bytes, true));
        if let Err(error) = written {
            eprintln!("Dono da trava do dispositivo não registrado: {error}");
        }
        Ok(Held { _file: file })
    }
}

/// Opens `<stem>.lock` in a validated directory. O_CREAT without O_TRUNC or
/// O_EXCL: an existing lock file keeps its inode, and it is never removed.
fn open_lock_file(directory: &RecordDir, stem: &str, uid: u32) -> Result<File, SafetyFailure> {
    let fd = openat(
        directory,
        format!("{stem}.lock"),
        OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o600),
    )
    .map_err(|_| SafetyFailure::RuntimeDirectory)?;
    let stat = fstat(&fd).map_err(|_| SafetyFailure::RuntimeDirectory)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_uid != uid {
        return Err(SafetyFailure::RuntimeDirectory);
    }
    Ok(File::from(fd))
}

/// Single instance of a release channel for this user (06.6.1):
/// `/run/user/<uid>/alloy-engine/instance-<identifier>.lock`. Like the device
/// locks, the path comes from the real UID, not from `XDG_RUNTIME_DIR` or the
/// session bus, so instances on different buses or profiles still exclude each
/// other. `Ok(None)` means another process of the channel holds it. The file
/// is kept open for the life of the process and never removed.
pub(crate) fn instance_lock(identifier: &str) -> Result<Option<File>, SafetyFailure> {
    let uid = real_uid()?;
    instance_lock_in(Path::new(&format!("/run/user/{uid}")), uid, identifier)
}

pub(crate) fn instance_lock_in(
    runtime: &Path,
    uid: u32,
    identifier: &str,
) -> Result<Option<File>, SafetyFailure> {
    let directory = open_runtime(runtime, uid)?;
    let file = open_lock_file(&directory, &format!("instance-{identifier}"), uid)?;
    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(file)),
        Err(Errno::WOULDBLOCK) => Ok(None),
        Err(_) => Err(SafetyFailure::RuntimeDirectory),
    }
}

fn device_stem(layout: &Layout, usb_token: &str) -> String {
    format!("device-{}-{}", layout.boot, usb_token.replace(':', "-"))
}

/// Channel and PID of the last lock owner, for the interface message and the
/// fork window only. Never a proof of ownership.
fn owner(directory: &RecordDir, stem: &str) -> (Option<ReleaseChannel>, Option<u32>) {
    let value = directory
        .read(&format!("{stem}.owner"), MAX_RECORD)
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
    use std::os::unix::fs::DirBuilderExt;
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
