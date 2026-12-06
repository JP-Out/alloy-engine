//! Semantic read batches for the A50. Polling decisions depend on authorization,
//! visibility and the lifetime of the selected HID context.

use std::time::{Duration, Instant};

use crate::{ValueFreshness, operations::OperationError};

use super::{
    BatteryReading, FirmwareReading, HeadsetState, NativeNoiseGate, NativePercent,
    protocol::{Bank, Reply, Request},
    transport::{Context, Gates, HidSession, ReportIo},
};

const STATUS_INTERVAL: Duration = Duration::from_secs(15);
const BATTERY_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Default)]
pub struct ReadPlan {
    pub status: bool,
    pub battery: bool,
    pub firmware: bool,
    pub settings: bool,
}

#[derive(Default)]
pub struct ReadSchedule {
    next_status: Option<Instant>,
    next_battery: Option<Instant>,
    next_settings: Option<Instant>,
    checked_firmware: bool,
    invalidated: bool,
}

impl ReadSchedule {
    /// This schedule belongs to one HID generation. On a desynchronized handle,
    /// drop it and revalidate the context instead of polling the same session.
    pub fn due(&mut self, now: Instant, view_active: bool, read_authorized: bool) -> ReadPlan {
        if !view_active || !read_authorized || self.invalidated {
            return ReadPlan::default();
        }
        ReadPlan {
            status: schedule(&mut self.next_status, now, STATUS_INTERVAL),
            battery: schedule(&mut self.next_battery, now, BATTERY_INTERVAL),
            settings: schedule(&mut self.next_settings, now, STATUS_INTERVAL),
            firmware: !std::mem::replace(&mut self.checked_firmware, true),
        }
    }

    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }
}

fn schedule(next: &mut Option<Instant>, now: Instant, interval: Duration) -> bool {
    if next.is_some_and(|due| now < due) {
        return false;
    }
    *next = now.checked_add(interval);
    true
}

pub struct Telemetry {
    pub headset: HeadsetState,
    pub battery: Option<BatteryReading>,
    pub base_firmware: Option<FirmwareReading>,
    pub headset_firmware: Option<FirmwareReading>,
    pub sidetone: Option<NativePercent>,
    pub noise_gate: Option<NativeNoiseGate>,
    pub alerts: Option<NativePercent>,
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
        }
    }
}

impl Telemetry {
    pub fn update(
        &mut self,
        plan: ReadPlan,
        context: &Context,
        mut query: impl FnMut(Request) -> Result<Reply, OperationError>,
        monotonic_now: impl Fn() -> Instant,
        wall_now_ms: impl Fn() -> f64,
    ) -> Result<(), OperationError> {
        if plan.firmware {
            self.base_firmware = Some(read_version(
                &mut query,
                Request::BaseMajor,
                Request::BaseMinor,
            )?);
        }
        if plan.status || plan.battery {
            self.headset = HeadsetState::Unknown;
            let Reply::Status(headset) = query(Request::Status)? else {
                return Err(OperationError::Malformed);
            };
            let was_fresh = self
                .headset_firmware
                .as_ref()
                .is_some_and(|reading| reading.freshness == ValueFreshness::Current);
            self.headset = headset;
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
                return Err(OperationError::Malformed);
            };
            self.battery = BatteryReading::new(
                percent,
                charging,
                context.hid_generation,
                monotonic_now(),
                wall_now_ms(),
            );
            if self.battery.is_none() {
                return Err(OperationError::Malformed);
            }
        }
        if plan.settings {
            let Reply::Sidetone(sidetone) = query(Request::Sidetone)? else {
                return Err(OperationError::Malformed);
            };
            let Reply::NoiseGate(noise_gate) = query(Request::NoiseGate)? else {
                return Err(OperationError::Malformed);
            };
            let Reply::AlertVolume {
                bank: Bank::Active,
                percent: active,
            } = query(Request::AlertVolume(Bank::Active))?
            else {
                return Err(OperationError::Malformed);
            };
            let Reply::AlertVolume {
                bank: Bank::Saved,
                percent: saved,
            } = query(Request::AlertVolume(Bank::Saved))?
            else {
                return Err(OperationError::Malformed);
            };
            self.sidetone = Some(sidetone);
            self.noise_gate = Some(noise_gate);
            self.alerts = Some(NativePercent { active, saved });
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
    }
}

pub fn observe<T: ReportIo>(
    session: &mut HidSession<T>,
    context: &Context,
    gates: Gates,
    schedule: &mut ReadSchedule,
    telemetry: &mut Telemetry,
    view_active: bool,
    wall_now_ms: impl Fn() -> f64,
) -> Result<(), OperationError> {
    if !gates.read {
        session.close();
        schedule.invalidate();
        telemetry.invalidate();
        return Err(OperationError::NotAuthorized);
    }
    let plan = schedule.due(Instant::now(), view_active, gates.read);
    if let Err(error) = telemetry.update(
        plan,
        context,
        |request| session.transact(context, gates, request, Instant::now(), Instant::now),
        Instant::now,
        wall_now_ms,
    ) {
        session.close();
        schedule.invalidate();
        telemetry.invalidate();
        return Err(error);
    }
    Ok(())
}

fn read_version(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
    major: Request,
    minor: Request,
) -> Result<FirmwareReading, OperationError> {
    let Reply::FirmwareMajor(major) = query(major)? else {
        return Err(OperationError::Malformed);
    };
    let Reply::FirmwareMinor(minor) = query(minor)? else {
        return Err(OperationError::Malformed);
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

    #[test]
    fn cadence_is_monotonic_and_stops_when_hidden_or_invalidated() {
        let now = Instant::now();
        let mut schedule = ReadSchedule::default();
        assert!(!schedule.due(now, false, true).status);
        assert!(!schedule.due(now, true, false).firmware);
        let first = schedule.due(now, true, true);
        assert!(first.status && first.battery && first.firmware);
        assert!(!schedule.due(now, true, true).settings);
        let next = schedule.due(now + STATUS_INTERVAL, true, true);
        assert!(next.status && !next.battery && !next.firmware);
        assert!(schedule.due(now + BATTERY_INTERVAL, true, true).battery);
        schedule.invalidate();
        let closed = schedule.due(now + BATTERY_INTERVAL * 2, true, true);
        assert!(!closed.status && !closed.battery && !closed.settings && !closed.firmware);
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
        telemetry
            .update(
                ReadSchedule::default().due(now, true, true),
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
        assert_eq!(telemetry.base_firmware.unwrap().version, "40372.43");
        assert!(telemetry.battery.is_none());
    }
}
