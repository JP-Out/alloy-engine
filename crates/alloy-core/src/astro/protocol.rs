//! Typed reports for the verified A50 Gen 4 PC/Xbox interface. No transport I/O.

use super::equalizer::memory::{EqReply, EqReport};
use super::{HeadsetState, NativeNoiseGate, NativePercent, NoiseGate};
use crate::operations::OperationError;
use std::time::Duration;

pub const REPORT_SIZE: usize = 64;
pub(super) const REPORT_ID: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bank {
    Active,
    Saved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    BaseMajor,
    BaseMinor,
    HeadsetMajor,
    HeadsetMinor,
    Status,
    Battery,
    Sidetone,
    NoiseGate,
    AlertVolume(Bank),
    /// HID sliders 0–4: Stream mic, chat, game, aux and the microphone gain.
    Slider(u8),
    DefaultBalance(Bank),
    /// The position the Game and Chat buttons of the headset left (REF-088).
    LiveBalance,
    MicEq(Bank),
    Equalizer(EqReport),
    SetSidetone(u8),
    SetNoiseGate(NoiseGate),
    SetAlerts(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Equalizer(EqReply),
    FirmwareMajor(u32),
    FirmwareMinor(u8),
    Status(HeadsetState),
    Battery {
        percent: u8,
        charging: bool,
    },
    Sidetone(NativePercent),
    NoiseGate(NativeNoiseGate),
    AlertVolume {
        bank: Bank,
        percent: u8,
    },
    Slider {
        index: u8,
        value: NativePercent,
    },
    DefaultBalance {
        bank: Bank,
        value: u8,
    },
    LiveBalance(u8),
    MicEq {
        bank: Bank,
        value: u8,
    },
    /// An echo acknowledges the request. A separate GET confirms the actual value.
    Echo,
}

/// Persisting the configuration takes about two seconds on the validated firmware.
pub const SAVE_TIMEOUT: Duration = Duration::from_millis(3500);

impl Request {
    /// Each transmission has its own bound. Only SAVE_VALUES needs a longer one.
    pub fn timeout(self) -> Duration {
        match self {
            Self::Equalizer(EqReport::Save) => SAVE_TIMEOUT,
            _ => super::transport::READ_TIMEOUT,
        }
    }

    pub fn modifies(self) -> bool {
        if let Self::Equalizer(report) = self {
            return report.modifies();
        }
        matches!(
            self,
            Self::SetSidetone(_) | Self::SetNoiseGate(_) | Self::SetAlerts(_)
        )
    }

    /// A reading that the headset answers through the base, so none comes once it left.
    pub fn reads_headset(self) -> bool {
        !self.modifies() && !matches!(self, Self::BaseMajor | Self::BaseMinor | Self::Status)
    }

    pub fn encode(self) -> Result<[u8; REPORT_SIZE], OperationError> {
        let mut report = [0; REPORT_SIZE];
        if let Self::Equalizer(request) = self {
            request.encode(&mut report)?;
            return Ok(report);
        }
        let (command, length, args) = match self {
            Self::BaseMajor => (0x03, 0, [0, 0]),
            Self::BaseMinor => (0x55, 0, [0, 0]),
            Self::HeadsetMajor => (0xda, 1, [10, 0]),
            Self::HeadsetMinor => (0xd6, 1, [10, 0]),
            Self::Status => (0x54, 0, [0, 0]),
            Self::Battery => (0x7c, 0, [0, 0]),
            Self::Sidetone => (0x68, 1, [5, 0]),
            Self::NoiseGate => (0x6a, 0, [0, 0]),
            Self::AlertVolume(bank) => (0x7a, 1, [u8::from(bank == Bank::Saved), 0]),
            Self::Slider(index) if index <= 4 => (0x68, 1, [index, 0]),
            Self::DefaultBalance(bank) => (0x77, 1, [u8::from(bank == Bank::Saved), 0]),
            Self::LiveBalance => (0x72, 0, [0, 0]),
            Self::MicEq(bank) => (0x7b, 1, [u8::from(bank == Bank::Saved), 0]),
            Self::SetSidetone(value) if value <= 100 => (0x62, 2, [5, value]),
            Self::SetNoiseGate(value) => (0x64, 1, [value.wire(), 0]),
            Self::SetAlerts(value) if value <= 100 => (0x76, 1, [value, 0]),
            _ => return Err(OperationError::Invalid),
        };
        report[..3].copy_from_slice(&[REPORT_ID, command, length]);
        let length = usize::from(length);
        report[3..3 + length].copy_from_slice(&args[..length]);
        Ok(report)
    }

    pub fn decode(self, report: &[u8]) -> Result<Reply, OperationError> {
        if report.len() != REPORT_SIZE || report[0] != REPORT_ID {
            return Err(OperationError::Malformed);
        }
        let length = usize::from(report[2]);
        if length == 0 || length > REPORT_SIZE - 3 || !matches!(report[1], 0 | 2) {
            return Err(OperationError::Malformed);
        }
        let body = &report[3..3 + length];
        let byte = body[0];
        let percent = |value| {
            (value <= 100)
                .then_some(value)
                .ok_or(OperationError::Malformed)
        };
        let mode = |value| NoiseGate::from_wire(value).ok_or(OperationError::Malformed);
        Ok(match self {
            Self::Equalizer(request) => Reply::Equalizer(request.decode(body)?),
            Self::BaseMajor => Reply::FirmwareMajor(dword(body, 21)?),
            Self::HeadsetMajor => Reply::FirmwareMajor(dword(body, 0)?),
            Self::BaseMinor | Self::HeadsetMinor if body.len() == 1 => Reply::FirmwareMinor(byte),
            Self::Status if body.len() == 1 => Reply::Status(match byte & 3 {
                0 => HeadsetState::Off,
                2 => HeadsetState::On,
                _ => HeadsetState::Docked,
            }),
            Self::Battery if body.len() == 1 => Reply::Battery {
                percent: percent(byte & 0x7f)?,
                charging: byte & 0x80 != 0,
            },
            Self::Sidetone if let [0x68, 5, active, saved, ..] = body => {
                Reply::Sidetone(NativePercent {
                    active: percent(*active)?,
                    saved: percent(*saved)?,
                })
            }
            Self::NoiseGate if let [0x6a, active, saved, ..] = body => {
                Reply::NoiseGate(NativeNoiseGate {
                    active: mode(*active)?,
                    saved: mode(*saved)?,
                })
            }
            Self::AlertVolume(bank) if body.len() == 1 => Reply::AlertVolume {
                bank,
                percent: percent(byte)?,
            },
            Self::Slider(index)
                if let [0x68, echoed, active, saved, ..] = body
                    && *echoed == index =>
            {
                Reply::Slider {
                    index,
                    value: NativePercent {
                        active: percent(*active)?,
                        saved: percent(*saved)?,
                    },
                }
            }
            Self::DefaultBalance(bank) if body.len() == 1 => {
                Reply::DefaultBalance { bank, value: byte }
            }
            Self::LiveBalance if body.len() == 1 => Reply::LiveBalance(byte),
            Self::MicEq(bank) if body.len() == 1 && byte <= 2 => Reply::MicEq { bank, value: byte },
            Self::SetSidetone(value) if value <= 100 && body.starts_with(&[0x62, 5]) => Reply::Echo,
            Self::SetNoiseGate(mode) if byte == mode.wire() => Reply::Echo,
            Self::SetAlerts(value) if value <= 100 && byte == 0x76 => Reply::Echo,
            _ => return Err(OperationError::Malformed),
        })
    }
}

fn dword(body: &[u8], offset: usize) -> Result<u32, OperationError> {
    body.get(offset..offset + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or(OperationError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operations::TransportQueue;
    use std::time::{Duration, Instant};

    fn response(data: &[u8]) -> [u8; REPORT_SIZE] {
        let mut bytes = [0; REPORT_SIZE];
        bytes[..3].copy_from_slice(&[2, 2, data.len().try_into().unwrap()]);
        bytes[3..3 + data.len()].copy_from_slice(data);
        bytes
    }

    #[test]
    fn verified_layouts_and_read_banks() {
        assert_eq!(
            &Request::HeadsetMajor.encode().unwrap()[..5],
            &[2, 0xda, 1, 10, 0]
        );
        assert_eq!(
            &Request::SetSidetone(55).encode().unwrap()[..5],
            &[2, 0x62, 2, 5, 55]
        );
        assert_eq!(
            &Request::AlertVolume(Bank::Saved).encode().unwrap()[..4],
            &[2, 0x7a, 1, 1]
        );
        assert_eq!(
            Request::Sidetone.decode(&response(&[0x68, 5, 0, 1])),
            Ok(Reply::Sidetone(NativePercent {
                active: 0,
                saved: 1
            }))
        );
        assert_eq!(
            Request::Battery.decode(&response(&[0xe3])),
            Ok(Reply::Battery {
                percent: 99,
                charging: true
            })
        );
        let mut descriptor = [0; 25];
        descriptor[21..].copy_from_slice(&40372_u32.to_le_bytes());
        assert_eq!(
            Request::BaseMajor.decode(&response(&descriptor)),
            Ok(Reply::FirmwareMajor(40372))
        );
        assert_eq!(
            Request::HeadsetMinor.decode(&response(&[43])),
            Ok(Reply::FirmwareMinor(43))
        );
        assert_eq!(
            Request::SetAlerts(35).decode(&response(&[0x76])),
            Ok(Reply::Echo)
        );
        assert_eq!(
            Request::SetNoiseGate(NoiseGate::Home).decode(&response(&[2])),
            Ok(Reply::Echo)
        );
        assert_eq!(
            Request::SetNoiseGate(NoiseGate::Home).decode(&response(&[0x64])),
            Err(OperationError::Malformed)
        );
    }

    #[test]
    fn known_native_banks_and_save_timeout_follow_the_bench_layouts() {
        assert_eq!(&Request::Slider(4).encode().unwrap()[..4], &[2, 0x68, 1, 4]);
        assert_eq!(Request::Slider(5).encode(), Err(OperationError::Invalid));
        assert_eq!(
            &Request::DefaultBalance(Bank::Saved).encode().unwrap()[..4],
            &[2, 0x77, 1, 1]
        );
        assert_eq!(
            &Request::MicEq(Bank::Active).encode().unwrap()[..4],
            &[2, 0x7b, 1, 0]
        );
        assert_eq!(
            Request::Slider(2).decode(&response(&[0x68, 2, 64, 63])),
            Ok(Reply::Slider {
                index: 2,
                value: NativePercent {
                    active: 64,
                    saved: 63
                }
            })
        );
        for (request, body) in [
            (Request::Slider(2), vec![0x68, 3, 64, 64]),
            (Request::Slider(2), vec![0x68, 2, 101, 64]),
            (Request::MicEq(Bank::Saved), vec![3]),
            (Request::DefaultBalance(Bank::Saved), vec![126, 0]),
            (Request::LiveBalance, vec![126, 0]),
        ] {
            assert_eq!(
                request.decode(&response(&body)),
                Err(OperationError::Malformed)
            );
        }
        assert_eq!(
            &Request::LiveBalance.encode().unwrap()[..4],
            &[2, 0x72, 0, 0]
        );
        assert!(!Request::LiveBalance.modifies());
        assert_eq!(
            Request::LiveBalance.decode(&response(&[255])),
            Ok(Reply::LiveBalance(255))
        );
        assert_eq!(
            Request::DefaultBalance(Bank::Active).decode(&response(&[126])),
            Ok(Reply::DefaultBalance {
                bank: Bank::Active,
                value: 126
            })
        );
        assert_eq!(
            Request::Equalizer(EqReport::Save).timeout(),
            Duration::from_millis(3500)
        );
        assert_eq!(Request::Status.timeout(), Duration::from_millis(1200));
    }

    #[test]
    fn invalid_lengths_ids_echoes_and_domains_fail_closed() {
        assert_eq!(
            Request::SetAlerts(101).encode(),
            Err(OperationError::Invalid)
        );
        assert_eq!(
            Request::SetSidetone(101).encode(),
            Err(OperationError::Invalid)
        );
        assert_eq!(
            Request::Status.decode(&[2, 2, 1, 1]),
            Err(OperationError::Malformed)
        );
        assert_eq!(
            Request::Battery.decode(&response(&[127])),
            Err(OperationError::Malformed)
        );
        assert_eq!(
            Request::NoiseGate.decode(&response(&[0x6a, 4, 2])),
            Err(OperationError::Malformed)
        );
        assert_eq!(
            Request::Sidetone.decode(&response(&[0x68, 4, 0, 1])),
            Err(OperationError::Malformed)
        );
        let mut wrong = response(&[1]);
        wrong[0] = 3;
        assert_eq!(
            Request::Status.decode(&wrong),
            Err(OperationError::Malformed)
        );
        wrong[0] = 2;
        wrong[2] = 64;
        assert_eq!(
            Request::Status.decode(&wrong),
            Err(OperationError::Malformed)
        );
    }

    #[test]
    fn timeout_invalidates_the_whole_context_even_for_replies_without_echo() {
        let now = Instant::now();
        let mut queue = TransportQueue::new(12, 2);
        let first = queue.enqueue(Request::Status).unwrap();
        queue.enqueue(Request::Battery).unwrap();
        queue.start(now, Duration::from_millis(200)).unwrap();
        let later = now + Duration::from_millis(201);
        assert_eq!(
            queue.complete(later, first, &response(&[2]), REPORT_SIZE, |raw| {
                Request::Status.decode(raw)
            }),
            Err(OperationError::Timeout)
        );
        assert_eq!(
            queue.start(later, Duration::from_secs(1)),
            Err(OperationError::Disconnected)
        );
        let mut replacement = TransportQueue::new(13, 2);
        let fresh = replacement.enqueue(Request::Battery).unwrap();
        replacement.start(later, Duration::from_secs(1)).unwrap();
        assert_ne!(fresh, first);
        assert_eq!(
            replacement.complete(later, first, &response(&[2]), REPORT_SIZE, |raw| {
                Request::Battery.decode(raw)
            }),
            Err(OperationError::Stale)
        );
    }
}
