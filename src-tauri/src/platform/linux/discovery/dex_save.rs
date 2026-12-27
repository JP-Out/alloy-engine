//! The durable transaction around one save in the memory of the Logitech DEX.
//!
//! The backup and the block of the USB connection are on disk before the first
//! byte of the write. The block is lifted only when the outcome is known and
//! recorded: a save cut by the end of the process, or not confirmed, leaves the
//! connection closed until the cable or the receiver is plugged in again.

use std::{
    fmt::Write as _,
    io,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use alloy_core::dex::{
    DexLink, DexSave,
    hidpp::{Backup, Drafts, Failure, Reply, ReportIo, Request, Saved, save_mouse},
};
use sha2::{Digest, Sha256};

use super::a50_backup::{block_usb, unblock_usb};
use crate::platform::linux::safety::{
    DEX_RECOVERY, HardwareSafety, RecordDir, boot_id, process_channel,
};

/// Saves what is pending, with `io` open and its device locked. An error means
/// that nothing of the memory was asked to change.
pub(super) fn save(
    io: impl ReportIo,
    link: DexLink,
    drafts: &mut Drafts,
    safety: &HardwareSafety,
    usb_token: &str,
) -> Result<Saved, Failure> {
    transact(io, link, safety, usb_token, |io| {
        save_mouse(io, link, drafts)
    })
}

fn transact<T: ReportIo>(
    io: T,
    link: DexLink,
    safety: &HardwareSafety,
    usb_token: &str,
    write: impl FnOnce(&mut Recorded<'_, T>) -> Result<Saved, Failure>,
) -> Result<Saved, Failure> {
    let mut recorded = Recorded {
        io,
        link,
        safety,
        usb_token,
        pending: None,
    };
    let saved = write(&mut recorded);
    let Some(pending) = recorded.pending else {
        return saved;
    };
    let state = match &saved {
        Ok(saved) if saved.save == DexSave::Idle => "confirmed",
        Ok(saved) if saved.save == DexSave::Failed => "refused",
        Err(_) => "refused",
        Ok(_) => "unconfirmed",
    };
    if close(safety, usb_token, &pending, state) {
        return saved;
    }
    // The connection stays closed, so nothing else is sent to this mouse.
    Ok(Saved {
        save: DexSave::Unconfirmed,
        settings: None,
    })
}

/// Records the outcome and lifts the block when it is known. Whether the
/// connection is free.
fn close(safety: &HardwareSafety, usb_token: &str, pending: &str, state: &str) -> bool {
    let root = safety.root();
    let recorded = root.as_ref().is_some_and(|root| {
        let outcome = serde_json::json!({ "state": state, "resolves": pending });
        write_record(root, outcome)
            .inspect_err(|error| eprintln!("Desfecho da gravação do DEX não registrado: {error}"))
            .is_ok()
    });
    let lift = root
        .filter(|_| recorded && state != "unconfirmed")
        .map(|root| move || unblock_usb(&root, usb_token));
    let lifted = safety
        .settle(
            usb_token,
            lift.as_ref()
                .map(|lift| lift as &dyn Fn() -> io::Result<()>),
        )
        .inspect_err(|error| eprintln!("Bloqueio do DEX não removido: {error}"));
    lift.is_some() && lifted.is_ok()
}

struct Recorded<'a, T> {
    io: T,
    link: DexLink,
    safety: &'a HardwareSafety,
    usb_token: &'a str,
    /// The record of the write in progress.
    pending: Option<String>,
}

impl<T: ReportIo> ReportIo for Recorded<'_, T> {
    fn exchange(&mut self, request: &Request) -> Result<Reply, Failure> {
        // The core asks for the backup first. This does not depend on it.
        if request.writes_memory() && self.pending.is_none() {
            return Err(Failure::Io);
        }
        self.io.exchange(request)
    }

    fn pause(&mut self, time: Duration) {
        self.io.pause(time);
    }

    fn note(&mut self, answers: String) {
        self.io.note(answers);
    }

    fn keep_backup(&mut self, backup: &Backup) -> Result<(), Failure> {
        let root = self.safety.root().ok_or(Failure::Busy)?;
        let kept = self.safety.arm(self.usb_token, || {
            let name = write_record(&root, pending_record(backup, self.link, self.usb_token))?;
            block_usb(&root, self.usb_token)?;
            Ok(name)
        });
        match kept {
            Ok(name) => {
                self.pending = Some(name);
                Ok(())
            }
            Err(error) => {
                eprintln!("Backup do mouse DEX não guardado: {error}");
                // A block already on disk stays: it can only refuse.
                let _ = self.safety.settle(self.usb_token, None);
                Err(Failure::Io)
            }
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// What will be written and what it replaces, for a restoration by hand. The
/// unit is recorded only by the hash of its identity.
fn pending_record(backup: &Backup, link: DexLink, usb_token: &str) -> serde_json::Value {
    serde_json::json!({
        "state": "pending",
        "unitSha256": hex(&Sha256::digest(backup.unit)),
        "link": link,
        "usbToken": usb_token,
        "sector": 1,
        "before": hex(&backup.before),
        "after": hex(&backup.after),
    })
}

/// Publishes a new synced record, never over an earlier one.
fn write_record(root: &RecordDir, mut value: serde_json::Value) -> io::Result<String> {
    let created = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    if let Some(fields) = value.as_object_mut() {
        fields.insert("version".into(), 1.into());
        fields.insert("operation".into(), "dex_profile".into());
        fields.insert("channel".into(), process_channel().into());
        fields.insert("appVersion".into(), env!("CARGO_PKG_VERSION").into());
        fields.insert("boot".into(), boot_id().into());
        fields.insert("createdAtMs".into(), (created.as_millis() as u64).into());
    }
    let mut bytes = serde_json::to_vec(&value)?;
    bytes.push(b'\n');
    let name = format!("{}.json", uuid::Uuid::new_v4());
    if !root
        .private_child(DEX_RECOVERY)?
        .publish(&name, &bytes, false)?
    {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::linux::safety::{Refusal, STABLE_IDENTIFIER, test_safety};
    use alloy_core::safety::{PhysicalSafety, ReleaseChannel};
    use std::{fs, os::unix::fs::PermissionsExt, path::Path};

    const TOKEN: &str = "3:5:21:4242";
    const BACKUP: Backup = Backup {
        unit: [7; 16],
        before: [1; 255],
        after: [2; 255],
    };

    /// The mouse is played by each test.
    struct Silent;
    impl ReportIo for Silent {
        fn exchange(&mut self, _: &Request) -> Result<Reply, Failure> {
            panic!("nenhum pedido neste teste");
        }

        fn pause(&mut self, _: Duration) {}
    }

    fn ready(base: &Path) -> HardwareSafety {
        let safety = test_safety(base, ReleaseChannel::Stable, STABLE_IDENTIFIER);
        assert_eq!(safety.prepare(), PhysicalSafety::Ready);
        safety
    }

    fn ended(save: DexSave) -> Result<Saved, Failure> {
        Ok(Saved {
            save,
            settings: None,
        })
    }

    fn records(safety: &HardwareSafety) -> Vec<serde_json::Value> {
        let Some(directory) = safety.root().unwrap().child(DEX_RECOVERY).unwrap() else {
            return Vec::new();
        };
        let mut records: Vec<serde_json::Value> = directory
            .names()
            .unwrap()
            .iter()
            .map(|name| serde_json::from_slice(&directory.read(name, 1 << 16).unwrap()).unwrap())
            .collect();
        records.sort_by_key(|record| record["state"] != "pending");
        records
    }

    #[test]
    fn the_backup_and_the_block_exist_before_the_write_and_only_a_known_end_lifts_it() {
        for (end, state, free) in [
            (DexSave::Idle, "confirmed", true),
            (DexSave::Failed, "refused", true),
            (DexSave::Unconfirmed, "unconfirmed", false),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let safety = ready(dir.path());
            let mut guard = Some(safety.acquire(TOKEN).unwrap());
            let saved = transact(Silent, DexLink::Cable, &safety, TOKEN, |io| {
                io.keep_backup(&BACKUP)?;
                let kept = records(&safety);
                assert_eq!(kept.len(), 1);
                assert_eq!(kept[0]["before"], "01".repeat(255));
                assert_eq!(kept[0]["after"], "02".repeat(255));
                assert!(kept[0].get("unit").is_none(), "só o hash da identidade");
                // Another process finds the mouse in use, not blocked for good.
                let other = ready(dir.path());
                assert!(!other.reread().blocked.contains(TOKEN));
                assert!(matches!(other.acquire(TOKEN), Err(Refusal::InUse(_))));
                // A crash frees the lock, and then the block counts.
                drop(guard.take());
                assert!(ready(dir.path()).reread().blocked.contains(TOKEN));
                assert!(matches!(other.acquire(TOKEN), Err(Refusal::Quarantined)));
                ended(end)
            });
            assert_eq!(saved, ended(end));
            let kept = records(&safety);
            assert_eq!(kept.len(), 2);
            assert_eq!(kept[1]["state"], state);
            let refused = matches!(safety.acquire(TOKEN), Err(Refusal::Quarantined));
            assert_eq!(refused, !free, "{state}");
            // Plugged in again, it is another connection.
            assert!(safety.acquire("3:6:21:4243").is_ok());
        }
    }

    #[test]
    fn a_save_that_stops_before_the_backup_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let safety = ready(dir.path());
        let saved = transact(Silent, DexLink::Cable, &safety, TOKEN, |_| {
            Err(Failure::LowBattery)
        });
        assert_eq!(saved, Err(Failure::LowBattery));
        assert!(records(&safety).is_empty() && safety.acquire(TOKEN).is_ok());
    }

    #[test]
    fn without_a_place_for_the_backup_or_the_outcome_nothing_goes_on() {
        if rustix::process::geteuid().as_raw() == 0 {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let safety = ready(dir.path());
        let directory = safety.root_path().join(DEX_RECOVERY);
        let close = |mode| fs::set_permissions(&directory, fs::Permissions::from_mode(mode));
        transact(Silent, DexLink::Cable, &safety, TOKEN, |io| {
            io.keep_backup(&BACKUP)?;
            ended(DexSave::Idle)
        })
        .unwrap();
        close(0o500).unwrap();
        let saved = transact(Silent, DexLink::Cable, &safety, TOKEN, |io| {
            assert_eq!(io.keep_backup(&BACKUP), Err(Failure::Io));
            ended(DexSave::Failed)
        });
        assert_eq!(saved, ended(DexSave::Failed));
        assert!(safety.acquire(TOKEN).is_ok(), "nada foi escrito");
        close(0o700).unwrap();
        // The write ended well, but nothing on disk says so.
        let saved = transact(Silent, DexLink::Cable, &safety, TOKEN, |io| {
            io.keep_backup(&BACKUP)?;
            close(0o500).unwrap();
            ended(DexSave::Idle)
        });
        close(0o700).unwrap();
        assert_eq!(saved, ended(DexSave::Unconfirmed));
        assert!(matches!(safety.acquire(TOKEN), Err(Refusal::Quarantined)));
    }
}
