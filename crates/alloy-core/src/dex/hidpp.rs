//! Reading of the DEX over HID++ 2.0, by cable or through its receiver.
//!
//! Only the queries of [`Query`] and [`Register`] exist here, and every one of
//! them is a GET confirmed on the bench (`diagnosticos/logitech-dex`). There is
//! no request that changes the mode, an adjustment or the memory of the mouse.

use super::{
    DexIdentity, DexLink, DexSettings, Level,
    profile::{SECTOR, Sector},
    session::{Fault, Mode, Mouse, SaveGate, Session},
};
use crate::astro::BatteryPower;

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
/// Sector of the first profile, the only one read and written on the bench.
const ACTIVE_PROFILE: u16 = 1;
const BLOCK: usize = 16;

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
}

impl Request {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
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
            Self::Memory { offset } => {
                let [high, low] = ACTIVE_PROFILE.to_be_bytes();
                (Feature::Onboard, 5, [high, low, 0, offset])
            }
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

/// Reads everything the screens show. Sends no change.
pub fn read_mouse(io: &mut impl ReportIo, link: DexLink) -> Result<MouseReading, Failure> {
    let mut device = Device {
        io,
        link,
        indices: Vec::new(),
        failure: None,
    };
    let identity = device.get(Query::Identity)?;
    if identity[6] != TRANSPORTS || identity[7..13] != MODEL {
        return Err(Failure::Unexpected);
    }
    let (mut application, mut bootloader) = (None, None);
    for entity in 0..identity[0].min(4) {
        let firmware = device.get(Query::Firmware(entity))?;
        match firmware[0] & 0x0f {
            0 => application = version(&firmware),
            1 => bootloader = version(&firmware),
            _ => {}
        }
    }
    let battery = device.get(Query::Battery)?;
    let power = match battery[2] {
        0 => BatteryPower::Discharging,
        1..=3 => BatteryPower::Charging,
        _ => BatteryPower::Unknown,
    };
    let settings = device.settings()?;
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

/// The mouse for one reading. Everything that would change it is refused
/// before anything is sent.
struct Device<'a, T> {
    io: &'a mut T,
    link: DexLink,
    indices: Vec<(Feature, u8)>,
    /// Why the last query failed, which `Fault` does not say.
    failure: Option<Failure>,
}

impl<T: ReportIo> Device<'_, T> {
    fn get(&mut self, query: Query) -> Result<Reply, Failure> {
        let (feature, function, parameters) = query.parts();
        let index = self.index(feature)?;
        let mut bytes = [0; LONG_SIZE];
        let target = match self.link {
            DexLink::Cable => SELF_TARGET,
            DexLink::Receiver => SLOT_TARGET,
        };
        bytes[..4].copy_from_slice(&[LONG, target, index, function << 4 | SOFTWARE]);
        bytes[4..8].copy_from_slice(&parameters);
        self.io.exchange(&Request {
            bytes,
            length: LONG_SIZE,
            answer: (LONG, LONG_SIZE),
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

    fn settings(&mut self) -> Result<Option<DexSettings>, Failure> {
        let layout = self.get(Query::Layout)?;
        let active = self.get(Query::ActiveProfile)?;
        if layout[..LAYOUT.len()] != LAYOUT || active[..2] != ACTIVE_PROFILE.to_be_bytes() {
            return Ok(None);
        }
        match Session::open(self, SaveGate::Proven) {
            Ok(session) => Ok(Some(session.settings())),
            Err(Fault) => self.failure.take().map_or(Ok(None), Err),
        }
    }

    fn ask(&mut self, query: Query) -> Result<Reply, Fault> {
        self.get(query).map_err(|failure| {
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
            1 => Ok(Mode::Onboard),
            2 => Ok(Mode::Host),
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
                offset: offset as u8,
            })?;
            if offset == last && sector[last] != block[0] {
                return Err(Fault);
            }
            sector[offset..offset + BLOCK].copy_from_slice(&block);
        }
        Ok(sector)
    }

    fn set_mode(&mut self, _: Mode) -> Result<(), Fault> {
        Err(Fault)
    }

    fn set_sensor(&mut self, _: Level) -> Result<(), Fault> {
        Err(Fault)
    }

    fn set_rate(&mut self, _: u8) -> Result<(), Fault> {
        Err(Fault)
    }

    fn keep_backup(&mut self, _: &Sector) -> Result<(), Fault> {
        Err(Fault)
    }

    fn write_sector(&mut self, _: &Sector) -> Result<(), Fault> {
        Err(Fault)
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
        charge: [u8; 3],
        /// The code the receiver gives instead of the answer of the mouse.
        away: Option<u8>,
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

    impl Bench {
        fn new(link: DexLink) -> Self {
            Self {
                mouse: SimulatedMouse::new(link),
                wireless_id: WIRELESS_ID,
                model: MODEL,
                profile: 1,
                charge: [82, 8, 0],
                away: None,
                sent: Vec::new(),
            }
        }

        fn feature(&mut self, index: u8, function: u8, data: [u8; 4]) -> Vec<u8> {
            let feature = TABLE.iter().find(|entry| entry.1 == index);
            match (feature.map_or(0, |entry| entry.0), function) {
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
                (0x8100, 0) => LAYOUT.to_vec(),
                (0x8100, 2) => vec![1],
                (0x8100, 4) => vec![0, self.profile],
                (0x8100, 5) => {
                    let [0, 1, 0, offset] = data else {
                        panic!("setor {data:?}")
                    };
                    self.mouse.sector[usize::from(offset)..][..BLOCK].to_vec()
                }
                other => panic!("pedido fora da lista: {other:04x?}"),
            }
        }
    }

    impl ReportIo for Bench {
        fn exchange(&mut self, request: &Request) -> Result<Reply, Failure> {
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
                    report.extend(self.feature(bytes[2], bytes[3] >> 4, data));
                    report.resize(LONG_SIZE, 0);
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
    }

    #[test]
    fn both_links_give_the_identity_the_battery_and_the_levels() {
        for (link, target, rate) in [(DexLink::Cable, 0xff, 1_000), (DexLink::Receiver, 1, 8_000)] {
            let mut bench = Bench::new(link);
            let reading = read_mouse(&mut bench, link).unwrap();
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
            assert_eq!(read_mouse(&mut bench, DexLink::Receiver), Err(failure));
            assert_eq!(bench.sent.len(), 1, "nada mais é enviado");
        }
    }

    #[test]
    fn another_model_gives_no_values() {
        let mut bench = Bench::new(DexLink::Cable);
        bench.model[3] = 0xa1;
        let result = read_mouse(&mut bench, DexLink::Cable);
        assert_eq!(result, Err(Failure::Unexpected));
    }

    #[test]
    fn a_memory_outside_the_known_format_only_hides_the_levels() {
        let mut other_profile = Bench::new(DexLink::Cable);
        other_profile.profile = 2;
        let mut damaged = Bench::new(DexLink::Cable);
        damaged.mouse.sector[100] ^= 1;
        assert!(Profile::read(&damaged.mouse.sector).is_none());
        for mut bench in [other_profile, damaged] {
            let reading = read_mouse(&mut bench, DexLink::Cable).unwrap();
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
            let reading = read_mouse(&mut bench, DexLink::Cable).unwrap();
            assert_eq!(reading.battery, (100, power));
        }
        let mut bench = Bench::new(DexLink::Cable);
        bench.charge[0] = 101;
        let result = read_mouse(&mut bench, DexLink::Cable);
        assert_eq!(result, Err(Failure::Unexpected));
    }

    #[test]
    fn a_change_is_refused_without_sending_anything() {
        let mut bench = Bench::new(DexLink::Cable);
        let mut device = Device {
            io: &mut bench,
            link: DexLink::Cable,
            indices: Vec::new(),
            failure: None,
        };
        let level = Level {
            x: 850,
            y: 850,
            lod: 1,
        };
        for refused in [
            device.set_mode(Mode::Host),
            device.set_sensor(level),
            device.set_rate(0),
            device.keep_backup(&[0; SECTOR]),
            device.write_sector(&[0; SECTOR]),
        ] {
            assert_eq!(refused, Err(Fault));
        }
        assert!(bench.sent.is_empty());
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
