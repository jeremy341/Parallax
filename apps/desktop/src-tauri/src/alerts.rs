//! A word when the tracker is not counting while the computer is in use. Off until turned on in Settings. It is a plain
//! Windows notification, so do-not-disturb holds it back. Nothing here changes counted time.
//!
//! It runs on a thread of its own, so it works with every window closed.

use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::bridge::{self, DaemonStatus};
use crate::{notice, prefs};

/// What was already told, so a restart does not tell it again.
const FILE: &str = "alerts.json";
const EVERY: Duration = Duration::from_secs(30);
const MIN: u64 = 60_000;
/// How long the computer has to be in use without the tracker before that is told.
const DOWN: u64 = 5 * MIN;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertPrefs {
    pub stopped: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Told {
    /// The tracker being off was told, and it has not counted since.
    stopped: bool,
}

/// What is carried from one look to the next.
#[derive(Debug, Default)]
struct Watch {
    last: Option<u64>,
    down_for: u64,
}

impl Watch {
    /// One look at the tracker at `now`, with the time since the last key or mouse input where the system says. True
    /// when it is time to tell, and then `off` in `words` is whether tracking was turned off.
    fn look(
        &mut self,
        now: u64,
        idle: Option<u64>,
        status: &DaemonStatus,
        told: &mut Told,
    ) -> bool {
        let since = self.last.map_or(0, |at| now.saturating_sub(at));
        self.last = Some(now);

        // Not counting: not running, turned off or unable to save. A pause with an end was asked for, and a tracker
        // the app cannot read may well be counting.
        let down = status.installed
            && status.problem.is_none()
            && (!status.reachable || status.tracking_off || status.tracking_error);
        if !down {
            self.down_for = 0;
            if status.reachable && status.problem.is_none() && status.paused_until.is_none() {
                told.stopped = false;
            }
        } else if idle.is_some_and(|idle| idle < MIN) {
            self.down_for += since.min(MIN);
            if !told.stopped && self.down_for >= DOWN {
                told.stopped = true;
                return true;
            }
        }
        false
    }
}

const TITLE: &str = "No time is being counted";

fn words(status: &DaemonStatus) -> &'static str {
    if status.reachable && status.tracking_off {
        "Tracking is turned off."
    } else {
        "The tracker has stopped."
    }
}

/// Wakes the thread when the choice changes.
static CHANGED: Condvar = Condvar::new();
/// Held while the thread decides to wait, so a change is not missed.
static STORE: Mutex<()> = Mutex::new(());

fn locked() -> MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    prefs::folder(app).map(|dir| dir.join(FILE))
}

#[cfg(windows)]
fn idle_ms() -> Option<u64> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `last` is a valid structure of the size it names.
    if !unsafe { GetLastInputInfo(&mut last) }.as_bool() {
        return None;
    }
    // SAFETY: takes nothing and only reads the clock. Both counts wrap together.
    let now = unsafe { GetTickCount() };
    Some(now.wrapping_sub(last.dwTime).into())
}

#[cfg(not(windows))]
fn idle_ms() -> Option<u64> {
    None
}

fn run(app: AppHandle) {
    let mut watch = Watch::default();
    loop {
        if !prefs::get(&app).alerts.stopped {
            watch = Watch::default();
            let held = locked();
            if !prefs::get(&app).alerts.stopped {
                drop(CHANGED.wait(held).unwrap_or_else(PoisonError::into_inner));
            }
            continue;
        }
        let status = bridge::observe();
        let Ok(file) = file(&app) else { return };
        let mut told: Told = prefs::read_json(&file);
        let before = told.clone();
        let now = chrono::Utc::now().timestamp_millis().max(0) as u64;
        let tell = watch.look(now, idle_ms(), &status, &mut told);
        if told != before {
            if let Err(error) = prefs::write_json(&file, &told) {
                eprintln!("parallax-desktop: {error}");
            }
        }
        if tell {
            notice::post(&app, TITLE, words(&status), "/");
        }
        let held = locked();
        drop(
            CHANGED
                .wait_timeout(held, EVERY)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

pub(crate) fn init(app: &AppHandle) {
    if !cfg!(windows) {
        return;
    }
    let app = app.clone();
    if let Err(error) = thread::Builder::new()
        .name("alerts".into())
        .spawn(move || run(app))
    {
        eprintln!("parallax-desktop: could not start the alerts: {error}");
    }
}

#[tauri::command(async)]
pub fn alerts_get(app: AppHandle) -> AlertPrefs {
    prefs::get(&app).alerts
}

#[tauri::command(async)]
pub fn alerts_set(app: AppHandle, alerts: AlertPrefs) -> Result<AlertPrefs, String> {
    {
        let _store = locked();
        prefs::change(&app, |p| p.alerts = alerts.clone())?;
    }
    CHANGED.notify_all();
    Ok(alerts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting() -> DaemonStatus {
        DaemonStatus {
            reachable: true,
            installed: true,
            ..DaemonStatus::default()
        }
    }

    /// Looks every half minute from `from` to `to` minutes, and counts how often it was told.
    fn run(
        watch: &mut Watch,
        told: &mut Told,
        minutes: std::ops::Range<u64>,
        status: &DaemonStatus,
    ) -> usize {
        (minutes.start * 2..minutes.end * 2)
            .filter(|half| watch.look(half * 30_000, Some(1000), status, told))
            .count()
    }

    #[test]
    fn it_starts_off() {
        assert!(!AlertPrefs::default().stopped);
    }

    #[test]
    fn a_stopped_tracker_is_told_once_per_stop_but_not_a_timed_pause() {
        let (mut watch, mut told) = (Watch::default(), Told::default());
        let stopped = DaemonStatus::unavailable(true);
        assert_eq!(run(&mut watch, &mut told, 0..5, &stopped), 0);
        assert_eq!(run(&mut watch, &mut told, 5..20, &stopped), 1);
        assert_eq!(words(&stopped), "The tracker has stopped.");
        let paused = DaemonStatus {
            paused_until: Some(1.0),
            ..counting()
        };
        assert_eq!(run(&mut watch, &mut told, 20..40, &paused), 0);
        assert!(told.stopped);
        run(&mut watch, &mut told, 40..41, &counting());
        let off = DaemonStatus {
            tracking_off: true,
            ..counting()
        };
        assert_eq!(run(&mut watch, &mut told, 41..60, &off), 1);
        assert_eq!(words(&off), "Tracking is turned off.");
        // No tracker was ever installed: nothing to say.
        let absent = DaemonStatus::unavailable(false);
        let mut watch = Watch::default();
        assert_eq!(run(&mut watch, &mut Told::default(), 0..20, &absent), 0);
    }

    #[test]
    fn nothing_is_told_while_nobody_is_at_the_computer() {
        let (mut watch, mut told) = (Watch::default(), Told::default());
        let stopped = DaemonStatus::unavailable(true);
        assert!((0..60).all(|half| !watch.look(half * 30_000, Some(DOWN), &stopped, &mut told)));
    }
}
