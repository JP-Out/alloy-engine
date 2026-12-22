//! REF-060: durable record of a preset preview, so the slot can get its bands back
//! after a lost connection or a forced exit. A record never writes by itself.
//!
//! The A50 has no serial number, so a record is matched by the saved banks of the
//! three slots, which a preview never changes and a save is refused during it.

use std::io;

use alloy_core::astro::equalizer::{
    EqBands,
    memory::{EqMemory, EqPreview},
};
use serde::{Deserialize, Serialize};

use crate::platform::linux::safety::{RecordDir, boot_id, process_channel};

const DIRECTORY: &str = "astro-eq-preview";
const MAX_RECORD: u64 = 64 * 1024;
const MAX_NAME: usize = 128;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    version: u8,
    created_at_ms: u64,
    slot: u8,
    preset: String,
    original: EqBands,
    /// Name and bands of each saved bank.
    saved: Vec<(String, EqBands)>,
    // Audit only.
    boot: String,
    channel: String,
}

fn saved_banks(memory: &EqMemory) -> Vec<(String, EqBands)> {
    memory
        .slots
        .iter()
        .map(|slot| (slot.saved.name.clone(), slot.saved.bands))
        .collect()
}

/// A preview and the name of its record.
#[derive(Clone)]
pub(super) struct Preview {
    pub state: EqPreview,
    /// The bands of the last confirmed write. A different reading means that
    /// something else changed the slot, and it is not overwritten.
    pub last: Option<EqBands>,
    record: String,
}

impl Preview {
    pub(super) fn new(slot: u8, preset: &str, original: EqBands) -> Self {
        Self {
            state: EqPreview {
                slot,
                preset: preset.chars().take(MAX_NAME).collect(),
                original,
                live: true,
            },
            last: None,
            record: format!("{}.json", uuid::Uuid::new_v4()),
        }
    }

    pub(super) fn rename(&self, preset: &str) -> Self {
        let mut next = self.clone();
        next.state.preset = preset.chars().take(MAX_NAME).collect();
        next
    }

    /// Stored and synced before the first write of the preview.
    pub(super) fn store(&self, root: &RecordDir, memory: &EqMemory) -> io::Result<()> {
        let record = Record {
            version: 1,
            created_at_ms: super::a50_backup::now_ms(),
            slot: self.state.slot,
            preset: self.state.preset.clone(),
            original: self.state.original,
            saved: saved_banks(memory),
            boot: boot_id(),
            channel: process_channel().into(),
        };
        let bytes = serde_json::to_vec(&record)?;
        root.private_child(DIRECTORY)?
            .publish(&self.record, &bytes, true)
            .map(drop)
    }

    pub(super) fn discard(&self, root: &RecordDir) -> io::Result<()> {
        let Some(directory) = root.child(DIRECTORY)? else {
            return Ok(());
        };
        match directory.remove(&self.record) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result.and_then(|()| directory.sync()),
        }
    }

    /// The latest preview of this headset that ended without giving the slot
    /// back. An unreadable record is skipped and kept for inspection.
    pub(super) fn find(root: &RecordDir, memory: &EqMemory) -> Option<Self> {
        let directory = root.child(DIRECTORY).ok()??;
        let saved = saved_banks(memory);
        directory
            .names()
            .ok()?
            .into_iter()
            .filter(|name| !name.starts_with('.'))
            .filter_map(|name| {
                let bytes = directory.read(&name, MAX_RECORD).ok()?;
                let record: Record = serde_json::from_slice(&bytes).ok()?;
                (record.version == 1 && (1..=3).contains(&record.slot) && record.saved == saved)
                    .then_some((record, name))
            })
            .max_by_key(|(record, _)| record.created_at_ms)
            .map(|(record, name)| Self {
                state: EqPreview {
                    slot: record.slot,
                    preset: record.preset,
                    original: record.original,
                    live: false,
                },
                last: None,
                record: name,
            })
    }
}
