//! Live adjustment and explicit save of the DEX, over any transport.
//!
//! The mouse takes adjustments only in host mode and leaves it by itself after
//! minutes without use, going back to the first level of its memory. Nothing
//! is reapplied then: the pending values stay in the draft until the person
//! selects a level, adjusts something or saves.

use super::{
    DexIntent, DexLevel, DexLink, DexSave, DexSettings, LEVELS, LODS, Level, dpi_allowed,
    profile::{Profile, Sector},
    rate_hz,
};

/// The mouse refused, did not answer or answered something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The memory of the mouse is in charge. Adjustments are refused.
    Onboard,
    Host,
}

/// What the session needs from a mouse whose identity was already confirmed.
/// Every call is one exchange with a finite wait and is never repeated.
pub trait Mouse {
    fn link(&mut self) -> Result<DexLink, Fault>;
    fn mode(&mut self) -> Result<Mode, Fault>;
    fn set_mode(&mut self, mode: Mode) -> Result<(), Fault>;
    fn sensor(&mut self) -> Result<Level, Fault>;
    fn set_sensor(&mut self, level: Level) -> Result<(), Fault>;
    fn rate(&mut self) -> Result<u8, Fault>;
    fn set_rate(&mut self, index: u8) -> Result<(), Fault>;
    /// The sector of the active profile.
    fn sector(&mut self) -> Result<Sector, Fault>;
    /// Keeps the image and the one that will replace it durably. Without it the
    /// sector is not written.
    fn keep_backup(&mut self, sector: &Sector, next: &Sector) -> Result<(), Fault>;
    fn write_sector(&mut self, sector: &Sector) -> Result<(), WriteStop>;
}

/// Where a write that was not confirmed stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteStop {
    /// Before the mouse accepted anything.
    Refused,
    /// After the mouse may have started it, with the write still open.
    Open,
    /// At the last part: the mouse had everything and may have stored it.
    Closing,
}

/// Which points the save may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveGate {
    /// Nothing. The real mouse without the grant of the process.
    Closed,
    /// Only what the bench had covered before the rehearsal of the levels. The
    /// demonstration still shows the levels it blocks.
    Proven,
    /// Every point, as in the rehearsal of the levels on the real mouse (D96).
    Released,
}

impl SaveGate {
    /// Whether a level can be saved with these fields changed. `Proven`
    /// covers X, Y and LOD of the first level on both links, and X of the
    /// second one by cable (D59 to D95).
    fn allows(self, index: usize, stored: Level, next: Level, link: DexLink) -> bool {
        self == Self::Released
            || match index {
                0 => true,
                1 => link == DexLink::Cable && (stored.y, stored.lod) == (next.y, next.lod),
                _ => stored == next,
            }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeError {
    /// Not a change of what is shown. Nothing was sent.
    Rejected,
    /// The mouse did not confirm it.
    Unconfirmed,
}

impl From<Fault> for ChangeError {
    fn from(_: Fault) -> Self {
        Self::Unconfirmed
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    gate: SaveGate,
    link: DexLink,
    sector: Sector,
    stored: Profile,
    draft: Profile,
    selected: usize,
    save: DexSave,
}

impl Session {
    /// Reads the mouse. Sends no change.
    pub fn open(mouse: &mut impl Mouse, gate: SaveGate) -> Result<Self, Fault> {
        let link = mouse.link()?;
        let (sector, stored) = stable_profile(mouse)?;
        let mut session = Self {
            gate,
            link,
            sector,
            stored,
            draft: stored,
            selected: 0,
            save: DexSave::Idle,
        };
        session.follow(mouse, closest_level)?;
        Ok(session)
    }

    pub fn link(&self) -> DexLink {
        self.link
    }

    pub fn save_state(&self) -> DexSave {
        self.save
    }

    pub fn settings(&self) -> DexSettings {
        let rate = self.draft.rate(self.link);
        DexSettings {
            levels: std::iter::zip(self.draft.levels, self.stored.levels)
                .map(|(level, stored)| DexLevel {
                    x: level.x,
                    y: level.y,
                    lod: level.lod,
                    pending: level != stored,
                })
                .collect(),
            selected: self.selected as u8,
            rate: rate_hz(rate),
            rate_pending: rate != self.stored.rate(self.link),
            rates: self.link.rates(),
            savable: self.savable().is_some(),
        }
    }

    /// Shows what is in use. Outside the memory, in host mode, the values come
    /// only from the mouse: they enter the draft, over what was pending there.
    /// `owner` says whose values they are when no level has them.
    fn follow(
        &mut self,
        mouse: &mut impl Mouse,
        owner: impl FnOnce(&Self, Level) -> usize,
    ) -> Result<(), Fault> {
        let Some((level, rate)) = adjusted(mouse)? else {
            self.selected = level_in_use(&self.stored, mouse.sensor()?);
            return Ok(());
        };
        let known = dpi_allowed(level.x)
            && dpi_allowed(level.y)
            && LODS.contains(&level.lod)
            && self.link.rate_index(rate_hz(rate)).is_some();
        if !known {
            return Err(Fault);
        }
        if self.draft.levels[self.selected] != level {
            let same = self.draft.levels.iter().position(|other| *other == level);
            self.selected = same.unwrap_or_else(|| owner(self, level));
            self.draft.levels[self.selected] = level;
        }
        self.draft.set_rate(self.link, rate);
        Ok(())
    }

    /// Reads the mouse again. Sends no change and keeps what is pending, except
    /// where the mouse uses something else.
    pub fn refresh(&mut self, mouse: &mut impl Mouse) -> Result<(), Fault> {
        let link = mouse.link()?;
        if self.save == DexSave::Unconfirmed {
            self.link = link;
            return Ok(());
        }
        let (sector, stored) = stable_profile(mouse)?;
        for index in 0..LEVELS {
            if self.draft.levels[index] == self.stored.levels[index] {
                self.draft.levels[index] = stored.levels[index];
            }
        }
        for link in [DexLink::Cable, DexLink::Receiver] {
            if self.draft.rate(link) == self.stored.rate(link) {
                self.draft.set_rate(link, stored.rate(link));
            }
        }
        (self.link, self.sector, self.stored) = (link, sector, stored);
        // A gesture that was not confirmed can only have changed this level.
        self.follow(mouse, |session, _| session.selected)
    }

    /// Applies one finished gesture at once, without touching the memory.
    pub fn change(&mut self, mouse: &mut impl Mouse, intent: DexIntent) -> Result<(), ChangeError> {
        if self.save == DexSave::Unconfirmed {
            return Err(ChangeError::Rejected);
        }
        let mut draft = self.draft;
        let mut selected = self.selected;
        let shown = |level: u8| {
            (usize::from(level) == selected)
                .then_some(selected)
                .ok_or(ChangeError::Rejected)
        };
        match intent {
            DexIntent::SelectLevel { level } if usize::from(level) < LEVELS => {
                selected = level.into();
            }
            DexIntent::Dpi { level, x, y } if dpi_allowed(x) && dpi_allowed(y) => {
                let level = &mut draft.levels[shown(level)?];
                (level.x, level.y) = (x, y);
            }
            DexIntent::Lod { level, lod } if LODS.contains(&lod) => {
                draft.levels[shown(level)?].lod = lod;
            }
            DexIntent::Rate { hz } => {
                let index = self.link.rate_index(hz).ok_or(ChangeError::Rejected)?;
                draft.set_rate(self.link, index);
            }
            _ => return Err(ChangeError::Rejected),
        }
        if mouse.link()? != self.link {
            return Err(ChangeError::Unconfirmed);
        }
        make_live(mouse, draft.levels[selected], draft.rate(self.link))?;
        (self.draft, self.selected) = (draft, selected);
        if self.save == DexSave::Failed {
            self.save = DexSave::Idle;
        }
        Ok(())
    }

    /// The memory after a save: what is pending and may be written. A level
    /// goes whole or not at all. `None` when nothing would change.
    fn savable(&self) -> Option<Profile> {
        if self.save == DexSave::Unconfirmed || self.gate == SaveGate::Closed {
            return None;
        }
        let mut next = self.stored;
        for (index, level) in self.draft.levels.into_iter().enumerate() {
            let stored = self.stored.levels[index];
            if self.gate.allows(index, stored, level, self.link) {
                next.levels[index] = level;
            }
        }
        next.set_rate(self.link, self.draft.rate(self.link));
        (next != self.stored).then_some(next)
    }

    /// Writes the pending values to the memory, once, and rereads it. Never
    /// sends the sector again and never restores the backup by itself.
    /// The outcome is in `save_state`; an error means the adjustments may not be
    /// live any more.
    pub fn save(&mut self, mouse: &mut impl Mouse) -> Result<(), Fault> {
        let Some(next) = self.savable() else {
            return Ok(());
        };
        self.save = DexSave::Failed;
        let host = mouse.mode()? == Mode::Host;
        let candidate = next.write(&self.sector);
        if mouse.link()? != self.link || stable_sector(mouse)? != self.sector {
            return Err(Fault);
        }
        mouse.keep_backup(&self.sector, &candidate)?;
        // The bench wrote the sector only in onboard mode.
        if host {
            mouse.set_mode(Mode::Onboard)?;
        }
        if mouse.mode()? != Mode::Onboard {
            return Err(Fault);
        }
        let written = mouse.write_sector(&candidate);
        // Nothing else is sent while the write may be open, not even a reading:
        // the bench never read this mouse in that state.
        if written == Err(WriteStop::Open) {
            self.save = DexSave::Unconfirmed;
            return Err(Fault);
        }
        // The answer alone proves nothing: the memory decides. A write that did
        // not confirm its end is over only if the memory has the new image.
        match stable_sector(mouse) {
            Ok(sector) if sector == candidate => {
                (self.sector, self.stored) = (candidate, next);
                self.save = DexSave::Idle;
            }
            Ok(sector) if sector == self.sector && written != Err(WriteStop::Closing) => {}
            _ => {
                self.save = DexSave::Unconfirmed;
                return Err(Fault);
            }
        }
        if host {
            make_live(
                mouse,
                self.draft.levels[self.selected],
                self.draft.rate(self.link),
            )
        } else {
            self.selected = level_in_use(&self.stored, mouse.sensor()?);
            Ok(())
        }
    }
}

/// Puts these values in use and confirms them by reading.
fn make_live(mouse: &mut impl Mouse, level: Level, rate: u8) -> Result<(), Fault> {
    if mouse.mode()? != Mode::Host {
        mouse.set_mode(Mode::Host)?;
        if mouse.mode()? != Mode::Host {
            return Err(Fault);
        }
    }
    if mouse.sensor()? != level {
        mouse.set_sensor(level)?;
    }
    if mouse.rate()? != rate {
        mouse.set_rate(rate)?;
    }
    let live = mouse.sensor()? == level && mouse.rate()? == rate;
    if live { Ok(()) } else { Err(Fault) }
}

/// Two equal readings in a row.
fn stable_sector(mouse: &mut impl Mouse) -> Result<Sector, Fault> {
    let first = mouse.sector()?;
    if mouse.sector()? == first {
        Ok(first)
    } else {
        Err(Fault)
    }
}

fn stable_profile(mouse: &mut impl Mouse) -> Result<(Sector, Profile), Fault> {
    let sector = stable_sector(mouse)?;
    Ok((sector, Profile::read(&sector).ok_or(Fault)?))
}

/// The sensor and the rate in host mode, or `None` in onboard mode. The mouse
/// may leave host mode by itself between two answers.
fn adjusted(mouse: &mut impl Mouse) -> Result<Option<(Level, u8)>, Fault> {
    if mouse.mode()? != Mode::Host {
        return Ok(None);
    }
    let live = (mouse.sensor()?, mouse.rate()?);
    Ok((mouse.mode()? == Mode::Host).then_some(live))
}

/// The level with the nearest DPI, the first one in a tie. The mouse does not
/// say which level was adjusted before Alloy opened.
fn closest_level(session: &Session, level: Level) -> usize {
    let distance =
        |other: &Level| u32::from(other.x.abs_diff(level.x)) + u32::from(other.y.abs_diff(level.y));
    (0..LEVELS)
        .min_by_key(|index| distance(&session.stored.levels[*index]))
        .unwrap_or(0)
}

/// The level with the values of the sensor; the first one, used when the mouse
/// turns on, if none has them.
fn level_in_use(profile: &Profile, sensor: Level) -> usize {
    profile
        .levels
        .iter()
        .position(|level| *level == sensor)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dex::fixture::{SimulatedMouse, WriteFault, factory_sector};

    fn start(link: DexLink, gate: SaveGate) -> (SimulatedMouse, Session) {
        let mut mouse = SimulatedMouse::new(link);
        let session = Session::open(&mut mouse, gate).unwrap();
        (mouse, session)
    }

    fn dpi(level: u8, value: u16) -> DexIntent {
        DexIntent::Dpi {
            level,
            x: value,
            y: value,
        }
    }

    #[test]
    fn opening_and_refreshing_send_no_change() {
        let (mut mouse, mut session) = start(DexLink::Receiver, SaveGate::Proven);
        session.refresh(&mut mouse).unwrap();
        assert_eq!((mouse.mode, mouse.writes), (Mode::Onboard, 0));
        let settings = session.settings();
        assert_eq!((settings.selected, settings.rate), (0, 8_000));
        assert!(!settings.savable && !settings.rate_pending);
        assert!(settings.levels.iter().all(|level| !level.pending));
    }

    #[test]
    fn an_adjustment_is_live_at_once_and_never_reaches_the_memory() {
        let (mut mouse, mut session) = start(DexLink::Receiver, SaveGate::Released);
        for intent in [
            DexIntent::SelectLevel { level: 2 },
            DexIntent::Dpi {
                level: 2,
                x: 1_650,
                y: 1_700,
            },
            DexIntent::Lod { level: 2, lod: 1 },
            DexIntent::Rate { hz: 4_000 },
        ] {
            session.change(&mut mouse, intent).unwrap();
        }
        let level = Level {
            x: 1_650,
            y: 1_700,
            lod: 1,
        };
        assert_eq!((mouse.sensor, mouse.rate), (level, 5));
        assert_eq!((mouse.sector, mouse.writes), (factory_sector(), 0));
        let settings = session.settings();
        assert!(settings.rate_pending && settings.savable);
        let pending: Vec<_> = settings.levels.iter().map(|level| level.pending).collect();
        assert_eq!(pending, [false, false, true, false, false]);
    }

    #[test]
    fn selecting_a_level_or_undoing_a_change_leaves_nothing_pending() {
        let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Proven);
        session.change(&mut mouse, dpi(0, 850)).unwrap();
        session.change(&mut mouse, dpi(0, 800)).unwrap();
        session
            .change(&mut mouse, DexIntent::SelectLevel { level: 4 })
            .unwrap();
        assert_eq!(mouse.sensor.x, 3_200);
        assert!(!session.settings().savable);
    }

    #[test]
    fn values_outside_the_domain_or_of_another_level_are_not_sent() {
        let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Released);
        for intent in [
            dpi(0, 801),
            dpi(1, 1_200),
            DexIntent::Lod { level: 0, lod: 0 },
            DexIntent::Rate { hz: 8_000 },
            DexIntent::SelectLevel { level: 5 },
        ] {
            let result = session.change(&mut mouse, intent);
            assert_eq!(result, Err(ChangeError::Rejected), "{intent:?}");
        }
        assert_eq!(mouse.mode, Mode::Onboard);
    }

    #[test]
    fn a_change_the_mouse_did_not_take_is_not_shown() {
        let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Proven);
        mouse.ignores_changes = true;
        let result = session.change(&mut mouse, dpi(0, 850));
        assert_eq!(result, Err(ChangeError::Unconfirmed));
        assert_eq!(session.settings().levels[0].x, 800);
    }

    #[test]
    fn saving_keeps_a_backup_and_the_selected_level_in_use() {
        let (mut mouse, mut session) = start(DexLink::Receiver, SaveGate::Released);
        for intent in [
            dpi(0, 850),
            DexIntent::SelectLevel { level: 3 },
            DexIntent::Lod { level: 3, lod: 1 },
            DexIntent::Rate { hz: 1_000 },
        ] {
            session.change(&mut mouse, intent).unwrap();
        }
        session.save(&mut mouse).unwrap();
        assert_eq!(
            (mouse.writes, &mouse.backups[..]),
            (1, &[factory_sector()][..])
        );
        let stored = Profile::read(&mouse.sector).unwrap();
        assert_eq!((stored.levels[0].x, stored.levels[3].lod), (850, 1));
        assert_eq!(stored.rate(DexLink::Receiver), 3);
        assert_eq!(stored.rate(DexLink::Cable), 3);
        assert_eq!((mouse.mode, mouse.sensor), (Mode::Host, stored.levels[3]));
        let settings = session.settings();
        assert_eq!(session.save_state(), DexSave::Idle);
        assert!(!settings.savable && settings.selected == 3);
    }

    #[test]
    fn only_the_points_proven_on_the_bench_are_saved() {
        let x_only = DexIntent::Dpi {
            level: 1,
            x: 1_210,
            y: 1_200,
        };
        for (link, level, intent, saved) in [
            (DexLink::Cable, 0, dpi(0, 850), true),
            (
                DexLink::Receiver,
                0,
                DexIntent::Lod { level: 0, lod: 1 },
                true,
            ),
            (DexLink::Cable, 1, x_only, true),
            (DexLink::Receiver, 1, x_only, false),
            (DexLink::Cable, 1, dpi(1, 1_210), false),
            (
                DexLink::Cable,
                1,
                DexIntent::Lod { level: 1, lod: 1 },
                false,
            ),
            (DexLink::Cable, 2, dpi(2, 1_650), false),
            (
                DexLink::Cable,
                4,
                DexIntent::Lod { level: 4, lod: 1 },
                false,
            ),
        ] {
            let (mut mouse, mut session) = start(link, SaveGate::Proven);
            session
                .change(&mut mouse, DexIntent::SelectLevel { level })
                .unwrap();
            session.change(&mut mouse, intent).unwrap();
            assert_eq!(session.settings().savable, saved, "{link:?} {intent:?}");
            session.save(&mut mouse).unwrap();
            assert_eq!(mouse.writes, usize::from(saved));
        }
    }

    #[test]
    fn a_blocked_level_stays_pending_while_the_rest_is_saved() {
        let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Proven);
        for intent in [
            dpi(0, 850),
            DexIntent::SelectLevel { level: 2 },
            dpi(2, 1_650),
        ] {
            session.change(&mut mouse, intent).unwrap();
        }
        session.save(&mut mouse).unwrap();
        let stored = Profile::read(&mouse.sector).unwrap();
        assert_eq!((stored.levels[0].x, stored.levels[2].x), (850, 1_600));
        let settings = session.settings();
        assert!(!settings.levels[0].pending && settings.levels[2].pending);
        assert!(!settings.savable);
        assert_eq!(mouse.sensor.x, 1_650, "o ajuste continua valendo");
    }

    #[test]
    fn the_memory_decides_how_a_save_ended() {
        for (fault, state, writable) in [
            (WriteFault::Refused, DexSave::Failed, true),
            (WriteFault::Unanswered, DexSave::Idle, false),
            (WriteFault::Torn, DexSave::Unconfirmed, false),
            (WriteFault::Open, DexSave::Unconfirmed, false),
        ] {
            let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Proven);
            session.change(&mut mouse, dpi(0, 850)).unwrap();
            mouse.write_fault = Some(fault);
            let _ = session.save(&mut mouse);
            assert_eq!(session.save_state(), state, "{fault:?}");
            assert_eq!(session.settings().savable, writable);
            assert_eq!(mouse.writes, 1, "o setor nunca é reenviado");
            if state == DexSave::Unconfirmed {
                let result = session.change(&mut mouse, dpi(0, 900));
                assert_eq!(result, Err(ChangeError::Rejected));
                session.save(&mut mouse).unwrap();
                session.refresh(&mut mouse).unwrap();
                assert_eq!((session.save_state(), mouse.writes), (state, 1));
            }
        }
    }

    #[test]
    fn a_memory_changed_elsewhere_is_never_overwritten() {
        let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Proven);
        session.change(&mut mouse, dpi(0, 850)).unwrap();
        let mut other = Profile::read(&mouse.sector).unwrap();
        other.levels[4].x = 6_400;
        mouse.sector = other.write(&mouse.sector);
        assert_eq!(session.save(&mut mouse), Err(Fault));
        assert_eq!((session.save_state(), mouse.writes), (DexSave::Failed, 0));
        // The new reading keeps what was pending and allows another try.
        session.refresh(&mut mouse).unwrap();
        assert_eq!(session.settings().levels[4].x, 6_400);
        session.save(&mut mouse).unwrap();
        let stored = Profile::read(&mouse.sector).unwrap();
        assert_eq!((stored.levels[0].x, stored.levels[4].x), (850, 6_400));
    }

    #[test]
    fn going_back_to_onboard_reapplies_nothing_until_the_next_gesture() {
        let (mut mouse, mut session) = start(DexLink::Receiver, SaveGate::Proven);
        session
            .change(&mut mouse, DexIntent::SelectLevel { level: 2 })
            .unwrap();
        session.change(&mut mouse, dpi(2, 1_650)).unwrap();
        mouse.fall_back();
        session.refresh(&mut mouse).unwrap();
        assert_eq!((mouse.mode, mouse.sensor.x), (Mode::Onboard, 800));
        let settings = session.settings();
        assert_eq!(settings.selected, 0);
        assert!(settings.levels[2].pending);
        session
            .change(&mut mouse, DexIntent::SelectLevel { level: 2 })
            .unwrap();
        assert_eq!((mouse.mode, mouse.sensor.x), (Mode::Host, 1_650));
    }

    #[test]
    fn a_reading_shows_what_is_in_use_in_host_mode() {
        let edited = Level {
            x: 1_650,
            y: 1_700,
            lod: 1,
        };
        for link in [DexLink::Cable, DexLink::Receiver] {
            // Applied, without a confirmation: it belongs to the shown level.
            let (mut mouse, mut session) = start(link, SaveGate::Proven);
            session.change(&mut mouse, dpi(0, 900)).unwrap();
            (mouse.sensor, mouse.rate) = (edited, 2);
            session.refresh(&mut mouse).unwrap();
            let settings = session.settings();
            assert_eq!((settings.selected, settings.rate), (0, 500));
            assert_eq!((settings.levels[0].x, settings.levels[0].lod), (1_650, 1));
            assert!(settings.levels[0].pending && settings.rate_pending);
            // The values of another level mean that it is the one in use.
            mouse.sensor = session.stored.levels[3];
            session.refresh(&mut mouse).unwrap();
            assert_eq!(session.settings().selected, 3);
            assert!(!session.settings().levels[3].pending);

            // Adjusted before Alloy opened: the level with the nearest DPI.
            mouse.sensor = edited;
            let mut session = Session::open(&mut mouse, SaveGate::Proven).unwrap();
            let settings = session.settings();
            assert_eq!((settings.selected, settings.rate), (2, 500));
            let pending: Vec<_> = settings.levels.iter().map(|level| level.pending).collect();
            assert_eq!(pending, [false, false, true, false, false]);
            assert!(settings.rate_pending);
            // A gesture on the rate leaves the DPI alone.
            session
                .change(&mut mouse, DexIntent::Rate { hz: 250 })
                .unwrap();
            assert_eq!((mouse.sensor, mouse.rate, mouse.writes), (edited, 1, 0));
        }
    }

    #[test]
    fn a_value_alloy_does_not_offer_is_not_shown_as_another() {
        for (level, rate) in [
            (
                Level {
                    x: 801,
                    y: 800,
                    lod: 2,
                },
                3,
            ),
            (
                Level {
                    x: 800,
                    y: 800,
                    lod: 0,
                },
                3,
            ),
            (
                Level {
                    x: 800,
                    y: 800,
                    lod: 2,
                },
                4,
            ),
        ] {
            let (mut mouse, mut session) = start(DexLink::Cable, SaveGate::Proven);
            (mouse.mode, mouse.sensor, mouse.rate) = (Mode::Host, level, rate);
            assert_eq!(session.refresh(&mut mouse), Err(Fault));
            assert!(Session::open(&mut mouse, SaveGate::Proven).is_err());
        }
    }

    #[test]
    fn a_mouse_that_stops_answering_receives_nothing_else() {
        let (mut mouse, mut session) = start(DexLink::Receiver, SaveGate::Proven);
        session.change(&mut mouse, dpi(0, 850)).unwrap();
        mouse.answers = false;
        assert_eq!(session.refresh(&mut mouse), Err(Fault));
        assert_eq!(session.save(&mut mouse), Err(Fault));
        assert_eq!(mouse.writes, 0);
        mouse.answers = true;
        session.refresh(&mut mouse).unwrap();
        assert!(session.settings().levels[0].pending);
    }
}
