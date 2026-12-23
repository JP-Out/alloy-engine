//! Private, immutable EQ recovery records. Reading a record confers no hardware authority.

use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};

use alloy_core::astro::{
    equalizer::{memory::EqMemory, save_preflight::KnownNativeBanks},
    protocol::Bank,
    transport::{Context, NativeState},
};
use serde::Serialize;

use crate::platform::linux::safety::{BLOCKED, RECOVERY, RecordDir, boot_id};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot<'a> {
    values: &'a EqMemory,
    opaque_names: [[Option<&'a [u8]>; 2]; 3],
}

impl<'a> From<&'a EqMemory> for Snapshot<'a> {
    fn from(values: &'a EqMemory) -> Self {
        Self {
            values,
            opaque_names: std::array::from_fn(|index| {
                let slot = &values.slots[index];
                [Bank::Active, Bank::Saved].map(|bank| slot.unverified_name_payload(bank))
            }),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record<'a> {
    version: u8,
    created_at_ms: u64,
    device: &'a alloy_core::DeviceId,
    usb_generation: u32,
    hid_generation: u32,
    revision: u32,
    original: Snapshot<'a>,
    before_write: Snapshot<'a>,
    known_native: &'a [NativeState; 3],
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(super) fn save(
    data_dir: &RecordDir,
    context: &Context,
    revision: u32,
    original: &EqMemory,
    before_write: &EqMemory,
    known_native: &[NativeState; 3],
) -> io::Result<()> {
    write(
        data_dir,
        &Record {
            version: 1,
            created_at_ms: now_ms(),
            device: &context.device,
            usb_generation: context.usb_generation,
            hid_generation: context.hid_generation,
            revision,
            original: original.into(),
            before_write: before_write.into(),
            known_native,
        },
    )
    .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Observation<'a> {
    eq: Snapshot<'a>,
    native: &'a KnownNativeBanks,
}

#[derive(Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state"
)]
enum SaveState<'a> {
    /// Written and synced before SAVE_VALUES leaves the process.
    Pending {
        before: Observation<'a>,
        expected_after: Snapshot<'a>,
    },
    Confirmed {
        intent: &'a str,
        observed: Observation<'a>,
    },
    /// SAVE_VALUES never left the process. The pending record is closed.
    #[serde(rename = "aborted_before_send")]
    AbortedBeforeSend {
        intent: &'a str,
        cause: &'a str,
        observed: Option<Observation<'a>>,
    },
    /// The device may or may not have persisted the configuration.
    Indeterminate {
        intent: &'a str,
        cause: &'a str,
        observed: Option<Observation<'a>>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveRecord<'a> {
    version: u8,
    operation: &'static str,
    created_at_ms: u64,
    device: &'a alloy_core::DeviceId,
    usb_generation: u32,
    hid_generation: u32,
    revision: u32,
    /// Absent when only the headset settings were saved (REF-058).
    slot: Option<u8>,
    firmware: [(u32, u8); 2],
    #[serde(flatten)]
    state: SaveState<'a>,
}

pub(super) struct SaveIntent<'a> {
    pub context: &'a Context,
    pub revision: u32,
    pub slot: Option<u8>,
    pub firmware: [(u32, u8); 2],
}

pub(super) enum SaveOutcome<'a> {
    Confirmed(&'a EqMemory, &'a KnownNativeBanks),
    Indeterminate(&'a str, Option<(&'a EqMemory, &'a KnownNativeBanks)>),
    Aborted(&'a str, Option<(&'a EqMemory, &'a KnownNativeBanks)>),
}

impl SaveIntent<'_> {
    fn record<'a>(&'a self, state: SaveState<'a>) -> SaveRecord<'a> {
        SaveRecord {
            version: 2,
            operation: "save_values",
            created_at_ms: now_ms(),
            device: &self.context.device,
            usb_generation: self.context.usb_generation,
            hid_generation: self.context.hid_generation,
            revision: self.revision,
            slot: self.slot,
            firmware: self.firmware,
            state,
        }
    }

    /// Returns the record name that later outcome records refer to.
    pub(super) fn pending(
        &self,
        data_dir: &RecordDir,
        before: (&EqMemory, &KnownNativeBanks),
        expected_after: &EqMemory,
    ) -> io::Result<String> {
        write(
            data_dir,
            &self.record(SaveState::Pending {
                before: Observation {
                    eq: before.0.into(),
                    native: before.1,
                },
                expected_after: expected_after.into(),
            }),
        )
    }

    pub(super) fn outcome(
        &self,
        data_dir: &RecordDir,
        intent: &str,
        outcome: SaveOutcome<'_>,
    ) -> io::Result<String> {
        fn observation<'a>((eq, native): (&'a EqMemory, &'a KnownNativeBanks)) -> Observation<'a> {
            Observation {
                eq: eq.into(),
                native,
            }
        }
        write(
            data_dir,
            &self.record(match outcome {
                SaveOutcome::Confirmed(eq, native) => SaveState::Confirmed {
                    intent,
                    observed: observation((eq, native)),
                },
                SaveOutcome::Indeterminate(cause, observed) => SaveState::Indeterminate {
                    intent,
                    cause,
                    observed: observed.map(observation),
                },
                SaveOutcome::Aborted(cause, observed) => SaveState::AbortedBeforeSend {
                    intent,
                    cause,
                    observed: observed.map(observation),
                },
            }),
        )
    }
}

fn blocked_name(boot: &str, usb_token: &str) -> Option<String> {
    usb_token
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b':')
        .then(|| format!("{boot}_{}", usb_token.replace(':', "-")))
}

/// Keep a quarantined or interrupted USB connection blocked across app restarts.
/// Only a physical reconnection, which yields a new token, lifts it.
pub(super) fn block_usb(data_dir: &RecordDir, usb_token: &str) -> io::Result<()> {
    block_usb_in(data_dir, &boot_id(), usb_token)
}

fn block_usb_in(data_dir: &RecordDir, boot: &str, usb_token: &str) -> io::Result<()> {
    let name = blocked_name(boot, usb_token).ok_or(io::ErrorKind::InvalidInput)?;
    // An earlier attempt may have created the file and then failed to sync it
    // or its directory: an existing entry is only durable after both syncs.
    data_dir.private_child(BLOCKED)?.create_empty(&name)
}

/// Lifts a block armed before a physical write that ended cleanly. A failure
/// leaves the connection blocked after a restart, never released.
pub(super) fn unblock_usb(data_dir: &RecordDir, usb_token: &str) -> io::Result<()> {
    unblock_usb_in(data_dir, &boot_id(), usb_token)
}

fn unblock_usb_in(data_dir: &RecordDir, boot: &str, usb_token: &str) -> io::Result<()> {
    let name = blocked_name(boot, usb_token).ok_or(io::ErrorKind::InvalidInput)?;
    let directory = data_dir.child(BLOCKED)?.ok_or(io::ErrorKind::NotFound)?;
    directory.remove(&name)?;
    directory.sync()
}

/// Lifts the mirrored copy in a legacy directory. An absent copy is not an error.
pub(super) fn unblock_mirror(data_dir: &RecordDir, usb_token: &str) -> io::Result<()> {
    match unblock_usb(data_dir, usb_token) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// USB tokens blocked during this boot. Unreadable state blocks nothing new by
/// itself, so the caller reports the error.
pub(super) fn blocked_usb(data_dir: &RecordDir) -> io::Result<std::collections::BTreeSet<String>> {
    blocked_usb_in(data_dir, &boot_id())
}

fn blocked_usb_in(
    data_dir: &RecordDir,
    boot: &str,
) -> io::Result<std::collections::BTreeSet<String>> {
    let Some(directory) = data_dir.child(BLOCKED)? else {
        return Ok(Default::default());
    };
    let prefix = format!("{boot}_");
    Ok(directory
        .names()?
        .iter()
        .filter_map(|name| name.strip_prefix(&prefix))
        .map(|token| token.replace('-', ":"))
        .collect())
}

/// Publish one new synced record without replacing any earlier one. Additive
/// audit fields name the channel, the version and the boot that wrote it.
fn write(data_dir: &RecordDir, record: &impl Serialize) -> io::Result<String> {
    let directory = data_dir.private_child(RECOVERY)?;
    let mut value = serde_json::to_value(record)?;
    if let Some(fields) = value.as_object_mut() {
        fields.insert(
            "channel".into(),
            crate::platform::linux::safety::process_channel().into(),
        );
        fields.insert("appVersion".into(), env!("CARGO_PKG_VERSION").into());
        fields.insert("boot".into(), boot_id().into());
    }
    let mut bytes = serde_json::to_vec(&value)?;
    bytes.push(b'\n');
    let name = format!("{}.json", uuid::Uuid::new_v4());
    if !directory.publish(&name, &bytes, false)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(name)
}

/// A fixed directory of records for the regressions.
#[cfg(test)]
pub(super) fn test_dir(path: &std::path::Path) -> RecordDir {
    RecordDir::create(path, rustix::process::geteuid().as_raw()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::{
        DeviceId,
        astro::{
            HeadsetState, NativeNoiseGate, NativePercent, NoiseGate,
            equalizer::memory::{EqReply, EqReport, demo_memory, read_memory},
            protocol::{Reply, Request},
        },
    };
    use std::{
        fs::{self, File},
        os::unix::fs::PermissionsExt,
    };

    fn fixture() -> (EqMemory, Context, [NativeState; 3]) {
        let demo = demo_memory();
        let mut payload = [0; 50];
        payload[..3].copy_from_slice(&[b'A', 0, 0xab]);
        let memory = read_memory(&mut |request| {
            if request == Request::Status {
                return Ok(Reply::Status(HeadsetState::On));
            }
            let Request::Equalizer(report) = request else {
                unreachable!();
            };
            let values = |slot: u8| &demo.slots[usize::from(slot - 1)].active;
            let reply = match report {
                EqReport::ActiveSlot => EqReply::Slot(demo.active_slot),
                EqReport::Name(1, _) => {
                    let mut text = [0; 11];
                    text[0] = b'A';
                    EqReply::Name {
                        text,
                        unverified_payload: Some(payload),
                    }
                }
                EqReport::Name(_, _) => EqReply::Name {
                    text: [0; 11],
                    unverified_payload: None,
                },
                EqReport::Gains(slot) => {
                    let gains = values(slot).bands.as_array().map(|band| band.gain_db);
                    EqReply::Gains(gains, gains)
                }
                EqReport::Band(slot, band) => {
                    let band = values(slot).bands.as_array()[usize::from(band - 1)];
                    EqReply::Band {
                        widths: [band.bandwidth_raw; 2],
                        frequencies: [band.frequency_hz; 2],
                    }
                }
                _ => unreachable!(),
            };
            Ok(Reply::Equalizer(reply))
        })
        .unwrap();
        let context = Context {
            device: DeviceId::from_verified_key("fixture").unwrap(),
            usb_generation: 3,
            hid_generation: 4,
        };
        let native = [
            NativeState::Sidetone(NativePercent {
                active: 1,
                saved: 0,
            }),
            NativeState::NoiseGate(NativeNoiseGate {
                active: NoiseGate::Home,
                saved: NoiseGate::Home,
            }),
            NativeState::Alerts(NativePercent {
                active: 35,
                saved: 35,
            }),
        ];
        (memory, context, native)
    }

    #[test]
    fn durable_records_keep_both_opaque_banks_and_never_replace_the_original() {
        let directory = tempfile::tempdir().unwrap();
        let (original, context, native) = fixture();
        let mut observed = original.clone();
        observed.active_slot = 3;
        save(
            &test_dir(directory.path()),
            &context,
            1,
            &original,
            &original,
            &native,
        )
        .unwrap();
        save(
            &test_dir(directory.path()),
            &context,
            2,
            &original,
            &observed,
            &native,
        )
        .unwrap();
        drop((original, observed, context, native));

        let path = directory.path().join("astro-eq-recovery");
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        let mut records = fs::read_dir(path)
            .unwrap()
            .map(|entry| {
                let record = entry.unwrap();
                assert_eq!(
                    record.metadata().unwrap().permissions().mode() & 0o777,
                    0o600
                );
                serde_json::from_reader::<_, serde_json::Value>(File::open(record.path()).unwrap())
                    .unwrap()
            })
            .collect::<Vec<_>>();
        records.sort_by_key(|record| record["revision"].as_u64());
        assert_eq!(records.len(), 2);
        assert_eq!(records[1]["version"], 1);
        assert_eq!(records[0]["original"], records[1]["original"]);
        assert_eq!(records[1]["original"]["values"]["activeSlot"], 2);
        assert_eq!(records[1]["beforeWrite"]["values"]["activeSlot"], 3);
        assert_eq!(records[1]["knownNative"][0]["sidetone"]["saved"], 0);
        for bank in 0..2 {
            let opaque = records[1]["original"]["opaqueNames"][0][bank]
                .as_array()
                .unwrap();
            assert_eq!(opaque.len(), 50);
            assert_eq!(opaque[2], 0xab);
        }
    }

    #[test]
    fn refuses_unsafe_recovery_directories() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let (memory, context, native) = fixture();
        symlink(other.path(), directory.path().join("astro-eq-recovery")).unwrap();
        // The link is never followed (ELOOP from O_NOFOLLOW).
        assert!(
            save(
                &test_dir(directory.path()),
                &context,
                1,
                &memory,
                &memory,
                &native
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(other.path()).unwrap().count(), 0);
    }

    #[test]
    fn blocked_connections_survive_a_restart_only_for_the_same_boot() {
        let dir = tempfile::tempdir().unwrap();
        block_usb_in(&test_dir(dir.path()), "boot-a", "1:7:22:3301").unwrap();
        // Repeating the block is harmless.
        block_usb_in(&test_dir(dir.path()), "boot-a", "1:7:22:3301").unwrap();
        let tokens = blocked_usb_in(&test_dir(dir.path()), "boot-a").unwrap();
        assert!(tokens.contains("1:7:22:3301") && tokens.len() == 1);
        assert!(
            blocked_usb_in(&test_dir(dir.path()), "boot-b")
                .unwrap()
                .is_empty()
        );
        assert!(block_usb_in(&test_dir(dir.path()), "boot-a", "../x").is_err());
    }

    #[test]
    fn an_existing_block_is_reported_durable_only_after_its_directory_syncs() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        block_usb_in(&test_dir(dir.path()), "boot-a", "1:7:22:3301").unwrap();
        // Without read access the directory cannot be opened for its fsync, as
        // after a creation whose directory sync failed. Never a silent success.
        let blocked = dir.path().join(BLOCKED);
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o300)).unwrap();
        assert!(block_usb_in(&test_dir(dir.path()), "boot-a", "1:7:22:3301").is_err());
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();
        block_usb_in(&test_dir(dir.path()), "boot-a", "1:7:22:3301").unwrap();
    }
}
