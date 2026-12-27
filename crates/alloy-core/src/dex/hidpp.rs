//! Reading, live adjustment and save of the DEX over HID++ 2.0, by cable or
//! through its receiver.
//!
//! Every request here was confirmed on the bench (`diagnosticos/logitech-dex`).
//! The queries of [`Query`] and [`Register`] are GETs. The ones of [`Setting`]
//! are lost when the mouse goes back to its memory. The ones of [`Write`]
//! replace the sector of the first profile, whole, and are sent only by
//! [`save_mouse`].

use super::{
    DexIdentity, DexIntent, DexLink, DexSave, DexSettings, Level,
    profile::{SECTOR, Sector},
    session::{ChangeError, Fault, Mode, Mouse, SaveGate, Session, WriteStop},
};
use crate::astro::BatteryPower;
use std::time::Duration;

const SHORT: u8 = 0x10;
const LONG: u8 = 0x11;
pub const SHORT_SIZE: usize = 7;
pub const LONG_SIZE: usize = 20;
/// Marks the answers to this application among those of other programs.
const SOFTWARE: u8 = 0x0b;
/// The receiver itself, and also the mouse when it is on the cable.
const SELF_TARGET: u8 = 0xff;
/// The mouse in the first pairing slot of the receiver.
const SLOT_TARGET: u8 = 1;
/// Wireless product ID of the DEX. The receiver is sold with other mice too.
const WIRELESS_ID: [u8; 2] = [0x40, 0xb8];
/// Wireless and USB product IDs of the DEX, as its identity feature has them.
const MODEL: [u8; 6] = [0x40, 0xb8, 0xc0, 0xa0, 0, 0];
const TRANSPORTS: u8 = 0x0c;
/// Memory layout whose profile format the bench decoded (format 7).
const LAYOUT: [u8; 9] = [1, 7, 1, 5, 1, 5, 0x10, 0, 0xff];
/// Sector that lists the profiles, four bytes for each one.
const DIRECTORY: u16 = 0;
/// Sector of the first profile, the only one read and written on the bench.
const ACTIVE_PROFILE: u16 = 1;
const PROFILES: u8 = 5;
const BLOCK: usize = 16;
/// The two modes, as the mouse has them.
const ONBOARD: u8 = 1;
const HOST: u8 = 2;
/// What the bench waited after changing the mode, before the next query.
const MODE_SETTLES: Duration = Duration::from_millis(300);
/// Between the two readings of the battery before a save.
const CHARGE_SETTLES: Duration = Duration::from_millis(500);
/// The versions whose memory the bench wrote (D47 to D95).
const WRITTEN_MOUSE: [&str; 2] = ["MPM 37.03.0007", "BL2 38.03.0007"];
const WRITTEN_RECEIVER: &str = "07.02.B0011";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Asleep, off, out of reach or on the other link.
    Unanswered,
    /// The mouse or the receiver refused the query, with its error code.
    Refused(u8),
    /// Another model, or an answer that does not have the known format.
    Unexpected,
    Disconnected,
    PermissionDenied,
    /// Another process holds the device.
    Busy,
    /// A write of this connection was not confirmed.
    Blocked,
    /// Not enough charge to write the memory.
    LowBattery,
    Io,
}

/// Parameters of an answer. What a shorter report does not have is zero.
pub type Reply = [u8; BLOCK];

/// One query, ready to send. Only this module creates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    bytes: [u8; LONG_SIZE],
    length: usize,
    answer: (u8, usize),
    writes_memory: bool,
}

impl Request {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    /// Part of a write that cannot stop halfway, with a longer wait.
    pub fn writes_memory(&self) -> bool {
        self.writes_memory
    }

    /// The outcome in this report, or `None` when it answers something else:
    /// movement, a notification or the query of another program.
    pub fn answer(&self, report: &[u8]) -> Option<Result<Reply, Failure>> {
        let (&id, body) = report.split_first()?;
        let [target, index, function, parameter] = *self.bytes[1..].first_chunk()?;
        if !matches!(id, SHORT | LONG) || body.first() != Some(&target) {
            return None;
        }
        // HID++ 1.0 and 2.0 errors repeat the query after their own marker.
        if let [_, marker @ (0x8f | 0xff), i, f, code, ..] = *body
            && (i, f) == (index, function)
        {
            // Unknown or unreachable device: the receiver answers for the mouse.
            let absent = marker == 0x8f && matches!(code, 0x04 | 0x08 | 0x09);
            return Some(Err(if absent {
                Failure::Unanswered
            } else {
                Failure::Refused(code)
            }));
        }
        let same_register = self.length == LONG_SIZE || body.get(3) == Some(&parameter);
        if body.get(1..3) != Some(&[index, function]) || !same_register {
            return None;
        }
        if (id, report.len()) != self.answer {
            return Some(Err(Failure::Unexpected));
        }
        let mut reply = [0; BLOCK];
        reply[..report.len() - 4].copy_from_slice(&report[4..]);
        Some(Ok(reply))
    }
}

/// Sends one request and waits for its answer, for a finite time.
pub trait ReportIo {
    fn exchange(&mut self, request: &Request) -> Result<Reply, Failure>;
    /// Sends nothing for this long.
    fn pause(&mut self, time: Duration);
    /// What the mouse answered when it was not what Alloy expected, for a
    /// bench report. It never has the identity or the content of a profile.
    fn note(&mut self, _answers: String) {}
    /// Keeps the backup durably, right before the memory is written. Whoever
    /// does not know how to keep it does not write.
    fn keep_backup(&mut self, _backup: &Backup) -> Result<(), Failure> {
        Err(Failure::Io)
    }
}

/// What a save replaces, and with what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    /// The identity of the unit, as it answers.
    pub unit: Reply,
    pub before: Sector,
    pub after: Sector,
}

/// Registers of the receiver, which answers even without the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Register {
    Pairing,
    Version,
    Build,
}

impl Register {
    fn request(self) -> Request {
        let (command, register, parameter, answer) = match self {
            Self::Pairing => (0x83, 0xb5, 0x20, (LONG, LONG_SIZE)),
            Self::Version => (0x81, 0xf1, 1, (SHORT, SHORT_SIZE)),
            Self::Build => (0x81, 0xf1, 2, (SHORT, SHORT_SIZE)),
        };
        let mut bytes = [0; LONG_SIZE];
        bytes[..5].copy_from_slice(&[SHORT, SELF_TARGET, command, register, parameter]);
        Request {
            bytes,
            length: SHORT_SIZE,
            answer,
            writes_memory: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Query {
    /// Index of a feature in this unit. The table changes with the link.
    Index(Feature),
    Identity,
    Firmware(u8),
    Battery,
    Sensor,
    Rate(DexLink),
    Layout,
    Mode,
    ActiveProfile,
    Memory {
        sector: u16,
        offset: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Feature {
    Root = 0,
    Identity = 0x0003,
    Battery = 0x1004,
    Sensor = 0x2202,
    Rate = 0x8061,
    Onboard = 0x8100,
}

impl Query {
    /// Whether the answer says how the mouse is, without identifying it.
    fn is_state(self) -> bool {
        match self {
            Self::Sensor | Self::Rate(_) | Self::Layout | Self::Mode | Self::ActiveProfile => true,
            Self::Memory { sector, .. } => sector == DIRECTORY,
            Self::Index(_) | Self::Identity | Self::Firmware(_) | Self::Battery => false,
        }
    }

    fn parts(self) -> (Feature, u8, [u8; 4]) {
        match self {
            Self::Index(feature) => {
                let [high, low] = (feature as u16).to_be_bytes();
                (Feature::Root, 0, [high, low, 0, 0])
            }
            Self::Identity => (Feature::Identity, 0, [0; 4]),
            Self::Firmware(entity) => (Feature::Identity, 1, [entity, 0, 0, 0]),
            Self::Battery => (Feature::Battery, 1, [0; 4]),
            Self::Sensor => (Feature::Sensor, 5, [0; 4]),
            Self::Rate(link) => {
                let radio = u8::from(link == DexLink::Receiver);
                (Feature::Rate, 2, [radio, 0, 0, 0])
            }
            Self::Layout => (Feature::Onboard, 0, [0; 4]),
            Self::Mode => (Feature::Onboard, 2, [0; 4]),
            Self::ActiveProfile => (Feature::Onboard, 4, [0; 4]),
            Self::Memory { sector, offset } => {
                let [high, low] = sector.to_be_bytes();
                (Feature::Onboard, 5, [high, low, 0, offset])
            }
        }
    }
}

/// One value in use, never in the memory. Accepted only in host mode, except
/// for the mode itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    Mode(Mode),
    Sensor(Level),
    /// Index of the rate on the current link.
    Rate(u8),
}

impl Setting {
    fn parts(self) -> (Feature, u8, [u8; 6]) {
        match self {
            Self::Mode(mode) => {
                let mode = match mode {
                    Mode::Onboard => ONBOARD,
                    Mode::Host => HOST,
                };
                (Feature::Onboard, 1, [mode, 0, 0, 0, 0, 0])
            }
            Self::Sensor(Level { x, y, lod }) => {
                let ([x_high, x_low], [y_high, y_low]) = (x.to_be_bytes(), y.to_be_bytes());
                (Feature::Sensor, 6, [0, x_high, x_low, y_high, y_low, lod])
            }
            Self::Rate(index) => (Feature::Rate, 3, [index, 0, 0, 0, 0, 0]),
        }
    }
}

/// One part of the write of the first profile, in this order: open, the sector
/// in blocks, close (D59 to D93).
enum Write {
    Open,
    Block([u8; BLOCK]),
    Close,
}

impl Write {
    fn parts(self) -> (u8, [u8; BLOCK]) {
        let mut parameters = [0; BLOCK];
        match self {
            Self::Open => {
                let [high, low] = ACTIVE_PROFILE.to_be_bytes();
                parameters[..6].copy_from_slice(&[high, low, 0, 0, 0, SECTOR as u8]);
                (6, parameters)
            }
            Self::Block(block) => (7, block),
            Self::Close => (8, parameters),
        }
    }
}

/// Battery charge now, in percent.
pub type Battery = (u8, BatteryPower);

/// What a mouse that answered says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MouseReading {
    pub application: String,
    pub bootloader: String,
    pub battery: Battery,
    /// `None` when another profile is active or the memory is not in the
    /// format decoded on the bench.
    pub settings: Option<DexSettings>,
}

/// Whether the receiver is paired with a DEX. It does not prove that the mouse
/// is on.
pub fn paired_with_dex(io: &mut impl ReportIo) -> Result<bool, Failure> {
    let reply = io.exchange(&Register::Pairing.request())?;
    Ok(reply[3..5] == WIRELESS_ID)
}

pub fn receiver_firmware(io: &mut impl ReportIo) -> Result<String, Failure> {
    let version = io.exchange(&Register::Version.request())?;
    let build = io.exchange(&Register::Build.request())?;
    Ok(format!(
        "{:02X}.{:02X}.B{:02X}{:02X}",
        version[1], version[2], build[1], build[2]
    ))
}

/// What was adjusted and is not in the memory, by the mouse that has it. It
/// survives a sleep and the change between the cable and the receiver.
pub struct Drafts {
    units: Vec<(Reply, Session)>,
    gate: SaveGate,
}

impl Default for Drafts {
    fn default() -> Self {
        Self::new(SaveGate::Closed)
    }
}

impl Drafts {
    pub fn new(gate: SaveGate) -> Self {
        Self {
            units: Vec::new(),
            gate,
        }
    }

    fn of(&mut self, identity: &Reply) -> Option<&mut Session> {
        self.units
            .iter_mut()
            .find_map(|(unit, session)| (unit == identity).then_some(session))
    }
}

/// Reads everything the screens show. Sends no change.
pub fn read_mouse(
    io: &mut impl ReportIo,
    link: DexLink,
    drafts: &mut Drafts,
) -> Result<MouseReading, Failure> {
    let mut device = Device::new(io, link, Access::Read);
    let reading = read(&mut device, drafts);
    device.explained(reading)
}

fn read(
    device: &mut Device<'_, impl ReportIo>,
    drafts: &mut Drafts,
) -> Result<MouseReading, Failure> {
    let identity = device.identity()?;
    let [application, bootloader] = device.firmware(&identity)?;
    let battery = device.get(Query::Battery)?;
    let power = match battery[2] {
        0 => BatteryPower::Discharging,
        1..=3 => BatteryPower::Charging,
        _ => BatteryPower::Unknown,
    };
    let gate = device.gate(drafts.gate, &[&application, &bootloader]);
    let settings = device.settings(drafts.of(&identity), gate)?;
    if battery[0] > 100 || device.get(Query::Identity)? != identity {
        return Err(Failure::Unexpected);
    }
    Ok(MouseReading {
        application: application.ok_or(Failure::Unexpected)?,
        bootloader: bootloader.ok_or(Failure::Unexpected)?,
        battery: (battery[0], power),
        settings,
    })
}

/// Applies one finished gesture at once and confirms it by reading. The memory
/// stays as it is. Nothing is repeated: after an error, only a new reading says
/// what is in use.
pub fn adjust_mouse(
    io: &mut impl ReportIo,
    link: DexLink,
    drafts: &mut Drafts,
    intent: DexIntent,
) -> Result<DexSettings, Failure> {
    let mut device = Device::new(io, link, Access::Adjust);
    let settings = adjust(&mut device, drafts, intent);
    device.explained(settings)
}

fn adjust(
    device: &mut Device<'_, impl ReportIo>,
    drafts: &mut Drafts,
    intent: DexIntent,
) -> Result<DexSettings, Failure> {
    let identity = device.identity()?;
    if !device.has_known_memory()? {
        return Err(Failure::Unexpected);
    }
    let mut session = device.session(&identity, drafts)?;
    let known = drafts.of(&identity);
    let changed = session.change(device, intent);
    let settings = session.settings();
    // Without a confirmation the session is as before. It stays, so that the
    // next reading knows which level the gesture was for.
    if changed != Err(ChangeError::Rejected) {
        match known {
            Some(known) => *known = session,
            None => drafts.units.push((identity, session)),
        }
    }
    changed.map_err(|_| device.reason())?;
    Ok(settings)
}

/// How a save asked by the person ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub save: DexSave,
    /// Only after a confirmed save whose adjustments are in use again.
    pub settings: Option<DexSettings>,
}

/// Writes what is pending to the memory, once, and rereads it. An error means
/// that nothing of the memory was asked to change. After
/// [`DexSave::Unconfirmed`], nothing else may be sent on this connection.
pub fn save_mouse(
    io: &mut impl ReportIo,
    link: DexLink,
    drafts: &mut Drafts,
) -> Result<Saved, Failure> {
    let known_receiver = match link {
        DexLink::Cable => true,
        DexLink::Receiver => paired_with_dex(io)? && receiver_firmware(io)? == WRITTEN_RECEIVER,
    };
    let mut device = Device::new(io, link, Access::Save);
    if !known_receiver {
        return Err(Failure::Unexpected);
    }
    let saved = save(&mut device, drafts);
    device.explained(saved)
}

fn save(device: &mut Device<'_, impl ReportIo>, drafts: &mut Drafts) -> Result<Saved, Failure> {
    let identity = device.identity()?;
    if !device.has_known_memory()? {
        return Err(Failure::Unexpected);
    }
    let [application, bootloader] = device.firmware(&identity)?;
    if device.gate(drafts.gate, &[&application, &bootloader]) == SaveGate::Closed {
        return Err(Failure::Unexpected);
    }
    device.enough_charge()?;
    let mut session = device.session(&identity, drafts)?;
    if !session.settings().savable {
        return Err(Failure::Unexpected);
    }
    let live = session.save(device).is_ok();
    let save = session.save_state();
    if save != DexSave::Idle {
        device.explain();
    }
    let settings = (live && save == DexSave::Idle).then(|| session.settings());
    drafts.units.retain(|(unit, _)| *unit != identity);
    // An unconfirmed session only refuses. The next connection starts from what
    // the mouse has.
    if save != DexSave::Unconfirmed {
        drafts.units.push((identity, session));
    }
    Ok(Saved { save, settings })
}

/// "MPM 37.03.0007": three letters, then the version in hexadecimal digits.
fn version(firmware: &Reply) -> Option<String> {
    let name = std::str::from_utf8(&firmware[1..4]).ok()?;
    name.bytes()
        .all(|byte| byte.is_ascii_alphanumeric())
        .then(|| {
            format!(
                "{name} {:02X}.{:02X}.{:02X}{:02X}",
                firmware[4], firmware[5], firmware[6], firmware[7]
            )
        })
}

/// What this opening may send besides queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Access {
    Read,
    Adjust,
    Save,
}

/// The mouse while its node is open. What `access` does not cover is refused
/// before anything is sent.
struct Device<'a, T> {
    io: &'a mut T,
    link: DexLink,
    access: Access,
    /// The unit that answered when the node was opened.
    unit: Option<Reply>,
    indices: Vec<(Feature, u8)>,
    /// Why the last query failed, which `Fault` does not say.
    failure: Option<Failure>,
    /// The last answer to each query that says how the mouse is.
    seen: Vec<(Query, Reply)>,
    /// The request without a valid answer.
    failed: Option<String>,
}

impl<'a, T: ReportIo> Device<'a, T> {
    fn new(io: &'a mut T, link: DexLink, access: Access) -> Self {
        Self {
            io,
            link,
            access,
            unit: None,
            indices: Vec::new(),
            failure: None,
            seen: Vec::new(),
            failed: None,
        }
    }

    /// The identity of this unit, when it is a DEX.
    fn identity(&mut self) -> Result<Reply, Failure> {
        let identity = self.get(Query::Identity)?;
        if identity[6] != TRANSPORTS || identity[7..13] != MODEL {
            return Err(Failure::Unexpected);
        }
        self.unit = Some(identity);
        Ok(identity)
    }

    /// The versions of the application and of the bootloader.
    fn firmware(&mut self, identity: &Reply) -> Result<[Option<String>; 2], Failure> {
        let mut versions = [None, None];
        for entity in 0..identity[0].min(4) {
            let firmware = self.get(Query::Firmware(entity))?;
            if let Some(known) = versions.get_mut(usize::from(firmware[0] & 0x0f)) {
                *known = version(&firmware);
            }
        }
        Ok(versions)
    }

    /// What may be saved in a mouse with these versions.
    fn gate(&self, gate: SaveGate, versions: &[&Option<String>; 2]) -> SaveGate {
        if versions.map(Option::as_deref) == WRITTEN_MOUSE.map(Some) {
            gate
        } else {
            SaveGate::Closed
        }
    }

    /// What was adjusted on this unit, on the link now in use.
    fn session(&mut self, identity: &Reply, drafts: &mut Drafts) -> Result<Session, Failure> {
        let mut session = match drafts.of(identity) {
            Some(session) => session.clone(),
            None => {
                let [application, bootloader] = self.firmware(identity)?;
                let gate = self.gate(drafts.gate, &[&application, &bootloader]);
                Session::open(self, gate).map_err(|_| self.reason())?
            }
        };
        if session.link() != self.link {
            session.refresh(self).map_err(|_| self.reason())?;
        }
        Ok(session)
    }

    /// The least charge of the bench, in two readings: 30% while the cable
    /// feeds the mouse, 50% without it.
    fn enough_charge(&mut self) -> Result<(), Failure> {
        for settles in [Some(CHARGE_SETTLES), None] {
            let [percent, level, status, ..] = self.get(Query::Battery)?;
            let enough = match self.link {
                DexLink::Cable => (30..=100).contains(&percent) && matches!(status, 1..=3),
                DexLink::Receiver => {
                    (50..=100).contains(&percent) && matches!(level, 4 | 8) && status == 0
                }
            };
            if !enough {
                return Err(Failure::LowBattery);
            }
            if let Some(time) = settles {
                self.io.pause(time);
            }
        }
        Ok(())
    }

    fn get(&mut self, query: Query) -> Result<Reply, Failure> {
        let (feature, function, parameters) = query.parts();
        let answer = self.send(feature, function, &parameters);
        match answer {
            Ok(reply) if query.is_state() => {
                self.seen.retain(|(known, _)| *known != query);
                self.seen.push((query, reply));
            }
            Ok(_) => {}
            // The index of a feature is asked inside another query.
            Err(_) => {
                self.failed.get_or_insert_with(|| format!("{query:?}"));
            }
        }
        answer
    }

    /// Notes the answers behind an outcome that they alone can explain.
    fn explained<V>(&mut self, outcome: Result<V, Failure>) -> Result<V, Failure> {
        if let Err(Failure::Unexpected | Failure::Refused(_)) = outcome {
            self.explain();
        }
        outcome
    }

    fn explain(&mut self) {
        let mut answers: Vec<String> = self
            .failed
            .iter()
            .map(|it| format!("falhou {it}"))
            .collect();
        answers.extend(self.seen.iter().map(|(query, reply)| {
            let bytes: String = reply.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{query:?} {bytes}")
        }));
        self.io.note(answers.join(", "));
    }

    fn send(
        &mut self,
        feature: Feature,
        function: u8,
        parameters: &[u8],
    ) -> Result<Reply, Failure> {
        let request = self.request(feature, function, parameters)?;
        self.io.exchange(&request)
    }

    fn request(
        &mut self,
        feature: Feature,
        function: u8,
        parameters: &[u8],
    ) -> Result<Request, Failure> {
        let index = self.index(feature)?;
        let mut bytes = [0; LONG_SIZE];
        let target = match self.link {
            DexLink::Cable => SELF_TARGET,
            DexLink::Receiver => SLOT_TARGET,
        };
        bytes[..4].copy_from_slice(&[LONG, target, index, function << 4 | SOFTWARE]);
        bytes[4..4 + parameters.len()].copy_from_slice(parameters);
        Ok(Request {
            bytes,
            length: LONG_SIZE,
            answer: (LONG, LONG_SIZE),
            writes_memory: false,
        })
    }

    fn index(&mut self, feature: Feature) -> Result<u8, Failure> {
        if feature == Feature::Root {
            return Ok(0);
        }
        if let Some((_, index)) = self.indices.iter().find(|(known, _)| *known == feature) {
            return Ok(*index);
        }
        let index = self.get(Query::Index(feature))?[0];
        if index == 0 || self.indices.iter().any(|(_, known)| *known == index) {
            return Err(Failure::Unexpected);
        }
        self.indices.push((feature, index));
        Ok(index)
    }

    /// The format decoded on the bench, with the first profile in use.
    ///
    /// Only in onboard mode does the mouse say which profile that is. In host
    /// mode other Logitech mice answer zero, and the bench never asked this
    /// one. So the first profile must be the only one enabled, in any mode.
    fn has_known_memory(&mut self) -> Result<bool, Failure> {
        let layout = self.get(Query::Layout)?;
        if layout[..LAYOUT.len()] != LAYOUT || !self.only_first_profile()? {
            return Ok(false);
        }
        if self.get(Query::Mode)?[0] == HOST {
            return Ok(true);
        }
        let active = self.get(Query::ActiveProfile)?;
        Ok(active[..2] == ACTIVE_PROFILE.to_be_bytes())
    }

    /// Whether the directory has the known profiles, with only the first one
    /// enabled.
    fn only_first_profile(&mut self) -> Result<bool, Failure> {
        let mut directory = Vec::new();
        for offset in [0, BLOCK as u8] {
            let sector = DIRECTORY;
            directory.extend(self.get(Query::Memory { sector, offset })?);
        }
        let expected = (1..=PROFILES).map(|profile| [0, profile, u8::from(profile == 1)]);
        Ok(std::iter::zip(directory.as_chunks::<4>().0, expected)
            .all(|(entry, expected)| entry[..3] == expected))
    }

    /// With a draft, the values in the memory are renewed under it.
    fn settings(
        &mut self,
        draft: Option<&mut Session>,
        gate: SaveGate,
    ) -> Result<Option<DexSettings>, Failure> {
        if !self.has_known_memory()? {
            self.explain();
            return Ok(None);
        }
        let settings = match draft {
            Some(session) => session.refresh(self).map(|()| session.settings()),
            None => Session::open(self, gate).map(|session| session.settings()),
        };
        match settings {
            Ok(settings) => Ok(Some(settings)),
            Err(Fault) => match self.failure.take() {
                Some(failure) => Err(failure),
                None => {
                    self.explain();
                    Ok(None)
                }
            },
        }
    }

    /// Why the session stopped.
    fn reason(&mut self) -> Failure {
        self.failure.take().unwrap_or(Failure::Unexpected)
    }

    fn set(&mut self, setting: Setting) -> Result<(), Fault> {
        if self.access < Access::Adjust {
            return Err(Fault);
        }
        let (feature, function, parameters) = setting.parts();
        let sent = self.send(feature, function, &parameters);
        if sent.is_err() {
            self.failed = Some(format!("{setting:?}"));
        }
        self.noted(sent).map(|_| ())
    }

    fn ask(&mut self, query: Query) -> Result<Reply, Fault> {
        let answer = self.get(query);
        self.noted(answer)
    }

    /// One part of the write, sent once. Whether the mouse refused it.
    fn write(&mut self, part: Write) -> Result<(), Failure> {
        let (function, parameters) = part.parts();
        let mut request = self.request(Feature::Onboard, function, &parameters)?;
        request.writes_memory = true;
        self.io.exchange(&request).map(|_| ()).inspect_err(|_| {
            self.failed = Some(format!("gravação, função {function}"));
        })
    }

    fn noted(&mut self, answer: Result<Reply, Failure>) -> Result<Reply, Fault> {
        answer.map_err(|failure| {
            self.failure = Some(failure);
            Fault
        })
    }
}

impl<T: ReportIo> Mouse for Device<'_, T> {
    fn link(&mut self) -> Result<DexLink, Fault> {
        Ok(self.link)
    }

    fn mode(&mut self) -> Result<Mode, Fault> {
        match self.ask(Query::Mode)?[0] {
            ONBOARD => Ok(Mode::Onboard),
            HOST => Ok(Mode::Host),
            _ => Err(Fault),
        }
    }

    fn sensor(&mut self) -> Result<Level, Fault> {
        let reply = self.ask(Query::Sensor)?;
        let axis = |at: usize| u16::from_be_bytes([reply[at], reply[at + 1]]);
        // The factory value of each axis sits between the two.
        Ok(Level {
            x: axis(1),
            y: axis(5),
            lod: reply[9],
        })
    }

    fn rate(&mut self) -> Result<u8, Fault> {
        Ok(self.ask(Query::Rate(self.link))?[0])
    }

    fn sector(&mut self) -> Result<Sector, Fault> {
        let mut sector = [0; SECTOR];
        // The last block starts earlier, to end with the sector.
        let last = SECTOR - BLOCK;
        for offset in (0..last).step_by(BLOCK).chain([last]) {
            let block = self.ask(Query::Memory {
                sector: ACTIVE_PROFILE,
                offset: offset as u8,
            })?;
            if offset == last && sector[last] != block[0] {
                return Err(Fault);
            }
            sector[offset..offset + BLOCK].copy_from_slice(&block);
        }
        Ok(sector)
    }

    fn set_mode(&mut self, mode: Mode) -> Result<(), Fault> {
        self.set(Setting::Mode(mode))?;
        self.io.pause(MODE_SETTLES);
        Ok(())
    }

    fn set_sensor(&mut self, level: Level) -> Result<(), Fault> {
        self.set(Setting::Sensor(level))
    }

    fn set_rate(&mut self, index: u8) -> Result<(), Fault> {
        self.set(Setting::Rate(index))
    }

    fn keep_backup(&mut self, sector: &Sector, next: &Sector) -> Result<(), Fault> {
        let Some(unit) = self.unit.filter(|_| self.access == Access::Save) else {
            return Err(Fault);
        };
        let (before, after) = (*sector, *next);
        let kept = self.io.keep_backup(&Backup {
            unit,
            before,
            after,
        });
        kept.map_err(|failure| {
            self.failure = Some(failure);
            Fault
        })
    }

    fn write_sector(&mut self, sector: &Sector) -> Result<(), WriteStop> {
        if self.access != Access::Save || self.get(Query::Identity).ok() != self.unit {
            return Err(WriteStop::Refused);
        }
        self.write(Write::Open).map_err(|failure| match failure {
            Failure::Refused(_) => WriteStop::Refused,
            _ => WriteStop::Open,
        })?;
        for bytes in sector.chunks(BLOCK) {
            let mut block = [0; BLOCK];
            block[..bytes.len()].copy_from_slice(bytes);
            self.write(Write::Block(block))
                .map_err(|_| WriteStop::Open)?;
        }
        self.write(Write::Close).map_err(|_| WriteStop::Closing)
    }
}

/// Identification of what is plugged in, with what answered.
pub fn identity(
    link: DexLink,
    receiver: Option<String>,
    mouse: Option<&MouseReading>,
) -> DexIdentity {
    let usb = link.usb();
    let [major, minor] = usb.revision.to_be_bytes();
    DexIdentity {
        link,
        usb_id: format!("{:04x}:{:04x}", usb.vendor, usb.product),
        usb_revision: format!("{major:02x}.{minor:02x}"),
        application: mouse.map(|mouse| mouse.application.clone()),
        bootloader: mouse.map(|mouse| mouse.bootloader.clone()),
        receiver,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dex::{fixture::SimulatedMouse, profile::Profile};

    /// The mouse in memory, behind the reports recorded on the bench. A query
    /// outside the confirmed ones ends the test.
    struct Bench {
        mouse: SimulatedMouse,
        wireless_id: [u8; 2],
        model: [u8; 6],
        profile: u8,
        /// The answer about the profile in use while in host mode.
        host_profile: [u8; 2],
        directory: [u8; 32],
        notes: Vec<String>,
        backups: Vec<Backup>,
        /// Without it, the backup cannot be kept.
        storage: bool,
        /// The open write and its parts so far.
        writing: Option<Vec<u8>>,
        parts: usize,
        /// The part of the write that goes wrong, and how.
        stop: Option<(usize, Stop)>,
        charge: [u8; 3],
        /// The code the receiver gives instead of the answer of the mouse.
        away: Option<u8>,
        /// The next change is applied and its answer is lost.
        loses_answer: bool,
        /// The mode changed and the wait for it is still due.
        settling: bool,
        sent: Vec<Request>,
    }

    /// Position of each feature in the table of the unit (D03).
    const TABLE: [(u16, u8); 5] = [
        (0x0003, 2),
        (0x1004, 6),
        (0x2202, 9),
        (0x8061, 12),
        (0x8100, 13),
    ];

    /// The list of profiles, as far as Alloy reads it (D41).
    fn directory(enabled: [u8; 5]) -> [u8; 32] {
        let mut sector = [0xff; 32];
        for (index, (entry, enabled)) in
            std::iter::zip(sector.as_chunks_mut::<4>().0, enabled).enumerate()
        {
            entry[..3].copy_from_slice(&[0, index as u8 + 1, enabled]);
        }
        sector
    }

    /// What happens to one part of a write.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Stop {
        Refused,
        /// It never reached the mouse.
        Lost,
        /// It reached the mouse and its answer did not come back.
        Unanswered,
    }

    impl Bench {
        fn new(link: DexLink) -> Self {
            Self {
                mouse: SimulatedMouse::new(link),
                wireless_id: WIRELESS_ID,
                model: MODEL,
                profile: 1,
                host_profile: [0, 0],
                directory: directory([1, 0, 0, 0, 0]),
                notes: Vec::new(),
                backups: Vec::new(),
                storage: true,
                writing: None,
                parts: 0,
                stop: None,
                charge: [82, 8, 0],
                away: None,
                loses_answer: false,
                settling: false,
                sent: Vec::new(),
            }
        }

        fn read(&mut self, link: DexLink) -> Result<MouseReading, Failure> {
            read_mouse(self, link, &mut Drafts::default())
        }

        /// One part of the write of the first profile.
        fn write(&mut self, function: u8, data: &[u8]) -> Result<Vec<u8>, u8> {
            assert_eq!(self.mouse.mode, Mode::Onboard, "gravação em modo host");
            assert_eq!(self.backups.len(), 1, "gravação sem backup");
            match function {
                6 => {
                    assert_eq!(data[..6], [0, 1, 0, 0, 0, 0xff]);
                    assert!(self.writing.replace(Vec::new()).is_none());
                }
                7 => self.writing.as_mut().unwrap().extend(data),
                _ => {
                    let image = self.writing.take().unwrap();
                    assert_eq!((image.len(), image[SECTOR]), (SECTOR + 1, 0));
                    self.mouse.sector.copy_from_slice(&image[..SECTOR]);
                    self.mouse.writes += 1;
                    self.mouse.fall_back();
                }
            }
            Ok(vec![])
        }

        /// The answer, or the code the mouse gives when it refuses.
        fn feature(&mut self, index: u8, function: u8, data: [u8; 6]) -> Result<Vec<u8>, u8> {
            let feature = TABLE.iter().find(|entry| entry.1 == index);
            Ok(match (feature.map_or(0, |entry| entry.0), function) {
                (0, 0) => {
                    let wanted = u16::from_be_bytes([data[0], data[1]]);
                    vec![TABLE.iter().find(|entry| entry.0 == wanted).unwrap().1]
                }
                (0x0003, 0) => [&[2, 9, 9, 9, 9, 0, TRANSPORTS][..], &self.model].concat(),
                (0x0003, 1) => [
                    *b"\x01BL2\x38\x03\x00\x07\x00\xab\x36",
                    *b"\x00MPM\x37\x03\x00\x07\x01\xc0\xa0",
                ][usize::from(data[0])]
                .to_vec(),
                (0x1004, 1) => self.charge.to_vec(),
                (0x2202, 5) => {
                    let Level { x, y, lod } = self.mouse.sensor;
                    let mut reply = vec![0];
                    for value in [x, 800, y, 800] {
                        reply.extend(value.to_be_bytes());
                    }
                    reply.push(lod);
                    reply
                }
                // Refused by the mouse outside host mode (D05 to D08).
                (0x2202, 6) => {
                    let [0, x_high, x_low, y_high, y_low, lod] = data else {
                        panic!("sensor {data:?}")
                    };
                    let level = Level {
                        x: u16::from_be_bytes([x_high, x_low]),
                        y: u16::from_be_bytes([y_high, y_low]),
                        lod,
                    };
                    self.mouse.set_sensor(level).map_err(|_| 5)?;
                    vec![]
                }
                (0x8061, 2) => {
                    let radio = u8::from(self.mouse.link == DexLink::Receiver);
                    assert_eq!(data[0], radio);
                    vec![self.mouse.rate]
                }
                (0x8061, 3) => {
                    self.mouse.set_rate(data[0]).map_err(|_| 2)?;
                    vec![]
                }
                (0x8100, 0) => LAYOUT.to_vec(),
                (0x8100, 1) => {
                    let mode = match data {
                        [1, 0, 0, 0, 0, 0] => Mode::Onboard,
                        [2, 0, 0, 0, 0, 0] => Mode::Host,
                        other => panic!("modo {other:?}"),
                    };
                    self.mouse.set_mode(mode).unwrap();
                    self.settling = true;
                    vec![]
                }
                (0x8100, 2) => vec![if self.mouse.mode == Mode::Host { 2 } else { 1 }],
                (0x8100, 4) if self.mouse.mode == Mode::Host => self.host_profile.to_vec(),
                (0x8100, 4) => vec![0, self.profile],
                (0x8100, 5) => {
                    let (sector, offset) = match data {
                        [0, 0, 0, offset, 0, 0] => (&self.directory[..], offset),
                        [0, 1, 0, offset, 0, 0] => (&self.mouse.sector[..], offset),
                        other => panic!("setor {other:?}"),
                    };
                    sector[usize::from(offset)..][..BLOCK].to_vec()
                }
                other => panic!("pedido fora da lista: {other:04x?}"),
            })
        }
    }

    impl ReportIo for Bench {
        fn exchange(&mut self, request: &Request) -> Result<Reply, Failure> {
            assert!(!self.settling, "pedido sem a espera da troca de modo");
            self.sent.push(*request);
            let bytes = request.bytes();
            let report = if bytes[0] == SHORT {
                assert_eq!((bytes.len(), bytes[1]), (SHORT_SIZE, SELF_TARGET));
                match bytes[2..5] {
                    [0x83, 0xb5, 0x20] => {
                        let mut report = vec![LONG, 0xff, 0x83, 0xb5, 0x20, 0, 0];
                        report.extend(self.wireless_id);
                        report.resize(LONG_SIZE, 0);
                        report
                    }
                    [0x81, 0xf1, 1] => vec![SHORT, 0xff, 0x81, 0xf1, 1, 7, 2],
                    [0x81, 0xf1, 2] => vec![SHORT, 0xff, 0x81, 0xf1, 2, 0, 0x11],
                    ref other => panic!("registro fora da lista: {other:02x?}"),
                }
            } else {
                assert_eq!(bytes.len(), LONG_SIZE);
                if !self.mouse.answers {
                    return Err(Failure::Unanswered);
                }
                if let Some(code) = self.away {
                    vec![SHORT, bytes[1], 0x8f, bytes[2], bytes[3], code, 0]
                } else {
                    let data = *bytes[4..].first_chunk().unwrap();
                    let mut report = bytes[..4].to_vec();
                    let writes = bytes[2] == 13 && matches!(bytes[3] >> 4, 6..=8);
                    assert_eq!(request.writes_memory(), writes);
                    let mut stop = None;
                    if writes {
                        self.parts += 1;
                        stop = self.stop.filter(|(part, _)| *part == self.parts);
                    }
                    let outcome = match stop {
                        Some((_, Stop::Refused)) => Err(5),
                        Some((_, Stop::Lost)) => return Err(Failure::Unanswered),
                        _ if writes => self.write(bytes[3] >> 4, &bytes[4..]),
                        _ => self.feature(bytes[2], bytes[3] >> 4, data),
                    };
                    if let Some((_, Stop::Unanswered)) = stop {
                        return Err(Failure::Unanswered);
                    }
                    match outcome {
                        Ok(reply) => report.extend(reply),
                        Err(code) => report = vec![LONG, bytes[1], 0xff, bytes[2], bytes[3], code],
                    }
                    report.resize(LONG_SIZE, 0);
                    let change = matches!((bytes[2], bytes[3] >> 4), (9, 6) | (12, 3));
                    if change && std::mem::take(&mut self.loses_answer) {
                        return Err(Failure::Unanswered);
                    }
                    report
                }
            };
            // Movement and the answer to another program come in between.
            assert_eq!(request.answer(&[LONG, bytes[1], 0x41, 0, 0]), None);
            let mut other = report.clone();
            other[3] ^= 0x01;
            assert_eq!(request.answer(&other), None);
            request.answer(&report).expect("resposta do pedido")
        }

        fn pause(&mut self, time: Duration) {
            assert!([MODE_SETTLES, CHARGE_SETTLES].contains(&time));
            self.settling = false;
        }

        fn keep_backup(&mut self, backup: &Backup) -> Result<(), Failure> {
            if !self.storage {
                return Err(Failure::Io);
            }
            self.backups.push(backup.clone());
            Ok(())
        }

        fn note(&mut self, answers: String) {
            self.notes.push(answers);
        }
    }

    #[test]
    fn both_links_give_the_identity_the_battery_and_the_levels() {
        for (link, target, rate) in [(DexLink::Cable, 0xff, 1_000), (DexLink::Receiver, 1, 8_000)] {
            let mut bench = Bench::new(link);
            let reading = bench.read(link).unwrap();
            assert_eq!(reading.application, "MPM 37.03.0007");
            assert_eq!(reading.bootloader, "BL2 38.03.0007");
            assert_eq!(reading.battery, (82, BatteryPower::Discharging));
            let settings = reading.settings.unwrap();
            assert_eq!((settings.selected, settings.rate), (0, rate));
            let levels: Vec<_> = settings.levels.iter().map(|level| level.x).collect();
            assert_eq!(levels, [800, 1_200, 1_600, 2_400, 3_200]);
            assert!(!settings.savable && !settings.rate_pending);
            assert!(bench.sent.iter().all(|sent| sent.bytes()[1] == target));
            assert_eq!(bench.mouse.writes, 0);
        }
    }

    #[test]
    fn the_receiver_says_which_mouse_it_has_without_the_mouse() {
        let mut bench = Bench::new(DexLink::Receiver);
        bench.mouse.answers = false;
        assert_eq!(paired_with_dex(&mut bench), Ok(true));
        assert_eq!(receiver_firmware(&mut bench).unwrap(), "07.02.B0011");
        bench.wireless_id = [0x40, 0xa9];
        assert_eq!(paired_with_dex(&mut bench), Ok(false));
    }

    #[test]
    fn a_mouse_away_from_the_receiver_is_not_a_refusal() {
        let mut bench = Bench::new(DexLink::Receiver);
        for (code, failure) in [
            (0x04, Failure::Unanswered),
            (0x08, Failure::Unanswered),
            (0x09, Failure::Unanswered),
            (0x02, Failure::Refused(2)),
        ] {
            bench.away = Some(code);
            bench.sent.clear();
            assert_eq!(bench.read(DexLink::Receiver), Err(failure));
            assert_eq!(bench.sent.len(), 1, "nada mais é enviado");
        }
    }

    #[test]
    fn another_model_gives_no_values() {
        let mut bench = Bench::new(DexLink::Cable);
        bench.model[3] = 0xa1;
        let result = bench.read(DexLink::Cable);
        assert_eq!(result, Err(Failure::Unexpected));
    }

    #[test]
    fn a_memory_outside_the_known_format_only_hides_the_levels() {
        let mut other_profile = Bench::new(DexLink::Cable);
        other_profile.profile = 2;
        let mut two_profiles = Bench::new(DexLink::Cable);
        two_profiles.directory = directory([1, 1, 0, 0, 0]);
        let mut damaged = Bench::new(DexLink::Cable);
        damaged.mouse.sector[100] ^= 1;
        assert!(Profile::read(&damaged.mouse.sector).is_none());
        for mut bench in [other_profile, two_profiles, damaged] {
            let reading = bench.read(DexLink::Cable).unwrap();
            assert_eq!(reading.settings, None);
            assert_eq!(reading.battery.0, 82);
        }
    }

    #[test]
    fn the_charge_follows_the_status_of_the_battery() {
        for (status, power) in [
            (0, BatteryPower::Discharging),
            (1, BatteryPower::Charging),
            (3, BatteryPower::Charging),
            (7, BatteryPower::Unknown),
        ] {
            let mut bench = Bench::new(DexLink::Cable);
            bench.charge = [100, 8, status];
            let reading = bench.read(DexLink::Cable).unwrap();
            assert_eq!(reading.battery, (100, power));
        }
        let mut bench = Bench::new(DexLink::Cable);
        bench.charge[0] = 101;
        let result = bench.read(DexLink::Cable);
        assert_eq!(result, Err(Failure::Unexpected));
    }

    #[test]
    fn a_reading_refuses_changes_without_sending_anything() {
        let mut bench = Bench::new(DexLink::Cable);
        let mut device = Device::new(&mut bench, DexLink::Cable, Access::Read);
        let level = Level {
            x: 850,
            y: 850,
            lod: 1,
        };
        for refused in [
            device.set_mode(Mode::Host),
            device.set_sensor(level),
            device.set_rate(0),
            device.keep_backup(&[0; SECTOR], &[0; SECTOR]),
        ] {
            assert_eq!(refused, Err(Fault));
        }
        let refused = device.write_sector(&[0; SECTOR]);
        assert_eq!(refused, Err(WriteStop::Refused));
        assert!(bench.sent.is_empty());
    }

    /// What was sent besides queries, as (feature, function, first bytes).
    fn changes(bench: &Bench) -> Vec<(u16, u8, [u8; 6])> {
        let changing = [(0x8100, 1), (0x2202, 6), (0x8061, 3)];
        bench
            .sent
            .iter()
            .filter_map(|sent| {
                let bytes = sent.bytes();
                let feature = TABLE.iter().find(|entry| entry.1 == bytes[2])?.0;
                let function = bytes[3] >> 4;
                changing
                    .contains(&(feature, function))
                    .then(|| (feature, function, *bytes[4..].first_chunk().unwrap()))
            })
            .collect()
    }

    fn dpi(level: u8, value: u16) -> DexIntent {
        DexIntent::Dpi {
            level,
            x: value,
            y: value,
        }
    }

    #[test]
    fn a_gesture_is_live_on_both_links_and_never_reaches_the_memory() {
        for (link, hz, index) in [(DexLink::Cable, 500, 2), (DexLink::Receiver, 4_000, 5)] {
            let mut bench = Bench::new(link);
            let mut drafts = Drafts::default();
            let memory = bench.mouse.sector;
            let mut settings = None;
            for intent in [
                DexIntent::Dpi {
                    level: 0,
                    x: 805,
                    y: 900,
                },
                DexIntent::Lod { level: 0, lod: 1 },
                DexIntent::Rate { hz },
            ] {
                settings = Some(adjust_mouse(&mut bench, link, &mut drafts, intent).unwrap());
            }
            assert_eq!(
                changes(&bench),
                [
                    (0x8100, 1, [2, 0, 0, 0, 0, 0]),
                    (0x2202, 6, [0, 3, 0x25, 3, 0x84, 2]),
                    (0x2202, 6, [0, 3, 0x25, 3, 0x84, 1]),
                    (0x8061, 3, [index, 0, 0, 0, 0, 0]),
                ]
            );
            assert_eq!((bench.mouse.sector, bench.mouse.writes), (memory, 0));
            let settings = settings.unwrap();
            assert!(settings.levels[0].pending && settings.rate_pending);
            assert!(!settings.savable, "gravar continua fechado");
            // The next reading keeps it and sends no change.
            bench.sent.clear();
            let reading = read_mouse(&mut bench, link, &mut drafts).unwrap();
            assert_eq!(reading.settings, Some(settings));
            assert_eq!(changes(&bench), []);
        }
    }

    #[test]
    fn the_profile_in_use_does_not_matter_in_host_mode() {
        let link = DexLink::Receiver;
        for host_profile in [[0, 0], [0, 1], [0xff, 0xff]] {
            let mut bench = Bench::new(link);
            bench.host_profile = host_profile;
            let mut drafts = Drafts::default();
            for intent in [DexIntent::SelectLevel { level: 2 }, dpi(2, 4_000)] {
                adjust_mouse(&mut bench, link, &mut drafts, intent).unwrap();
            }
            assert_eq!(bench.mouse.sensor.x, 4_000);
            // Also without what this Alloy adjusted before.
            let settings = bench.read(link).unwrap().settings.unwrap();
            assert!(settings.levels.iter().any(|level| level.x == 4_000));
            assert!(bench.notes.is_empty());
        }
    }

    #[test]
    fn a_second_enabled_profile_ends_the_adjustments_before_and_in_host_mode() {
        let link = DexLink::Cable;
        for host in [false, true] {
            let mut bench = Bench::new(link);
            let mut drafts = Drafts::default();
            if host {
                adjust_mouse(&mut bench, link, &mut drafts, dpi(0, 850)).unwrap();
            }
            bench.directory = directory([1, 0, 0, 1, 0]);
            bench.sent.clear();
            let result = adjust_mouse(&mut bench, link, &mut drafts, dpi(0, 900));
            assert_eq!(result, Err(Failure::Unexpected));
            assert_eq!(changes(&bench), []);
        }
    }

    #[test]
    fn an_unexpected_answer_is_noted_without_what_identifies_the_mouse() {
        let link = DexLink::Receiver;
        let mut bench = Bench::new(link);
        bench.profile = 2;
        let result = adjust_mouse(&mut bench, link, &mut Drafts::default(), dpi(0, 850));
        assert_eq!(result, Err(Failure::Unexpected));
        let [note] = &bench.notes[..] else {
            panic!("{:?}", bench.notes)
        };
        assert!(note.contains("ActiveProfile 0002"), "{note}");
        assert!(note.contains("Mode 01"), "{note}");
        assert!(
            !note.contains("Identity") && !note.contains("09090909"),
            "{note}"
        );

        // The values that were not confirmed, and the request that was refused.
        let mut ignoring = Bench::new(link);
        ignoring.mouse.ignores_changes = true;
        let intent = DexIntent::Rate { hz: 4_000 };
        assert!(adjust_mouse(&mut ignoring, link, &mut Drafts::default(), intent).is_err());
        assert!(
            ignoring.notes[0].contains("Rate(Receiver) 06"),
            "{:?}",
            ignoring.notes
        );

        let mut asleep = Bench::new(link);
        asleep.mouse.answers = false;
        assert!(asleep.read(link).is_err());
        assert!(asleep.notes.is_empty(), "dormir não é inesperado");
    }

    #[test]
    fn a_draft_survives_the_sleep_and_the_change_of_link() {
        let mut bench = Bench::new(DexLink::Receiver);
        let mut drafts = Drafts::default();
        for intent in [DexIntent::SelectLevel { level: 2 }, dpi(2, 1_650)] {
            adjust_mouse(&mut bench, DexLink::Receiver, &mut drafts, intent).unwrap();
        }
        bench.mouse.link = DexLink::Cable;
        bench.mouse.fall_back();
        bench.sent.clear();
        let reading = read_mouse(&mut bench, DexLink::Cable, &mut drafts).unwrap();
        let settings = reading.settings.unwrap();
        assert_eq!((settings.selected, settings.rate), (0, 1_000));
        assert!(settings.levels[2].pending);
        assert_eq!((changes(&bench), bench.mouse.sensor.x), (vec![], 800));
        let level = DexIntent::SelectLevel { level: 2 };
        adjust_mouse(&mut bench, DexLink::Cable, &mut drafts, level).unwrap();
        assert_eq!(bench.mouse.sensor.x, 1_650);
        // Another unit of the same model starts from its own memory.
        assert!(drafts.of(&[0; BLOCK]).is_none());
    }

    #[test]
    fn a_gesture_that_was_not_confirmed_leaves_no_draft() {
        let link = DexLink::Cable;
        let adjust = |bench: &mut Bench, intent| {
            let mut drafts = Drafts::default();
            let result = adjust_mouse(bench, link, &mut drafts, intent);
            for (_, session) in &drafts.units {
                let settings = session.settings();
                assert!(!settings.rate_pending);
                assert!(settings.levels.iter().all(|level| !level.pending));
            }
            result
        };
        let mut ignoring = Bench::new(link);
        ignoring.mouse.ignores_changes = true;
        let result = adjust(&mut ignoring, dpi(0, 850));
        assert_eq!(result, Err(Failure::Unexpected));

        // Nothing is sent for a level that is not in use, a value outside the
        // domain, another model, another profile or an unknown memory.
        let mut other_model = Bench::new(link);
        other_model.model[3] = 0xa1;
        let mut other_profile = Bench::new(link);
        other_profile.profile = 2;
        let mut damaged = Bench::new(link);
        damaged.mouse.sector[100] ^= 1;
        for (mut bench, intent) in [
            (Bench::new(link), dpi(1, 1_210)),
            (Bench::new(link), dpi(0, 801)),
            (other_model, dpi(0, 850)),
            (other_profile, dpi(0, 850)),
            (damaged, dpi(0, 850)),
        ] {
            let result = adjust(&mut bench, intent);
            assert_eq!(result, Err(Failure::Unexpected));
            assert_eq!(changes(&bench), []);
        }

        let mut silent = Bench::new(link);
        silent.mouse.answers = false;
        let result = adjust(&mut silent, dpi(0, 850));
        assert_eq!(result, Err(Failure::Unanswered));
        assert_eq!(silent.sent.len(), 1);
    }

    #[test]
    fn a_gesture_whose_answer_was_lost_is_shown_by_the_next_reading() {
        let link = DexLink::Receiver;
        for before in [None, Some(dpi(0, 900))] {
            let mut bench = Bench::new(link);
            let mut drafts = Drafts::default();
            if let Some(intent) = before {
                adjust_mouse(&mut bench, link, &mut drafts, intent).unwrap();
            }
            bench.loses_answer = true;
            let result = adjust_mouse(&mut bench, link, &mut drafts, dpi(0, 1_650));
            assert_eq!(result, Err(Failure::Unanswered));
            assert_eq!(bench.mouse.sensor.x, 1_650);
            bench.sent.clear();
            let reading = read_mouse(&mut bench, link, &mut drafts).unwrap();
            let settings = reading.settings.unwrap();
            assert_eq!((settings.selected, settings.levels[0].x), (0, 1_650));
            assert!(settings.levels[0].pending);
            assert_eq!(changes(&bench), []);
        }
    }

    #[test]
    fn what_was_adjusted_before_alloy_opened_is_shown_and_kept() {
        let link = DexLink::Cable;
        let mut bench = Bench::new(link);
        let mut drafts = Drafts::default();
        for intent in [
            DexIntent::SelectLevel { level: 2 },
            dpi(2, 1_650),
            DexIntent::Rate { hz: 500 },
        ] {
            adjust_mouse(&mut bench, link, &mut drafts, intent).unwrap();
        }
        bench.sent.clear();
        let settings = bench.read(link).unwrap().settings.unwrap();
        assert_eq!((settings.selected, settings.rate), (2, 500));
        assert_eq!(settings.levels[2].x, 1_650);
        assert!(settings.levels[2].pending && settings.rate_pending);
        assert_eq!(changes(&bench), []);
        let rate = DexIntent::Rate { hz: 250 };
        adjust_mouse(&mut bench, link, &mut Drafts::default(), rate).unwrap();
        assert_eq!(changes(&bench), [(0x8061, 3, [1, 0, 0, 0, 0, 0])]);
        assert_eq!(bench.mouse.sensor.x, 1_650);
    }

    /// Ready to save: level 1 at 850 DPI and the rate at 500 Hz, in use.
    fn pending(link: DexLink) -> (Bench, Drafts) {
        let mut bench = Bench::new(link);
        bench.charge = [60, 8, u8::from(link == DexLink::Cable)];
        let mut drafts = Drafts::new(SaveGate::Proven);
        for intent in [dpi(0, 850), DexIntent::Rate { hz: 500 }] {
            let settings = adjust_mouse(&mut bench, link, &mut drafts, intent).unwrap();
            assert!(settings.savable);
        }
        bench.sent.clear();
        (bench, drafts)
    }

    fn writes(bench: &Bench) -> usize {
        bench
            .sent
            .iter()
            .filter(|sent| sent.writes_memory())
            .count()
    }

    #[test]
    fn a_save_writes_the_sector_once_and_keeps_the_adjustment_in_use() {
        for link in [DexLink::Cable, DexLink::Receiver] {
            let (mut bench, mut drafts) = pending(link);
            let before = bench.mouse.sector;
            let saved = save_mouse(&mut bench, link, &mut drafts).unwrap();
            assert_eq!(saved.save, DexSave::Idle);
            let settings = saved.settings.unwrap();
            assert!(!settings.levels[0].pending && !settings.rate_pending && !settings.savable);
            assert_eq!((settings.levels[0].x, settings.rate), (850, 500));
            // Open, sixteen blocks and close.
            assert_eq!((writes(&bench), bench.mouse.writes), (18, 1));
            let [backup] = &bench.backups[..] else {
                panic!("um backup")
            };
            assert_eq!((backup.before, backup.after), (before, bench.mouse.sector));
            assert_eq!(backup.unit[7..13], MODEL);
            assert_eq!((bench.mouse.mode, bench.mouse.sensor.x), (Mode::Host, 850));
            // A second one has nothing to write.
            let again = save_mouse(&mut bench, link, &mut drafts);
            assert_eq!((again, bench.mouse.writes), (Err(Failure::Unexpected), 1));
        }
    }

    #[test]
    fn a_write_that_stops_is_never_sent_again() {
        let link = DexLink::Receiver;
        for part in 1..=18 {
            for stop in [Stop::Refused, Stop::Lost, Stop::Unanswered] {
                let (mut bench, mut drafts) = pending(link);
                let before = bench.mouse.sector;
                bench.stop = Some((part, stop));
                let saved = save_mouse(&mut bench, link, &mut drafts).unwrap();
                assert_eq!(writes(&bench), part, "nada depois da parada");
                // With the write open, not even a reading. A refused opening
                // left nothing open, and the last part is proved by reading.
                let last = bench.sent.iter().rposition(Request::writes_memory).unwrap();
                let after = bench.sent.len() - last - 1;
                let reads = part == 18 || (part, stop) == (1, Stop::Refused);
                assert_eq!(after > 0, reads, "{part} {stop:?}: {after} depois");
                let expected = match (part, stop) {
                    // The mouse did not accept the write.
                    (1, Stop::Refused) => DexSave::Failed,
                    // It had everything, and the reading shows it.
                    (18, Stop::Unanswered) => DexSave::Idle,
                    _ => DexSave::Unconfirmed,
                };
                assert_eq!(saved.save, expected, "{part} {stop:?}");
                assert_eq!(saved.settings.is_some(), expected == DexSave::Idle);
                assert_eq!(bench.mouse.sector == before, expected != DexSave::Idle);
                let kept = drafts.of(&bench.backups[0].unit).is_some();
                assert_eq!(kept, expected != DexSave::Unconfirmed);
            }
        }
    }

    #[test]
    fn nothing_is_written_without_what_the_bench_required() {
        type Change = fn(&mut Bench);
        let cases: [(&str, DexLink, Change); 9] = [
            ("49%", DexLink::Receiver, |b| b.charge[0] = 49),
            ("carga baixa", DexLink::Receiver, |b| b.charge[1] = 2),
            ("29% no cabo", DexLink::Cable, |b| b.charge[0] = 29),
            ("cabo sem carga", DexLink::Cable, |b| b.charge[2] = 0),
            ("sem armazenamento", DexLink::Cable, |b| b.storage = false),
            ("outro modelo", DexLink::Cable, |b| b.model[3] = 0xa1),
            ("dois perfis", DexLink::Cable, |b| {
                b.directory = directory([1, 1, 0, 0, 0]);
            }),
            ("memória mudada", DexLink::Cable, |b| {
                let mut other = Profile::read(&b.mouse.sector).unwrap();
                other.levels[4].x = 6_400;
                b.mouse.sector = other.write(&b.mouse.sector);
            }),
            ("sem resposta", DexLink::Receiver, |b| {
                b.mouse.answers = false
            }),
        ];
        for (case, link, change) in cases {
            let (mut bench, mut drafts) = pending(link);
            change(&mut bench);
            let saved = save_mouse(&mut bench, link, &mut drafts);
            let failed = |saved: &Saved| saved.save == DexSave::Failed;
            assert!(saved.as_ref().map_or(true, failed), "{case}: {saved:?}");
            assert_eq!((writes(&bench), bench.mouse.writes), (0, 0), "{case}");
            assert_eq!(drafts.units.len(), 1, "{case}: o ajuste continua pendente");
        }
        // Closed, the default, not even the button works.
        let link = DexLink::Cable;
        let mut bench = Bench::new(link);
        let mut drafts = Drafts::default();
        let settings = adjust_mouse(&mut bench, link, &mut drafts, dpi(0, 850)).unwrap();
        assert!(settings.levels[0].pending && !settings.savable);
        assert!(save_mouse(&mut bench, link, &mut drafts).is_err());
        assert_eq!(writes(&bench), 0);
    }

    #[test]
    fn what_was_adjusted_before_alloy_opened_can_be_saved() {
        let link = DexLink::Cable;
        let (mut bench, _) = pending(link);
        let mut drafts = Drafts::new(SaveGate::Proven);
        let reading = read_mouse(&mut bench, link, &mut drafts).unwrap();
        assert!(reading.settings.unwrap().savable);
        let saved = save_mouse(&mut bench, link, &mut drafts).unwrap();
        assert_eq!((saved.save, bench.mouse.writes), (DexSave::Idle, 1));
        let stored = Profile::read(&bench.mouse.sector).unwrap();
        assert_eq!((stored.levels[0].x, stored.rate(link)), (850, 2));
    }

    #[test]
    fn a_truncated_or_refused_answer_ends_the_query() {
        let request = Register::Pairing.request();
        let echo = [LONG, 0xff, 0x83, 0xb5, 0x20, 0, 0, 0x40, 0xb8];
        assert_eq!(request.answer(&echo), Some(Err(Failure::Unexpected)));
        assert_eq!(request.answer(&[]), None);
        assert_eq!(request.answer(&[LONG]), None);
        let refused = [SHORT, 0xff, 0x8f, 0x83, 0xb5, 0x02, 0];
        assert_eq!(request.answer(&refused), Some(Err(Failure::Refused(2))));
    }
}
