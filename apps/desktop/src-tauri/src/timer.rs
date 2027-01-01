//! The focus timer: a countdown, Pomodoro rounds or counting up. It lives here and not in a page, so closing the window
//! does not stop it, and it changes nothing in counted time. Its history per day is kept in `timer.json` on this
//! computer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::{bridge, focus_hint, notice, prefs};

const FILE: &str = "timer.json";
pub(crate) const EVENT: &str = "timer://state";
/// The history keeps this many days.
const KEEP_DAYS: usize = 366;
/// A gap this long between two looks means the computer slept: the timer is paused where it was.
const SLEPT: u64 = 120_000;
/// How long a game, video or social window is in front before the hint.
const HINT_AFTER: f64 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Countdown,
    Pomodoro,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Focus,
    Break,
    LongBreak,
}

/// The lengths, in minutes. Kept in the app's settings file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lengths {
    pub countdown_min: u32,
    pub focus_min: u32,
    pub break_min: u32,
    pub long_break_min: u32,
    /// A long break after this many focus rounds.
    pub long_every: u32,
    /// A notice when a game, video or social window is in front during a focus block. Needs window labels.
    pub hint: bool,
}

impl Default for Lengths {
    fn default() -> Self {
        Self {
            countdown_min: 25,
            focus_min: 25,
            break_min: 5,
            long_break_min: 15,
            long_every: 4,
            hint: false,
        }
    }
}

impl Lengths {
    pub(crate) fn checked(mut self) -> Self {
        let minutes = |v: u32| v.clamp(1, 600);
        self.countdown_min = minutes(self.countdown_min);
        self.focus_min = minutes(self.focus_min);
        self.break_min = minutes(self.break_min);
        self.long_break_min = minutes(self.long_break_min);
        self.long_every = self.long_every.clamp(1, 12);
        self
    }

    fn of(&self, mode: Mode, phase: Phase) -> Option<u64> {
        let minutes = match (mode, phase) {
            (Mode::Up, _) => return None,
            (Mode::Countdown, _) => self.countdown_min,
            (Mode::Pomodoro, Phase::Focus) => self.focus_min,
            (Mode::Pomodoro, Phase::Break) => self.break_min,
            (Mode::Pomodoro, Phase::LongBreak) => self.long_break_min,
        };
        Some(u64::from(minutes) * 60_000)
    }
}

/// Focus time of one day. Breaks are not focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct DayFocus {
    pub focus_ms: u64,
    /// Focus blocks that ran to their end.
    pub blocks: u32,
}

/// By local date, "2027-01-01", which sorts as the dates do.
pub type History = BTreeMap<String, DayFocus>;

/// What ended by itself, which is worth a notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Countdown,
    Focus { next: Phase },
    Break,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub mode: Mode,
    pub phase: Phase,
    /// Focus rounds finished since the start.
    pub rounds: u32,
    /// Time of this phase before the last time it was started.
    held_ms: u64,
    /// When it was last started, if it runs.
    since: Option<u64>,
    /// When the history was last brought up to date.
    counted: u64,
}

#[derive(Debug, Default)]
pub struct Timer {
    pub lengths: Lengths,
    pub run: Option<Run>,
    pub history: History,
}

impl Run {
    fn new(mode: Mode, phase: Phase, rounds: u32, now: u64, running: bool) -> Self {
        Self {
            mode,
            phase,
            rounds,
            held_ms: 0,
            since: running.then_some(now),
            counted: now,
        }
    }

    pub fn elapsed(&self, now: u64) -> u64 {
        self.held_ms + self.since.map_or(0, |since| now.saturating_sub(since))
    }

    pub fn paused(&self) -> bool {
        self.since.is_none()
    }
}

impl Timer {
    /// Adds the focus time since the last look to the day it is. Nothing past the end of the phase.
    fn count(&mut self, now: u64, date: NaiveDate) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        if let Some(since) = run.since {
            let from = run.counted.max(since);
            let mut to = now;
            if let Some(target) = self.lengths.of(run.mode, run.phase) {
                to = to.min(since + target.saturating_sub(run.held_ms));
            }
            if run.phase == Phase::Focus && to > from {
                self.history.entry(date.to_string()).or_default().focus_ms += to - from;
                while self.history.len() > KEEP_DAYS {
                    self.history.pop_first();
                }
            }
        }
        run.counted = now;
    }

    pub fn start(&mut self, mode: Mode, now: u64, date: NaiveDate) {
        self.count(now, date);
        self.run = Some(Run::new(mode, Phase::Focus, 0, now, true));
    }

    pub fn pause(&mut self, now: u64, date: NaiveDate) {
        self.count(now, date);
        if let Some(run) = self.run.as_mut() {
            run.held_ms = run.elapsed(now);
            run.since = None;
        }
    }

    pub fn resume(&mut self, now: u64) {
        if let Some(run) = self.run.as_mut() {
            if run.since.is_none() {
                run.since = Some(now);
                run.counted = now;
            }
        }
    }

    pub fn stop(&mut self, now: u64, date: NaiveDate) {
        self.count(now, date);
        self.run = None;
    }

    /// Goes from a break straight to the next focus block.
    pub fn skip(&mut self, now: u64) {
        if let Some(run) = &self.run {
            if run.phase != Phase::Focus {
                self.run = Some(Run::new(run.mode, Phase::Focus, run.rounds, now, true));
            }
        }
    }

    /// Brings the history up to date and ends a phase that has run out.
    pub fn tick(&mut self, now: u64, date: NaiveDate) -> Option<Ended> {
        self.count(now, date);
        let run = self.run.as_ref()?;
        let target = self.lengths.of(run.mode, run.phase)?;
        if run.paused() || run.elapsed(now) < target {
            return None;
        }
        let (mode, phase, rounds) = (run.mode, run.phase, run.rounds);
        match (mode, phase) {
            (Mode::Countdown, _) => {
                self.history.entry(date.to_string()).or_default().blocks += 1;
                self.run = None;
                Some(Ended::Countdown)
            }
            (_, Phase::Focus) => {
                self.history.entry(date.to_string()).or_default().blocks += 1;
                let rounds = rounds + 1;
                let next = if rounds % self.lengths.long_every == 0 {
                    Phase::LongBreak
                } else {
                    Phase::Break
                };
                // The break runs by itself; the focus block after it waits for the person.
                self.run = Some(Run::new(mode, next, rounds, now, true));
                Some(Ended::Focus { next })
            }
            _ => {
                self.run = Some(Run::new(mode, Phase::Focus, rounds, now, false));
                Some(Ended::Break)
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DayRow {
    pub date: String,
    pub focus_s: u64,
    pub blocks: u32,
}

/// What the pages draw.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub mode: Option<Mode>,
    pub phase: Phase,
    pub running: bool,
    pub paused: bool,
    pub rounds: u32,
    pub elapsed_ms: u64,
    pub target_ms: Option<u64>,
    pub lengths: Lengths,
    pub today: DayRow,
    /// Newest first, the days with any focus time.
    pub history: Vec<DayRow>,
}

fn row(date: &str, day: DayFocus) -> DayRow {
    DayRow {
        date: date.to_string(),
        focus_s: day.focus_ms / 1000,
        blocks: day.blocks,
    }
}

impl Timer {
    pub fn view(&self, now: u64, today: NaiveDate) -> View {
        let run = self.run.as_ref();
        View {
            mode: run.map(|r| r.mode),
            phase: run.map_or(Phase::Focus, |r| r.phase),
            running: run.is_some_and(|r| !r.paused()),
            paused: run.is_some_and(Run::paused),
            rounds: run.map_or(0, |r| r.rounds),
            elapsed_ms: run.map_or(0, |r| r.elapsed(now)),
            target_ms: run.and_then(|r| self.lengths.of(r.mode, r.phase)),
            lengths: self.lengths.clone(),
            today: {
                let today = today.to_string();
                row(
                    &today,
                    self.history.get(&today).copied().unwrap_or_default(),
                )
            },
            history: self
                .history
                .iter()
                .rev()
                .take(14)
                .map(|(d, f)| row(d, *f))
                .collect(),
        }
    }
}

struct Shared {
    timer: Timer,
    file: Option<PathBuf>,
    saved_at: u64,
    /// The hint was given for this focus block.
    hinted: bool,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();

fn shared() -> MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Milliseconds on a clock that setting the computer's time does not move.
fn now_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn save(held: &mut Shared, now: u64) {
    held.saved_at = now;
    if let Some(file) = &held.file {
        if let Err(error) = prefs::write_json(file, &held.timer.history) {
            eprintln!("parallax-desktop: {error}");
        }
    }
}

pub(crate) fn view() -> Option<View> {
    let now = now_ms();
    shared().as_ref().map(|held| held.timer.view(now, today()))
}

/// Changes the timer, writes the history down and tells the windows.
fn change(app: &AppHandle, edit: impl FnOnce(&mut Timer, u64, NaiveDate)) -> Result<View, String> {
    let (now, date) = (now_ms(), today());
    let view = {
        let mut held = shared();
        let held = held
            .as_mut()
            .ok_or_else(|| "The timer is not ready yet.".to_string())?;
        edit(&mut held.timer, now, date);
        save(held, now);
        held.timer.view(now, date)
    };
    CHANGED.notify_all();
    let _ = app.emit(EVENT, &view);
    Ok(view)
}

fn words(ended: Ended, lengths: &Lengths) -> (&'static str, String) {
    match ended {
        Ended::Countdown => (
            "Countdown done",
            format!("{} minutes are up.", lengths.countdown_min),
        ),
        Ended::Focus { next } => {
            let minutes = if next == Phase::LongBreak {
                lengths.long_break_min
            } else {
                lengths.break_min
            };
            (
                "Focus block done",
                format!("A {minutes} minute break has started."),
            )
        }
        Ended::Break => (
            "Break over",
            "Start the next focus block when you are ready.".to_string(),
        ),
    }
}

/// Seconds a distracting window has been in front, if the hint is on and the tracker notes window kinds.
fn hint_seconds() -> f64 {
    if bridge::observe().window_kinds != Some(true) {
        return 0.0;
    }
    focus_hint::seconds(&bridge::data_dir(), Local::now())
}

/// One look at a running timer. `last` is the look before, while it ran: what lies further back than that is time the
/// computer slept, which is not focus, and the timer is paused where it was. The second value says whether the windows
/// need to hear of it.
fn step(
    timer: &mut Timer,
    last: &mut Option<u64>,
    now: u64,
    date: NaiveDate,
) -> (Option<Ended>, bool) {
    let running = timer.run.as_ref().is_some_and(|r| !r.paused());
    let slept = last.filter(|at| now.saturating_sub(*at) > SLEPT);
    *last = running.then_some(now);
    if !running {
        return (None, false);
    }
    if let Some(at) = slept {
        timer.pause(at, date);
        *last = None;
        return (None, true);
    }
    let ended = timer.tick(now, date);
    *last = timer
        .run
        .as_ref()
        .is_some_and(|r| !r.paused())
        .then_some(now);
    (ended, ended.is_some())
}

fn run(app: AppHandle) {
    let mut last = None;
    loop {
        // Only a running timer needs looking at every second.
        {
            let held = shared();
            let running = held
                .as_ref()
                .is_some_and(|h| h.timer.run.as_ref().is_some_and(|r| !r.paused()));
            let wait = if running {
                Duration::from_secs(1)
            } else {
                Duration::from_secs(3600)
            };
            drop(
                CHANGED
                    .wait_timeout(held, wait)
                    .unwrap_or_else(PoisonError::into_inner),
            );
        }
        let (now, date) = (now_ms(), today());
        let mut ended = None;
        let mut view = None;
        let mut hint = false;
        {
            let mut held = shared();
            let Some(held) = held.as_mut() else { continue };
            let (done, changed) = step(&mut held.timer, &mut last, now, date);
            if let Some(done) = done {
                ended = Some((done, held.timer.lengths.clone()));
                held.hinted = false;
            }
            if changed {
                view = Some(held.timer.view(now, date));
            }
            let focusing = held
                .timer
                .run
                .as_ref()
                .is_some_and(|r| r.phase == Phase::Focus && !r.paused());
            if !focusing {
                held.hinted = false;
            }
            if changed || (focusing && now.saturating_sub(held.saved_at) >= 60_000) {
                save(held, now);
            }
            if focusing && held.timer.lengths.hint && !held.hinted && now / 1000 % 5 == 0 {
                hint = true;
            }
        }
        if hint && hint_seconds() >= HINT_AFTER {
            if let Some(held) = shared().as_mut() {
                held.hinted = true;
            }
            notice::post(
                &app,
                "Focus block",
                "A game, video or social window has been in front for 2 minutes.",
                "/focus",
            );
        }
        if let Some((done, lengths)) = ended {
            let (title, line) = words(done, &lengths);
            notice::post(&app, title, &line, "/focus");
        }
        if let Some(view) = view {
            let _ = app.emit(EVENT, &view);
        }
    }
}

pub(crate) fn init(app: &AppHandle) {
    let file = prefs::folder(app).ok().map(|dir| dir.join(FILE));
    let history: History = file.as_deref().map(prefs::read_json).unwrap_or_default();
    *shared() = Some(Shared {
        timer: Timer {
            lengths: prefs::get(app).timer.checked(),
            run: None,
            history,
        },
        file,
        saved_at: now_ms(),
        hinted: false,
    });
    let app = app.clone();
    if std::thread::Builder::new()
        .name("focus-timer".to_string())
        .spawn(move || run(app))
        .is_err()
    {
        eprintln!("parallax-desktop: the focus timer could not be started");
    }
}

/// Writes down what ran until now, when the app ends.
pub(crate) fn shutdown() {
    let (now, date) = (now_ms(), today());
    if let Some(held) = shared().as_mut() {
        held.timer.count(now, date);
        save(held, now);
    }
}

#[tauri::command]
pub fn timer_state() -> Result<View, String> {
    view().ok_or_else(|| "The timer is not ready yet.".to_string())
}

#[tauri::command(async)]
pub fn timer_start(app: AppHandle, mode: Mode) -> Result<View, String> {
    if let Some(held) = shared().as_mut() {
        held.hinted = false;
    }
    change(&app, |timer, now, date| timer.start(mode, now, date))
}

#[tauri::command(async)]
pub fn timer_pause(app: AppHandle) -> Result<View, String> {
    change(&app, Timer::pause)
}

#[tauri::command(async)]
pub fn timer_resume(app: AppHandle) -> Result<View, String> {
    change(&app, |timer, now, _| timer.resume(now))
}

#[tauri::command(async)]
pub fn timer_stop(app: AppHandle) -> Result<View, String> {
    change(&app, Timer::stop)
}

#[tauri::command(async)]
pub fn timer_skip(app: AppHandle) -> Result<View, String> {
    change(&app, |timer, now, _| timer.skip(now))
}

#[tauri::command(async)]
pub fn timer_set_lengths(app: AppHandle, lengths: Lengths) -> Result<View, String> {
    let lengths = lengths.checked();
    prefs::change(&app, |prefs| prefs.timer = lengths.clone())?;
    change(&app, |timer, _, _| timer.lengths = lengths)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, n).unwrap()
    }

    fn timer() -> Timer {
        Timer {
            lengths: Lengths {
                focus_min: 25,
                break_min: 5,
                long_break_min: 15,
                long_every: 2,
                countdown_min: 10,
                hint: false,
            },
            ..Timer::default()
        }
    }

    #[test]
    fn pomodoro_goes_through_its_phases_and_counts_focus_only() {
        let mut t = timer();
        t.start(Mode::Pomodoro, 0, day(1));
        assert_eq!(t.tick(25 * MIN - 1, day(1)), None);
        assert_eq!(
            t.tick(25 * MIN + 900, day(1)),
            Some(Ended::Focus { next: Phase::Break })
        );
        assert_eq!(
            t.history["2027-01-01"],
            DayFocus {
                focus_ms: 25 * MIN,
                blocks: 1
            }
        );
        // The break runs by itself, then waits.
        let after = 25 * MIN + 900 + 5 * MIN;
        assert_eq!(t.tick(after, day(1)), Some(Ended::Break));
        assert!(t.run.as_ref().unwrap().paused());
        assert_eq!(t.tick(after + 60 * MIN, day(1)), None);
        t.resume(after);
        assert_eq!(
            t.tick(after + 25 * MIN, day(1)),
            Some(Ended::Focus {
                next: Phase::LongBreak
            })
        );
        assert_eq!(t.history["2027-01-01"].focus_ms, 50 * MIN);
        t.skip(after + 26 * MIN);
        assert_eq!(t.run.as_ref().unwrap().phase, Phase::Focus);
        assert_eq!(t.run.as_ref().unwrap().rounds, 2);
    }

    #[test]
    fn pause_holds_the_time_and_stop_keeps_what_was_focused() {
        let mut t = timer();
        t.start(Mode::Up, 0, day(1));
        t.pause(3 * MIN, day(1));
        assert_eq!(t.tick(60 * MIN, day(1)), None);
        t.resume(60 * MIN);
        assert_eq!(t.run.as_ref().unwrap().elapsed(62 * MIN), 5 * MIN);
        t.stop(62 * MIN, day(2));
        assert_eq!(t.history["2027-01-01"].focus_ms, 3 * MIN);
        assert_eq!(t.history["2027-01-02"].focus_ms, 2 * MIN);
        assert!(t.run.is_none());
        // Skip does nothing outside a break.
        t.skip(70 * MIN);
        assert!(t.run.is_none());
    }

    #[test]
    fn a_countdown_ends_once() {
        let mut t = timer();
        t.start(Mode::Countdown, 0, day(1));
        assert_eq!(t.tick(10 * MIN, day(1)), Some(Ended::Countdown));
        assert_eq!(t.tick(11 * MIN, day(1)), None);
        assert_eq!(
            t.history["2027-01-01"],
            DayFocus {
                focus_ms: 10 * MIN,
                blocks: 1
            }
        );
        assert_eq!(t.view(0, day(1)).today.focus_s, 600);
    }

    #[test]
    fn what_the_computer_slept_through_is_not_focus() {
        let mut t = timer();
        let mut last = None;
        // A timer started long after the last look is not mistaken for one that slept.
        t.start(Mode::Up, 60 * MIN, day(1));
        assert_eq!(
            step(&mut t, &mut last, 60 * MIN + 1000, day(1)),
            (None, false)
        );
        assert_eq!(step(&mut t, &mut last, 61 * MIN, day(1)), (None, false));
        assert_eq!(step(&mut t, &mut last, 400 * MIN, day(1)), (None, true));
        assert!(t.run.as_ref().unwrap().paused());
        assert_eq!(t.run.as_ref().unwrap().elapsed(400 * MIN), MIN);
        assert_eq!(t.history["2027-01-01"].focus_ms, MIN);
        assert_eq!(last, None);
    }

    #[test]
    fn odd_lengths_are_brought_into_range() {
        let odd = Lengths {
            focus_min: 0,
            long_every: 0,
            countdown_min: 100_000,
            ..Lengths::default()
        }
        .checked();
        assert_eq!(
            (odd.focus_min, odd.long_every, odd.countdown_min),
            (1, 1, 600)
        );
    }
}
