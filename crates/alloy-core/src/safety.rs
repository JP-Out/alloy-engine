//! Shared physical safety: the state that gates every physical operation of a
//! process, independent of the release channel that runs it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The release channel of an Alloy Engine process. Only used to name the owner
/// of a device lock; it never selects the shared safety root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseChannel {
    Stable,
    Development,
}

impl ReleaseChannel {
    /// Development identifiers end in `.dev` (D1).
    pub fn from_identifier(identifier: &str) -> Self {
        if identifier.ends_with(".dev") {
            Self::Development
        } else {
            Self::Stable
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Development => "development",
        }
    }
}

/// Why the shared safety records cannot be trusted. Never carries a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SafetyFailure {
    /// The real UID has no entry or no home directory in the account database.
    Account,
    /// The process runs as root or with a real UID different from the effective one.
    Privileges,
    /// A directory or record belongs to another user.
    Ownership,
    /// A directory is open to the group or to other users.
    Permissions,
    /// A symbolic link or a non-regular entry where a directory or record was expected.
    SymbolicLink,
    /// A read, write, `fsync` or verification failed, including a full disk.
    Storage,
    /// A legacy record differs from the shared copy with the same name.
    ImportConflict,
    /// A shared or legacy record cannot be interpreted by this version.
    UnreadableRecord,
    /// The per-user runtime directory for the device locks is missing or unsafe.
    RuntimeDirectory,
}

/// Gate of every physical operation in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PhysicalSafety {
    /// No physical capability in this process: simulation or no opt-in.
    #[default]
    NotRequired,
    /// The shared root is being validated and the legacy records imported.
    Preparing,
    Ready,
    /// Every physical operation is refused until an explicit retry or the next opening.
    Failed {
        reason: SafetyFailure,
    },
    /// Another Alloy Engine process holds the device lock.
    InUse {
        owner: Option<ReleaseChannel>,
    },
}

impl PhysicalSafety {
    pub fn permits_physical(self) -> bool {
        self == Self::Ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_follows_the_identifier_and_only_ready_permits_physical_operations() {
        assert_eq!(
            ReleaseChannel::from_identifier("com.alloyengine.desktop"),
            ReleaseChannel::Stable
        );
        assert_eq!(
            ReleaseChannel::from_identifier("com.alloyengine.desktop.dev"),
            ReleaseChannel::Development
        );
        for state in [
            PhysicalSafety::NotRequired,
            PhysicalSafety::Preparing,
            PhysicalSafety::Failed {
                reason: SafetyFailure::Storage,
            },
            PhysicalSafety::InUse { owner: None },
        ] {
            assert!(!state.permits_physical());
        }
        assert!(PhysicalSafety::Ready.permits_physical());
        assert_eq!(
            serde_json::to_value(PhysicalSafety::InUse {
                owner: Some(ReleaseChannel::Development)
            })
            .unwrap(),
            serde_json::json!({"state": "in_use", "owner": "development"})
        );
    }
}
