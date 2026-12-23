use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Listener, Manager};

use super::client::BridgeClient;
use super::types::DaemonStatus;

const STATUS_EVENT: &str = "daemon://status";
const VISIBLE_INTERVAL: Duration = Duration::from_secs(2);
const HIDDEN_INTERVAL: Duration = Duration::from_secs(15);
const MAX_INTERVAL: Duration = Duration::from_secs(60);

struct PollerControl {
    app: Mutex<Option<AppHandle>>,
    visible: AtomicBool,
    stop: AtomicBool,
    started: AtomicBool,
    woken: AtomicBool,
    wait_lock: Mutex<()>,
    wake: Condvar,
}

impl PollerControl {
    fn new() -> Self {
        Self {
            app: Mutex::new(None),
            visible: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            started: AtomicBool::new(false),
            woken: AtomicBool::new(false),
            wait_lock: Mutex::new(()),
            wake: Condvar::new(),
        }
    }
}

static CONTROL: OnceLock<PollerControl> = OnceLock::new();

fn control() -> &'static PollerControl {
    CONTROL.get_or_init(PollerControl::new)
}

pub fn spawn_status_poller(app: AppHandle) {
    let control = control();
    if let Ok(mut slot) = control.app.lock() {
        *slot = Some(app.clone());
    }
    control.stop.store(false, Ordering::Release);
    if control.started.swap(true, Ordering::AcqRel) {
        return;
    }

    if let Some(tray) = app.get_webview_window("tray") {
        let _ = tray.listen("tauri://destroyed", |_| stop_poller());
    }

    let app_for_thread = app.clone();
    if thread::Builder::new()
        .name("daemon-status-poller".into())
        .spawn(move || poll(app_for_thread))
        .is_err()
    {
        control.started.store(false, Ordering::Release);
        if let Ok(mut slot) = control.app.lock() {
            *slot = None;
        }
    }
}

pub fn set_tray_visible(visible: bool) {
    let control = control();
    // A window that just opened must not wait out the slow hidden interval.
    if !control.visible.swap(visible, Ordering::AcqRel) && visible {
        poll_now(control);
    }
}

fn poll_now(control: &PollerControl) {
    let _guard = control
        .wait_lock
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    control.woken.store(true, Ordering::Release);
    control.wake.notify_all();
}

pub(super) fn emit_status(status: &DaemonStatus) {
    let app = control().app.lock().ok().and_then(|slot| slot.clone());
    if let Some(app) = app {
        let _ = app.emit(STATUS_EVENT, status);
    }
    // The poller remembers what it last sent, so let it see the change too.
    poll_now(control());
}

fn stop_poller() {
    let control = control();
    control.stop.store(true, Ordering::Release);
    control.wake.notify_all();
}

fn poll(app: AppHandle) {
    let control = control();
    let mut previous: Option<DaemonStatus> = None;
    let mut failures = 0u32;

    loop {
        if control.stop.load(Ordering::Acquire) {
            break;
        }

        control.woken.store(false, Ordering::Release);
        let status = BridgeClient::new().observe();
        let visible = control.visible.load(Ordering::Acquire);
        if should_emit(visible, previous.as_ref(), &status) {
            let _ = app.emit(STATUS_EVENT, &status);
            previous = Some(status.clone());
        }

        if status.reachable {
            failures = 0;
        } else {
            failures = failures.saturating_add(1);
        }

        if app.webview_windows().is_empty() {
            stop_poller();
            break;
        }

        wait(control, poll_interval(visible, failures));
    }

    control.started.store(false, Ordering::Release);
    if let Ok(mut slot) = control.app.lock() {
        *slot = None;
    }
}

fn should_emit(visible: bool, previous: Option<&DaemonStatus>, status: &DaemonStatus) -> bool {
    visible || previous != Some(status)
}

fn poll_interval(visible: bool, failures: u32) -> Duration {
    let base = if visible {
        VISIBLE_INTERVAL
    } else {
        HIDDEN_INTERVAL
    };
    let shift = failures.saturating_sub(1).min(2);
    let multiplier = 1u32 << shift;
    base.saturating_mul(multiplier).min(MAX_INTERVAL)
}

fn wait(control: &PollerControl, interval: Duration) {
    let guard = control
        .wait_lock
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _ = control
        .wake
        .wait_timeout_while(guard, interval, |_| {
            !control.stop.load(Ordering::Acquire) && !control.woken.load(Ordering::Acquire)
        })
        .unwrap_or_else(|error| error.into_inner());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_uses_visible_and_hidden_rates_then_backs_off() {
        assert_eq!(poll_interval(true, 0), Duration::from_secs(2));
        assert_eq!(poll_interval(false, 0), Duration::from_secs(15));
        assert_eq!(poll_interval(true, 2), Duration::from_secs(4));
        assert_eq!(poll_interval(false, 3), Duration::from_secs(60));
    }

    #[test]
    fn hidden_polling_deduplicates_but_visible_polling_does_not() {
        let status = DaemonStatus::unavailable(false);
        assert!(should_emit(false, None, &status));
        assert!(!should_emit(false, Some(&status), &status));
        assert!(should_emit(true, Some(&status), &status));
    }

    #[test]
    fn a_wake_up_ends_the_wait_early() {
        let control = std::sync::Arc::new(PollerControl::new());
        let waker = control.clone();
        let started = std::time::Instant::now();
        let thread = thread::spawn(move || poll_now(&waker));
        wait(&control, Duration::from_secs(30));
        thread.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
