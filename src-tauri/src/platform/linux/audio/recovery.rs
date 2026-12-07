use std::time::{Duration, Instant};

const INITIAL_READ_TIMEOUT: Duration = Duration::from_millis(750);
const MAX_ATTEMPTS: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Waiting,
    Ready,
    Failed,
}

pub(super) struct Recovery<T> {
    attempts: u8,
    retry_at: Instant,
    current: Option<(T, Instant)>,
}

impl<T> Recovery<T> {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            attempts: 0,
            retry_at: now,
            current: None,
        }
    }

    pub(super) fn step(
        &mut self,
        now: Instant,
        status: impl Fn(&T) -> Status,
        bind: impl FnOnce() -> Option<T>,
    ) -> Option<Instant> {
        if let Some((proxy, deadline)) = &self.current {
            match status(proxy) {
                Status::Ready => {
                    self.attempts = 0;
                    return None;
                }
                Status::Waiting if now < *deadline => return Some(*deadline),
                Status::Waiting | Status::Failed => {
                    self.current = None;
                    self.backoff(now);
                }
            }
        }
        if self.attempts == MAX_ATTEMPTS {
            return None;
        }
        if now < self.retry_at {
            return Some(self.retry_at);
        }
        self.attempts += 1;
        if let Some(proxy) = bind() {
            let deadline = now + INITIAL_READ_TIMEOUT;
            self.current = Some((proxy, deadline));
            Some(deadline)
        } else {
            self.backoff(now)
        }
    }

    fn backoff(&mut self, now: Instant) -> Option<Instant> {
        self.retry_at = now + Duration::from_millis(250) * u32::from(self.attempts);
        (self.attempts < MAX_ATTEMPTS).then_some(self.retry_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn bind_failure_and_missing_props_recover_without_restarting_the_observer() {
        let start = Instant::now();
        let attempts = Cell::new(0);
        let state = Cell::new(Status::Waiting);
        let mut recovery = Recovery::new(start);
        let mut probe = |now| {
            recovery.step(
                now,
                |_| state.get(),
                || {
                    attempts.set(attempts.get() + 1);
                    (attempts.get() > 1).then_some(())
                },
            )
        };
        let retry = probe(start).unwrap();
        assert_eq!(retry, start + Duration::from_millis(250));
        assert_eq!(probe(start), Some(retry));
        assert_eq!(attempts.get(), 1);
        let deferral = probe(retry).unwrap();
        assert_eq!(deferral, retry + INITIAL_READ_TIMEOUT);
        let last = probe(deferral).unwrap();
        assert_eq!(last, deferral + Duration::from_millis(500));
        assert!(probe(last).is_some());
        state.set(Status::Ready);
        assert_eq!(probe(last), None);
        assert_eq!(attempts.get(), 3);
    }

    #[test]
    fn persistent_failure_leaves_props_unavailable_without_polling_forever() {
        let now = Instant::now();
        let mut time = now;
        let mut recovery = Recovery::<()>::new(now);
        for _ in 0..2 {
            time = recovery.step(time, |_| Status::Failed, || None).unwrap();
        }
        assert_eq!(recovery.step(time, |_| Status::Failed, || None), None);
        assert_eq!(
            recovery.step(
                time + Duration::from_secs(10),
                |_| Status::Failed,
                || panic!("tentativa extra")
            ),
            None
        );
    }
}
