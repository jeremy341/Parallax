//! Backends only report facts. Classification happens once, in `focus::Tracker`.

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use crate::Msg;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(windows, test))]
mod tabs;
#[cfg(unix)]
mod ttys;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
#[allow(unused_imports)]
pub use linux::{classify, lock_probe, process_cwd, spawn};
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub use macos::{classify, document_title, lock_probe, process_cwd, spawn};
#[cfg(windows)]
#[allow(unused_imports)]
pub use windows::{classify, lock_probe, process_cwd, spawn, wsl_command_lines};

/// Turns idle-time readings into the instant of the newest input, once for each reading that shows new input.
#[derive(Default)]
pub struct InputWatch {
    started: Option<Instant>,
    // When the newest input seen happened, on a clock that never steps.
    last: Option<f64>,
}

impl InputWatch {
    // Two readings of the same input differ by the jitter between the clocks they are taken against.
    const MARGIN: f64 = 0.05;

    /// How long to wait before the next idle-time reading. A reading only shows the newest input, so while someone is at
    /// the keyboard they come well inside every second, or a second whose input was overtaken by the next one goes unseen.
    pub fn poll_every(idle: bool) -> Duration {
        Duration::from_millis(if idle { 1000 } else { 200 })
    }

    pub fn observe(&mut self, now: f64, idle_secs: f64) -> Option<f64> {
        let monotonic = self.started.get_or_insert_with(Instant::now).elapsed().as_secs_f64();
        self.observe_at(monotonic, now, idle_secs)
    }

    /// Whether the input is new is judged on `monotonic`: the wall clock can be stepped either way, which would report
    /// one input twice or hide the next ones until it caught up.
    fn observe_at(&mut self, monotonic: f64, now: f64, idle_secs: f64) -> Option<f64> {
        let input = monotonic - idle_secs;
        self.last.is_none_or(|last| input > last + Self::MARGIN).then(|| {
            self.last = Some(input);
            now - idle_secs
        })
    }
}

/// How long between two looks at whether the screen is locked. A lock held for less could be missed.
const LOOK: Duration = Duration::from_millis(500);
/// A look this much later than it was due, or clocks this far apart, means the computer slept or the clock was set.
const SLACK_SECS: f64 = 3.0;

/// Since when every look has found the screen unlocked and the computer awake.
#[derive(Default)]
pub struct AwakeRun {
    from: Option<f64>,
    // The last look on the wall clock and on one that is never set.
    last: Option<(f64, f64)>,
}

impl AwakeRun {
    /// `locked` is None where it can't be told, which counts as not seen unlocked. The result is the run so far.
    pub fn look(&mut self, wall: f64, monotonic: f64, locked: Option<bool>) -> Option<(f64, f64)> {
        // The monotonic clock stops in suspend on some systems and not on others, so both and their difference count.
        let jumped = self.last.replace((wall, monotonic)).is_some_and(|(w, m)| {
            let (by_wall, by_monotonic) = (wall - w, monotonic - m);
            by_monotonic > LOOK.as_secs_f64() + SLACK_SECS || (by_wall - by_monotonic).abs() > SLACK_SECS
        });
        if jumped || locked != Some(false) {
            self.from = None;
        }
        (locked == Some(false)).then(|| (*self.from.get_or_insert(wall), wall))
    }
}

/// The one place the lock and sleep are watched. It only reads state.
pub fn watch_awake(events: Sender<Msg>) {
    std::thread::spawn(move || {
        let mut locked = lock_probe();
        let (mut run, started) = (AwakeRun::default(), Instant::now());
        loop {
            // The clocks are read after the lock, so a slow answer is inside the run it vouches for.
            let state = locked();
            if let Some((from, to)) = run.look(crate::now(), started.elapsed().as_secs_f64(), state) {
                if events.send(Msg::Awake { from, to }).is_err() {
                    return;
                }
            }
            std::thread::sleep(LOOK);
        }
    });
}

/// `title` is only held in memory for classification and dropped right after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Foreground {
    pub pid: u32,
    pub wclass: String,
    pub title: String,
    /// For terminals that run every window and tab in one process (Windows Terminal): the sessions this window shows,
    /// all of the window's when the one in use is unknown. Empty when everything the process runs is the window's. On
    /// macOS and Linux the terminal's own pid alone means none of its sessions is known to be this window's.
    pub sessions: Vec<u32>,
    /// The window in front, 0 when the backend can't say. Only compared, never shown.
    pub window: u64,
}

#[derive(Clone)]
pub struct Sinks {
    pub foreground: Sender<Option<Foreground>>,
    pub events: Sender<Msg>,
}

/// Names of the backends that are running, recorded in the `backends` event. `none` means that signal is unavailable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backends {
    pub focus: &'static str,
    pub idle: &'static str,
}

impl Backends {
    pub const NONE: Backends = Backends { focus: "none", idle: "none" };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_broken_by_a_lock_an_unknown_state_sleep_or_a_set_clock() {
        let mut run = AwakeRun::default();
        assert_eq!(run.look(100.0, 0.0, Some(false)), Some((100.0, 100.0)));
        assert_eq!(run.look(100.5, 0.5, Some(false)), Some((100.0, 100.5)));
        assert_eq!(run.look(101.0, 1.0, Some(true)), None);
        assert_eq!(run.look(101.5, 1.5, Some(false)), Some((101.5, 101.5)));
        assert_eq!(run.look(102.0, 2.0, None), None);
        assert_eq!(run.look(102.5, 2.5, Some(false)), Some((102.5, 102.5)));
        // Suspend on a system whose monotonic clock goes on through it, then on one where it stops.
        assert_eq!(run.look(702.5, 602.5, Some(false)), Some((702.5, 702.5)));
        assert_eq!(run.look(1303.0, 603.0, Some(false)), Some((1303.0, 1303.0)));
        // The wall clock set back an hour, and ahead a minute.
        assert_eq!(run.look(-2297.0, 603.5, Some(false)), Some((-2297.0, -2297.0)));
        assert_eq!(run.look(-2236.5, 604.0, Some(false)), Some((-2236.5, -2236.5)));
        assert_eq!(run.look(-2236.0, 604.5, Some(false)), Some((-2236.5, -2236.0)));
    }

    #[test]
    fn reports_an_input_once_and_the_next_one_when_it_comes() {
        let mut w = InputWatch::default();
        assert_eq!(w.observe_at(100.0, 100.0, 0.4), Some(99.6));
        assert_eq!(w.observe_at(101.0, 101.0, 1.4), None);
        assert_eq!(w.observe_at(102.0005, 102.0005, 2.4), None);
        assert_eq!(w.observe_at(103.0, 103.0, 3.4), None);
        assert_eq!(w.observe_at(104.0, 104.0, 0.2), Some(103.8));
        assert_eq!(w.observe_at(105.0, 105.0, 0.9), Some(104.1));
        assert_eq!(w.observe_at(106.0, 106.0, 1.9), None);
    }

    #[test]
    fn a_wall_clock_step_neither_repeats_nor_drops_an_input() {
        let mut w = InputWatch::default();
        assert_eq!(w.observe_at(5.0, 10_000.0, 0.5), Some(9_999.5));
        // The clock steps half a minute ahead between two readings 0.2 s apart: still the same input.
        assert_eq!(w.observe_at(5.2, 10_030.2, 0.7), None);
        // And an hour back: a new input is new, though its time of day is before the last one's.
        assert_eq!(w.observe_at(7.0, 6_432.0, 0.5), Some(6_431.5));
    }

    // Seconds that had a keystroke but no reported input, typing 4 to 6 keys a second for ten minutes while the readings
    // come `every` seconds apart.
    fn seconds_missed(every: f64) -> usize {
        let mut seed = 7u64;
        let mut rand = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut keys = vec![1000.0];
        while *keys.last().unwrap() < 1600.0 {
            let gap = 0.2 + rand() * 0.17;
            keys.push(keys.last().unwrap() + gap);
        }
        let mut watch = InputWatch::default();
        let mut seen = std::collections::HashSet::new();
        let mut at = 1000.0 + rand();
        while at < 1600.0 {
            if let Some(last) = keys.iter().rev().find(|&&k| k <= at) {
                if let Some(t) = watch.observe_at(at, at, at - last) {
                    seen.insert(t.floor() as i64);
                }
            }
            at += every;
        }
        let typed: std::collections::HashSet<i64> = keys.iter().filter(|&&k| k < at).map(|k| k.floor() as i64).collect();
        typed.difference(&seen).count()
    }

    #[test]
    fn every_second_with_input_is_seen_even_when_readings_drift() {
        let slow = seconds_missed(1.02);
        let fast = InputWatch::poll_every(false).as_secs_f64();
        println!("seconds missed in ten minutes of typing: {slow} reading every 1.02 s, {} every {:.3} s", seconds_missed(fast * 1.02), fast * 1.02);
        assert!(slow > 20, "readings a second apart miss seconds, which is the bug this guards");
        assert_eq!(seconds_missed(fast * 1.02), 0);
        assert_eq!(seconds_missed(fast * 1.5), 0);
        assert_eq!(InputWatch::poll_every(true), Duration::from_secs(1));
    }

    #[test]
    fn an_input_found_on_the_first_reading_is_reported_with_its_own_time() {
        assert_eq!(InputWatch::default().observe_at(100.0, 100.0, 30.0), Some(70.0));
    }
}

/// This is transient and only called by the opt-in focus observer.
pub fn editor_document_title(fg: &Foreground) -> Option<std::borrow::Cow<'_, str>> {
    #[cfg(target_os = "macos")]
    return document_title(fg.pid, fg.window).map(std::borrow::Cow::Owned);
    #[cfg(not(target_os = "macos"))]
    return (!fg.title.is_empty()).then(|| std::borrow::Cow::Borrowed(fg.title.as_str()));
}
