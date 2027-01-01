//! The app's own alerts: a daily target, a break reminder, a summary of the day and a word when the tracker is not
//! counting. Each is off until turned on in Settings. They are plain Windows notifications, so do-not-disturb holds
//! them back. Nothing here changes counted time.
//!
//! They run on a thread of their own, so they work with every window closed.

use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use chrono::{Local, Timelike};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::bridge::{self, DaemonStatus};
use crate::{notice, prefs};

/// What was already told, so a restart does not tell it again.
const FILE: &str = "alerts.json";
const EVERY: Duration = Duration::from_secs(30);
const MIN: u64 = 60_000;
/// A pause from work this long is a break.
const BREAK: u64 = 5 * MIN;
/// How long the computer has to be in use without the tracker before that is told.
const DOWN: u64 = 5 * MIN;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertPrefs {
    pub target: bool,
    /// Counted minutes that make the day's target.
    pub target_min: u32,
    pub breaks: bool,
    /// Minutes of work without a 5 minute break before the reminder.
    pub break_after_min: u32,
    pub summary: bool,
    /// The hour of the day, 0 to 23, at which the summary comes.
    pub summary_hour: u32,
    pub stopped: bool,
}

impl Default for AlertPrefs {
    fn default() -> Self {
        Self {
            target: false,
            target_min: 240,
            breaks: false,
            break_after_min: 50,
            summary: false,
            summary_hour: 18,
            stopped: false,
        }
    }
}

impl AlertPrefs {
    fn checked(mut self) -> Self {
        self.target_min = self.target_min.clamp(1, 24 * 60);
        self.break_after_min = self.break_after_min.clamp(10, 8 * 60);
        self.summary_hour = self.summary_hour.min(23);
        self
    }

    fn any(&self) -> bool {
        self.target || self.breaks || self.summary || self.stopped
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Told {
    /// The day the target was last told, as `YYYY-MM-DD`.
    target: String,
    summary: String,
    /// The tracker being off was told, and it has not counted since.
    stopped: bool,
}

#[derive(Debug, PartialEq)]
enum Alert {
    Target { min: u32 },
    Break { min: u64 },
    Summary { secs: f64, target_min: Option<u32> },
    Stopped { off: bool },
}

/// One look at the computer and the tracker.
struct Look<'a> {
    now: u64,
    date: &'a str,
    hour: u32,
    /// Since the last key or mouse input; none where the system does not say.
    idle: Option<u64>,
    status: &'a DaemonStatus,
}

/// What is carried from one look to the next.
#[derive(Debug, Default)]
struct Watch {
    last: Option<(u64, f64)>,
    /// When the running stretch of work began, and when it was last seen to go on.
    stretch: Option<(u64, u64)>,
    break_told: bool,
    down_for: u64,
}

impl Watch {
    fn look(&mut self, look: Look, prefs: &AlertPrefs, told: &mut Told) -> Vec<Alert> {
        let mut alerts = Vec::new();
        let status = look.status;
        let since = self.last.map_or(0, |(at, _)| look.now.saturating_sub(at));
        let counting = status.reachable && status.problem.is_none();
        // Work is counted time that grows while the person is there.
        let working = counting
            && self.last.is_some_and(|(_, secs)| status.today_secs > secs)
            && look.idle.is_none_or(|idle| idle < BREAK);
        self.last = Some((look.now, status.today_secs));

        // The stretch of work. A long gap between looks is a computer that slept.
        if since >= BREAK
            || self
                .stretch
                .is_some_and(|(_, on)| look.now.saturating_sub(on) >= BREAK)
        {
            self.stretch = None;
            self.break_told = false;
        }
        if working {
            // What passed while the computer slept is not part of a new stretch.
            let just = if since < BREAK { since } else { 0 };
            let began = self
                .stretch
                .map_or(look.now.saturating_sub(just), |(began, _)| began);
            self.stretch = Some((began, look.now));
        }
        if let Some((began, on)) = self.stretch {
            let worked = on.saturating_sub(began) / MIN;
            if prefs.breaks && !self.break_told && working && worked >= prefs.break_after_min.into()
            {
                self.break_told = true;
                alerts.push(Alert::Break { min: worked });
            }
        }

        if prefs.target
            && counting
            && told.target != look.date
            && status.today_secs >= f64::from(prefs.target_min) * 60.0
        {
            told.target = look.date.to_string();
            alerts.push(Alert::Target {
                min: prefs.target_min,
            });
        }

        if prefs.summary
            && counting
            && told.summary != look.date
            && look.hour >= prefs.summary_hour
            && status.today_secs >= 60.0
        {
            told.summary = look.date.to_string();
            alerts.push(Alert::Summary {
                secs: status.today_secs,
                target_min: prefs.target.then_some(prefs.target_min),
            });
        }

        // Not counting: not running, turned off or unable to save. A pause with an end was asked for, and a tracker
        // the app cannot read may well be counting.
        let down = status.installed
            && status.problem.is_none()
            && (!status.reachable || status.tracking_off || status.tracking_error);
        if !down {
            self.down_for = 0;
            if counting && status.paused_until.is_none() {
                told.stopped = false;
            }
        } else if look.idle.is_some_and(|idle| idle < MIN) {
            self.down_for += since.min(MIN);
            if prefs.stopped && !told.stopped && self.down_for >= DOWN {
                told.stopped = true;
                alerts.push(Alert::Stopped {
                    off: status.reachable && status.tracking_off,
                });
            }
        }
        alerts
    }
}

fn length(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// Title, line and the page a click opens.
fn words(alert: &Alert) -> (&'static str, String, &'static str) {
    match alert {
        Alert::Target { min } => (
            "Daily target reached",
            format!("{} counted today.", length((*min).into())),
            "/",
        ),
        Alert::Break { min } => (
            "Time for a break",
            format!("{} of work without a 5 minute break.", length(*min)),
            "/focus",
        ),
        Alert::Summary { secs, target_min } => {
            let counted = length((*secs / 60.0) as u64);
            let line = match target_min {
                Some(target) => format!(
                    "{counted} counted. Your target is {}.",
                    length((*target).into())
                ),
                None => format!("{counted} counted."),
            };
            ("Today so far", line, "/")
        }
        Alert::Stopped { off } => (
            "No time is being counted",
            if *off {
                "Tracking is turned off.".to_string()
            } else {
                "The tracker has stopped.".to_string()
            },
            "/",
        ),
    }
}

/// Wakes the thread when the choices change.
static CHANGED: Condvar = Condvar::new();
/// Held while the choices and what was told are read and written.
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
        let choices = prefs::get(&app).alerts;
        if !choices.any() {
            watch = Watch::default();
            let held = locked();
            if !prefs::get(&app).alerts.any() {
                drop(CHANGED.wait(held).unwrap_or_else(PoisonError::into_inner));
            }
            continue;
        }
        // Asked for before the lock: the tracker can take a moment.
        let status = bridge::observe();
        let now = Local::now();
        let alerts = {
            let _store = locked();
            let Ok(file) = file(&app) else { return };
            let mut told: Told = prefs::read_json(&file);
            let before = told.clone();
            let alerts = watch.look(
                Look {
                    now: now.timestamp_millis().max(0) as u64,
                    date: &now.format("%Y-%m-%d").to_string(),
                    hour: now.hour(),
                    idle: idle_ms(),
                    status: &status,
                },
                &prefs::get(&app).alerts,
                &mut told,
            );
            if told != before {
                if let Err(error) = prefs::write_json(&file, &told) {
                    eprintln!("parallax-desktop: {error}");
                }
            }
            alerts
        };
        for alert in &alerts {
            let (title, line, page) = words(alert);
            notice::post(&app, title, &line, page);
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

#[tauri::command]
pub async fn alerts_set(app: AppHandle, alerts: AlertPrefs) -> Result<AlertPrefs, String> {
    // Asking the tracker blocks, which is not for a thread of the async runtime.
    tauri::async_runtime::spawn_blocking(move || set(&app, alerts))
        .await
        .map_err(|_| "Could not save that.".to_string())?
}

fn set(app: &AppHandle, alerts: AlertPrefs) -> Result<AlertPrefs, String> {
    let alerts = alerts.checked();
    // Turning an alert on, or changing what it waits for, does not tell what is already past.
    let status = (alerts.target || alerts.summary).then(bridge::observe);
    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    {
        let _store = locked();
        let old = prefs::get(app).alerts;
        let file = file(app)?;
        let mut told: Told = prefs::read_json(&file);
        let secs = status.map_or(0.0, |s| s.today_secs);
        if (alerts.target, alerts.target_min) != (old.target, old.target_min) {
            let past = secs >= f64::from(alerts.target_min) * 60.0;
            told.target = if past { today.clone() } else { String::new() };
        }
        if (alerts.summary, alerts.summary_hour) != (old.summary, old.summary_hour) {
            let past = now.hour() >= alerts.summary_hour;
            told.summary = if past { today } else { String::new() };
        }
        prefs::write_json(&file, &told)?;
        prefs::change(app, |p| p.alerts = alerts.clone())?;
    }
    CHANGED.notify_all();
    Ok(alerts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting(secs: f64) -> DaemonStatus {
        DaemonStatus {
            reachable: true,
            installed: true,
            today_secs: secs,
            ..DaemonStatus::default()
        }
    }

    fn all_on() -> AlertPrefs {
        AlertPrefs {
            target: true,
            target_min: 60,
            breaks: true,
            break_after_min: 30,
            summary: true,
            summary_hour: 18,
            stopped: true,
        }
    }

    /// Looks every half minute from `from` to `to` minutes, with counted time growing by what `secs` says.
    fn run(
        watch: &mut Watch,
        told: &mut Told,
        minutes: std::ops::Range<u64>,
        status: impl Fn(u64) -> DaemonStatus,
    ) -> Vec<Alert> {
        let prefs = all_on();
        let mut all = Vec::new();
        for half in minutes.start * 2..minutes.end * 2 {
            let status = status(half);
            let look = Look {
                now: half * 30_000,
                date: "2027-01-01",
                hour: 12,
                idle: Some(1000),
                status: &status,
            };
            all.extend(watch.look(look, &prefs, told));
        }
        all
    }

    #[test]
    fn everything_starts_off() {
        assert!(!AlertPrefs::default().any());
    }

    #[test]
    fn a_break_and_the_target_are_told_once() {
        let (mut watch, mut told) = (Watch::default(), Told::default());
        let work = |half: u64| counting(half as f64 * 30.0);
        let alerts = run(&mut watch, &mut told, 0..120, work);
        assert_eq!(
            alerts,
            [Alert::Break { min: 30 }, Alert::Target { min: 60 }]
        );

        // Six quiet minutes end the stretch, so the next one can be told again.
        assert!(run(&mut watch, &mut told, 120..126, |_| counting(7200.0)).is_empty());
        let alerts = run(&mut watch, &mut told, 126..160, work);
        assert_eq!(alerts, [Alert::Break { min: 30 }]);
    }

    #[test]
    fn short_pauses_are_not_a_break_and_sleep_is() {
        let (mut watch, mut told) = (Watch::default(), Told::default());
        // Twenty minutes of work, four still, then work again.
        let secs = |half: u64| counting((half.min(40) + half.saturating_sub(48)) as f64 * 30.0);
        assert_eq!(
            run(&mut watch, &mut told, 0..33, secs),
            [Alert::Break { min: 30 }]
        );
        // Asleep for an hour: a new stretch.
        // The day's target is passed by then; no break is due after 17 minutes.
        assert_eq!(
            run(&mut watch, &mut told, 93..110, secs),
            [Alert::Target { min: 60 }]
        );
    }

    #[test]
    fn the_summary_comes_once_at_its_hour() {
        let (mut watch, mut told) = (Watch::default(), Told::default());
        let status = counting(5400.0);
        let prefs = AlertPrefs {
            summary: true,
            ..AlertPrefs::default()
        };
        let mut at = |hour, date| {
            let look = Look {
                now: 0,
                date,
                hour,
                idle: None,
                status: &status,
            };
            watch.look(look, &prefs, &mut told)
        };
        assert!(at(17, "2027-01-01").is_empty());
        let alerts = at(19, "2027-01-01");
        assert_eq!(
            words(&alerts[0]),
            ("Today so far", "1h 30m counted.".to_string(), "/")
        );
        assert!(at(20, "2027-01-01").is_empty());
        assert_eq!(at(18, "2027-01-02").len(), 1);
    }

    #[test]
    fn a_stopped_tracker_is_told_once_per_stop_but_not_a_timed_pause() {
        let (mut watch, mut told) = (Watch::default(), Told::default());
        let stopped = |_| DaemonStatus::unavailable(true);
        assert!(run(&mut watch, &mut told, 0..5, stopped).is_empty());
        assert_eq!(
            run(&mut watch, &mut told, 5..20, stopped),
            [Alert::Stopped { off: false }]
        );
        let paused = |_| DaemonStatus {
            paused_until: Some(1.0),
            ..counting(0.0)
        };
        assert!(run(&mut watch, &mut told, 20..40, paused).is_empty());
        assert!(told.stopped);
        run(&mut watch, &mut told, 40..41, |_| counting(0.0));
        let off = |_| DaemonStatus {
            tracking_off: true,
            ..counting(0.0)
        };
        assert_eq!(
            run(&mut watch, &mut told, 41..60, off),
            [Alert::Stopped { off: true }]
        );
        // No tracker was ever installed: nothing to say.
        let mut watch = Watch::default();
        assert!(run(&mut watch, &mut Told::default(), 0..20, |_| {
            DaemonStatus::unavailable(false)
        })
        .is_empty());
    }
}
