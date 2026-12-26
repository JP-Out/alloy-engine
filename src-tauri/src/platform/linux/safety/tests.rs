use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink},
    process::{Command, Stdio},
};

const STABLE: ReleaseChannel = ReleaseChannel::Stable;
const DEV: ReleaseChannel = ReleaseChannel::Development;

struct Bench {
    dir: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn stable(&self) -> HardwareSafety {
        test_safety(self.dir.path(), STABLE, STABLE_IDENTIFIER)
    }

    fn dev(&self) -> HardwareSafety {
        test_safety(self.dir.path(), DEV, DEV_IDENTIFIER)
    }

    fn root(&self) -> PathBuf {
        self.dir
            .path()
            .join("home/.local/state/alloy-engine/hardware")
    }

    fn legacy(&self, identifier: &str) -> PathBuf {
        self.dir.path().join("data").join(identifier)
    }

    fn lock_file(&self, token: &str) -> PathBuf {
        self.dir.path().join(format!(
            "run/alloy-engine/device-{}-{}.lock",
            boot_id(),
            token.replace(':', "-")
        ))
    }
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Writes a record the way earlier versions did: a private directory and a file.
fn put(directory: &Path, kind: &str, name: &str, bytes: &[u8]) {
    let directory = directory.join(kind);
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&directory)
        .unwrap();
    fs::write(directory.join(name), bytes).unwrap();
}

fn block_name(token: &str) -> String {
    format!("{}_{}", boot_id(), token.replace(':', "-"))
}

fn save_record(state: &str, created: u64, intent: Option<&str>) -> Vec<u8> {
    let mut record = serde_json::json!({
        "version": 2,
        "operation": "save_values",
        "createdAtMs": created,
        "state": state,
    });
    if let Some(intent) = intent {
        record["intent"] = intent.into();
    }
    serde_json::to_vec(&record).unwrap()
}

const BACKUP: &[u8] = br#"{"version":1,"original":{}}"#;

fn failed(reason: SafetyFailure) -> PhysicalSafety {
    PhysicalSafety::Failed { reason }
}

#[test]
fn a_quarantine_of_one_channel_blocks_the_other() {
    let bench = Bench::new();
    let (stable, dev) = (bench.stable(), bench.dev());
    assert_eq!(stable.prepare(), PhysicalSafety::Ready);
    assert_eq!(dev.prepare(), PhysicalSafety::Ready);
    // Stored by the Stable channel in the shared root.
    put(&bench.root(), BLOCKED, &block_name("1:2:3:4"), b"");
    assert_eq!(dev.acquire("1:2:3:4").err(), Some(Refusal::Quarantined));
    assert!(dev.reread().blocked.contains("1:2:3:4"));
    assert!(dev.acquire("5:6:7:8").is_ok());
    // A quarantine of an earlier boot has no effect but is kept for audit.
    put(&bench.root(), BLOCKED, "old-boot_9-9-9-9", b"");
    assert!(stable.acquire("9:9:9:9").is_ok());
    assert!(bench.root().join(BLOCKED).join("old-boot_9-9-9-9").exists());
}

/// REF-068: the other channel lifts its block between the listing and the read.
#[test]
fn a_block_lifted_after_the_listing_is_not_a_storage_failure() {
    let bench = Bench::new();
    assert_eq!(bench.stable().prepare(), PhysicalSafety::Ready);
    let root = RecordDir::open(&bench.root(), rustix::process::getuid().as_raw()).unwrap();
    for (kind, expected) in [
        (Kind::Blocked, Ok(None)),
        (Kind::Recovery, Err(SafetyFailure::Storage)),
        (Kind::VataRecovery, Err(SafetyFailure::Storage)),
    ] {
        let directory = root.private_child(kind.directory()).unwrap();
        assert_eq!(read_listed(&directory, kind, "gone"), expected);
    }
}

#[test]
fn a_pending_save_of_one_channel_blocks_saving_in_the_other() {
    let bench = Bench::new();
    let dev = bench.dev();
    dev.prepare();
    let pending = save_record("pending", 2_000, None);
    put(&bench.root(), RECOVERY, "11111111-aaaa.json", &pending);
    // Written in an earlier boot: kept, without effect.
    put(
        &bench.root(),
        RECOVERY,
        "22222222-bbbb.json",
        &save_record("pending", 500, None),
    );
    dev.acquire("1:2:3:4").unwrap();
    assert!(dev.reread().save_blocked);
    put(
        &bench.root(),
        RECOVERY,
        "33333333-cccc.json",
        &save_record("confirmed", 3_000, Some("11111111-aaaa.json")),
    );
    dev.acquire("1:2:3:4").unwrap();
    assert!(!dev.reread().save_blocked);
}

/// Child half of the environment test: prints the layout it resolves.
fn print_layout_child() -> bool {
    if std::env::var("ALLOY_SAFETY_CHILD").as_deref() != Ok("layout") {
        return false;
    }
    let safety = HardwareSafety::new(Some(Path::new("/nonexistent/com.alloyengine.desktop")));
    let layout = safety.layout.as_ref().unwrap();
    println!(
        "ALLOY_LAYOUT={}|{}",
        layout.home.display(),
        layout.runtime.display()
    );
    true
}

fn child(test: &str, mode: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env("ALLOY_SAFETY_CHILD", mode);
    command
}

#[test]
fn home_and_xdg_variables_never_change_the_root() {
    if print_layout_child() {
        return;
    }
    let uid = rustix::process::getuid().as_raw();
    let output = child(
        "platform::linux::safety::tests::home_and_xdg_variables_never_change_the_root",
        "layout",
    )
    .env("HOME", "/nonexistent/home")
    .env("XDG_STATE_HOME", "/nonexistent/state")
    .env("XDG_DATA_HOME", "/nonexistent/data")
    .env("XDG_RUNTIME_DIR", "/nonexistent/run")
    .output()
    .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find_map(|line| line.split_once("ALLOY_LAYOUT=").map(|(_, layout)| layout))
        .unwrap_or_else(|| panic!("{stdout}{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(
        line,
        format!("{}|/run/user/{uid}", account_home(uid).unwrap().display())
    );
    assert!(!line.contains("nonexistent"));
}

#[test]
fn wrong_owner_permissions_and_links_are_refused() {
    let bench = Bench::new();
    assert_eq!(bench.stable().prepare(), PhysicalSafety::Ready);
    let private = bench.root().parent().unwrap().to_path_buf();
    // An existing permission is never corrected silently.
    set_mode(&private, 0o750);
    assert_eq!(bench.stable().prepare(), failed(SafetyFailure::Permissions));
    assert_eq!(fs::metadata(&private).unwrap().mode() & 0o777, 0o750);
    set_mode(&private, 0o700);

    let other = tempfile::tempdir().unwrap();
    fs::remove_dir_all(bench.root()).unwrap();
    symlink(other.path(), bench.root()).unwrap();
    assert_eq!(
        bench.stable().prepare(),
        failed(SafetyFailure::SymbolicLink)
    );
    assert_eq!(fs::read_dir(other.path()).unwrap().count(), 0);
    fs::remove_file(bench.root()).unwrap();

    let home = bench.dir.path().join("home");
    set_mode(&home, 0o770);
    assert_eq!(bench.stable().prepare(), failed(SafetyFailure::Permissions));
    set_mode(&home, 0o700);

    let mut foreign = bench.stable();
    foreign.layout.as_mut().unwrap().uid += 1;
    assert_eq!(foreign.prepare(), failed(SafetyFailure::Ownership));

    // A legacy directory replaced by a link is not followed either.
    let legacy = bench.legacy(STABLE_IDENTIFIER);
    fs::create_dir_all(&legacy).unwrap();
    symlink(other.path(), legacy.join(BLOCKED)).unwrap();
    assert_eq!(
        bench.stable().prepare(),
        failed(SafetyFailure::SymbolicLink)
    );
    fs::remove_file(legacy.join(BLOCKED)).unwrap();
    assert_eq!(bench.stable().prepare(), PhysicalSafety::Ready);
}

#[test]
fn storage_failures_close_physical_operations_until_an_explicit_retry() {
    let bench = Bench::new();
    let stable = bench.stable();
    stable.prepare();
    put(
        &bench.legacy(DEV_IDENTIFIER),
        BLOCKED,
        &block_name("1:2:3:4"),
        b"",
    );
    let blocked = bench.root().join(BLOCKED);
    set_mode(&blocked, 0o500);
    let refusal = stable.acquire("5:6:7:8").err().unwrap();
    assert!(matches!(
        refusal,
        Refusal::Unavailable(PhysicalSafety::Failed { .. })
    ));
    assert!(matches!(stable.status(), PhysicalSafety::Failed { .. }));
    assert!(stable.root().is_none());
    set_mode(&blocked, 0o700);
    // No automatic retry: the failure stays until an explicit action.
    assert!(stable.acquire("5:6:7:8").is_err());
    assert_eq!(stable.retry(), PhysicalSafety::Ready);
    assert!(stable.acquire("5:6:7:8").is_ok());
    assert!(blocked.join(block_name("1:2:3:4")).exists());

    // A missing runtime directory never falls back to another one.
    fs::remove_dir_all(bench.dir.path().join("run")).unwrap();
    assert_eq!(
        stable.acquire("5:6:7:8").err(),
        Some(Refusal::Unavailable(failed(
            SafetyFailure::RuntimeDirectory
        )))
    );
    assert_eq!(stable.status(), failed(SafetyFailure::RuntimeDirectory));
}

#[test]
fn a_second_instance_gets_the_device_in_use() {
    let bench = Bench::new();
    let (stable, dev) = (bench.stable(), bench.dev());
    stable.prepare();
    dev.prepare();
    let first = stable.acquire("1:2:3:4").unwrap();
    // The HID session, a PipeWire write and the meter of one process share it.
    let again = stable.acquire("1:2:3:4").unwrap();
    assert_eq!(
        dev.acquire("1:2:3:4").err(),
        Some(Refusal::InUse(Some(STABLE)))
    );
    // Another device is independent.
    assert!(dev.acquire("5:6:7:8").is_ok());
    drop(first);
    assert!(dev.acquire("1:2:3:4").is_err());
    drop(again);
    assert!(dev.acquire("1:2:3:4").is_ok());
}

/// Child half of the forced termination test: holds the lock until killed.
fn hold_lock_child() -> bool {
    if std::env::var("ALLOY_SAFETY_CHILD").as_deref() != Ok("lock") {
        return false;
    }
    let base = PathBuf::from(std::env::var_os("ALLOY_SAFETY_BASE").unwrap());
    let safety = test_safety(&base, DEV, DEV_IDENTIFIER);
    safety.prepare();
    let _guard = safety.acquire("1:2:3:4").unwrap();
    println!("ALLOY_LOCKED");
    std::io::stdout().flush().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(60));
    true
}

#[test]
fn the_lock_is_released_after_a_forced_termination() {
    if hold_lock_child() {
        return;
    }
    let bench = Bench::new();
    let mut holder = child(
        "platform::linux::safety::tests::the_lock_is_released_after_a_forced_termination",
        "lock",
    )
    .env("ALLOY_SAFETY_BASE", bench.dir.path())
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
    let stdout = BufReader::new(holder.stdout.take().unwrap());
    assert!(
        stdout
            .lines()
            .map_while(Result::ok)
            .any(|line| line.contains("ALLOY_LOCKED"))
    );
    let stable = bench.stable();
    stable.prepare();
    assert_eq!(
        stable.acquire("1:2:3:4").err(),
        Some(Refusal::InUse(Some(DEV)))
    );
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert!(stable.acquire("1:2:3:4").is_ok());
}

#[test]
fn an_import_conflict_quarantines_everything_without_overwriting() {
    let bench = Bench::new();
    let stable = bench.stable();
    stable.prepare();
    let name = "44444444-dddd.json";
    put(&bench.root(), RECOVERY, name, BACKUP);
    let other = br#"{"version":1,"original":{"other":true}}"#;
    put(&bench.legacy(DEV_IDENTIFIER), RECOVERY, name, other);
    for _ in 0..2 {
        assert_eq!(stable.prepare(), failed(SafetyFailure::ImportConflict));
    }
    assert_eq!(
        fs::read(bench.root().join(RECOVERY).join(name)).unwrap(),
        BACKUP
    );
    let copies = fs::read_dir(bench.root().join(RECOVERY))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|entry| entry.starts_with(&format!("{name}{CONFLICT}")))
        .collect::<Vec<_>>();
    assert_eq!(copies.len(), 1, "a repeated import adds no copy");
    assert_eq!(
        fs::read(bench.root().join(RECOVERY).join(&copies[0])).unwrap(),
        other
    );
    assert!(
        bench
            .legacy(DEV_IDENTIFIER)
            .join(RECOVERY)
            .join(name)
            .exists()
    );
    assert!(matches!(
        stable.acquire("1:2:3:4"),
        Err(Refusal::Unavailable(PhysicalSafety::Failed {
            reason: SafetyFailure::ImportConflict
        }))
    ));
    let marker: serde_json::Value =
        serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap();
    assert_eq!(marker["result"], "conflict");
    // Only after inspection, with the copy marked resolved, does the root
    // become usable. Every original stays (D6, A2).
    let root = bench.root().join(RECOVERY);
    fs::rename(
        root.join(&copies[0]),
        root.join(copies[0].replace(CONFLICT, RESOLVED)),
    )
    .unwrap();
    assert_eq!(stable.retry(), PhysicalSafety::Ready);
    assert!(
        bench
            .legacy(DEV_IDENTIFIER)
            .join(RECOVERY)
            .join(name)
            .exists()
    );
}

#[test]
fn no_physical_capability_is_released_before_the_import() {
    let bench = Bench::new();
    put(
        &bench.legacy(STABLE_IDENTIFIER),
        BLOCKED,
        &block_name("1:2:3:4"),
        b"",
    );
    put(
        &bench.legacy(STABLE_IDENTIFIER),
        RECOVERY,
        "55555555-eeee.json",
        BACKUP,
    );
    // A backup profile kept by D6 is one of the explicit sources.
    put(
        &bench.legacy(BACKUP_IDENTIFIER),
        RECOVERY,
        "66666666-ffff.json",
        BACKUP,
    );
    let stable = bench.stable();
    assert_eq!(
        stable.acquire("5:6:7:8").err(),
        Some(Refusal::Unavailable(PhysicalSafety::NotRequired))
    );
    assert!(!bench.root().exists());
    assert_eq!(stable.prepare(), PhysicalSafety::Ready);
    for (kind, name) in [
        (BLOCKED, block_name("1:2:3:4")),
        (RECOVERY, "55555555-eeee.json".to_owned()),
        (RECOVERY, "66666666-ffff.json".to_owned()),
    ] {
        let copy = bench.root().join(kind).join(&name);
        assert_eq!(fs::metadata(&copy).unwrap().mode() & 0o777, 0o600);
        // Copied, never moved.
        assert!(
            bench
                .legacy(STABLE_IDENTIFIER)
                .join(kind)
                .join(&name)
                .exists()
                || bench
                    .legacy(BACKUP_IDENTIFIER)
                    .join(kind)
                    .join(&name)
                    .exists()
        );
    }
    let marker: serde_json::Value =
        serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap();
    assert_eq!(marker["result"], "ok");
    assert_eq!(marker["summary"]["copied"], 3);
    assert_eq!(marker["channel"], "stable");
    assert_eq!(stable.acquire("1:2:3:4").err(), Some(Refusal::Quarantined));

    // A legacy record this version cannot interpret quarantines everything.
    put(
        &bench.legacy(STABLE_IDENTIFIER),
        RECOVERY,
        "77777777-0000.json",
        br#"{"version":9}"#,
    );
    assert_eq!(
        stable.acquire("5:6:7:8").err(),
        Some(Refusal::Unavailable(failed(
            SafetyFailure::UnreadableRecord
        )))
    );
}

#[test]
fn a_legacy_record_written_after_the_import_is_found_after_the_lock() {
    let bench = Bench::new();
    let dev = bench.dev();
    assert_eq!(dev.prepare(), PhysicalSafety::Ready);
    assert!(dev.acquire("1:2:3:4").is_ok());
    // An old Stable binary, open in parallel, stores a quarantine in its legacy folder.
    put(
        &bench.legacy(STABLE_IDENTIFIER),
        BLOCKED,
        &block_name("1:2:3:4"),
        b"",
    );
    assert_eq!(dev.acquire("1:2:3:4").err(), Some(Refusal::Quarantined));
    assert!(
        bench
            .root()
            .join(BLOCKED)
            .join(block_name("1:2:3:4"))
            .exists()
    );
    assert!(
        bench
            .legacy(STABLE_IDENTIFIER)
            .join(BLOCKED)
            .join(block_name("1:2:3:4"))
            .exists()
    );
}

#[test]
fn the_lock_file_is_never_removed_or_replaced() {
    let bench = Bench::new();
    let (stable, dev) = (bench.stable(), bench.dev());
    stable.prepare();
    dev.prepare();
    let guard = stable.acquire("1:2:3:4").unwrap();
    let inode = fs::metadata(bench.lock_file("1:2:3:4")).unwrap().ino();
    drop(guard);
    assert!(bench.lock_file("1:2:3:4").exists());
    let guard = dev.acquire("1:2:3:4").unwrap();
    assert_eq!(
        fs::metadata(bench.lock_file("1:2:3:4")).unwrap().ino(),
        inode
    );
    drop(guard);
    drop((stable, dev));
    assert_eq!(
        fs::metadata(bench.lock_file("1:2:3:4")).unwrap().ino(),
        inode
    );
    // A link planted in place of the lock file is refused, never followed.
    let target = bench.dir.path().join("elsewhere");
    fs::write(&target, b"").unwrap();
    fs::remove_file(bench.lock_file("1:2:3:4")).unwrap();
    symlink(&target, bench.lock_file("1:2:3:4")).unwrap();
    let stable = bench.stable();
    stable.prepare();
    assert_eq!(
        stable.acquire("1:2:3:4").err(),
        Some(Refusal::Unavailable(failed(
            SafetyFailure::RuntimeDirectory
        )))
    );
}

#[test]
fn layouts_of_both_channels_read_the_same_explicit_sources() {
    let bench = Bench::new();
    let home = bench.dir.path().join("home");
    let conventional = home.join(".local/share");
    let (sources, mirrors) = Layout::legacy(&bench.legacy(DEV_IDENTIFIER), &home);
    assert_eq!(
        mirrors,
        [
            bench.legacy(STABLE_IDENTIFIER),
            conventional.join(STABLE_IDENTIFIER)
        ]
    );
    let mut expected = vec![
        bench.legacy(DEV_IDENTIFIER),
        bench.legacy(STABLE_IDENTIFIER),
    ];
    expected.push(bench.legacy(BACKUP_IDENTIFIER));
    expected.extend(
        [STABLE_IDENTIFIER, DEV_IDENTIFIER, BACKUP_IDENTIFIER].map(|id| conventional.join(id)),
    );
    assert_eq!(sources, expected);
    // Without redirection both bases coincide and nothing is listed twice.
    let (sources, mirrors) = Layout::legacy(&conventional.join(STABLE_IDENTIFIER), &home);
    assert_eq!(sources.len(), 3);
    assert_eq!(mirrors, [conventional.join(STABLE_IDENTIFIER)]);
}

/// 06.6.1: the channel identities feed the safety layer, but the legacy paths
/// that old binaries read, the shared root, the lock directory and the owner
/// shown to the other channel must not move with them.
#[test]
fn channel_identities_keep_the_shared_root_legacy_paths_and_lock_owner() {
    use crate::channel::{DEVELOPMENT, STABLE as STABLE_CHANNEL};
    assert_eq!(STABLE_IDENTIFIER, "com.alloyengine.desktop");
    assert_eq!(DEV_IDENTIFIER, "com.alloyengine.desktop.dev");
    assert_eq!(BACKUP_IDENTIFIER, "com.alloyengine.desktop.pre-v0.1.0");
    let bench = Bench::new();
    let stable = test_safety(
        bench.dir.path(),
        STABLE_CHANNEL.channel,
        STABLE_CHANNEL.identifier,
    );
    let dev = test_safety(
        bench.dir.path(),
        DEVELOPMENT.channel,
        DEVELOPMENT.identifier,
    );
    assert_eq!(stable.prepare(), PhysicalSafety::Ready);
    assert_eq!(dev.prepare(), PhysicalSafety::Ready);
    let held = dev.acquire("1:2:3:4").unwrap();
    assert!(bench.lock_file("1:2:3:4").exists());
    assert_eq!(
        stable.acquire("1:2:3:4").err(),
        Some(Refusal::InUse(Some(ReleaseChannel::Development)))
    );
    drop(held);
    // A record of the Dev profile is imported into the one root both read.
    put(
        &bench.legacy(DEVELOPMENT.identifier),
        BLOCKED,
        &block_name("5:6:7:8"),
        b"",
    );
    assert_eq!(stable.acquire("5:6:7:8").err(), Some(Refusal::Quarantined));
    assert!(
        bench
            .root()
            .join(BLOCKED)
            .join(block_name("5:6:7:8"))
            .exists()
    );
    assert_eq!(dev.acquire("5:6:7:8").err(), Some(Refusal::Quarantined));
}

mod review {
    //! Reproductions of the independent review of PR #9 against 59cb30b.
    use super::*;

    /// Mechanism of finding 1: a block armed before the lock is read back by the
    /// acquisition as a quarantine of the same process. The worker now takes the
    /// lock first (`a50_read::a_native_write_takes_the_lock_before_arming_its_block`).
    #[test]
    fn finding_1_a_block_armed_before_the_lock_quarantines_its_own_process() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        put(&bench.root(), BLOCKED, &block_name("1:2:3:4"), b"");
        assert_eq!(stable.acquire("1:2:3:4").err(), Some(Refusal::Quarantined));
    }

    /// Finding 2: an import without the device lock copies back a block that
    /// the owner removed (mirror first, then root) after it was listed.
    #[test]
    fn finding_2_an_import_without_the_lock_never_resurrects_a_lifted_block() {
        let bench = Bench::new();
        let (stable, dev) = (bench.stable(), bench.dev());
        dev.prepare();
        let _owner = dev.acquire("1:2:3:4").unwrap();
        // The state the importer observed: listed in the mirror, already
        // lifted from the root by its owner.
        put(
            &bench.legacy(STABLE_IDENTIFIER),
            BLOCKED,
            &block_name("1:2:3:4"),
            b"",
        );
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        assert!(
            !bench
                .root()
                .join(BLOCKED)
                .join(block_name("1:2:3:4"))
                .exists()
        );
    }

    /// Finding 3: the conventional legacy directory is read even when the data
    /// directory of the process was redirected by XDG_DATA_HOME.
    #[test]
    fn finding_3_conventional_legacy_records_are_read_with_a_redirected_data_dir() {
        let bench = Bench::new();
        let conventional = bench
            .dir
            .path()
            .join("home/.local/share")
            .join(STABLE_IDENTIFIER);
        put(&conventional, BLOCKED, &block_name("1:2:3:4"), b"");
        let stable = bench.stable();
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        assert!(stable.reread().blocked.contains("1:2:3:4"));
    }

    /// Finding 4: an identical copy left by an earlier process, whose syncs
    /// may have failed, counts only after this process synced it (file and
    /// directory, through their descriptors) and recorded it as durable.
    #[test]
    fn finding_4_an_identical_copy_is_synced_before_it_counts() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        let name = "88888888-1111.json";
        put(&bench.legacy(STABLE_IDENTIFIER), RECOVERY, name, BACKUP);
        put(&bench.root(), RECOVERY, name, BACKUP);
        let key = format!("{RECOVERY}/{name}");
        assert!(!stable.durable.lock().unwrap().contains(&key));
        let layout = stable.layout.as_ref().unwrap();
        let root = open_root(&layout.home, layout.uid).unwrap();
        stable.import(&root).unwrap();
        assert!(stable.durable.lock().unwrap().contains(&key));
        let marker: serde_json::Value =
            serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap();
        assert_eq!(marker["summary"]["identical"], 1);
        assert_eq!(marker["files"]["identical"][0]["name"], name);
    }

    /// An identical marker left by a publish whose `fsync` failed is synced
    /// before the import counts it, and an unchanged one is not rewritten.
    #[test]
    fn an_identical_marker_is_synced_before_it_counts() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        let key = format!("{MARKER}-durable");
        let path = bench.root().join(MARKER);
        let layout = stable.layout.as_ref().unwrap();
        let root = open_root(&layout.home, layout.uid).unwrap();
        // The first import published and synced it.
        assert!(stable.durable.lock().unwrap().contains(&key));
        let bytes = fs::read(&path).unwrap();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        // As after a failed sync of a renamed marker: same bytes on disk, but
        // nothing in this process proves them durable.
        stable.durable.lock().unwrap().remove(&key);
        stable.import(&root).unwrap();
        assert!(
            stable.durable.lock().unwrap().contains(&key),
            "the identical marker was accepted without a sync"
        );
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
        // A changed marker is published again and counts only afterwards.
        put(
            &bench.legacy(STABLE_IDENTIFIER),
            RECOVERY,
            "99999999-2222.json",
            BACKUP,
        );
        stable.import(&root).unwrap();
        assert!(stable.durable.lock().unwrap().contains(&key));
        assert_ne!(fs::read(&path).unwrap(), bytes);
    }

    /// Finding 2 with an independent process holding the device lock.
    #[test]
    fn finding_2_a_block_held_by_another_process_is_deferred_until_its_lock_is_free() {
        let bench = Bench::new();
        let mut holder = child(
            "platform::linux::safety::tests::the_lock_is_released_after_a_forced_termination",
            "lock",
        )
        .env("ALLOY_SAFETY_BASE", bench.dir.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
        let stdout = BufReader::new(holder.stdout.take().unwrap());
        assert!(
            stdout
                .lines()
                .map_while(Result::ok)
                .any(|line| line.contains("ALLOY_LOCKED"))
        );
        put(
            &bench.legacy(STABLE_IDENTIFIER),
            BLOCKED,
            &block_name("1:2:3:4"),
            b"",
        );
        let stable = bench.stable();
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        let marker: serde_json::Value =
            serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap();
        assert_eq!(marker["summary"]["deferred"], 1);
        assert!(
            !bench
                .root()
                .join(BLOCKED)
                .join(block_name("1:2:3:4"))
                .exists()
        );
        holder.kill().unwrap();
        holder.wait().unwrap();
        // A leftover of an old binary is imported once the lock is free.
        assert_eq!(stable.acquire("1:2:3:4").err(), Some(Refusal::Quarantined));
        assert!(
            bench
                .root()
                .join(BLOCKED)
                .join(block_name("1:2:3:4"))
                .exists()
        );
    }
}

/// Latency probe (06.6.2 review): cost of `acquire` while the HID session
/// already holds the device, as every PipeWire write and meter start pays it
/// under the inventory mutex. Run on a real disk:
/// `ALLOY_PERF_BASE=<dir on ext4> cargo test -p alloy-engine-desktop -- --ignored perf_probe --nocapture`
#[test]
#[ignore = "medição manual de latência em disco real"]
fn perf_probe_acquire_latency() {
    let base = std::env::var_os("ALLOY_PERF_BASE").map(PathBuf::from);
    let dir = match &base {
        Some(base) => tempfile::tempdir_in(base).unwrap(),
        None => tempfile::tempdir().unwrap(),
    };
    let bench = Bench { dir };
    for index in 0..24 {
        let name = format!("{index:08}-aaaa.json");
        put(&bench.legacy(STABLE_IDENTIFIER), RECOVERY, &name, BACKUP);
        put(&bench.legacy(DEV_IDENTIFIER), RECOVERY, &name, BACKUP);
    }
    put(
        &bench.legacy(STABLE_IDENTIFIER),
        BLOCKED,
        "old-boot_9-9-9-9",
        b"",
    );
    let stable = bench.stable();
    let started = std::time::Instant::now();
    assert_eq!(stable.prepare(), PhysicalSafety::Ready);
    let prepare = started.elapsed();
    let _session = stable.acquire("1:2:3:4").unwrap();
    let mut samples = Vec::new();
    for _ in 0..50 {
        let started = std::time::Instant::now();
        drop(stable.acquire("1:2:3:4").unwrap());
        samples.push(started.elapsed());
    }
    samples.sort();
    println!(
        "ALLOY_PERF prepare={prepare:?} acquire_p50={:?} acquire_p95={:?} acquire_max={:?}",
        samples[25], samples[47], samples[49]
    );
}

mod second_review {
    //! Reproductions of the second independent review of PR #9 (d2b0345).
    use super::*;

    const TOKEN: &str = "1:2:3:4";

    fn arm(safety: &HardwareSafety, bench: &Bench) {
        let root = bench.root();
        safety
            .arm(TOKEN, || {
                put(&root, BLOCKED, &block_name(TOKEN), b"");
                put(
                    &bench.legacy(STABLE_IDENTIFIER),
                    BLOCKED,
                    &block_name(TOKEN),
                    b"",
                );
                Ok(())
            })
            .unwrap();
    }

    fn lift(bench: &Bench) -> io::Result<()> {
        fs::remove_file(
            bench
                .legacy(STABLE_IDENTIFIER)
                .join(BLOCKED)
                .join(block_name(TOKEN)),
        )?;
        fs::remove_file(bench.root().join(BLOCKED).join(block_name(TOKEN)))
    }

    /// A1: an EQ operation of this process armed its block. A PipeWire write
    /// or the meter of the same process reuses the lock: the own block is not
    /// a quarantine, and after the clean end nothing stays retired.
    #[test]
    fn a1_an_armed_block_of_this_process_is_not_read_as_a_quarantine() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        let session = stable.acquire(TOKEN).unwrap();
        arm(&stable, &bench);
        let concurrent = stable.acquire(TOKEN);
        assert!(concurrent.is_ok(), "{:?}", concurrent.err());
        assert!(stable.reread().blocked.is_empty());
        stable.settle(TOKEN, Some(&|| lift(&bench))).unwrap();
        drop(concurrent);
        assert!(stable.acquire(TOKEN).is_ok());
        assert!(stable.reread().blocked.is_empty());
        drop(session);
        // The other channel finds no leftover either.
        assert!(bench.dev().prepare() == PhysicalSafety::Ready);
    }

    /// A1: an operation that ends inconclusively keeps its block. From then on
    /// every acquisition of this process reads it as a quarantine.
    #[test]
    fn a1_a_kept_block_quarantines_once_its_operation_settles() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        let _session = stable.acquire(TOKEN).unwrap();
        arm(&stable, &bench);
        assert!(stable.acquire(TOKEN).is_ok());
        stable.settle(TOKEN, None).unwrap();
        assert_eq!(stable.acquire(TOKEN).err(), Some(Refusal::Quarantined));
        assert!(stable.reread().blocked.contains(TOKEN));
    }

    /// A1 (import variant): an import of another thread that listed the mirror
    /// before the block was lifted never copies it back into the root.
    #[test]
    fn a1_a_concurrent_import_never_resurrects_a_block_lifted_by_this_process() {
        use std::sync::{Barrier, mpsc};
        let bench = Bench::new();
        let stable = Arc::new(bench.stable());
        stable.prepare();
        let _session = stable.acquire(TOKEN).unwrap();
        arm(&stable, &bench);
        // While armed, the import skips the own block and names it.
        assert!(stable.acquire(TOKEN).is_ok());
        let marker: serde_json::Value =
            serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap();
        assert_eq!(marker["files"]["deferred"][0]["reason"], "armed_here");
        assert_eq!(marker["result"], "deferred");
        // Lifting holds the records lock: an import started meanwhile waits
        // and then finds neither copy.
        let barrier = Arc::new(Barrier::new(2));
        let (done, finished) = mpsc::channel();
        let importer = {
            let (stable, barrier) = (stable.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                let result = stable.acquire(TOKEN).map(drop);
                done.send(()).unwrap();
                result
            })
        };
        stable
            .settle(
                TOKEN,
                Some(&|| {
                    barrier.wait();
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    assert!(finished.try_recv().is_err(), "a importação não esperou");
                    lift(&bench)
                }),
            )
            .unwrap();
        assert_eq!(importer.join().unwrap(), Ok(()));
        assert!(!bench.root().join(BLOCKED).join(block_name(TOKEN)).exists());
        assert!(stable.reread().blocked.is_empty());
    }

    /// A1 under load: arming, lifting and acquiring from several threads never
    /// quarantine a connection whose every operation ended cleanly.
    #[test]
    fn a1_concurrent_clean_operations_never_quarantine_their_own_connection() {
        let bench = Arc::new(Bench::new());
        let stable = Arc::new(bench.stable());
        stable.prepare();
        let _session = stable.acquire(TOKEN).unwrap();
        let writers = (0..3)
            .map(|_| {
                let stable = stable.clone();
                std::thread::spawn(move || {
                    (0..40).filter(|_| stable.acquire(TOKEN).is_err()).count()
                })
            })
            .collect::<Vec<_>>();
        for _ in 0..40 {
            arm(&stable, &bench);
            stable.settle(TOKEN, Some(&|| lift(&bench))).unwrap();
        }
        let refused: usize = writers.into_iter().map(|w| w.join().unwrap()).sum();
        assert_eq!(refused, 0);
        assert!(stable.acquire(TOKEN).is_ok());
        assert!(!bench.root().join(BLOCKED).join(block_name(TOKEN)).exists());
    }

    /// A2: the documented procedure releases a conflict without removing any
    /// original: the inspected copy is renamed `.resolved-`, and a repeated
    /// import neither adds a copy nor reports a conflict again.
    #[test]
    fn a2_a_resolved_conflict_releases_the_root_and_keeps_every_record() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        let name = "44444444-dddd.json";
        put(&bench.root(), RECOVERY, name, BACKUP);
        let other = br#"{"version":1,"original":{"other":true}}"#;
        put(&bench.legacy(DEV_IDENTIFIER), RECOVERY, name, other);
        assert_eq!(stable.prepare(), failed(SafetyFailure::ImportConflict));
        let directory = bench.root().join(RECOVERY);
        let copy = fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .find(|entry| entry.contains(CONFLICT))
            .unwrap();
        // Removing the copy alone is not enough: the next import recreates it.
        fs::remove_file(directory.join(&copy)).unwrap();
        assert_eq!(stable.retry(), failed(SafetyFailure::ImportConflict));
        let copy = fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .find(|entry| entry.contains(CONFLICT))
            .unwrap();
        let resolved = copy.replace(CONFLICT, RESOLVED);
        fs::rename(directory.join(&copy), directory.join(&resolved)).unwrap();
        assert_eq!(stable.retry(), PhysicalSafety::Ready);
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        assert_eq!(fs::read(directory.join(name)).unwrap(), BACKUP);
        assert_eq!(fs::read(directory.join(&resolved)).unwrap(), other);
        assert_eq!(
            fs::read(bench.legacy(DEV_IDENTIFIER).join(RECOVERY).join(name)).unwrap(),
            other
        );
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
        let marker: serde_json::Value =
            serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap();
        assert_eq!(marker["result"], "ok");
        assert_eq!(marker["files"]["resolved"][0]["copy"], resolved.as_str());
        // A resolved copy is still a record: a pending save in it still blocks.
        put(&bench.root(), RECOVERY, "55555555-eeee.json", BACKUP);
        put(
            &bench.legacy(DEV_IDENTIFIER),
            RECOVERY,
            "55555555-eeee.json",
            &save_record("pending", 2_000, None),
        );
        assert_eq!(stable.prepare(), failed(SafetyFailure::ImportConflict));
        let copy = fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .find(|entry| entry.contains(CONFLICT))
            .unwrap();
        fs::rename(
            directory.join(&copy),
            directory.join(copy.replace(CONFLICT, RESOLVED)),
        )
        .unwrap();
        assert_eq!(stable.retry(), PhysicalSafety::Ready);
        assert!(stable.reread().save_blocked);
    }

    /// Marker: every legacy file is named with its outcome, a failure is
    /// recorded as `failed`, and an unchanged import rewrites nothing.
    #[test]
    fn the_marker_names_files_and_outcomes_and_is_rewritten_only_on_change() {
        let bench = Bench::new();
        put(
            &bench.legacy(STABLE_IDENTIFIER),
            RECOVERY,
            "66666666-ffff.json",
            BACKUP,
        );
        put(
            &bench.legacy(DEV_IDENTIFIER),
            RECOVERY,
            "66666666-ffff.json",
            BACKUP,
        );
        let stable = bench.stable();
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        let read = || -> serde_json::Value {
            serde_json::from_slice(&fs::read(bench.root().join(MARKER)).unwrap()).unwrap()
        };
        let marker = read();
        assert_eq!(marker["version"], 2);
        assert_eq!(marker["result"], "ok");
        assert_eq!(marker["files"]["copied"].as_array().unwrap().len(), 1);
        assert_eq!(marker["files"]["identical"].as_array().unwrap().len(), 1);
        let source = marker["files"]["copied"][0]["source"].as_str().unwrap();
        assert!(source.ends_with(STABLE_IDENTIFIER));
        // The second import only finds identical copies; nothing else changes.
        stable.prepare();
        let second = read();
        let modified = fs::metadata(bench.root().join(MARKER))
            .unwrap()
            .modified()
            .unwrap();
        stable.prepare();
        assert_eq!(read(), second);
        assert_eq!(
            fs::metadata(bench.root().join(MARKER))
                .unwrap()
                .modified()
                .unwrap(),
            modified
        );
        // An unreadable legacy record: the import fails and the marker says so.
        put(
            &bench.legacy(DEV_IDENTIFIER),
            RECOVERY,
            "77777777-0000.json",
            b"{",
        );
        assert_eq!(stable.prepare(), failed(SafetyFailure::UnreadableRecord));
        let failure = read();
        assert_eq!(failure["result"], "failed");
        assert_eq!(failure["failure"], "unreadable_record");
    }
}
