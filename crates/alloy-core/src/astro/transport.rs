//! Bounded transactions for a single A50 HID context. No platform access.

use std::time::{Duration, Instant};

use crate::{
    DeviceId,
    operations::{OperationError, TransportQueue},
};

use super::{
    HeadsetState, NativeNoiseGate, NativePercent, NoiseGate,
    equalizer::save_preflight::KnownNativeBanks,
    protocol::{Bank, REPORT_ID, REPORT_SIZE, Reply, Request},
};

pub const READ_TIMEOUT: Duration = Duration::from_millis(1200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub device: DeviceId,
    pub usb_generation: u32,
    pub hid_generation: u32,
}

/// Between the two checks of a headset that may be leaving.
const SECOND_CHECK: Duration = Duration::from_secs(2);

/// The adapter owns the lifetime of the selected endpoint and its access.
pub trait ReportIo {
    fn exchange(
        &mut self,
        expected: &Context,
        request: Request,
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError>;

    /// What came in the last exchange was not a valid answer to its request. Tells its size
    /// and first byte when it was not even a whole report.
    fn rejected(&mut self) -> Option<(usize, u8)> {
        None
    }

    /// Waits before the base is asked again about a headset that may be leaving.
    fn pause(&mut self, _: Duration) {}

    fn close(&mut self);
}

/// A report that was not a valid answer to the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rejected {
    pub request: Request,
    pub shape: Shape,
}

/// The content stays out, as it may be the name of a slot: only a body of one byte is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Answer {
        /// 1 when the base refused the request.
        status: u8,
        length: u8,
        value: Option<u8>,
    },
    /// Another size or another kind of report, where status and length mean nothing.
    Other { size: usize, first: u8 },
}

impl Shape {
    fn of(report: &[u8; REPORT_SIZE]) -> Self {
        let [first, status, length, value, ..] = *report;
        if first != REPORT_ID {
            return Self::Other {
                size: REPORT_SIZE,
                first,
            };
        }
        Self::Answer {
            status,
            length,
            value: (length == 1).then_some(value),
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Gates {
    pub read: bool,
    pub sidetone: bool,
    pub noise_gate: bool,
    pub alerts: bool,
    pub eq_activate_bench: bool,
    pub eq_volatile_bench: bool,
    /// SAVE_VALUES persists the whole active configuration. It needs its own opt-in.
    pub eq_save: bool,
}

impl Gates {
    pub const READ_ONLY: Self = Self {
        read: true,
        sidetone: false,
        noise_gate: false,
        alerts: false,
        eq_activate_bench: false,
        eq_volatile_bench: false,
        eq_save: false,
    };

    pub fn allows(self, request: Request) -> bool {
        match request {
            Request::SetSidetone(_) => self.sidetone && self.read,
            Request::SetNoiseGate(_) => self.noise_gate && self.read,
            Request::SetAlerts(_) => self.alerts && self.read,
            Request::Equalizer(report) => {
                use super::equalizer::memory::EqReport;
                self.read
                    && match report {
                        EqReport::Save => self.eq_save && self.eq_volatile_bench,
                        EqReport::Activate(_) => self.eq_activate_bench,
                        EqReport::SetGains(..) | EqReport::SetName(..) | EqReport::SetBand(..) => {
                            self.eq_volatile_bench
                        }
                        _ => true,
                    }
            }
            _ => self.read,
        }
    }

    pub fn permits_change(self, change: NativeChange) -> bool {
        self.allows(change.request())
    }
}

/// Why a reading of the headset brought no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadMiss {
    /// The base says that the headset is off, or on its stand, after a reading without a
    /// valid answer. Nothing failed in the connection.
    HeadsetAway(HeadsetState),
    Failed(OperationError),
}

impl From<OperationError> for ReadMiss {
    fn from(error: OperationError) -> Self {
        Self::Failed(error)
    }
}

/// What a sequence of readings and writes already did. After the first write, a reading
/// also confirms it, and its silence is never forgiven.
#[derive(Debug, Default)]
pub struct Progress {
    pub sent: bool,
    /// The headset left before anything was sent.
    pub away: Option<HeadsetState>,
}

pub struct HidSession<T: ReportIo> {
    context: Context,
    queue: TransportQueue<Request>,
    io: T,
    closed: bool,
    rejected: Option<Rejected>,
}

impl<T: ReportIo> HidSession<T> {
    pub fn new(context: Context, io: T) -> Self {
        Self {
            queue: TransportQueue::new(context.hid_generation, 1),
            context,
            io,
            closed: false,
            rejected: None,
        }
    }

    pub fn transact(
        &mut self,
        expected: &Context,
        gates: Gates,
        request: Request,
        start: Instant,
        now: impl FnOnce() -> Instant,
    ) -> Result<Reply, OperationError> {
        self.attempt(expected, gates, request, start, now, false)
    }

    /// A passive reading. The headset can be turned off, or put on its stand, after the
    /// base said that it was there. The reading then has no answer, or one that is not a
    /// value, such as a refusal of the base. Only that case is forgiven: any other failure
    /// closes the session, as in `transact`.
    ///
    /// The base may take a moment to notice that the headset left. After an answer that is
    /// not a value nothing is in flight, so a base that still says "on" is asked once more.
    pub fn read(
        &mut self,
        expected: &Context,
        gates: Gates,
        request: Request,
        now: impl Fn() -> Instant,
    ) -> Result<Reply, ReadMiss> {
        let forgivable = request.reads_headset();
        let result = self.attempt(expected, gates, request, now(), &now, forgivable);
        if forgivable
            && matches!(
                result,
                Err(OperationError::Timeout | OperationError::Malformed)
            )
        {
            let mut headset = self.headset_after_miss(expected, gates, &now);
            if headset == Some(HeadsetState::On) && result == Err(OperationError::Malformed) {
                self.io.pause(SECOND_CHECK);
                headset = self.headset_after_miss(expected, gates, &now);
            }
            if let Some(headset @ (HeadsetState::Off | HeadsetState::Docked)) = headset {
                return Err(ReadMiss::HeadsetAway(headset));
            }
            self.close();
        }
        Ok(result?)
    }

    /// Asks the base after a reading without a valid answer. Replies carry no identifier, and a
    /// late byte can look like a state of the headset. The firmware of the base is longer
    /// than any other reply but the name of a slot, so asking for it before and after the
    /// state, with the same answer, exposes a late reply, which fails here. A headset that
    /// is on explains nothing, and the second firmware is not asked.
    fn headset_after_miss(
        &mut self,
        expected: &Context,
        gates: Gates,
        now: &impl Fn() -> Instant,
    ) -> Option<HeadsetState> {
        self.queue = TransportQueue::new(self.context.hid_generation, 1);
        let mut ask = |request| {
            self.attempt(expected, gates, request, now(), now, false)
                .ok()
        };
        let base = ask(Request::BaseMajor)?;
        let Reply::Status(headset) = ask(Request::Status)? else {
            return None;
        };
        if headset == HeadsetState::On {
            return Some(headset);
        }
        (ask(Request::BaseMajor)? == base).then_some(headset)
    }

    /// One request of an operation that may write. Until its first write, a reading
    /// without an answer may be of a headset that left. The write itself, and every
    /// reading after it, keep the strict rule of `transact`. Once the headset left, the
    /// operation is over: nothing else is sent, even if the caller goes on.
    pub fn step(
        &mut self,
        expected: &Context,
        gates: Gates,
        request: Request,
        progress: &mut Progress,
        now: impl Fn() -> Instant,
    ) -> Result<Reply, OperationError> {
        if progress.away.is_some() {
            return Err(OperationError::NotAuthorized);
        }
        progress.sent |= request.modifies();
        if progress.sent {
            return self.transact(expected, gates, request, now(), &now);
        }
        self.read(expected, gates, request, now)
            .map_err(|miss| match miss {
                // As when the base says it before the reading: nothing can be asked.
                ReadMiss::HeadsetAway(headset) => {
                    progress.away = Some(headset);
                    OperationError::NotAuthorized
                }
                ReadMiss::Failed(error) => error,
            })
    }

    fn attempt(
        &mut self,
        expected: &Context,
        gates: Gates,
        request: Request,
        start: Instant,
        now: impl FnOnce() -> Instant,
        open_after_miss: bool,
    ) -> Result<Reply, OperationError> {
        if self.closed {
            return Err(OperationError::Disconnected);
        }
        if *expected != self.context {
            // A new context needs a new adapter, even when the next request has the same shape.
            self.close();
            return Err(OperationError::Stale);
        }
        if !gates.allows(request) {
            return Err(OperationError::NotAuthorized);
        }
        request.encode()?;
        self.queue.enqueue(request)?;
        let timeout = request.timeout();
        let Some((ticket, queued)) = self.queue.start(start, timeout)? else {
            self.close();
            return Err(OperationError::Invalid);
        };
        let mut shape = None;
        let result = self
            .io
            .exchange(expected, queued, start + timeout)
            .and_then(|report| {
                shape = Some(Shape::of(&report));
                self.queue
                    .complete(now(), ticket, &report, REPORT_SIZE, |bytes| {
                        queued.decode(bytes)
                    })
            });
        if result == Err(OperationError::Malformed) {
            let other = self.io.rejected();
            let shape = shape.or(other.map(|(size, first)| Shape::Other { size, first }));
            if let (None, Some(shape)) = (self.rejected, shape) {
                // The first one is the cause: the check that follows may fail too.
                self.rejected = Some(Rejected {
                    request: queued,
                    shape,
                });
            }
        }
        let missed = matches!(
            result,
            Err(OperationError::Timeout | OperationError::Malformed)
        );
        if result.is_err() && !(open_after_miss && missed) {
            // Reports can arrive late without any transaction identifier. Never retry on this handle.
            self.close();
        }
        result
    }

    /// The first report of this session that was not a valid answer.
    pub fn rejected(&self) -> Option<Rejected> {
        self.rejected
    }

    pub fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            self.queue.invalidate();
            self.io.close();
        }
    }
}

impl<T: ReportIo> Drop for HidSession<T> {
    fn drop(&mut self) {
        self.close();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeChange {
    Sidetone(u8),
    NoiseGate(NoiseGate),
    Alerts(u8),
}

impl NativeChange {
    fn request(self) -> Request {
        match self {
            Self::Sidetone(percent) => Request::SetSidetone(percent),
            Self::NoiseGate(mode) => Request::SetNoiseGate(mode),
            Self::Alerts(percent) => Request::SetAlerts(percent),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeState {
    Sidetone(NativePercent),
    NoiseGate(NativeNoiseGate),
    Alerts(NativePercent),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeResult {
    HeadsetUnavailable(HeadsetState),
    Confirmed(NativeState),
    Diverged(NativeState),
}

impl<T: ReportIo> HidSession<T> {
    pub fn confirm_native_change(
        &mut self,
        expected: &Context,
        gates: Gates,
        change: NativeChange,
        expected_before: Option<NativeState>,
        now: impl Fn() -> Instant,
    ) -> Result<NativeResult, OperationError> {
        let request = change.request();
        if !gates.allows(request) {
            return Err(OperationError::NotAuthorized);
        }
        // Reject invalid domains before even gathering the rollback/readback context.
        request.encode()?;
        let mut progress = Progress::default();
        let before = native_state(change, &mut |request| {
            self.step(expected, gates, request, &mut progress, &now)
        });
        if let Some(headset) = progress.away {
            return Ok(NativeResult::HeadsetUnavailable(headset));
        }
        let before = before?;
        let mut query = |request| self.step(expected, gates, request, &mut progress, &now);
        if expected_before.is_some_and(|expected| before != expected) {
            return Err(OperationError::Stale);
        }
        if expected_native(before, change) == Some(before) {
            return Ok(NativeResult::Confirmed(before));
        }
        let Reply::Status(headset) = query(Request::Status)? else {
            return Err(OperationError::Malformed);
        };
        if !headset.permits_battery() {
            return Ok(NativeResult::HeadsetUnavailable(headset));
        }
        if query(request)? != Reply::Echo {
            return Err(OperationError::Malformed);
        }
        let after = native_state(change, &mut query).map_err(|error| match error {
            // After a SET, a lost authorization or witness makes the result
            // inconclusive even if the next GET was blocked before sending.
            OperationError::NotAuthorized
            | OperationError::PermissionDenied
            | OperationError::Stale => OperationError::Partial,
            error => error,
        })?;
        if expected_native(before, change) == Some(after) {
            Ok(NativeResult::Confirmed(after))
        } else {
            // Publish the observed state without sending a retry or overwriting an external change.
            Ok(NativeResult::Diverged(after))
        }
    }
}

pub fn read_native_backup(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
) -> Result<[NativeState; 3], OperationError> {
    Ok([
        native_state(NativeChange::Sidetone(0), query)?,
        native_state(NativeChange::NoiseGate(NoiseGate::Home), query)?,
        native_state(NativeChange::Alerts(0), query)?,
    ])
}

/// Ten active/saved pairs observed by the Gate 6B bench, in the preflight order.
pub fn read_known_native(
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
) -> Result<KnownNativeBanks, OperationError> {
    let mut sliders = [NativePercent {
        active: 0,
        saved: 0,
    }; 5];
    for (index, slot) in (0..).zip(&mut sliders) {
        match query(Request::Slider(index))? {
            Reply::Slider {
                index: echoed,
                value,
            } if echoed == index => *slot = value,
            _ => return Err(OperationError::Malformed),
        }
    }
    let [
        NativeState::Sidetone(sidetone),
        NativeState::NoiseGate(noise_gate),
        NativeState::Alerts(alerts),
    ] = read_native_backup(query)?
    else {
        return Err(OperationError::Malformed);
    };
    let mut banks = |request: fn(Bank) -> Request| {
        let mut values = [0; 2];
        for (value, bank) in values.iter_mut().zip([Bank::Active, Bank::Saved]) {
            // Decoding is keyed by the request, so the reply kind always matches it.
            *value = match query(request(bank))? {
                Reply::DefaultBalance {
                    bank: echoed,
                    value,
                }
                | Reply::MicEq {
                    bank: echoed,
                    value,
                } if echoed == bank => value,
                _ => return Err(OperationError::Malformed),
            };
        }
        Ok(values)
    };
    let default_balance = banks(Request::DefaultBalance)?;
    let mic_eq = banks(Request::MicEq)?;
    Ok(KnownNativeBanks {
        sliders,
        sidetone,
        alerts,
        noise_gate,
        mic_eq,
        default_balance,
    })
}

fn native_state(
    change: NativeChange,
    query: &mut impl FnMut(Request) -> Result<Reply, OperationError>,
) -> Result<NativeState, OperationError> {
    match change {
        NativeChange::Sidetone(_) => match query(Request::Sidetone)? {
            Reply::Sidetone(value) => Ok(NativeState::Sidetone(value)),
            _ => Err(OperationError::Malformed),
        },
        NativeChange::NoiseGate(_) => match query(Request::NoiseGate)? {
            Reply::NoiseGate(value) => Ok(NativeState::NoiseGate(value)),
            _ => Err(OperationError::Malformed),
        },
        NativeChange::Alerts(_) => {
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
            Ok(NativeState::Alerts(NativePercent { active, saved }))
        }
    }
}

fn expected_native(before: NativeState, change: NativeChange) -> Option<NativeState> {
    Some(match (before, change) {
        (NativeState::Sidetone(mut old), NativeChange::Sidetone(active)) => {
            old.active = active;
            NativeState::Sidetone(old)
        }
        (NativeState::NoiseGate(mut old), NativeChange::NoiseGate(active)) => {
            old.active = active;
            NativeState::NoiseGate(old)
        }
        (NativeState::Alerts(mut old), NativeChange::Alerts(active)) => {
            old.active = active;
            NativeState::Alerts(old)
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Fake<'a> {
        sends: &'a Cell<usize>,
        closes: &'a Cell<usize>,
        result: Result<[u8; REPORT_SIZE], OperationError>,
    }

    impl ReportIo for Fake<'_> {
        fn exchange(
            &mut self,
            _: &Context,
            _: Request,
            _: Instant,
        ) -> Result<[u8; REPORT_SIZE], OperationError> {
            self.sends.set(self.sends.get() + 1);
            self.result
        }

        fn close(&mut self) {
            self.closes.set(self.closes.get() + 1);
        }
    }

    fn context(generation: u32) -> Context {
        Context {
            device: DeviceId::from_verified_key("test-unit").unwrap(),
            usb_generation: 1,
            hid_generation: generation,
        }
    }

    use std::cell::RefCell;
    use std::collections::VecDeque;

    struct Readback<'a>(&'a RefCell<VecDeque<(u8, Vec<u8>)>>);
    impl ReportIo for Readback<'_> {
        fn exchange(
            &mut self,
            _: &Context,
            request: Request,
            _: Instant,
        ) -> Result<[u8; REPORT_SIZE], OperationError> {
            let (command, payload) = self
                .0
                .borrow_mut()
                .pop_front()
                .expect("comando não previsto");
            assert_eq!(command, request.encode()?[1]);
            let mut response = [0; REPORT_SIZE];
            response[..3].copy_from_slice(&[2, 2, u8::try_from(payload.len()).unwrap()]);
            response[3..3 + payload.len()].copy_from_slice(&payload);
            Ok(response)
        }
        fn close(&mut self) {}
    }

    #[test]
    fn native_set_echo_cannot_hide_divergent_readback() {
        let exchanges = RefCell::new(VecDeque::from([
            (0x68, vec![0x68, 5, 10, 10]),
            (0x54, vec![2]),
            (0x62, vec![0x62, 5]),
            (0x68, vec![0x68, 5, 11, 5]),
        ]));
        let ctx = context(1);
        let mut session = HidSession::new(ctx.clone(), Readback(&exchanges));
        let gates = Gates {
            read: true,
            sidetone: true,
            ..Gates::default()
        };
        let result = session
            .confirm_native_change(&ctx, gates, NativeChange::Sidetone(11), None, Instant::now)
            .unwrap();
        assert_eq!(
            result,
            NativeResult::Diverged(NativeState::Sidetone(NativePercent {
                active: 11,
                saved: 5
            }))
        );
        assert!(exchanges.borrow().is_empty());
    }

    #[test]
    fn headset_off_after_snapshot_prevents_native_set() {
        let snapshot = NativeState::Sidetone(NativePercent {
            active: 10,
            saved: 10,
        });
        let exchanges = RefCell::new(VecDeque::from([
            (0x68, vec![0x68, 5, 10, 10]),
            (0x54, vec![0]),
        ]));
        let ctx = context(1);
        let mut session = HidSession::new(ctx.clone(), Readback(&exchanges));
        let gates = Gates {
            sidetone: true,
            ..Gates::READ_ONLY
        };
        assert_eq!(
            session.confirm_native_change(
                &ctx,
                gates,
                NativeChange::Sidetone(11),
                Some(snapshot),
                Instant::now
            ),
            Ok(NativeResult::HeadsetUnavailable(HeadsetState::Off))
        );
        assert!(exchanges.borrow().is_empty());
    }

    #[test]
    fn an_external_change_to_the_native_base_value_blocks_set() {
        let sends = Cell::new(0);
        let closes = Cell::new(0);
        let ctx = context(1);
        let mut reply = [0; REPORT_SIZE];
        reply[..7].copy_from_slice(&[2, 2, 4, 0x68, 5, 12, 10]);
        let mut session = HidSession::new(
            ctx.clone(),
            Fake {
                sends: &sends,
                closes: &closes,
                result: Ok(reply),
            },
        );
        let gates = Gates {
            read: true,
            sidetone: true,
            ..Gates::default()
        };
        assert_eq!(
            session.confirm_native_change(
                &ctx,
                gates,
                NativeChange::Sidetone(11),
                Some(NativeState::Sidetone(NativePercent {
                    active: 10,
                    saved: 10
                })),
                Instant::now,
            ),
            Err(OperationError::Stale)
        );
        assert_eq!(sends.get(), 1);
    }

    #[test]
    fn closed_gates_and_old_contexts_never_send_a_report() {
        let sends = Cell::new(0);
        let closes = Cell::new(0);
        let ctx = context(1);
        let mut session = HidSession::new(
            ctx.clone(),
            Fake {
                sends: &sends,
                closes: &closes,
                result: Err(OperationError::Disconnected),
            },
        );
        let now = Instant::now();
        assert_eq!(
            session.transact(&ctx, Gates::default(), Request::Status, now, || now),
            Err(OperationError::NotAuthorized)
        );
        let read_only = Gates {
            read: true,
            ..Gates::default()
        };
        for request in [
            Request::SetAlerts(10),
            Request::SetSidetone(10),
            Request::SetNoiseGate(crate::astro::NoiseGate::Night),
        ] {
            assert_eq!(
                session.transact(&ctx, read_only, request, now, || now),
                Err(OperationError::NotAuthorized)
            );
        }
        assert_eq!(sends.get(), 0);
        assert_eq!(
            session.transact(&context(2), read_only, Request::Status, now, || now),
            Err(OperationError::Stale)
        );
        assert_eq!(closes.get(), 1);
        drop(session);
        assert_eq!(closes.get(), 1);
    }

    #[test]
    fn save_needs_its_own_gate_and_gets_the_longer_deadline_once() {
        struct Deadline<'a>(&'a Cell<Option<Instant>>, &'a Cell<usize>);
        impl ReportIo for Deadline<'_> {
            fn exchange(
                &mut self,
                _: &Context,
                _: Request,
                deadline: Instant,
            ) -> Result<[u8; REPORT_SIZE], OperationError> {
                self.0.set(Some(deadline));
                self.1.set(self.1.get() + 1);
                let mut reply = [0; REPORT_SIZE];
                reply[..5].copy_from_slice(&[2, 2, 2, 0x61, 0]);
                Ok(reply)
            }
            fn close(&mut self) {}
        }
        use super::super::equalizer::memory::{EqReply, EqReport};
        let save = Request::Equalizer(EqReport::Save);
        let volatile = Gates {
            eq_activate_bench: true,
            eq_volatile_bench: true,
            ..Gates::READ_ONLY
        };
        let deadline = Cell::new(None);
        let sends = Cell::new(0);
        let ctx = context(1);
        let mut session = HidSession::new(ctx.clone(), Deadline(&deadline, &sends));
        let start = Instant::now();
        assert_eq!(
            session.transact(&ctx, volatile, save, start, || start),
            Err(OperationError::NotAuthorized)
        );
        assert_eq!(sends.get(), 0);
        let gates = Gates {
            eq_save: true,
            ..volatile
        };
        assert_eq!(
            session.transact(&ctx, gates, save, start, || start),
            Ok(Reply::Equalizer(EqReply::Echo))
        );
        assert_eq!(deadline.get(), Some(start + Duration::from_millis(3500)));
        assert_eq!(sends.get(), 1);
    }

    #[test]
    fn permission_loss_disconnect_and_timeout_close_without_followup() {
        for failure in [
            OperationError::PermissionDenied,
            OperationError::Disconnected,
            OperationError::Timeout,
            OperationError::Partial,
        ] {
            let sends = Cell::new(0);
            let closes = Cell::new(0);
            let ctx = context(1);
            let now = Instant::now();
            let mut session = HidSession::new(
                ctx.clone(),
                Fake {
                    sends: &sends,
                    closes: &closes,
                    result: Err(failure),
                },
            );
            let gates = Gates {
                read: true,
                ..Gates::default()
            };
            assert_eq!(
                session.transact(&ctx, gates, Request::Status, now, || now),
                Err(failure)
            );
            assert_eq!(
                session.transact(&ctx, gates, Request::Battery, now, || now),
                Err(OperationError::Disconnected)
            );
            assert_eq!(sends.get(), 1);
            assert_eq!(closes.get(), 1);
        }
    }

    /// Each step is a command and its reply, or `None` for no answer.
    struct Script(VecDeque<(u8, Option<Vec<u8>>)>);

    impl ReportIo for &RefCell<Script> {
        fn exchange(
            &mut self,
            _: &Context,
            request: Request,
            _: Instant,
        ) -> Result<[u8; REPORT_SIZE], OperationError> {
            let (command, body) = self.borrow_mut().0.pop_front().expect("pedido a mais");
            assert_eq!(request.encode()?[1], command);
            let body = body.ok_or(OperationError::Timeout)?;
            let mut reply = [0; REPORT_SIZE];
            reply[..3].copy_from_slice(&[2, 2, body.len() as u8]);
            reply[3..3 + body.len()].copy_from_slice(&body);
            Ok(reply)
        }
        fn close(&mut self) {}
    }

    /// The first exchange brings something that is not even a whole report.
    struct Short<'a>(bool, &'a RefCell<Script>);

    impl ReportIo for Short<'_> {
        fn exchange(
            &mut self,
            context: &Context,
            request: Request,
            deadline: Instant,
        ) -> Result<[u8; REPORT_SIZE], OperationError> {
            if std::mem::take(&mut self.0) {
                return Err(OperationError::Malformed);
            }
            self.1.exchange(context, request, deadline)
        }
        fn rejected(&mut self) -> Option<(usize, u8)> {
            Some((8, 5))
        }
        fn close(&mut self) {}
    }

    #[test]
    fn a_report_of_another_size_is_explained_and_keeps_its_shape() {
        let base = || (0x03, Some([vec![0; 21], vec![180, 157, 0, 0]].concat()));
        let script = RefCell::new(Script(vec![base(), (0x54, Some(vec![1])), base()].into()));
        let ctx = context(1);
        let mut session = HidSession::new(ctx.clone(), Short(true, &script));
        assert_eq!(
            session.read(&ctx, Gates::READ_ONLY, Request::Battery, Instant::now),
            Err(ReadMiss::HeadsetAway(HeadsetState::Docked))
        );
        assert!(!session.closed && script.borrow().0.is_empty());
        assert_eq!(
            session.rejected(),
            Some(Rejected {
                request: Request::Battery,
                shape: Shape::Other { size: 8, first: 5 },
            })
        );
        let mut other = [0; REPORT_SIZE];
        other[..3].copy_from_slice(&[7, 1, 20]);
        let first = 7;
        assert_eq!(Shape::of(&other), Shape::Other { size: 64, first });
    }

    #[test]
    fn a_headset_that_left_is_forgiven_only_before_the_setting_is_sent() {
        let base = || (0x03, Some([vec![0; 21], vec![180, 157, 0, 0]].concat()));
        let status = |raw| (0x54, Some(vec![raw]));
        let sidetone = |active| (0x68, Some(vec![0x68, 5, active, 10]));
        let ctx = context(1);
        let gates = Gates {
            sidetone: true,
            ..Gates::READ_ONLY
        };
        let run = |steps: Vec<(u8, Option<Vec<u8>>)>| {
            let script = RefCell::new(Script(steps.into()));
            let mut session = HidSession::new(ctx.clone(), &script);
            let result = session.confirm_native_change(
                &ctx,
                gates,
                NativeChange::Sidetone(11),
                None,
                Instant::now,
            );
            assert!(script.borrow().0.is_empty(), "sobrou pedido");
            (result, session.closed)
        };
        for (raw, state) in [
            (0, HeadsetState::Off),
            (1, HeadsetState::Docked),
            (3, HeadsetState::Docked),
        ] {
            assert_eq!(
                run(vec![(0x68, None), base(), status(raw), base()]),
                (Ok(NativeResult::HeadsetUnavailable(state)), false)
            );
        }
        // A refusal of the base before the SET is explained in the same way. After it, or in
        // place of its confirmation, it is not.
        let refusal = |command| (command, Some(vec![]));
        assert_eq!(
            run(vec![refusal(0x68), base(), status(1), base()]),
            (
                Ok(NativeResult::HeadsetUnavailable(HeadsetState::Docked)),
                false
            )
        );
        let refused = (Err(OperationError::Malformed), true);
        // A base slow to say it is asked once more, and only once.
        assert_eq!(
            run(vec![
                refusal(0x68),
                base(),
                status(2),
                base(),
                status(1),
                base()
            ]),
            (
                Ok(NativeResult::HeadsetUnavailable(HeadsetState::Docked)),
                false
            )
        );
        assert_eq!(
            run(vec![refusal(0x68), base(), status(2), base(), status(2)]),
            refused
        );
        assert_eq!(run(vec![sidetone(10), status(2), refusal(0x62)]), refused);
        let lost = (Err(OperationError::Timeout), true);
        // Still on, or a base that does not answer.
        assert_eq!(run(vec![(0x68, None), base(), status(2)]), lost);
        assert_eq!(run(vec![(0x68, None), (0x03, None)]), lost);
        // The SET, and the reading that would confirm it, are never explained.
        assert_eq!(run(vec![sidetone(10), status(2), (0x62, None)]), lost);
        let echo = (0x62, Some(vec![0x62, 5]));
        assert_eq!(run(vec![sidetone(10), status(2), echo, (0x68, None)]), lost);
    }
}
