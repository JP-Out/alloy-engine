//! REF-088: the position set by the Game and Chat buttons of the headset, and how it
//! adds up with the balance made on the computer.
//!
//! The first block is what a real A50 answered on 27/12/2026: 50 queries, one per second,
//! while its buttons were pressed.

use std::time::Duration;

/// Raw values of command 0x72.
const ALL_CHAT: u8 = 0;
/// The default of the headset. Its buttons move ten at a time and, back from an end, stop
/// at 130 instead: this much away is still the centre. Two stops in a row never fit in it.
const CENTRE: u8 = 126;
const SLACK: u8 = 4;
const ALL_GAME: u8 = 255;
/// Pace of the query while the Controls page is visible, the one the headset was read at.
pub const INTERVAL: Duration = Duration::from_secs(1);

/// Raw reading as a balance position: −100 is only Game, 100 is only Chat.
/// What is heard is assumed to follow it in a straight line, as the balance of the computer.
pub fn position(raw: u8) -> i16 {
    let (end, side) = if raw < CENTRE {
        (ALL_CHAT, 1)
    } else {
        (ALL_GAME, -1)
    };
    let away = |value: u8| f64::from(value.abs_diff(CENTRE).saturating_sub(SLACK));
    side * (away(raw) / away(end) * 100.0).round() as i16
}

/// The headset is all on one side: the other output is silent there, and nothing done
/// on the computer brings it back.
pub fn at_end(headset: i16) -> bool {
    headset.abs() >= 100
}

/// How loud Game and Chat are left by a position.
fn levels(position: f64) -> [f64; 2] {
    let t = position / 100.0;
    [1.0 - t.max(0.0), 1.0 - (-t).max(0.0)]
}

/// The position that leaves Game and Chat in this proportion.
fn proportion([game, chat]: [f64; 2]) -> f64 {
    if game >= chat {
        (chat / game - 1.0) * 100.0
    } else {
        (1.0 - game / chat) * 100.0
    }
}

/// What is heard, with the headset and the computer together.
pub fn combined(headset: Option<i16>, computer: f64) -> f64 {
    let headset = headset.unwrap_or_default();
    if headset == 0 {
        return computer;
    }
    if at_end(headset) {
        return f64::from(headset);
    }
    let [game, chat] = levels(headset.into());
    let [computer_game, computer_chat] = levels(computer);
    proportion([game * computer_game, chat * computer_chat])
}

/// Balance the computer needs for `target` to be heard. The headset never moves, so
/// the louder output is lowered. `None` when the headset is all on one side.
pub fn computer_for(headset: Option<i16>, target: i16) -> Option<f64> {
    let headset = headset.unwrap_or_default();
    if target == headset {
        return Some(0.0);
    }
    if headset == 0 {
        return Some(target.into());
    }
    if at_end(headset) {
        return None;
    }
    let [game, chat] = levels(headset.into());
    let [target_game, target_chat] = levels(target.into());
    Some(proportion([target_game / game, target_chat / chat]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_raw_range_has_its_centre_and_both_ends() {
        for (raw, expected) in [(126, 0), (130, 0), (255, -100), (0, 100)] {
            assert_eq!(position(raw), expected);
        }
        let mut last = position(0);
        for raw in 1..=255 {
            let next = position(raw);
            assert!((-100..=100).contains(&next));
            assert!(next <= last);
            last = next;
        }
        // Every press moves the bar, from the default and from both ends.
        for stops in [
            (0..=250).step_by(10).chain([255]).collect::<Vec<u8>>(),
            (6..=246).step_by(10).chain([255]).collect(),
        ] {
            assert!(
                stops
                    .windows(2)
                    .all(|two| position(two[0]) > position(two[1]))
            );
        }
    }

    #[test]
    fn every_reachable_target_is_what_is_heard() {
        for headset in -99..=99 {
            assert_eq!(combined(Some(headset), 0.0).round() as i16, headset);
            for target in -100..=100 {
                let computer = computer_for(Some(headset), target).unwrap();
                assert!((-100.0..=100.0).contains(&computer));
                let heard = combined(Some(headset), computer);
                assert!((heard - f64::from(target)).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn without_a_reading_only_the_computer_counts() {
        for target in -100..=100 {
            let computer = computer_for(None, target).unwrap();
            assert!((computer - f64::from(target)).abs() < 1e-9);
            assert!((combined(None, computer) - f64::from(target)).abs() < 1e-9);
        }
    }

    #[test]
    fn the_computer_lowers_the_louder_output() {
        // Headset half way to Chat: back to the centre, Chat is lowered by half.
        assert_eq!(computer_for(Some(50), 0), Some(-50.0));
        assert_eq!(computer_for(Some(-50), 0), Some(50.0));
    }

    #[test]
    fn at_an_end_of_the_headset_only_that_end_is_heard() {
        for end in [-100, 100] {
            assert!(at_end(end));
            assert_eq!(computer_for(Some(end), end), Some(0.0));
            assert_eq!(computer_for(Some(end), 0), None);
            assert_eq!(combined(Some(end), f64::from(-end)), f64::from(end));
        }
    }
}
