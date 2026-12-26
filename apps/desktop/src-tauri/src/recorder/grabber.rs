//! Takes pictures on a thread of their own, so that whoever asks waits no longer than it chooses to. Reading a window
//! waits for the program that owns it, and a busy one can take as long as it likes.
//!
//! There is never more than one such thread: while one is held up nothing new is started. What it brings in too late is
//! dropped.

use std::sync::{mpsc, Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::lock;

#[derive(Default)]
struct Busy {
    taking: Mutex<bool>,
    done: Condvar,
}

#[derive(Default)]
pub struct Grabber(Arc<Busy>);

/// Says that there is room for the next one again, also after a panic.
struct Free(Arc<Busy>);

impl Drop for Free {
    fn drop(&mut self) {
        *lock(&self.0.taking) = false;
        self.0.done.notify_all();
    }
}

impl Grabber {
    /// What `take` returns, or nothing if that takes longer than `within`, the wait for the one before included.
    pub fn take<T: Send + 'static>(
        &self,
        within: Duration,
        take: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let deadline = Instant::now() + within;
        let waited = self
            .0
            .done
            .wait_timeout_while(lock(&self.0.taking), within, |taking| *taking);
        let (mut taking, _) = waited.unwrap_or_else(PoisonError::into_inner);
        if *taking {
            return None;
        }
        *taking = true;
        drop(taking);
        let free = Free(self.0.clone());
        let (send, receive) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("recorder-grab".to_string())
            .spawn(move || {
                let _free = free;
                // Nobody listens any more if it took too long.
                let _ = send.send(take());
            })
            .ok()?;
        receive
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(10);
    const SHORT: Duration = Duration::from_millis(50);

    #[test]
    fn what_is_taken_in_time_is_handed_back() {
        let grabber = Grabber::default();
        assert_eq!(grabber.take(LONG, || 1), Some(1));
        assert_eq!(grabber.take(LONG, || 2), Some(2));
    }

    #[test]
    fn one_that_is_held_up_is_given_up_and_nothing_piles_up_behind_it() {
        let grabber = Grabber::default();
        let (release, held) = mpsc::channel::<()>();
        let asked = Instant::now();
        let first = grabber.take(SHORT, move || {
            let _ = held.recv();
            "late"
        });
        assert_eq!(first, None);
        let (start, started) = mpsc::channel();
        for _ in 0..3 {
            let start = start.clone();
            let next = grabber.take(SHORT, move || start.send(()).map(|()| "not now"));
            assert!(next.is_none());
        }
        assert!(asked.elapsed() < LONG);
        assert!(started.try_recv().is_err(), "no second thread");
        release.send(()).unwrap();
        // What was held up is gone for good.
        assert_eq!(grabber.take(LONG, || "next"), Some("next"));
    }

    #[test]
    fn a_panic_does_not_leave_it_taken() {
        let grabber = Grabber::default();
        let failed: Option<u8> = grabber.take(LONG, || panic!("on purpose"));
        assert_eq!(failed, None);
        assert_eq!(grabber.take(LONG, || 1), Some(1));
    }
}
