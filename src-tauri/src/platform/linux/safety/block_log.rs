//! Why a USB connection of the A50 was blocked (REF-068). The block files stay
//! empty by contract, so the reason goes to the application records instead. Only
//! fixed codes leave this module: no token or path, and of the device only the shape of a
//! report that was not a valid answer.

use std::{
    borrow::Cow,
    collections::HashSet,
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
};

use alloy_core::{
    astro::transport::{Rejected, Shape},
    operations::OperationError,
};

pub(crate) const COMPONENT: &str = "a50_usb_block";

/// What the worker was doing with the headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockedOperation {
    /// The periodic reading of state, battery, settings or firmware.
    Poll,
    /// Sidetone, Noise Gate or alerts changed live.
    Setting,
    MemoryRead,
    /// Slot, bands or preview, without saving.
    MemoryChange,
    MemorySave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockCause {
    Failed(BlockedOperation, OperationError),
    /// A write stopped halfway, or a save ended without its recorded outcome.
    Interrupted(BlockedOperation),
    /// The preventive block was only partly stored: the write was refused, but the
    /// copy in the root stays.
    NotArmed,
    /// The operation ended well, but its preventive block could not be removed.
    NotRemoved,
    /// Already blocked, without a cause seen by this process: a write that the
    /// end of the application interrupted, an earlier failure or another channel.
    Found,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BlockEntry {
    pub(crate) level: &'static str,
    pub(crate) code: Cow<'static, str>,
}

impl BlockCause {
    fn entry(self) -> BlockEntry {
        use BlockedOperation as Op;
        macro_rules! by_operation {
            ($operation:expr, $suffix:literal) => {
                match $operation {
                    Op::Poll => concat!("poll_", $suffix),
                    Op::Setting => concat!("setting_", $suffix),
                    Op::MemoryRead => concat!("memory_read_", $suffix),
                    Op::MemoryChange => concat!("memory_change_", $suffix),
                    Op::MemorySave => concat!("memory_save_", $suffix),
                }
            };
        }
        let code = match self {
            Self::Failed(operation, error) => match error {
                OperationError::Disconnected => by_operation!(operation, "disconnected"),
                OperationError::Full => by_operation!(operation, "full"),
                OperationError::Invalid => by_operation!(operation, "invalid"),
                OperationError::Stale => by_operation!(operation, "stale"),
                OperationError::Timeout => by_operation!(operation, "timeout"),
                OperationError::Malformed => by_operation!(operation, "malformed"),
                OperationError::Partial => by_operation!(operation, "partial"),
                OperationError::NotAuthorized => by_operation!(operation, "not_authorized"),
                OperationError::PermissionDenied => by_operation!(operation, "permission_denied"),
            },
            Self::Interrupted(operation) => by_operation!(operation, "interrupted"),
            Self::NotArmed => "not_armed",
            Self::NotRemoved => "not_removed",
            Self::Found => "already_blocked",
        };
        // Pulling the cable also ends an exchange, and is not a fault.
        let level = if matches!(self, Self::Failed(_, OperationError::Disconnected)) {
            "info"
        } else {
            "warning"
        };
        BlockEntry {
            level,
            code: code.into(),
        }
    }
}

/// The question, by its command, and the shape of what came instead of the answer.
fn rejected_entry(rejected: Rejected) -> Option<BlockEntry> {
    let command = rejected.request.encode().ok()?[1];
    let code = match rejected.shape {
        Shape::Answer {
            status,
            length,
            value,
        } => {
            let value = value.map_or_else(String::new, |value| format!("_value_{value:02x}"));
            format!("answer_{command:02x}_status_{status}_length_{length}{value}")
        }
        Shape::Other { size, first } => {
            format!("answer_{command:02x}_size_{size}_first_{first:02x}")
        }
    };
    Some(BlockEntry {
        level: "info",
        code: code.into(),
    })
}

/// Hands the reasons to whoever stores them, without making the worker wait for
/// the database. Entries wait here until `listen`.
pub(crate) struct BlockLog {
    noted: Mutex<HashSet<String>>,
    sender: Sender<BlockEntry>,
    receiver: Mutex<Option<Receiver<BlockEntry>>>,
}

impl BlockLog {
    pub(super) fn new() -> Self {
        let (sender, receiver) = channel();
        Self {
            noted: Mutex::default(),
            sender,
            receiver: Mutex::new(Some(receiver)),
        }
    }

    /// One entry per USB connection: the first cause is the one that matters, and
    /// the block outlives every later attempt.
    pub(crate) fn note(&self, usb_token: &str, cause: BlockCause) {
        if self.noted.lock().unwrap().insert(usb_token.to_owned()) {
            let _ = self.sender.send(cause.entry());
        }
    }

    /// A report that was not a valid answer, also when the headset was only leaving and
    /// nothing was blocked. Each shape enters once per USB connection.
    pub(crate) fn note_rejected(&self, usb_token: &str, rejected: Rejected) {
        if let Some(entry) = rejected_entry(rejected)
            && self
                .noted
                .lock()
                .unwrap()
                .insert(format!("{usb_token} {}", entry.code))
        {
            let _ = self.sender.send(entry);
        }
    }

    /// The entries, for a single listener.
    pub(crate) fn listen(&self) -> Option<Receiver<BlockEntry>> {
        self.receiver.lock().unwrap().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::astro::protocol::Request;

    #[test]
    fn the_shape_of_an_invalid_answer_enters_once_per_connection() {
        let log = BlockLog::new();
        let refused = Rejected {
            request: Request::Battery,
            shape: Shape::Answer {
                status: 1,
                length: 20,
                value: None,
            },
        };
        let outside = Rejected {
            shape: Shape::Answer {
                status: 2,
                length: 1,
                value: Some(0xff),
            },
            ..refused
        };
        let short = Rejected {
            shape: Shape::Other { size: 8, first: 1 },
            ..refused
        };
        for rejected in [refused, refused, outside, short] {
            log.note_rejected("1:2:3:4", rejected);
        }
        log.note_rejected("1:2:3:5", refused);
        let entries: Vec<_> = log.listen().unwrap().try_iter().collect();
        assert!(entries.iter().all(|entry| entry.level == "info"));
        let codes: Vec<_> = entries.iter().map(|entry| entry.code.as_ref()).collect();
        assert_eq!(
            codes,
            [
                "answer_7c_status_1_length_20",
                "answer_7c_status_2_length_1_value_ff",
                "answer_7c_size_8_first_01",
                "answer_7c_status_1_length_20",
            ]
        );
    }

    #[test]
    fn the_first_cause_of_a_connection_is_recorded_once_and_waits_for_the_listener() {
        let log = BlockLog::new();
        let poll = BlockCause::Failed(BlockedOperation::Poll, OperationError::Timeout);
        log.note("1:2:3:4", poll);
        for _ in 0..3 {
            log.note("1:2:3:4", BlockCause::Found);
        }
        log.note("1:2:3:5", BlockCause::Found);
        log.note(
            "1:2:3:6",
            BlockCause::Failed(BlockedOperation::MemorySave, OperationError::Disconnected),
        );
        let entries = log.listen().unwrap();
        assert!(log.listen().is_none());
        assert_eq!(
            entries
                .try_iter()
                .map(|entry| (entry.level, entry.code))
                .collect::<Vec<_>>(),
            [
                ("warning", "poll_timeout".into()),
                ("warning", "already_blocked".into()),
                ("info", "memory_save_disconnected".into()),
            ]
        );
    }
}
