use super::*;
use std::{
    io::{BufRead, BufReader},
    os::unix::fs::{PermissionsExt, symlink},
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
    assert_eq!(stable.root(), None);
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
    // Only after inspection and removal of the copy does the root become usable.
    fs::remove_file(bench.root().join(RECOVERY).join(&copies[0])).unwrap();
    fs::remove_file(bench.legacy(DEV_IDENTIFIER).join(RECOVERY).join(name)).unwrap();
    assert_eq!(stable.retry(), PhysicalSafety::Ready);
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

    /// Finding 4: an identical copy left by a failed directory fsync is
    /// accepted without syncing it again.
    #[test]
    fn finding_4_an_identical_copy_is_synced_before_it_counts() {
        let bench = Bench::new();
        let stable = bench.stable();
        stable.prepare();
        put(
            &bench.legacy(STABLE_IDENTIFIER),
            RECOVERY,
            "88888888-1111.json",
            BACKUP,
        );
        let target = bench.root().join(RECOVERY);
        // Without read access the directory cannot be opened for its fsync.
        set_mode(&target, 0o300);
        let first = stable.import(&bench.root());
        assert!(first.is_err());
        assert!(target.join("88888888-1111.json").exists());
        let second = stable.import(&bench.root());
        set_mode(&target, 0o700);
        assert!(second.is_err(), "the identical copy was never synced");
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
