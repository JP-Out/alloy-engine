//! Private, immutable EQ recovery records. Reading a record confers no hardware authority.

use std::{
    fs::{self, DirBuilder, File},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use alloy_core::astro::{
    equalizer::{memory::EqMemory, save_preflight::KnownNativeBanks},
    protocol::Bank,
    transport::{Context, NativeState},
};
use serde::Serialize;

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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(super) fn save(
    data_dir: &Path,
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
    slot: u8,
    firmware: [(u32, u8); 2],
    #[serde(flatten)]
    state: SaveState<'a>,
}

pub(super) struct SaveIntent<'a> {
    pub context: &'a Context,
    pub revision: u32,
    pub slot: u8,
    pub firmware: [(u32, u8); 2],
}

pub(super) enum SaveOutcome<'a> {
    Confirmed(&'a EqMemory, &'a KnownNativeBanks),
    Indeterminate(&'a str, Option<(&'a EqMemory, &'a KnownNativeBanks)>),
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
        data_dir: &Path,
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
        data_dir: &Path,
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
            }),
        )
    }
}

/// Publish one new synced record without replacing any earlier one.
fn write(data_dir: &Path, record: &impl Serialize) -> io::Result<String> {
    fs::create_dir_all(data_dir)?;
    let directory = data_dir.join("astro-eq-recovery");
    match DirBuilder::new().mode(0o700).create(&directory) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error),
    }
    let metadata = directory.symlink_metadata()?;
    if !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    File::open(data_dir)?.sync_all()?;

    let mut temporary = tempfile::NamedTempFile::new_in(&directory)?;
    serde_json::to_writer(temporary.as_file_mut(), record)?;
    temporary.write_all(b"\n")?;
    temporary.as_file().sync_all()?;
    let name = format!("{}.json", uuid::Uuid::new_v4());
    temporary.persist_noclobber(directory.join(&name))?;
    File::open(directory)?.sync_all()?;
    Ok(name)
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
        save(directory.path(), &context, 1, &original, &original, &native).unwrap();
        save(directory.path(), &context, 2, &original, &observed, &native).unwrap();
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
        let error = save(directory.path(), &context, 1, &memory, &memory, &native).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read_dir(other.path()).unwrap().count(), 0);
    }
}
