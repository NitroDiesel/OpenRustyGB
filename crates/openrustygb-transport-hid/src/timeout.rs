//! Deadline-aware polling for the macOS HID reader.
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

thread_local! {
    /// `hidra` keeps the waker of a timed-out read until the next report, and
    /// drops duplicates by identity. One waker per thread keeps repeated polls
    /// of an idle device from growing that list.
    static WAKER: Waker = Waker::from(Arc::new(Unpark(thread::current())));
}

/// Drives `future` until it completes or `timeout` elapses. It is always polled
/// once, and once more after the last wait, so a report that is already queued
/// is returned even with a zero timeout.
pub(crate) fn poll_for<F: Future>(future: F, timeout: Duration) -> Option<F::Output> {
    let started = Instant::now();
    let waker = WAKER.with(Waker::clone);
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        // Read the clock before polling: a poll after the deadline is final.
        let remaining = timeout.saturating_sub(started.elapsed());
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return Some(output);
        }
        if remaining.is_zero() {
            return None;
        }
        thread::park_timeout(remaining);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::{pending, poll_fn, ready};
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn zero_timeout_returns_a_ready_value_and_does_not_block() {
        assert_eq!(poll_for(ready(7), Duration::ZERO), Some(7));
        assert_eq!(poll_for(pending::<()>(), Duration::ZERO), None);
    }

    #[test]
    fn repeated_polls_register_the_same_waker() {
        let mut seen: Vec<Waker> = Vec::new();
        for _ in 0..3 {
            let poll = poll_fn(|context| {
                if !seen.iter().any(|waker| waker.will_wake(context.waker())) {
                    seen.push(context.waker().clone());
                }
                Poll::<()>::Pending
            });
            assert_eq!(poll_for(poll, Duration::ZERO), None);
        }
        assert_eq!(seen.len(), 1);
    }

    #[test]
    fn elapsed_timeout_is_not_reported_early() {
        let started = Instant::now();
        assert_eq!(poll_for(pending::<()>(), Duration::from_millis(30)), None);
        assert!(started.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn wake_from_another_thread_completes_before_the_timeout() {
        let done = Arc::new(AtomicBool::new(false));
        let future = poll_fn({
            let done = Arc::clone(&done);
            let mut started = false;
            move |context| {
                if done.load(Ordering::SeqCst) {
                    return Poll::Ready(9);
                }
                if !started {
                    started = true;
                    let (done, waker) = (Arc::clone(&done), context.waker().clone());
                    thread::spawn(move || {
                        done.store(true, Ordering::SeqCst);
                        waker.wake();
                    });
                }
                Poll::Pending
            }
        });
        assert_eq!(poll_for(future, Duration::from_secs(30)), Some(9));
    }
}
