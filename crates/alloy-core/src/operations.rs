//! Correlation for a single transport context. No adapter or physical command is enabled.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ticket {
    generation: u32,
    sequence: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationError {
    Disconnected,
    Full,
    Invalid,
    Stale,
    Timeout,
    Malformed,
    Partial,
    NotAuthorized,
    PermissionDenied,
}

struct InFlight {
    ticket: Ticket,
    deadline: Instant,
}

pub struct TransportQueue<T> {
    generation: Option<u32>,
    sequence: u32,
    capacity: usize,
    pending: VecDeque<(Ticket, T)>,
    active: Option<InFlight>,
}

impl<T> TransportQueue<T> {
    pub fn new(generation: u32, capacity: usize) -> Self {
        Self {
            generation: Some(generation),
            sequence: 0,
            capacity,
            pending: VecDeque::new(),
            active: None,
        }
    }

    pub fn enqueue(&mut self, intent: T) -> Result<Ticket, OperationError> {
        let generation = self.generation.ok_or(OperationError::Disconnected)?;
        if self.pending.len() >= self.capacity {
            return Err(OperationError::Full);
        }
        self.sequence = self.sequence.checked_add(1).ok_or(OperationError::Full)?;
        let ticket = Ticket {
            generation,
            sequence: self.sequence,
        };
        self.pending.push_back((ticket, intent));
        Ok(ticket)
    }

    pub fn start(
        &mut self,
        now: Instant,
        timeout: Duration,
    ) -> Result<Option<(Ticket, T)>, OperationError> {
        if self.expire(now) {
            return Err(OperationError::Timeout);
        }
        if self.generation.is_none() {
            return Err(OperationError::Disconnected);
        }
        if self.active.is_some() {
            return Ok(None);
        }
        let deadline = now
            .checked_add(timeout)
            .filter(|_| !timeout.is_zero())
            .ok_or(OperationError::Invalid)?;
        let Some((ticket, intent)) = self.pending.pop_front() else {
            return Ok(None);
        };
        self.active = Some(InFlight { ticket, deadline });
        Ok(Some((ticket, intent)))
    }

    pub fn cancel(&mut self, ticket: Ticket) -> bool {
        let before = self.pending.len();
        self.pending.retain(|(queued, _)| *queued != ticket);
        before != self.pending.len()
    }

    pub fn complete<R>(
        &mut self,
        now: Instant,
        ticket: Ticket,
        reply: &[u8],
        maximum: usize,
        decode: impl FnOnce(&[u8]) -> Result<R, OperationError>,
    ) -> Result<R, OperationError> {
        if self.active.as_ref().map(|active| active.ticket) != Some(ticket) {
            return Err(OperationError::Stale);
        }
        if self.expire(now) {
            return Err(OperationError::Timeout);
        }
        self.active = None;
        let result = if reply.len() > maximum || reply.is_empty() {
            Err(OperationError::Malformed)
        } else {
            decode(reply)
        };
        if result.is_err() {
            self.invalidate();
        }
        result
    }

    pub fn expire(&mut self, now: Instant) -> bool {
        if self
            .active
            .as_ref()
            .is_some_and(|operation| operation.deadline <= now)
        {
            self.invalidate();
            true
        } else {
            false
        }
    }

    pub fn invalidate(&mut self) {
        self.generation = None;
        self.pending.clear();
        self.active = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_one_intent_and_bounds_and_cancels_the_rest() {
        let now = Instant::now();
        let timeout = Duration::from_secs(1);
        let mut queue = TransportQueue::new(1, 1);
        let first = queue.enqueue("read").unwrap();
        assert_eq!(queue.enqueue("other"), Err(OperationError::Full));
        assert_eq!(queue.start(now, timeout), Ok(Some((first, "read"))));
        let second = queue.enqueue("other").unwrap();
        assert!(!queue.cancel(first));
        assert!(queue.cancel(second));
        assert_eq!(queue.start(now, timeout), Ok(None));
        assert_eq!(
            queue.complete(now, first, &[7], 1, |data| Ok(data[0])),
            Ok(7)
        );
        assert_eq!(queue.start(now, timeout), Ok(None));
    }

    #[test]
    fn timed_out_context_never_retries_and_late_response_cannot_cross_generations() {
        let now = Instant::now();
        let timeout = Duration::from_secs(1);
        let mut old = TransportQueue::new(1, 2);
        let request = old.enqueue("read").unwrap();
        old.start(now, timeout).unwrap();
        old.enqueue("pending").unwrap();
        assert_eq!(
            old.complete(now + timeout, request, &[7], 1, |_| Ok(())),
            Err(OperationError::Timeout)
        );
        assert_eq!(
            old.start(now + timeout, timeout),
            Err(OperationError::Disconnected)
        );

        let mut new = TransportQueue::new(2, 2);
        let current = new.enqueue("read").unwrap();
        new.start(now, timeout).unwrap();
        assert_eq!(
            new.complete(now, request, &[7], 1, |_| Ok(())),
            Err(OperationError::Stale)
        );
        assert_eq!(
            new.complete(now, current, &[1, 2], 1, |_| Ok(())),
            Err(OperationError::Malformed)
        );
        assert_eq!(new.enqueue("retry"), Err(OperationError::Disconnected));
    }

    #[test]
    fn removal_and_partial_results_invalidate_pending_work() {
        let now = Instant::now();
        let mut queue = TransportQueue::new(8, 1);
        let active = queue.enqueue(()).unwrap();
        queue.start(now, Duration::from_secs(1)).unwrap();
        queue.enqueue(()).unwrap();
        queue.invalidate();
        assert_eq!(
            queue.complete(now, active, &[1], 1, |_| Ok(())),
            Err(OperationError::Stale)
        );

        let mut queue = TransportQueue::new(9, 1);
        let active = queue.enqueue(()).unwrap();
        queue.start(now, Duration::from_secs(1)).unwrap();
        assert_eq!(
            queue.complete::<()>(now, active, &[1], 1, |_| Err(OperationError::Partial)),
            Err(OperationError::Partial)
        );
        assert_eq!(queue.enqueue(()), Err(OperationError::Disconnected));
    }
}
