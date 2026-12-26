//! A mouse in memory, for the demonstration and the tests. It keeps the rules
//! measured on the bench: an adjustment is accepted only in host mode, it is
//! lost on the way back to onboard, and there the first level is in use.

use super::{
    DexLink, Level,
    profile::{Profile, SECTOR, Sector},
    session::{Fault, Mode, Mouse, WriteStop},
};

/// The factory values, with a recognizable pattern in the bytes that Alloy
/// does not interpret.
pub fn factory_sector() -> Sector {
    let mut sector: Sector = std::array::from_fn(|index| (index % 251) as u8);
    sector[..4].copy_from_slice(&[6, 3, 0, 0]);
    for (index, dpi) in [800_u16, 1_200, 1_600, 2_400, 3_200].iter().enumerate() {
        let [low, high] = dpi.to_le_bytes();
        let at = 4 + index * 5;
        sector[at..at + 5].copy_from_slice(&[low, high, low, high, 2]);
    }
    // The checksum is the reflection-free CRC of the 253 bytes before it.
    let mut crc = 0xffff_u16;
    for byte in &sector[..SECTOR - 2] {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = crc << 1 ^ if crc & 0x8000 == 0 { 0 } else { 0x1021 };
        }
    }
    sector[SECTOR - 2..].copy_from_slice(&crc.to_be_bytes());
    sector
}

/// What goes wrong in the next write of the sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteFault {
    /// Refused before anything changed.
    Refused,
    /// Stored, but the confirmation never arrived.
    Unanswered,
    /// Interrupted halfway: neither the old nor the new image.
    Torn,
    /// Interrupted before the memory changed, with the write still open.
    Open,
}

#[derive(Debug, Clone)]
pub struct SimulatedMouse {
    pub link: DexLink,
    pub answers: bool,
    pub sector: Sector,
    pub mode: Mode,
    pub sensor: Level,
    pub rate: u8,
    pub write_fault: Option<WriteFault>,
    /// The mouse accepts the adjustment and keeps the previous value.
    pub ignores_changes: bool,
    pub backups: Vec<Sector>,
    pub writes: usize,
}

impl SimulatedMouse {
    pub fn new(link: DexLink) -> Self {
        let mut mouse = Self {
            link,
            answers: true,
            sector: factory_sector(),
            mode: Mode::Onboard,
            sensor: Level { x: 0, y: 0, lod: 0 },
            rate: 0,
            write_fault: None,
            ignores_changes: false,
            backups: Vec::new(),
            writes: 0,
        };
        mouse.load_onboard();
        mouse
    }

    /// The mouse leaves host mode by itself, as after minutes without use.
    pub fn fall_back(&mut self) {
        self.mode = Mode::Onboard;
        self.load_onboard();
    }

    fn load_onboard(&mut self) {
        if let Some(profile) = Profile::read(&self.sector) {
            self.sensor = profile.levels[0];
            self.rate = profile.rate(self.link);
        }
    }

    fn answer<T>(&self, value: T) -> Result<T, Fault> {
        if self.answers { Ok(value) } else { Err(Fault) }
    }

    fn accepts(&self) -> Result<bool, Fault> {
        if self.answers && self.mode == Mode::Host {
            Ok(!self.ignores_changes)
        } else {
            Err(Fault)
        }
    }
}

impl Mouse for SimulatedMouse {
    fn link(&mut self) -> Result<DexLink, Fault> {
        self.answer(self.link)
    }

    fn mode(&mut self) -> Result<Mode, Fault> {
        self.answer(self.mode)
    }

    fn set_mode(&mut self, mode: Mode) -> Result<(), Fault> {
        self.answer(())?;
        self.mode = mode;
        if mode == Mode::Onboard {
            self.load_onboard();
        }
        Ok(())
    }

    fn sensor(&mut self) -> Result<Level, Fault> {
        self.answer(self.sensor)
    }

    fn set_sensor(&mut self, level: Level) -> Result<(), Fault> {
        if self.accepts()? {
            self.sensor = level;
        }
        Ok(())
    }

    fn rate(&mut self) -> Result<u8, Fault> {
        self.answer(self.rate)
    }

    fn set_rate(&mut self, index: u8) -> Result<(), Fault> {
        if self.accepts()? {
            self.rate = index;
        }
        Ok(())
    }

    fn sector(&mut self) -> Result<Sector, Fault> {
        self.answer(self.sector)
    }

    fn keep_backup(&mut self, sector: &Sector, _: &Sector) -> Result<(), Fault> {
        self.backups.push(*sector);
        Ok(())
    }

    fn write_sector(&mut self, sector: &Sector) -> Result<(), WriteStop> {
        self.answer(()).map_err(|_| WriteStop::Interrupted)?;
        self.writes += 1;
        let fault = self.write_fault.take();
        match fault {
            Some(WriteFault::Refused) => return Err(WriteStop::Refused),
            Some(WriteFault::Open) => return Err(WriteStop::Interrupted),
            Some(WriteFault::Torn) => {
                self.sector[..32].copy_from_slice(&sector[..32]);
                self.sector[SECTOR - 1] ^= 0xff;
            }
            Some(WriteFault::Unanswered) | None => self.sector = *sector,
        }
        if self.mode == Mode::Onboard {
            self.load_onboard();
        }
        if fault.is_some() {
            Err(WriteStop::Interrupted)
        } else {
            Ok(())
        }
    }
}
