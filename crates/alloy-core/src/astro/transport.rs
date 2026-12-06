//! Bounded transactions for a single A50 HID context. No platform access.

use std::time::{Duration, Instant};

use crate::{
    DeviceId,
    operations::{OperationError, TransportQueue},
};

use super::protocol::{REPORT_SIZE, Reply, Request};

pub const READ_TIMEOUT: Duration = Duration::from_millis(1200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub device: DeviceId,
    pub usb_generation: u32,
    pub hid_generation: u32,
}

/// The adapter owns the lifetime of the selected endpoint and its access.
pub trait ReportIo {
    fn exchange(
        &mut self,
        expected: &Context,
        report: &[u8; REPORT_SIZE],
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError>;

    fn close(&mut self);
}

#[derive(Default, Clone, Copy)]
pub struct Gates {
    pub read: bool,
    pub sidetone: bool,
    pub noise_gate: bool,
    pub alerts: bool,
}

impl Gates {
    fn allows(self, request: Request) -> bool {
        match request {
            Request::SetSidetone(_) => self.sidetone && self.read,
            Request::SetNoiseGate(_) => self.noise_gate && self.read,
            Request::SetAlerts(_) => self.alerts && self.read,
            _ => self.read,
        }
    }
}

pub struct HidSession<T: ReportIo> {
    context: Context,
    queue: TransportQueue<Request>,
    io: T,
    closed: bool,
}

impl<T: ReportIo> HidSession<T> {
    pub fn new(context: Context, io: T) -> Self {
        Self {
            queue: TransportQueue::new(context.hid_generation, 1),
            context,
            io,
            closed: false,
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
        let encoded = request.encode()?;
        self.queue.enqueue(request)?;
        let Some((ticket, queued)) = self.queue.start(start, READ_TIMEOUT)? else {
            self.close();
            return Err(OperationError::Invalid);
        };
        let result = self
            .io
            .exchange(expected, &encoded, start + READ_TIMEOUT)
            .and_then(|report| {
                self.queue
                    .complete(now(), ticket, &report, REPORT_SIZE, |bytes| {
                        queued.decode(bytes)
                    })
            });
        if result.is_err() {
            // Reports can arrive late without any transaction identifier. Never retry on this handle.
            self.close();
        }
        result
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
            _: &[u8; REPORT_SIZE],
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
}
