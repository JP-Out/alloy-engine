//! Linear gain and verified transactions shared by the simulator and future gated writers.

use std::time::{Duration, Instant};

pub const COALESCE_INTERVAL: Duration = Duration::from_millis(50);
pub const BALANCE_BUDGET: Duration = Duration::from_millis(500);
pub const CONFIRMATION_TOLERANCE: f64 = 0.002;

pub fn valid_channels(channels: &[f64]) -> bool {
    (1..=64).contains(&channels.len())
        && channels
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0)
}

pub fn peak(channels: &[f64]) -> f64 {
    channels.iter().copied().fold(0.0, f64::max)
}

pub fn same_gains(left: &[f64], right: &[f64]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| (left - right).abs() <= CONFIRMATION_TOLERANCE)
}

pub fn resize_channels(
    channels: &[f64],
    previous: Option<&[f64]>,
    percent: u8,
) -> Option<Vec<f64>> {
    if percent > 100 || !valid_channels(channels) {
        return None;
    }
    let requested = f64::from(percent) / 100.0;
    let ratios = if peak(channels) > 0.0 {
        Some(channels)
    } else {
        previous.filter(|values| {
            values.len() == channels.len() && valid_channels(values) && peak(values) > 0.0
        })
    };
    Some(match ratios {
        None => vec![requested; channels.len()],
        Some(values) => {
            let maximum = peak(values);
            values
                .iter()
                .map(|value| (value / maximum) * requested)
                .collect()
        }
    })
}

pub fn mix_gains(game: &[f64], chat: &[f64], position: impl Into<f64>) -> Option<[Vec<f64>; 2]> {
    let position = position.into();
    if !(-100.0..=100.0).contains(&position) || !valid_channels(game) || !valid_channels(chat) {
        return None;
    }
    let t = position / 100.0;
    Some([
        game.iter().map(|gain| gain * (1.0 - t.max(0.0))).collect(),
        chat.iter()
            .map(|gain| gain * (1.0 - (-t).max(0.0)))
            .collect(),
    ])
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteReading {
    pub instance: u32,
    pub revision: u32,
    pub gains: Vec<f64>,
    pub muted: bool,
}

impl RouteReading {
    fn unchanged_from(&self, old: &Self) -> bool {
        self == old
    }

    fn valid(&self) -> bool {
        valid_channels(&self.gains)
    }
}

/// Confirmed software balance for one pair of observed PipeWire instances.
#[derive(Debug, Clone, PartialEq)]
pub struct BalanceSession {
    /// Balance made on the computer. It is a fraction when it completes the one of the
    /// headset (REF-088).
    pub position: f64,
    /// Last position read from the headset. A different one means that its buttons
    /// were pressed.
    headset: Option<i16>,
    /// The buttons were pressed after the balance of the computer, which is now undone.
    pub overtaken: bool,
    pub reset_external: bool,
    pub references: [Vec<f64>; 2],
    pub confirmed: [RouteReading; 2],
    /// Gain each route goes back to on exit, while it still has the one the balance wrote.
    returns: [Option<Vec<f64>>; 2],
    /// References and gains of the request in progress, until the first reading after it.
    sent: Option<[(Vec<f64>, Vec<f64>); 2]>,
    /// Lowered by an Alloy that ended without closing: give it back now, not on exit.
    pub recovered: bool,
}

impl BalanceSession {
    pub fn new(confirmed: [RouteReading; 2]) -> Self {
        Self {
            position: 0.0,
            headset: None,
            overtaken: false,
            reset_external: false,
            references: [confirmed[0].gains.clone(), confirmed[1].gains.clone()],
            confirmed,
            returns: [None, None],
            sent: None,
            recovered: false,
        }
    }

    /// Takes a new reading of the headset (REF-088). The last adjustment wins: once its
    /// buttons are pressed, the balance of the computer goes back to neutral.
    pub fn follow(&mut self, headset: Option<i16>) {
        if headset.is_none() {
            return;
        }
        let previous = std::mem::replace(&mut self.headset, headset);
        if previous.is_some() && previous != headset {
            self.overtaken = true;
        }
        self.overtaken &= self.position != 0.0;
    }

    /// Continues from the session that a confirmed write replaces. `headset` is the
    /// reading that the write took into account.
    pub fn succeed(&mut self, previous: &Self, headset: Option<i16>) {
        self.headset = headset.or(previous.headset);
        self.follow(previous.headset);
    }

    /// Records a request before it is written, to recognize its effect without a confirmation.
    pub fn send(&mut self, references: &[Vec<f64>; 2], targets: &[Vec<f64>; 2]) {
        self.sent = Some([0, 1].map(|index| (references[index].clone(), targets[index].clone())));
    }

    /// Gain to give back to a route on exit. `None` when the balance did not lower it
    /// or when anything else changed it since.
    pub fn owed(&self, route: PairRoute) -> Option<&[f64]> {
        self.returns[route.index()].as_deref()
    }

    /// What must survive the process: the gain to give back and the ones the balance may
    /// have left, including the one about to be written.
    pub fn debt(&self, route: PairRoute) -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
        let index = route.index();
        let current = self.returns[index]
            .as_ref()
            .map(|reference| (reference, &self.confirmed[index].gains));
        let next = self
            .sent
            .as_ref()
            .map(|sent| (&sent[index].0, &sent[index].1))
            .filter(|(reference, target)| !same_gains(reference, target));
        let (reference, _) = next.or(current)?;
        let gains = [next, current].into_iter().flatten();
        Some((
            reference.clone(),
            gains.map(|(_, gains)| gains.clone()).collect(),
        ))
    }

    /// Takes over the debt of a process that ended without closing.
    pub fn recover(&mut self, route: PairRoute, reference: Vec<f64>) {
        self.returns[route.index()] = Some(reference);
        self.recovered = true;
    }

    /// The user chose the volume of this route: it is no longer the balance's.
    pub fn keep(&mut self, route: PairRoute) {
        self.returns[route.index()] = None;
    }

    fn still_owed(&self, index: usize, live: &RouteReading) -> Option<Vec<f64>> {
        let old = &self.confirmed[index];
        if old.instance != live.instance {
            return None;
        }
        if same_gains(&old.gains, &live.gains) {
            return self.returns[index].clone();
        }
        let (reference, target) = &self.sent.as_ref()?[index];
        (same_gains(target, &live.gains) && !same_gains(reference, target))
            .then(|| reference.clone())
    }

    pub fn observe(&mut self, confirmed: [RouteReading; 2]) {
        let returns = [0, 1].map(|index| self.still_owed(index, &confirmed[index]));
        // From here on, the same gain is someone else's choice.
        self.sent = None;
        if !self
            .confirmed
            .iter()
            .zip(&confirmed)
            .all(|(old, new)| old.instance == new.instance && old.gains.len() == new.gains.len())
        {
            *self = Self {
                returns,
                headset: self.headset,
                ..Self::new(confirmed)
            };
            return;
        }
        if self
            .confirmed
            .iter()
            .zip(&confirmed)
            .any(|(old, new)| !same_gains(&old.gains, &new.gains))
        {
            self.reset_external |= self.position != 0.0;
            self.position = 0.0;
            self.overtaken = false;
            self.references = [confirmed[0].gains.clone(), confirmed[1].gains.clone()];
        }
        self.confirmed = confirmed;
        self.returns = returns;
    }

    pub fn confirm(
        &mut self,
        position: impl Into<f64>,
        references: [Vec<f64>; 2],
        confirmed: [RouteReading; 2],
    ) {
        self.returns = [0, 1].map(|index| {
            (!same_gains(&references[index], &confirmed[index].gains))
                .then(|| references[index].clone())
        });
        self.sent = None;
        self.confirmed = confirmed;
        self.references = references;
        self.position = position.into();
        self.overtaken = false;
        self.reset_external = false;
        self.recovered = false;
    }
}

#[cfg(test)]
#[test]
fn external_gain_recenters_but_external_mute_preserves_the_balance() {
    let game = RouteReading {
        instance: 1,
        revision: 1,
        gains: vec![0.8],
        muted: false,
    };
    let chat = RouteReading {
        instance: 2,
        revision: 1,
        gains: vec![0.6],
        muted: false,
    };
    let mut session = BalanceSession::new([game.clone(), chat.clone()]);
    let attenuated = RouteReading {
        gains: vec![0.4],
        revision: 2,
        ..game.clone()
    };
    session.confirm(
        50,
        [game.gains.clone(), chat.gains.clone()],
        [attenuated.clone(), chat.clone()],
    );
    let muted = RouteReading {
        muted: true,
        revision: 2,
        ..chat
    };
    session.observe([attenuated.clone(), muted.clone()]);
    assert_eq!(session.position, 50.0);
    assert!(!session.reset_external);
    let external = RouteReading {
        gains: vec![0.55],
        revision: 3,
        ..attenuated
    };
    session.observe([external.clone(), muted.clone()]);
    assert_eq!(session.position, 0.0);
    assert!(session.reset_external);
    assert_eq!(session.references[0], vec![0.55]);
    session.observe([
        RouteReading {
            instance: 3,
            ..external
        },
        muted,
    ]);
    assert_eq!(session.position, 0.0);
    assert!(!session.reset_external);
}

#[cfg(test)]
#[test]
fn only_a_route_still_as_the_balance_left_it_is_owed_its_volume() {
    let reading = |instance, revision, gain: f64| RouteReading {
        instance,
        revision,
        gains: vec![gain, gain / 2.0],
        muted: false,
    };
    let owed =
        |session: &BalanceSession| PairRoute::ALL.map(|r| session.owed(r).map(|gains| gains[0]));
    let start = [reading(1, 1, 0.8), reading(2, 1, 0.6)];
    let references = start.clone().map(|route| route.gains);
    let centred = BalanceSession::new(start.clone());
    assert_eq!(owed(&centred), [None, None]);

    let mut ended = centred.clone();
    ended.confirm(
        100,
        references.clone(),
        [reading(1, 2, 0.0), start[1].clone()],
    );
    assert_eq!(owed(&ended), [Some(0.8), None]);
    // Back to the centre, nothing is owed.
    let mut home = ended.clone();
    home.confirm(0, references.clone(), start.clone());
    assert_eq!(owed(&home), [None, None]);

    // The volume keys change Chat: the balance ends, Game is still owed.
    let mut other = ended.clone();
    other.observe([reading(1, 2, 0.0), reading(2, 2, 0.3)]);
    assert_eq!((other.position, owed(&other)), (0.0, [Some(0.8), None]));
    // Chat changes instance: the same.
    other.observe([reading(1, 2, 0.0), reading(5, 1, 0.3)]);
    assert_eq!(owed(&other), [Some(0.8), None]);
    // A volume chosen in Alloy, even the one already there.
    let mut chosen = other.clone();
    chosen.keep(PairRoute::Game);
    assert_eq!(owed(&chosen), [None, None]);
    // Another program changes Game, or Game is a new instance.
    for game in [reading(1, 3, 0.2), reading(7, 1, 0.0)] {
        let mut changed = other.clone();
        changed.observe([game, reading(5, 1, 0.3)]);
        assert_eq!(owed(&changed), [None, None]);
        // Returning later to the same gain does not bring the debt back.
        changed.observe([reading(1, 9, 0.0), reading(5, 1, 0.3)]);
        assert_eq!(owed(&changed), [None, None]);
    }

    // Written without an answer: the effect seen later is still the balance's.
    let targets = mix_gains(&references[0], &references[1], 50).unwrap();
    let mut lost = centred;
    lost.send(&references, &targets);
    lost.observe([reading(1, 2, 0.4), start[1].clone()]);
    assert_eq!(owed(&lost), [Some(0.8), None]);
    lost.observe([reading(1, 3, 0.5), start[1].clone()]);
    assert_eq!(owed(&lost), [None, None]);
    // The same gain, after a reading in which the request had no effect, is not.
    for game in [reading(1, 1, 0.8), reading(1, 2, 0.5)] {
        let mut failed = BalanceSession::new(start.clone());
        failed.send(&references, &targets);
        failed.observe([game, start[1].clone()]);
        failed.observe([reading(1, 3, 0.4), start[1].clone()]);
        assert_eq!(owed(&failed), [None, None]);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairRoute {
    Game,
    Chat,
}

impl PairRoute {
    const ALL: [Self; 2] = [Self::Game, Self::Chat];
    fn index(self) -> usize {
        match self {
            Self::Game => 0,
            Self::Chat => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    Unavailable,
    Conflict,
    Timeout,
    Unconfirmed,
}

pub trait PairWriter {
    fn read_pair(&mut self, deadline: Instant) -> Result<[RouteReading; 2], WriteError>;

    /// Revalidate both endpoints in the writer's own context immediately before sending.
    /// Return the affected route after a correlated event or readback. An ACK is not a reading.
    fn write_gain(
        &mut self,
        route: PairRoute,
        expected: &[RouteReading; 2],
        gains: &[f64],
        deadline: Instant,
    ) -> Result<RouteReading, WriteError>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum PairOutcome {
    Confirmed([RouteReading; 2]),
    Restored([RouteReading; 2]),
    Partial(Option<[RouteReading; 2]>),
    Conflict,
}

pub fn apply_pair(
    writer: &mut impl PairWriter,
    original: &[RouteReading; 2],
    targets: &[Vec<f64>; 2],
    now: Instant,
) -> PairOutcome {
    let deadline = now + BALANCE_BUDGET;
    if original[0].instance == original[1].instance
        || original
            .iter()
            .zip(targets)
            .any(|(old, new)| !old.valid() || !valid_channels(new) || old.gains.len() != new.len())
        || !writer
            .read_pair(deadline)
            .is_ok_and(|current| current == *original)
    {
        return PairOutcome::Conflict;
    }

    let mut expected = original.clone();
    let mut changed = [false; 2];
    for route in PairRoute::ALL {
        let index = route.index();
        if same_gains(&expected[index].gains, &targets[index]) {
            continue;
        }
        match writer.write_gain(route, &expected, &targets[index], deadline) {
            Ok(confirmed)
                if confirmed.valid()
                    && confirmed.instance == expected[index].instance
                    && confirmed.revision != expected[index].revision
                    && confirmed.muted == expected[index].muted
                    && same_gains(&confirmed.gains, &targets[index]) =>
            {
                expected[index] = confirmed;
                changed[index] = true;
            }
            _ => return rollback_pair(writer, original, &expected, changed, deadline),
        }
    }
    match writer.read_pair(deadline) {
        Ok(current) if current == expected => PairOutcome::Confirmed(current),
        Ok(current) => PairOutcome::Partial(Some(current)),
        Err(_) => PairOutcome::Partial(None),
    }
}

fn rollback_pair(
    writer: &mut impl PairWriter,
    original: &[RouteReading; 2],
    expected: &[RouteReading; 2],
    changed: [bool; 2],
    deadline: Instant,
) -> PairOutcome {
    let Ok(mut current) = writer.read_pair(deadline) else {
        return PairOutcome::Partial(None);
    };
    // Any revision change, mute change or endpoint replacement makes ownership inconclusive.
    if current
        .iter()
        .zip(expected)
        .any(|(live, known)| !live.unchanged_from(known))
    {
        return PairOutcome::Partial(Some(current));
    }
    for route in PairRoute::ALL {
        let index = route.index();
        if !changed[index] {
            continue;
        }
        let Ok(restored) = writer.write_gain(route, &current, &original[index].gains, deadline)
        else {
            return PairOutcome::Partial(writer.read_pair(deadline).ok());
        };
        if restored.instance != original[index].instance
            || restored.revision == current[index].revision
            || restored.muted != original[index].muted
            || !same_gains(&restored.gains, &original[index].gains)
        {
            return PairOutcome::Partial(writer.read_pair(deadline).ok());
        }
        current[index] = restored;
    }
    match writer.read_pair(deadline) {
        Ok(actual) if actual == current => PairOutcome::Restored(actual),
        result => PairOutcome::Partial(result.ok()),
    }
}

/// Meter calculation used by synthetic tests. No capture or buffering is done here.
#[derive(Debug, Clone, Copy)]
pub struct Meter {
    level: f64,
    clip_until: Option<Instant>,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            level: -60.0,
            clip_until: None,
        }
    }
}

impl Meter {
    pub fn update(&mut self, samples: &[f32], elapsed: Duration, now: Instant) -> (f64, bool) {
        let peak = samples
            .iter()
            .filter(|sample| sample.is_finite())
            .map(|sample| f64::from(sample.abs()))
            .fold(0.0, f64::max);
        let measured = if peak > 0.0 {
            (20.0 * peak.log10()).clamp(-60.0, 0.0)
        } else {
            -60.0
        };
        self.level = measured.max(self.level - 24.0 * elapsed.as_secs_f64());
        if peak >= 1.0 {
            self.clip_until = now.checked_add(Duration::from_secs(1));
        }
        (self.level, self.clip_until.is_some_and(|until| now < until))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_proportions_and_zero_recovery_are_linear() {
        assert_eq!(resize_channels(&[1.2, 0.6], None, 80), Some(vec![0.8, 0.4]));
        assert_eq!(
            resize_channels(&[0.0, 0.0], Some(&[0.8, 0.4]), 60),
            Some(vec![0.6, 0.3])
        );
        assert_eq!(resize_channels(&[0.0, 0.0], None, 60), Some(vec![0.6; 2]));
        assert_eq!(resize_channels(&[0.7], None, 0), Some(vec![0.0]));
        assert_eq!(resize_channels(&[0.7], None, 101), None);
        assert_eq!(resize_channels(&[f64::NAN], None, 0), None);
    }

    #[test]
    fn balance_preserves_reference_and_never_boosts() {
        for (position, game, chat) in [
            (-100, 0.8, 0.0),
            (-50, 0.8, 0.3),
            (0, 0.8, 0.6),
            (50, 0.4, 0.6),
            (100, 0.0, 0.6),
        ] {
            assert_eq!(
                mix_gains(&[0.8, 0.4], &[0.6], position),
                Some([vec![game, game / 2.0], vec![chat]])
            );
        }
        assert!(mix_gains(&[0.8], &[], 0).is_none());
        assert!(mix_gains(&[0.8], &[0.6], -101).is_none());
    }

    struct Fake {
        state: [RouteReading; 2],
        reject_chat: bool,
        external: bool,
        replacement: bool,
        writes: Vec<PairRoute>,
    }

    impl PairWriter for Fake {
        fn read_pair(&mut self, _: Instant) -> Result<[RouteReading; 2], WriteError> {
            Ok(self.state.clone())
        }

        fn write_gain(
            &mut self,
            route: PairRoute,
            expected: &[RouteReading; 2],
            gains: &[f64],
            _: Instant,
        ) -> Result<RouteReading, WriteError> {
            if self.state != *expected {
                return Err(WriteError::Conflict);
            }
            self.writes.push(route);
            if route == PairRoute::Chat && self.reject_chat {
                if self.external {
                    self.state[0].gains = vec![0.23];
                    self.state[0].revision += 1;
                }
                if self.replacement {
                    self.state[0].instance = 6;
                }
                return Err(WriteError::Unavailable);
            }
            let reading = &mut self.state[route.index()];
            reading.gains = gains.to_vec();
            reading.revision += 1;
            Ok(reading.clone())
        }
    }

    #[test]
    fn failed_second_write_restores_only_unchanged_confirmed_instance() {
        for (external, replacement, restores) in [
            (false, false, true),
            (true, false, false),
            (false, true, false),
        ] {
            let original = [
                RouteReading {
                    instance: 1,
                    revision: 1,
                    gains: vec![0.8],
                    muted: true,
                },
                RouteReading {
                    instance: 2,
                    revision: 3,
                    gains: vec![0.6],
                    muted: false,
                },
            ];
            let mut fake = Fake {
                state: original.clone(),
                reject_chat: true,
                external,
                replacement,
                writes: Vec::new(),
            };
            let result = apply_pair(
                &mut fake,
                &original,
                &[vec![0.0], vec![0.2]],
                Instant::now(),
            );
            if restores {
                assert!(matches!(result, PairOutcome::Restored(_)));
                assert_eq!(
                    fake.writes,
                    [PairRoute::Game, PairRoute::Chat, PairRoute::Game]
                );
                assert_eq!(fake.state[0].gains, vec![0.8]);
            } else {
                assert!(matches!(result, PairOutcome::Partial(_)));
                assert_eq!(fake.writes, [PairRoute::Game, PairRoute::Chat]);
            }
            assert!(fake.state[0].muted);
        }
    }

    #[test]
    fn digital_silence_attacks_and_recovers_with_clip_hold() {
        let now = Instant::now();
        let mut meter = Meter::default();
        assert_eq!(
            meter.update(&[0.0], Duration::from_millis(50), now),
            (-60.0, false)
        );
        assert_eq!(
            meter.update(&[-1.0], Duration::from_millis(50), now),
            (0.0, true)
        );
        let (fall, clipped) = meter.update(
            &[0.0],
            Duration::from_millis(50),
            now + Duration::from_millis(50),
        );
        assert!((fall + 1.2).abs() < 1e-9);
        assert!(clipped);
        assert_eq!(
            meter.update(&[], Duration::from_secs(3), now + Duration::from_secs(3)),
            (-60.0, false)
        );
    }
}
