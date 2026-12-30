//! Semantic read batches for the A50. Polling decisions depend on authorization,
//! visibility and the lifetime of the selected HID context.

use std::time::{Duration, Instant};

use crate::{ValueFreshness, operations::OperationError};

use super::{
    BatteryReading, FirmwareReading, HeadsetState, NativeNoiseGate, NativePercent, live_balance,
    protocol::{Bank, Reply, Request},
    transport::{Context, Gates, HidSession, ReadMiss, ReportIo},
};

const STATUS_INTERVAL: Duration = Duration::from_secs(15);
const BATTERY_INTERVAL: Duration = Duration::from_secs(30);
const HOME_STATUS_INTERVAL: Duration = Duration::from_secs(30);
const HOME_BATTERY_INTERVAL: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadScope {
    Hidden,
    /// No view needs the headset, but a notification does (REF-026): status and
    /// battery only, at the Home rhythm.
    Background,
    Home,
    Device,
    /// The Controls page: as `Device`, and the bar follows the headset (REF-088).
    Controls,
}

impl ReadScope {
    fn intervals(self) -> Option<(Duration, Duration)> {
        match self {
            Self::Hidden => None,
            Self::Home | Self::Background => Some((HOME_STATUS_INTERVAL, HOME_BATTERY_INTERVAL)),
            Self::Device | Self::Controls => Some((STATUS_INTERVAL, BATTERY_INTERVAL)),
        }
    }

    fn settings(self) -> bool {
        matches!(self, Self::Device | Self::Controls)
    }
}

#[derive(Clone, Copy, Default)]
pub struct ReadPlan {
    pub status: bool,
    pub battery: bool,
    pub firmware: bool,
    pub settings: bool,
    pub balance: bool,
    /// Never planned: the headset left before it answered this round.
    pub missed: bool,
}

impl ReadPlan {
    pub fn is_empty(self) -> bool {
        !(self.status || self.battery || self.firmware || self.settings || self.balance)
    }
}

#[derive(Default)]
pub struct ReadSchedule {
    last_status: Option<Instant>,
    last_battery: Option<Instant>,
    last_settings: Option<Instant>,
    last_balance: Option<Instant>,
    /// The headset did not answer, and the base said why. It is only asked again with the
    /// next state, also on its stand, where it usually answers.
    missed: bool,
    checked_firmware: bool,
    invalidated: bool,
}

impl ReadSchedule {
    /// This schedule belongs to one HID generation. On a desynchronized handle,
    /// drop it and revalidate the context instead of polling the same session.
    pub fn due(
        &self,
        now: Instant,
        scope: ReadScope,
        read_authorized: bool,
        headset: HeadsetState,
    ) -> ReadPlan {
        let Some((status_interval, battery_interval)) = scope.intervals() else {
            return ReadPlan::default();
        };
        if !read_authorized || self.invalidated {
            return ReadPlan::default();
        }
        let status = deadline(self.last_status, status_interval, now) <= now;
        let dependent = headset.permits_battery() && !self.missed || status;
        ReadPlan {
            status,
            battery: dependent && deadline(self.last_battery, battery_interval, now) <= now,
            settings: scope.settings()
                && dependent
                && deadline(self.last_settings, STATUS_INTERVAL, now) <= now,
            balance: scope == ReadScope::Controls
                && dependent
                && deadline(self.last_balance, live_balance::INTERVAL, now) <= now,
            firmware: scope.settings() && !self.checked_firmware,
            missed: false,
        }
    }

    pub fn next_poll(
        &self,
        now: Instant,
        scope: ReadScope,
        headset: HeadsetState,
    ) -> Option<Instant> {
        let (status_interval, battery_interval) = scope.intervals()?;
        if self.invalidated {
            return None;
        }
        let mut next = deadline(self.last_status, status_interval, now);
        if headset.permits_battery() && !self.missed {
            next = next.min(deadline(self.last_battery, battery_interval, now));
            if scope.settings() {
                next = next.min(deadline(self.last_settings, STATUS_INTERVAL, now));
            }
            if scope == ReadScope::Controls {
                next = next.min(deadline(self.last_balance, live_balance::INTERVAL, now));
            }
        }
        if scope.settings() && !self.checked_firmware {
            next = next.min(now);
        }
        Some(next)
    }

    pub fn complete(&mut self, observed: ReadPlan, now: Instant, headset: HeadsetState) {
        if observed.status {
            self.last_status = Some(now);
            self.missed = observed.missed;
            if !headset.permits_battery() || self.missed {
                self.last_battery = None;
                self.last_settings = None;
                self.last_balance = None;
            }
        }
        if observed.battery {
            self.last_battery = Some(now);
        }
        if observed.settings {
            self.last_settings = Some(now);
        }
        if observed.balance {
            self.last_balance = Some(now);
        }
        self.checked_firmware |= observed.firmware;
    }

    pub fn headset_missed(&self) -> bool {
        self.missed
    }

    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }
}

fn deadline(last: Option<Instant>, interval: Duration, now: Instant) -> Instant {
    last.and_then(|instant| instant.checked_add(interval))
        .unwrap_or(now)
}

#[derive(Clone)]
pub struct Telemetry {
    pub headset: HeadsetState,
    pub battery: Option<BatteryReading>,
    pub base_firmware: Option<FirmwareReading>,
    pub headset_firmware: Option<FirmwareReading>,
    pub sidetone: Option<NativePercent>,
    pub noise_gate: Option<NativeNoiseGate>,
    pub alerts: Option<NativePercent>,
    /// Raw position of the balance of the headset (REF-088).
    pub balance: Option<u8>,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self {
            headset: HeadsetState::Unknown,
            battery: None,
            base_firmware: None,
            headset_firmware: None,
            sidetone: None,
            noise_gate: None,
            alerts: None,
            balance: None,
        }
    }
}

impl Telemetry {
    pub fn update(
        &mut self,
        plan: ReadPlan,
        context: &Context,
        query: impl FnMut(Request) -> Result<Reply, ReadMiss>,
        monotonic_now: impl Fn() -> Instant,
        wall_now_ms: impl Fn() -> f64,
    ) -> Result<ReadPlan, OperationError> {
        let mut observed = ReadPlan::default();
        match self.read_round(
            plan,
            context,
            query,
            monotonic_now,
            wall_now_ms,
            &mut observed,
        ) {
            Ok(()) => Ok(observed),
            // It left halfway: what this round already read is of the headset before that.
            Err(ReadMiss::HeadsetAway(headset)) => {
                self.headset = headset;
                self.mark_headset_stale();
                Ok(ReadPlan {
                    status: true,
                    firmware: observed.firmware,
                    missed: true,
                    ..ReadPlan::default()
                })
            }
            Err(ReadMiss::Failed(error)) => Err(error),
        }
    }

    fn read_round(
        &mut self,
        plan: ReadPlan,
        context: &Context,
        mut query: impl FnMut(Request) -> Result<Reply, ReadMiss>,
        monotonic_now: impl Fn() -> Instant,
        wall_now_ms: impl Fn() -> f64,
        observed: &mut ReadPlan,
    ) -> Result<(), ReadMiss> {
        if plan.firmware {
            self.base_firmware = Some(read_version(
                &mut query,
                Request::BaseMajor,
                Request::BaseMinor,
            )?);
            observed.firmware = true;
        }
        // The headset is asked for nothing before the base says that it is there: a query
        // without an answer blocks the USB connection.
        if !plan.is_empty() {
            self.headset = HeadsetState::Unknown;
            let Reply::Status(headset) = query(Request::Status)? else {
                return Err(OperationError::Malformed.into());
            };
            let was_fresh = self
                .headset_firmware
                .as_ref()
                .is_some_and(|reading| reading.freshness == ValueFreshness::Current);
            self.headset = headset;
            observed.status = true;
            if self.headset.permits_battery() && (plan.firmware || !was_fresh) {
                self.headset_firmware = Some(read_version(
                    &mut query,
                    Request::HeadsetMajor,
                    Request::HeadsetMinor,
                )?);
            }
        }
        if !self.headset.permits_battery() {
            self.mark_headset_stale();
            return Ok(());
        }
        if plan.battery {
            let Reply::Battery { percent, charging } = query(Request::Battery)? else {
                return Err(OperationError::Malformed.into());
            };
            self.battery = BatteryReading::new(
                percent,
                charging,
                context.hid_generation,
                monotonic_now(),
                wall_now_ms(),
            );
            if self.battery.is_none() {
                return Err(OperationError::Malformed.into());
            }
            observed.battery = true;
        }
        if plan.settings {
            let Reply::Sidetone(sidetone) = query(Request::Sidetone)? else {
                return Err(OperationError::Malformed.into());
            };
            let Reply::NoiseGate(noise_gate) = query(Request::NoiseGate)? else {
                return Err(OperationError::Malformed.into());
            };
            let Reply::AlertVolume {
                bank: Bank::Active,
                percent: active,
            } = query(Request::AlertVolume(Bank::Active))?
            else {
                return Err(OperationError::Malformed.into());
            };
            let Reply::AlertVolume {
                bank: Bank::Saved,
                percent: saved,
            } = query(Request::AlertVolume(Bank::Saved))?
            else {
                return Err(OperationError::Malformed.into());
            };
            self.sidetone = Some(sidetone);
            self.noise_gate = Some(noise_gate);
            self.alerts = Some(NativePercent { active, saved });
            observed.settings = true;
        }
        if plan.balance {
            let Reply::LiveBalance(raw) = query(Request::LiveBalance)? else {
                return Err(OperationError::Malformed.into());
            };
            self.balance = Some(raw);
            observed.balance = true;
        }
        Ok(())
    }

    pub fn invalidate(&mut self) {
        self.headset = HeadsetState::Unknown;
        self.mark_headset_stale();
        if let Some(base) = &mut self.base_firmware {
            base.freshness = ValueFreshness::Stale;
        }
    }

    fn mark_headset_stale(&mut self) {
        if let Some(firmware) = &mut self.headset_firmware {
            firmware.freshness = ValueFreshness::Stale;
        }
        if let Some(battery) = &mut self.battery {
            battery.invalidate();
        }
        self.sidetone = None;
        self.noise_gate = None;
        self.alerts = None;
        self.balance = None;
    }
}

pub fn observe<T: ReportIo>(
    session: &mut HidSession<T>,
    context: &Context,
    gates: Gates,
    schedule: &mut ReadSchedule,
    telemetry: &mut Telemetry,
    scope: ReadScope,
    wall_now_ms: impl Fn() -> f64,
) -> Result<(), OperationError> {
    if !gates.read {
        session.close();
        schedule.invalidate();
        telemetry.invalidate();
        return Err(OperationError::NotAuthorized);
    }
    let plan = schedule.due(Instant::now(), scope, gates.read, telemetry.headset);
    if plan.is_empty() {
        return Ok(());
    }
    match telemetry.update(
        plan,
        context,
        |request| session.read(context, gates, request, Instant::now),
        Instant::now,
        wall_now_ms,
    ) {
        Ok(observed) => {
            schedule.complete(observed, Instant::now(), telemetry.headset);
            Ok(())
        }
        Err(error) => {
            session.close();
            schedule.invalidate();
            telemetry.invalidate();
            Err(error)
        }
    }
}

fn read_version(
    query: &mut impl FnMut(Request) -> Result<Reply, ReadMiss>,
    major: Request,
    minor: Request,
) -> Result<FirmwareReading, ReadMiss> {
    let Reply::FirmwareMajor(major) = query(major)? else {
        return Err(OperationError::Malformed.into());
    };
    let Reply::FirmwareMinor(minor) = query(minor)? else {
        return Err(OperationError::Malformed.into());
    };
    Ok(FirmwareReading {
        version: format!("{major}.{minor}"),
        freshness: ValueFreshness::Current,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceId;

    /// Fake HID handle of a validated A50: answers every telemetry GET and
    /// records the raw bytes of each report that reaches the wire.
    #[derive(Clone, Default)]
    struct Wire {
        sent: std::rc::Rc<std::cell::RefCell<Vec<[u8; super::super::protocol::REPORT_SIZE]>>>,
        headset_status: std::rc::Rc<std::cell::Cell<u8>>,
        fail_next: std::rc::Rc<std::cell::Cell<bool>>,
    }

    impl ReportIo for Wire {
        fn exchange(
            &mut self,
            _: &Context,
            request: Request,
            _: Instant,
        ) -> Result<[u8; super::super::protocol::REPORT_SIZE], OperationError> {
            let report = request.encode()?;
            self.sent.borrow_mut().push(report);
            if self.fail_next.replace(false) {
                return Err(OperationError::Timeout);
            }
            let body: Vec<u8> = match report[1] {
                0x03 => {
                    let mut body = vec![0; 25];
                    body[21..25].copy_from_slice(&40372u32.to_le_bytes());
                    body
                }
                0x55 | 0xd6 => vec![43],
                0xda => 39964u32.to_le_bytes().to_vec(),
                0x54 => vec![self.headset_status.get()],
                0x7c => vec![73],
                0x68 if report[3] == 5 => vec![0x68, 5, 0, 0],
                0x6a => vec![0x6a, super::super::NoiseGate::Home.wire(), 2],
                0x7a => vec![35],
                0x72 => vec![126],
                command => panic!("relatório inesperado no fio: {command:#04x}"),
            };
            let mut reply = [0; super::super::protocol::REPORT_SIZE];
            reply[..3].copy_from_slice(&[2, 2, body.len() as u8]);
            reply[3..3 + body.len()].copy_from_slice(&body);
            Ok(reply)
        }

        fn close(&mut self) {}
    }

    impl Wire {
        /// Every report sent so far, judged by its bytes: no SET command
        /// (0x62, 0x64, 0x76) and no modifying EQ report.
        fn assert_only_queries(&self) -> usize {
            let sent = self.sent.borrow();
            for report in sent.iter() {
                assert!(
                    !matches!(report[1], 0x62 | 0x64 | 0x76),
                    "SET nativo transmitido: {:#04x}",
                    report[1]
                );
                assert!(
                    [0x03, 0x55, 0xda, 0xd6, 0x54, 0x7c, 0x68, 0x6a, 0x7a, 0x72]
                        .contains(&report[1]),
                    "relatório fora da leitura passiva: {:#04x}",
                    report[1]
                );
            }
            sent.len()
        }
    }

    /// Every gate open, including the writes: only the absence of a request
    /// keeps a modifying report off the wire, not a closed gate.
    const ALL_GATES: Gates = Gates {
        read: true,
        sidetone: true,
        noise_gate: true,
        alerts: true,
        eq_activate_bench: true,
        eq_volatile_bench: true,
        eq_save: true,
    };

    #[test]
    fn opening_reconnecting_and_observing_send_only_queries() {
        let context = Context {
            device: DeviceId::from_verified_key("fixture").unwrap(),
            usb_generation: 1,
            hid_generation: 2,
        };
        let wire = Wire::default();
        wire.headset_status.set(2);
        let mut telemetry = Telemetry::default();

        // Opening: a new session runs the complete first round.
        let mut schedule = ReadSchedule::default();
        let mut session = HidSession::new(context.clone(), wire.clone());
        observe(
            &mut session,
            &context,
            ALL_GATES,
            &mut schedule,
            &mut telemetry,
            ReadScope::Device,
            || 0.0,
        )
        .unwrap();
        assert!(telemetry.sidetone.is_some() && telemetry.alerts.is_some());
        let opened = wire.assert_only_queries();
        assert!(
            opened >= 10,
            "a abertura leu firmware, estado, bateria e ajustes"
        );

        // Passive observation over time, including the headset going away and
        // coming back (as another headset could on the same base).
        let start = Instant::now();
        for (step, status) in [2, 2, 0, 0, 2, 2].into_iter().enumerate() {
            wire.headset_status.set(status);
            let now = start + BATTERY_INTERVAL * (step as u32 + 1);
            let plan = schedule.due(now, ReadScope::Device, true, telemetry.headset);
            assert!(!plan.is_empty());
            let observed = telemetry
                .update(
                    plan,
                    &context,
                    |request| session.read(&context, ALL_GATES, request, || now),
                    || now,
                    || 0.0,
                )
                .unwrap();
            schedule.complete(observed, now, telemetry.headset);
        }
        let observed = wire.assert_only_queries();
        assert!(observed > opened);

        // Loss of communication, then a new handle on the same base: the
        // telemetry is kept, the schedule restarts, nothing is reapplied.
        wire.fail_next.set(true);
        let mut lost = ReadSchedule::default();
        assert!(
            observe(
                &mut session,
                &context,
                ALL_GATES,
                &mut lost,
                &mut telemetry,
                ReadScope::Device,
                || 0.0
            )
            .is_err()
        );
        let mut reopened = HidSession::new(context.clone(), wire.clone());
        let mut schedule = ReadSchedule::default();
        observe(
            &mut reopened,
            &context,
            ALL_GATES,
            &mut schedule,
            &mut telemetry,
            ReadScope::Device,
            || 0.0,
        )
        .unwrap();
        assert!(wire.assert_only_queries() > observed);
        assert_eq!(telemetry.headset, HeadsetState::On);
    }

    #[test]
    fn cadence_is_monotonic_and_stops_when_hidden_or_invalidated() {
        let now = Instant::now();
        let mut schedule = ReadSchedule::default();
        let due = |schedule: &ReadSchedule, now| {
            schedule.due(now, ReadScope::Device, true, HeadsetState::On)
        };
        assert!(
            schedule
                .due(now, ReadScope::Hidden, true, HeadsetState::On)
                .is_empty()
        );
        assert!(
            schedule
                .due(now, ReadScope::Device, false, HeadsetState::On)
                .is_empty()
        );
        let first = due(&schedule, now);
        assert!(first.status && first.battery && first.firmware && first.settings);
        assert!(
            due(&schedule, now).settings,
            "consulta cancelada não altera a agenda"
        );
        schedule.complete(first, now, HeadsetState::On);
        assert!(due(&schedule, now).is_empty());
        let next = due(&schedule, now + STATUS_INTERVAL);
        assert!(next.status && next.settings && !next.battery && !next.firmware);
        assert!(due(&schedule, now + BATTERY_INTERVAL).battery);
        assert_eq!(
            schedule.next_poll(now, ReadScope::Home, HeadsetState::On),
            Some(now + HOME_STATUS_INTERVAL)
        );
        schedule.invalidate();
        assert!(due(&schedule, now + BATTERY_INTERVAL * 2).is_empty());
        assert_eq!(
            schedule.next_poll(now, ReadScope::Device, HeadsetState::On),
            None
        );
    }

    /// REF-088: only the Controls page asks for the balance, at its own pace and
    /// without repeating the other readings.
    #[test]
    fn only_the_controls_page_follows_the_balance_of_the_headset() {
        let now = Instant::now();
        let on = HeadsetState::On;
        let first = ReadSchedule::default().due(now, ReadScope::Controls, true, on);
        assert!(first.balance && first.settings && first.firmware);
        for scope in [ReadScope::Device, ReadScope::Home, ReadScope::Background] {
            assert!(!ReadSchedule::default().due(now, scope, true, on).balance);
        }
        let mut schedule = ReadSchedule::default();
        schedule.complete(first, now, on);
        let next = now + live_balance::INTERVAL;
        assert_eq!(schedule.next_poll(now, ReadScope::Controls, on), Some(next));
        let plan = schedule.due(next, ReadScope::Controls, true, on);
        assert!(plan.balance && !plan.status && !plan.battery && !plan.settings);

        let context = Context {
            device: DeviceId::from_verified_key("fixture").unwrap(),
            usb_generation: 1,
            hid_generation: 2,
        };
        let mut telemetry = Telemetry {
            headset: on,
            headset_firmware: Some(FirmwareReading {
                version: "39964.43".into(),
                freshness: ValueFreshness::Current,
            }),
            ..Telemetry::default()
        };
        let mut asked = Vec::new();
        let observed = telemetry
            .update(
                plan,
                &context,
                |request| {
                    asked.push(request);
                    Ok(match request {
                        Request::Status => Reply::Status(on),
                        Request::HeadsetMajor => Reply::FirmwareMajor(39964),
                        Request::HeadsetMinor => Reply::FirmwareMinor(43),
                        _ => Reply::LiveBalance(200),
                    })
                },
                || next,
                || 0.0,
            )
            .unwrap();
        assert_eq!(asked, [Request::Status, Request::LiveBalance]);
        assert!(observed.balance);
        assert_eq!(telemetry.balance, Some(200));

        // Turned off between two readings, only the base is asked, and no position is left.
        asked.clear();
        let mut off = telemetry.clone();
        off.update(
            plan,
            &context,
            |request| {
                asked.push(request);
                Ok(Reply::Status(HeadsetState::Off))
            },
            || next,
            || 0.0,
        )
        .unwrap();
        assert_eq!(asked, [Request::Status]);
        assert_eq!(off.balance, None);
        schedule.complete(
            ReadPlan {
                status: true,
                ..ReadPlan::default()
            },
            next,
            HeadsetState::Off,
        );
        let later = next + live_balance::INTERVAL;
        assert!(
            schedule
                .due(later, ReadScope::Controls, true, HeadsetState::Off)
                .is_empty()
        );
        telemetry.invalidate();
        assert_eq!(telemetry.balance, None);
    }

    #[test]
    fn fone_desligado_consulta_so_base_e_estado() {
        let now = Instant::now();
        let context = Context {
            device: DeviceId::from_verified_key("fixture").unwrap(),
            usb_generation: 1,
            hid_generation: 2,
        };
        let mut requests = Vec::new();
        let mut telemetry = Telemetry::default();
        let completed = telemetry
            .update(
                ReadSchedule::default().due(now, ReadScope::Device, true, HeadsetState::Unknown),
                &context,
                |request| {
                    requests.push(request);
                    Ok(match request {
                        Request::BaseMajor => Reply::FirmwareMajor(40372),
                        Request::BaseMinor => Reply::FirmwareMinor(43),
                        Request::Status => Reply::Status(HeadsetState::Off),
                        _ => panic!("consulta dependente enviada para fone desligado"),
                    })
                },
                || now,
                || 0.0,
            )
            .unwrap();
        assert_eq!(
            requests,
            [Request::BaseMajor, Request::BaseMinor, Request::Status]
        );
        assert_eq!(telemetry.headset, HeadsetState::Off);
        assert_eq!(
            telemetry.base_firmware.as_ref().unwrap().version,
            "40372.43"
        );
        assert!(telemetry.battery.is_none());

        let mut schedule = ReadSchedule::default();
        schedule.complete(completed, now, telemetry.headset);
        assert_eq!(
            schedule.next_poll(now, ReadScope::Device, HeadsetState::Off),
            Some(now + STATUS_INTERVAL)
        );
        assert!(
            schedule
                .due(now, ReadScope::Device, true, HeadsetState::Off)
                .is_empty()
        );

        let ready = now + STATUS_INTERVAL;
        let plan = schedule.due(ready, ReadScope::Device, true, telemetry.headset);
        assert!(plan.status && plan.battery && plan.settings && !plan.firmware);
        let completed = telemetry
            .update(
                plan,
                &context,
                |request| {
                    Ok(match request {
                        Request::Status => Reply::Status(HeadsetState::On),
                        Request::HeadsetMajor => Reply::FirmwareMajor(39964),
                        Request::HeadsetMinor => Reply::FirmwareMinor(43),
                        Request::Battery => Reply::Battery {
                            percent: 73,
                            charging: false,
                        },
                        Request::Sidetone => Reply::Sidetone(NativePercent {
                            active: 0,
                            saved: 0,
                        }),
                        Request::NoiseGate => Reply::NoiseGate(NativeNoiseGate {
                            active: super::super::NoiseGate::Home,
                            saved: super::super::NoiseGate::Home,
                        }),
                        Request::AlertVolume(bank) => Reply::AlertVolume { bank, percent: 35 },
                        _ => panic!("consulta fora da rodada do fone"),
                    })
                },
                || ready,
                || 1000.0,
            )
            .unwrap();
        assert!(completed.status && completed.battery && completed.settings && !completed.firmware);
        assert_eq!(telemetry.headset_firmware.unwrap().version, "39964.43");
        let battery = telemetry.battery.unwrap();
        let expiry = battery.expires_at().unwrap();
        assert_eq!(
            battery.classify(Some(2), HeadsetState::On, ready).freshness,
            ValueFreshness::Current
        );
        assert_eq!(
            battery
                .classify(Some(2), HeadsetState::On, expiry)
                .freshness,
            ValueFreshness::Stale
        );
        assert_eq!(
            battery.classify(Some(3), HeadsetState::On, ready).freshness,
            ValueFreshness::Stale
        );
    }

    /// The headset is turned off between the state and the reading that follows it, or
    /// something else silences that reading.
    #[derive(Clone, Copy, PartialEq)]
    enum Silence {
        HeadsetOff,
        /// Put on its stand, for each value that the base may use for it.
        HeadsetDocked(u8),
        HeadsetSaidOn,
        BaseSilent,
        /// The answer comes late, in place of the reply to the given question of the check.
        Late(usize),
        /// The name of a slot, long enough to pass for the firmware of the base.
        LateName,
    }

    struct Cut {
        at: u8,
        /// What comes instead of the answer: status, length and first byte. Nothing at all
        /// without it.
        instead: Option<[u8; 3]>,
        silence: Silence,
        /// Questions since the silence. Zero before it.
        after: usize,
        sent: std::rc::Rc<std::cell::RefCell<Vec<u8>>>,
        closed: std::rc::Rc<std::cell::Cell<bool>>,
    }

    impl ReportIo for Cut {
        fn exchange(
            &mut self,
            context: &Context,
            request: Request,
            deadline: Instant,
        ) -> Result<[u8; super::super::protocol::REPORT_SIZE], OperationError> {
            let command = request.encode()?[1];
            self.sent.borrow_mut().push(command);
            if self.after == 0 && command == self.at {
                self.after = 1;
                let [status, length, first] = self.instead.ok_or(OperationError::Timeout)?;
                let mut reply = [0; super::super::protocol::REPORT_SIZE];
                reply[..4].copy_from_slice(&[2, status, length, first]);
                return Ok(reply);
            }
            let wire = Wire::default();
            wire.headset_status.set(2);
            if self.after > 0 {
                let question = self.after;
                self.after += 1;
                match self.silence {
                    Silence::BaseSilent => return Err(OperationError::Timeout),
                    Silence::HeadsetSaidOn => {}
                    Silence::HeadsetOff => wire.headset_status.set(0),
                    Silence::HeadsetDocked(raw) => wire.headset_status.set(raw),
                    Silence::LateName if question == 3 => {
                        let mut reply = [0; super::super::protocol::REPORT_SIZE];
                        reply[..5].copy_from_slice(&[2, 2, 52, 0x6e, 1]);
                        reply[5..55].fill(b'A');
                        return Ok(reply);
                    }
                    Silence::LateName => wire.headset_status.set(0),
                    // From there on, every reply is the one of the question before.
                    Silence::Late(first) if question == first => {
                        let mut reply = [0; super::super::protocol::REPORT_SIZE];
                        reply[..3].copy_from_slice(&[2, 2, 1]);
                        return Ok(reply);
                    }
                    Silence::Late(first) if question > first => {
                        return wire.clone().exchange(context, Request::Status, deadline);
                    }
                    Silence::Late(_) => {}
                }
            }
            wire.clone().exchange(context, request, deadline)
        }

        fn close(&mut self) {
            self.closed.set(true);
        }
    }

    #[test]
    fn a_headset_turned_off_before_it_answers_does_not_fail_the_connection() {
        let context = Context {
            device: DeviceId::from_verified_key("fixture").unwrap(),
            usb_generation: 1,
            hid_generation: 2,
        };
        let round = |at, instead, silence| {
            let sent = std::rc::Rc::default();
            let closed = std::rc::Rc::default();
            let io = Cut {
                at,
                instead,
                silence,
                after: 0,
                sent: std::rc::Rc::clone(&sent),
                closed: std::rc::Rc::clone(&closed),
            };
            let mut session = HidSession::new(context.clone(), io);
            let mut schedule = ReadSchedule::default();
            let mut telemetry = Telemetry::default();
            let result = observe(
                &mut session,
                &context,
                ALL_GATES,
                &mut schedule,
                &mut telemetry,
                ReadScope::Controls,
                || 0.0,
            );
            let next = schedule.next_poll(Instant::now(), ReadScope::Controls, telemetry.headset);
            let sent = sent.borrow().clone();
            (result, closed.get(), telemetry, next, sent)
        };
        // Silence, a refusal of the base and an answer without a value.
        let answers = [None, Some([1, 20, 0]), Some([2, 0, 0])];
        // Firmware, battery, each setting and the balance: all have the same window.
        for (instead, (at, (silence, headset))) in answers.into_iter().flat_map(|instead| {
            [0xda, 0xd6, 0x7c, 0x68, 0x6a, 0x7a, 0x72]
                .into_iter()
                .flat_map(|at| {
                    [
                        (Silence::HeadsetOff, HeadsetState::Off),
                        (Silence::HeadsetDocked(1), HeadsetState::Docked),
                        (Silence::HeadsetDocked(3), HeadsetState::Docked),
                    ]
                    .map(|case| (at, case))
                })
                .map(move |case| (instead, case))
        }) {
            let (result, closed, telemetry, next, sent) = round(at, instead, silence);
            assert_eq!(result, Ok(()), "{at:#04x}");
            assert!(!closed, "{at:#04x}");
            assert_eq!(telemetry.headset, headset);
            assert!(telemetry.sidetone.is_none() && telemetry.balance.is_none());
            assert!(telemetry.battery.is_none_or(|battery| {
                battery
                    .classify(Some(2), HeadsetState::On, Instant::now())
                    .freshness
                    == ValueFreshness::Stale
            }));
            // Only the base is asked again, and the next round finds the headset back.
            assert!(sent.ends_with(&[at, 0x03, 0x54, 0x03]), "{sent:02x?}");
            // Also on its stand: a headset that keeps silent is not asked without a pause.
            let wait = next.unwrap() - Instant::now();
            assert!(wait > STATUS_INTERVAL - Duration::from_secs(1), "{wait:?}");

            let failure = if instead.is_some() {
                OperationError::Malformed
            } else {
                OperationError::Timeout
            };
            for silence in [
                Silence::HeadsetSaidOn,
                Silence::BaseSilent,
                Silence::Late(1),
                Silence::Late(2),
                Silence::LateName,
            ] {
                let (result, closed, telemetry, next, _) = round(at, instead, silence);
                assert_eq!(result, Err(failure), "{at:#04x}");
                assert!(closed && next.is_none());
                assert_eq!(telemetry.headset, HeadsetState::Unknown);
            }
        }
        // The base always answers for itself: neither its silence nor its refusal is forgiven.
        for at in [0x03, 0x55, 0x54] {
            let (result, closed, .., sent) = round(at, Some([1, 20, 0]), Silence::HeadsetOff);
            assert_eq!(result, Err(OperationError::Malformed), "{at:#04x}");
            assert!(closed && sent.last() == Some(&at));
            let (result, closed, .., sent) = round(at, None, Silence::HeadsetOff);
            assert_eq!(result, Err(OperationError::Timeout), "{at:#04x}");
            assert!(closed);
            assert_eq!(sent.last(), Some(&at), "nada depois do silêncio da base");
        }
    }

    #[test]
    fn a_headset_that_missed_a_question_is_asked_again_only_after_the_next_state() {
        let start = Instant::now();
        let mut schedule = ReadSchedule::default();
        let all = ReadPlan {
            status: true,
            battery: true,
            firmware: true,
            settings: true,
            balance: true,
            missed: false,
        };
        schedule.complete(all, start, HeadsetState::On);
        let missed = ReadPlan {
            status: true,
            missed: true,
            ..ReadPlan::default()
        };
        schedule.complete(missed, start, HeadsetState::Docked);
        assert!(schedule.headset_missed());
        let due = |schedule: &ReadSchedule, after| {
            schedule.due(
                start + after,
                ReadScope::Controls,
                true,
                HeadsetState::Docked,
            )
        };
        let early = STATUS_INTERVAL - Duration::from_millis(1);
        assert!(due(&schedule, early).is_empty());
        let round = due(&schedule, STATUS_INTERVAL);
        assert!(round.status && round.battery && round.settings && round.balance);
        // It answered this time: the pace of a headset on its stand is back.
        schedule.complete(round, start + STATUS_INTERVAL, HeadsetState::Docked);
        assert!(!schedule.headset_missed());
        let balance = due(&schedule, STATUS_INTERVAL + live_balance::INTERVAL);
        assert!(balance.balance && !balance.status);
    }
}
