//! When the slot switch of a memory operation needs the Game output silent (REF-090).

use std::sync::Mutex;

use alloy_core::{
    astro::{
        equalizer::memory::{EqReply, EqReport},
        protocol::{Reply, Request},
        transport::Context,
    },
    operations::OperationError,
};

use crate::inventory::{Published, QuietGame};

/// Silent from just before `Activate` until the base shows the new slot, or until
/// anything else happens. The full readings before and after it are heard normally.
pub(super) struct SwitchQuiet<'a> {
    published: &'a Mutex<Published>,
    context: &'a Context,
    held: Option<(u8, QuietGame)>,
}

impl<'a> SwitchQuiet<'a> {
    pub(super) fn new(published: &'a Mutex<Published>, context: &'a Context) -> Self {
        Self {
            published,
            context,
            held: None,
        }
    }

    pub(super) fn around(
        &mut self,
        command: Request,
        mut send: impl FnMut(Request) -> Result<Reply, OperationError>,
    ) -> Result<Reply, OperationError> {
        match command {
            Request::Equalizer(EqReport::Activate(slot)) => {
                let quiet = self
                    .published
                    .lock()
                    .unwrap()
                    .quiet_game(&self.context.device, self.context.usb_generation);
                // The published state is free again: the audio worker needs it.
                let waited = quiet.is_some();
                self.held = quiet.filter(QuietGame::wait).map(|quiet| (slot, quiet));
                // The headset may have left meanwhile, and a switch without an answer
                // blocks the base (REF-091). A docked one may still answer: a reading
                // tells, and a reading without an answer does not block.
                if waited {
                    let present = match send(Request::Status) {
                        Ok(Reply::Status(headset)) if headset.permits_battery() => {
                            send(Request::Equalizer(EqReport::Gains(slot))).map(|_| ())
                        }
                        Ok(Reply::Status(_)) => Err(OperationError::NotAuthorized),
                        Ok(_) => Err(OperationError::Malformed),
                        Err(error) => Err(error),
                    };
                    if let Err(error) = present {
                        self.held = None;
                        return Err(error);
                    }
                }
            }
            Request::Equalizer(EqReport::ActiveSlot) => {}
            _ => self.held = None,
        }
        let result = send(command);
        let switched = |slot| result == Ok(Reply::Equalizer(EqReply::Slot(slot)));
        if result.is_err() || self.held.as_ref().is_some_and(|(slot, _)| switched(*slot)) {
            self.held = None;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::audio_control::tests::Bench;
    use alloy_core::astro::HeadsetState;

    const SWITCH: Request = Request::Equalizer(EqReport::Activate(2));
    const SLOT: Request = Request::Equalizer(EqReport::ActiveSlot);

    /// Sends each command and tells whether Game was silent when it left. Then the
    /// volume must be back, with nothing else asked of the headset.
    fn heard(script: &[(Request, Result<Reply, OperationError>)]) -> Vec<bool> {
        let bench = Bench::new();
        let (published, context) = bench.outside_view();
        let mut quiet = SwitchQuiet::new(&published, &context);
        let silent = script
            .iter()
            .map(|(command, reply)| {
                let mut silent = false;
                let sent = quiet.around(*command, |request| {
                    if request != *command {
                        return match request {
                            Request::Status => Ok(Reply::Status(HeadsetState::On)),
                            Request::Equalizer(EqReport::Gains(2)) => {
                                Ok(Reply::Equalizer(EqReply::Gains([0; 5], [0; 5])))
                            }
                            other => panic!("{other:?}"),
                        };
                    }
                    silent = bench.game() == 0.0;
                    *reply
                });
                assert_eq!(sent, *reply);
                silent
            })
            .collect();
        assert!(quiet.held.is_none());
        bench.quiet_ends();
        assert_eq!(bench.game(), 0.8);
        silent
    }

    #[test]
    fn game_is_silent_from_the_switch_until_the_base_shows_the_new_slot() {
        let slot = |n| Ok(Reply::Equalizer(EqReply::Slot(n)));
        let echo = Ok(Reply::Equalizer(EqReply::Echo));
        assert_eq!(
            heard(&[
                (SLOT, slot(1)),
                (SWITCH, echo),
                (SLOT, slot(1)),
                (SLOT, slot(2))
            ]),
            [false, true, true, true]
        );
    }

    #[test]
    fn a_switch_that_fails_at_any_point_gives_the_volume_back() {
        let echo = Ok(Reply::Equalizer(EqReply::Echo));
        // Refused before it leaves: the view closed or the headset went away.
        for error in [OperationError::NotAuthorized, OperationError::Timeout] {
            assert_eq!(heard(&[(SWITCH, Err(error))]), [true]);
            assert_eq!(heard(&[(SWITCH, echo), (SLOT, Err(error))]), [true, true]);
        }
        // Another command follows: the switch is over, whatever became of it.
        let reading = Request::Equalizer(EqReport::Gains(1));
        heard(&[(SWITCH, echo), (reading, echo)]);
    }

    #[test]
    fn a_headset_that_left_during_the_silence_is_sent_nothing() {
        let bench = Bench::new();
        let (published, context) = bench.outside_view();
        // Off; docked without answering, as `HidSession::step` reports it; base mute.
        for (status, error) in [
            (
                Ok(Reply::Status(HeadsetState::Off)),
                OperationError::NotAuthorized,
            ),
            (
                Ok(Reply::Status(HeadsetState::Docked)),
                OperationError::NotAuthorized,
            ),
            (Err(OperationError::Timeout), OperationError::Timeout),
        ] {
            let mut quiet = SwitchQuiet::new(&published, &context);
            let sent = quiet.around(SWITCH, |request| {
                assert!(!request.modifies());
                match request {
                    Request::Status => status,
                    _ => Err(OperationError::NotAuthorized),
                }
            });
            assert_eq!(sent, Err(error));
            bench.quiet_ends();
            assert_eq!(bench.game(), 0.8);
        }
    }
}
