//! Volumes the balance lowered, remembered outside the process: if Alloy ends without
//! closing, the system mixer still shows the old volume while the output stays low.

use std::path::{Path, PathBuf};

use alloy_core::{AudioRole, astro::audio::same_gains};
use serde::{Deserialize, Serialize};

/// PipeWire server cookie and `object.serial`: the same node of the same server.
pub type NodeIdentity = (u32, u64);

/// The volume of one output, owed while it still has one of these gains.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Debt {
    pub node: NodeIdentity,
    pub role: AudioRole,
    pub reference: Vec<f64>,
    pub gains: Vec<Vec<f64>>,
}

#[derive(Default)]
pub(super) struct VolumeReturns {
    file: Option<PathBuf>,
    saved: Vec<Debt>,
    /// Left by a process that did not close, until the outputs are seen again.
    left: Vec<Debt>,
}

impl VolumeReturns {
    /// In the user's runtime directory, with the lock of the same instance. It ends with
    /// the session, as the PipeWire nodes do.
    #[cfg(not(test))]
    pub fn of_instance(identifier: &str) -> PathBuf {
        let uid = rustix::process::getuid().as_raw();
        PathBuf::from(format!(
            "/run/user/{uid}/alloy-engine/balance-{identifier}.json"
        ))
    }

    /// An absent or invalid file owes nothing.
    pub fn open(file: PathBuf) -> Self {
        let left: Vec<Debt> = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file: Some(file),
            saved: left.clone(),
            left,
        }
    }

    /// The volume to give back to an output that is still as the other process left it.
    pub fn claim(&self, node: NodeIdentity, role: AudioRole, gains: &[f64]) -> Option<Vec<f64>> {
        self.left
            .iter()
            .find(|debt| {
                debt.node == node
                    && debt.role == role
                    && debt.gains.iter().any(|known| same_gains(known, gains))
            })
            .map(|debt| debt.reference.clone())
    }

    /// The output went away while low: its volume is claimed when it is seen again.
    pub fn owe(&mut self, debt: Debt) {
        self.left.push(debt);
    }

    /// The outputs were seen: what was not claimed no longer exists. Whether there was any.
    pub fn settle(&mut self) -> bool {
        !std::mem::take(&mut self.left).is_empty()
    }

    pub fn save(&mut self, mut debts: Vec<Debt>) {
        debts.extend(self.left.iter().cloned());
        if let Some(file) = &self.file
            && debts != self.saved
        {
            store(file, &debts);
            self.saved = debts;
        }
    }

    /// The process is closing: the file keeps what could not be given back.
    pub fn close(&mut self) {
        self.file = None;
    }
}

/// Replaced by a rename. A failure only loses the return after a crash.
fn store(file: &Path, debts: &[Debt]) {
    if debts.is_empty() {
        let _ = std::fs::remove_file(file);
        return;
    }
    let temporary = file.with_extension("json.tmp");
    let stored = serde_json::to_vec(debts).is_ok_and(|bytes| {
        std::fs::write(&temporary, bytes).is_ok() && std::fs::rename(&temporary, file).is_ok()
    });
    if !stored {
        // A stale record could undo a later choice.
        let _ = std::fs::remove_file(&temporary);
        let _ = std::fs::remove_file(file);
    }
}
