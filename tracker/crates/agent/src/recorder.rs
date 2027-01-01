use std::collections::VecDeque;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyhow::Result;
use chrono::{Local, NaiveDate};
#[cfg(test)]
use parallax_core::credit::{total_credit_secs, Rule};
use parallax_core::event::{input_bits, load_events, log_files, Category, Event, Kind, Place, INPUT_WINDOW_SECS};
use parallax_core::event::{Remote, Vm};
use parallax_core::day;
use parallax_core::summary;

use crate::environment;
use crate::exclusions::Excluded;
use crate::diag::diag;
use crate::log::Log;
use crate::platform::Backends;
use crate::programs;
use crate::screen::Front;
use crate::status::{self, Shared};
use crate::tracking::Tracking;
use crate::window_kind;
use crate::{now, Msg};

const PRESENT_EVERY: Duration = Duration::from_secs(60);
const STATUS_EVERY: Duration = Duration::from_secs(10);
const EXCLUDED_IDS_EVERY: Duration = Duration::from_secs(300);
// Reuse the existing signed Pause/Resume event protocol so the server also breaks the active span.
const INDEFINITE: f64 = 253_402_300_799.0; // UTC 9999-12-31; never used as a timer.
// How far back timed pauses are remembered after a restart: agent logs, queued heartbeats and commits can turn up days late.
const PAUSE_LOG_DAYS: usize = 14;
// How much is kept in memory while the log can't be written. Events are a few hundred bytes, so this is days of
// ordinary work.
const MAX_HELD_BYTES: usize = 4 * 1024 * 1024;
const RETRY_EVERY: Duration = Duration::from_secs(5);
// A session can be taken over remotely while the tracker runs.
const LOOK_EVERY: Duration = Duration::from_secs(60);
// The recorder looks every ten seconds. A longer gap is the computer asleep, so it is left out.
const MAX_GAP_SECS: f64 = 30.0;

pub struct Recorder {
    excluded: Option<Arc<Excluded>>,
    log: Log,
    write_failed: bool,
    held: Held,
    // Why the log can't be written, while it can't.
    save_failure: Option<String>,
    next_retry: Instant,
    // Set while taking events from agent logs: those are read again if not written, so they are not held here.
    reading_logs: bool,
    opened_at: f64,
    status: Shared,
    tracking: Arc<Tracking>,
    hooks: bool,
    active: bool,
    next_present: Option<Instant>,
    // Set while the presence backend reports `Input`; without it a present carries no input bits.
    tracks_input: bool,
    inputs: Vec<f64>,
    // The newest input, which outlives `inputs`, and the idle stretch a `back` may still be written for.
    last_input: Option<f64>,
    away: Option<Away>,
    // The input that ended the last idle stretch, until a present carries it.
    returned: Option<f64>,
    // What is in front in an editor and on a docs page.
    screen: [Front; 2],
    // The `window_kind` setting, what the window in front was last said to be for, what the log now says it is, and
    // whether the computer is idle.
    window_kinds: Option<Arc<window_kind::Setting>>,
    window: Option<Category>,
    window_noted: Option<Category>,
    idled: bool,
    // The kept list of programs in front, the one in front now, when it was last counted up to and whether the setting
    // was on then.
    programs: Option<Arc<programs::Kept>>,
    front: Option<programs::Front>,
    counted: Option<(f64, bool)>,
    paused_until: Option<f64>,
    pauses: Pauses,
    // The newest focus seen while paused, written when tracking resumes so credit starts from the
    // window that is actually in front.
    held_focus: Option<Event>,
    today: Today,
    next_status: Instant,
    // The last virtual machine and remote session state written, and when to look again. Unset until `run` starts.
    environment: Option<(Vm, Remote)>,
    next_environment: Option<Instant>,
    /// When the tracker has been running (`parallax_core::health`).
    alive: parallax_core::health::Alive,
    /// The excluded list, when it was looked through, and the project names found in it.
    excluded_ids: Option<(Arc<parallax_core::exclude::Exclusions>, Instant, std::collections::HashSet<String>)>,
    /// What the status line file says.
    status_line: Option<summary::StatusLine>,
}

/// From the input before an idle stretch to the one that ended it.
struct Away {
    since: f64,
    until: Option<f64>,
}

/// Events the log would not take (a full disk, say), oldest first, until it does.
#[derive(Default)]
struct Held {
    events: VecDeque<(Event, usize)>,
    bytes: usize,
    // Once full, no more is kept. The newest window in front is still remembered, so that what follows the gap is
    // counted from the right one.
    focus: Option<Event>,
    lost: u64,
}

impl Held {
    fn is_empty(&self) -> bool {
        self.events.is_empty() && self.focus.is_none()
    }

    fn push(&mut self, e: Event, max_bytes: usize) {
        let size = serde_json::to_string(&e).map_or(0, |s| s.len());
        // Pause and Resume are small and rare, and without them time the person left out would count.
        let boundary = matches!(e.kind, Kind::Pause { .. } | Kind::Resume {});
        if !boundary && self.bytes + size > max_bytes {
            self.lost += 1;
            if matches!(e.kind, Kind::Focus { .. }) {
                self.focus = Some(e);
            }
            return;
        }
        if let Some(focus) = self.focus.take() {
            self.events.push_back((focus, 0));
        }
        self.bytes += size;
        self.events.push_back((e, size));
    }

    fn front(&mut self) -> Option<Event> {
        if self.events.is_empty() {
            self.events.extend(self.focus.take().map(|f| (f, 0)));
        }
        self.events.front().map(|(e, _)| e.clone())
    }

    fn pop(&mut self) {
        if let Some((_, size)) = self.events.pop_front() {
            self.bytes -= size;
        }
    }
}

/// What stopped the log being written, in words for the tray and `parallax status`.
fn save_reason(err: &anyhow::Error) -> String {
    match err.downcast_ref::<std::io::Error>().map(std::io::Error::kind) {
        Some(ErrorKind::StorageFull) => "disk full".into(),
        Some(ErrorKind::QuotaExceeded) => "disk quota reached".into(),
        _ => err.to_string(),
    }
}

struct Today {
    date: NaiveDate,
    // The day's events and what came before it that still bears on it (`parallax_core::day`).
    events: Vec<Event>,
}

impl Today {
    fn load(dir: &Path, date: NaiveDate) -> Today {
        Today { date, events: day::load(dir, date).unwrap_or_default() }
    }

    fn roll(&mut self, date: NaiveDate) {
        if date != self.date {
            self.date = date;
            self.events = day::around(std::mem::take(&mut self.events), date);
        }
    }

    fn push(&mut self, e: Event) {
        self.roll(Local::now().date_naive());
        self.events.push(e);
    }

    fn figures(&self) -> summary::Day {
        summary::Day::count(&self.events, self.date)
    }
}

/// Avoid storing even a filename fingerprint unless it can be tied to one known agent edit.
fn corroborated_document(events: &[Event], candidate: &Event) -> bool {
    let (Some(project), Kind::EditorDocument { key: Some(key) }) = (candidate.project.as_deref(), &candidate.kind) else {
        return false;
    };
    let mut matching_path: Option<&str> = None;
    for event in events.iter().rev() {
        if event.project.as_deref() != Some(project) || event.ts > candidate.ts || candidate.ts - event.ts > 600.0 {
            continue;
        }
        let Kind::AgentEdit { path, .. } = &event.kind else { continue };
        let Some(name) = path.rsplit(['/', '\\']).next() else { continue };
        if !parallax_core::credit::markdown_document_key(project, name).is_some_and(|matched| matched == *key) {
            continue;
        }
        if matching_path.is_some_and(|known| known != path) { return false; }
        matching_path = Some(path);
    }
    matching_path.is_some()
}

/// A pause that was still on when parallaxd last stopped. It holds across a restart: the server leaves out everything
/// until it ends, so recording again would only send what the person asked not to.
fn pending_pause(dir: &Path) -> Option<f64> {
    let files = log_files(dir);
    let mut until = None;
    for path in &files[files.len().saturating_sub(2)..] {
        for e in load_events(path).unwrap_or_default() {
            match e.kind {
                Kind::Pause { until: u } => until = Some(u),
                Kind::Resume {} => until = None,
                _ => {}
            }
        }
    }
    until.filter(|u| *u > now())
}

/// The timed pauses, so activity from inside one is left out however late it arrives. Off keeps its own, in `Tracking`.
#[derive(Default)]
struct Pauses(Vec<(f64, f64)>);

impl Pauses {
    fn load(dir: &Path) -> Pauses {
        let files = log_files(dir);
        let mut pauses = Pauses::default();
        for path in &files[files.len().saturating_sub(PAUSE_LOG_DAYS)..] {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            for line in text.lines().filter(|l| l.contains("\"pause\"") || l.contains("\"resume\"")) {
                match serde_json::from_str::<Event>(line) {
                    Ok(Event { ts, kind: Kind::Pause { until }, .. }) if until != INDEFINITE => pauses.begin(ts, until),
                    Ok(Event { ts, kind: Kind::Pause { .. } | Kind::Resume {}, .. }) => pauses.end(ts),
                    _ => {}
                }
            }
        }
        pauses
    }

    fn begin(&mut self, at: f64, until: f64) {
        match self.0.last_mut() {
            Some(last) if last.1 > at => last.1 = until,
            _ => self.0.push((at, until)),
        }
    }

    fn end(&mut self, at: f64) {
        if let Some(last) = self.0.last_mut() {
            last.1 = last.1.min(at);
        }
    }

    fn contain(&self, at: f64) -> bool {
        self.0.iter().any(|&(start, end)| at >= start && at < end)
    }

    /// Whether a pause fell anywhere in [from, to], so something that took that long was partly inside one.
    fn overlap(&self, from: f64, to: f64) -> bool {
        self.0.iter().any(|&(start, end)| from < end && to >= start)
    }
}

/// When the activity an event reports happened. Heartbeats and commits are stamped when parallaxd got them.
fn happened_at(e: &Event) -> f64 {
    match &e.kind {
        Kind::Heartbeat { at, .. } | Kind::AiHeartbeat { at, .. } => *at,
        Kind::Commit { committed: Some(at), .. } => *at as f64,
        Kind::DiffReview { seconds, .. } | Kind::ToolRun { seconds, .. } => e.ts - f64::from(*seconds),
        _ => e.ts,
    }
}

fn describe(e: &Event) -> String {
    let mut s = e.kind.name().to_string();
    match &e.kind {
        Kind::Focus { class, .. } => s.push_str(&format!(" class={}", class.as_str())),
        Kind::FileSave { count, .. } => s.push_str(&format!(" count={count}")),
        Kind::Backends { focus, idle } => s.push_str(&format!(" focus={focus} idle={idle}")),
        Kind::Commit { files, added, removed, .. } | Kind::Diff { files, added, removed, .. } => {
            s.push_str(&format!(" files={files} added={added} removed={removed}"))
        }
        Kind::AgentEdit { added, removed, .. } => s.push_str(&format!(" added={added} removed={removed}")),
        Kind::ProjectAlias { from } => s.push_str(&format!(" from={from}")),
        Kind::DiffReview { seconds, lines } => s.push_str(&format!(" seconds={seconds} lines={lines}")),
        Kind::ScreenText { place, blocks } => {
            let words: u32 = blocks.iter().map(|b| b.words).sum();
            s.push_str(&format!(" place={place:?} blocks={} words={words}", blocks.len()))
        }
        Kind::Back { since } => s.push_str(&format!(" idle={:.0}s", e.ts - since)),
        Kind::ToolRun { tool, exit, seconds, .. } => s.push_str(&format!(" tool={tool:?} exit={exit:?} seconds={seconds}")),
        _ => {}
    }
    if let Some(p) = &e.project {
        s.push_str(&format!(" project={p}"));
    }
    if let Some(h) = &e.harness {
        s.push_str(&format!(" harness={h}"));
    }
    s
}

impl Recorder {
    pub fn open(dir: &Path, status: Shared, hooks: bool, tracking: Arc<Tracking>) -> Result<Recorder> {
        let log = Log::open(&dir.to_path_buf())?;
        let paused_until = pending_pause(dir).filter(|u| *u != INDEFINITE);
        Ok(Recorder {
            excluded: None,
            alive: parallax_core::health::Alive::load(dir),
            excluded_ids: None,
            status_line: None,
            tracking,
            log,
            write_failed: false,
            held: Held::default(),
            save_failure: None,
            next_retry: Instant::now(),
            reading_logs: false,
            opened_at: now(),
            status,
            hooks,
            active: false,
            next_present: None,
            tracks_input: false,
            inputs: Vec::new(),
            last_input: None,
            away: None,
            returned: None,
            screen: Default::default(),
            window_kinds: None,
            window: None,
            window_noted: None,
            idled: false,
            programs: None,
            front: None,
            counted: None,
            paused_until,
            pauses: Pauses::load(dir),
            held_focus: None,
            today: Today::load(dir, Local::now().date_naive()),
            next_status: Instant::now(),
            environment: None,
            next_environment: None,
        })
    }

    /// Records no activity until the excluded folders have been read.
    pub fn hold_for(mut self, excluded: Arc<Excluded>) -> Recorder {
        self.excluded = Some(excluded);
        self
    }

    /// Writes `window_kind` while the setting is on.
    pub fn note_windows(mut self, setting: Arc<window_kind::Setting>) -> Recorder {
        status::set(&self.status, |s| s.window_kinds = setting.on());
        self.window_kinds = Some(setting);
        self
    }

    /// Keeps which program is in front while that setting is on.
    pub fn keep_programs(mut self, kept: Arc<programs::Kept>) -> Recorder {
        status::set(&self.status, |s| s.programs = kept.setting.on());
        self.programs = Some(kept);
        self
    }

    /// Adds the time since the last look to the program in front. Called before anything changes, so the time is what
    /// was so up to now.
    fn count_program(&mut self) {
        let Some(kept) = self.programs.clone() else { return };
        let (at, on) = (now(), kept.setting.on());
        let last = self.counted.replace((at, on));
        if let (Some((from, true)), Some(front)) = (last, &self.front) {
            let seconds = at - from;
            if on && self.active && !self.paused() && !self.blind() && seconds > 0.0 && seconds <= MAX_GAP_SECS {
                kept.add(front, from, seconds);
            }
        }
        kept.save(false);
    }

    /// Writes what the window in front is for, when the log doesn't already say so. Nothing while paused, off or idle: a
    /// pause and idle have ended it already.
    fn note_window(&mut self) {
        if self.paused() || self.idled {
            return;
        }
        let category = self.window.filter(|_| self.window_kinds.as_ref().is_some_and(|s| s.on()));
        if category != self.window_noted {
            self.write(Event::new(now(), None, Kind::WindowKind { category }));
        }
    }

    fn set_window_kinds(&mut self, enabled: bool) -> bool {
        let Some(setting) = self.window_kinds.clone() else { return false };
        if let Err(e) = setting.set(enabled) {
            diag!("parallaxd: could not change the window kinds setting: {e}");
            return false;
        }
        status::set(&self.status, |s| s.window_kinds = enabled);
        // Ends a known category when turned off.
        self.note_window();
        true
    }

    fn write(&mut self, e: Event) {
        // All recorder output passes here. While Off, only a control boundary may be written.
        if !self.tracking.active() && !matches!(&e.kind, Kind::Pause { until } if *until == INDEFINITE) {
            return;
        }
        // While the excluded folders are unknown, only what says nothing about what was being done.
        if self.blind() && !matches!(&e.kind, Kind::Start { .. } | Kind::Backends { .. } | Kind::Environment { .. } | Kind::Pause { .. } | Kind::Resume {}) {
            return;
        }
        match e.kind {
            Kind::WindowKind { category } => self.window_noted = category,
            Kind::Focus { .. } | Kind::Idle {} | Kind::Pause { .. } => self.window_noted = None,
            _ => {}
        }
        // Oldest first, so the log and its hash chain stay in the order things happened.
        if self.flush() {
            match self.log.append(e.clone()) {
                Ok(written) => return self.written(written),
                Err(err) => self.save_failed(&err),
            }
        }
        self.write_failed = true;
        if !self.reading_logs {
            self.held.push(e, MAX_HELD_BYTES);
            self.report_saving();
        }
    }

    /// Writes what is held. True once none is left.
    fn flush(&mut self) -> bool {
        while let Some(e) = self.held.front() {
            match self.log.append(e) {
                Ok(written) => {
                    self.held.pop();
                    self.written(written);
                }
                Err(err) => {
                    self.save_failed(&err);
                    return false;
                }
            }
        }
        true
    }

    fn written(&mut self, e: Event) {
        diag!("parallaxd: {}", describe(&e));
        self.today.push(e);
        if self.save_failure.is_some() && self.held.is_empty() {
            match std::mem::take(&mut self.held.lost) {
                0 => diag!("parallaxd: saving again"),
                n => diag!("parallaxd: saving again, {n} events did not fit in memory and are lost"),
            }
            self.save_failure = None;
            self.report_saving();
        }
    }

    fn save_failed(&mut self, err: &anyhow::Error) {
        let reason = save_reason(err);
        if self.save_failure.is_none() {
            diag!("parallaxd: can't save, {reason}. Events are held in memory and tried again");
        }
        self.save_failure = Some(reason);
        self.next_retry = Instant::now() + RETRY_EVERY;
        self.report_saving();
    }

    fn report_saving(&self) {
        let error = self.save_failure.as_ref().map(|reason| match self.held.lost {
            0 => reason.clone(),
            _ => format!("{reason}; memory is full, newer activity is being lost"),
        });
        status::set(&self.status, |s| s.save_error = error);
    }

    fn publish(&mut self) {
        // With nothing recorded since midnight, the last day's total would still show.
        self.today.roll(Local::now().date_naive());
        self.alive.beat(self.log.dir(), now());
        let today = self.today.figures();
        let secs = today.secs;
        let public = self.public_projects(&today);
        self.write_status_line(&today, &public);
        let paused_until = self.paused_until;
        let blind = self.blind().then(|| "exclusions.json can't be read".to_string());
        let site_rules: Vec<status::SiteRule> = self.window_kinds.as_ref().filter(|s| s.on()).map_or_else(Vec::new, |s| {
            let rules = s.rules();
            let sites = rules.iter().filter(|r| r.kind == parallax_core::window_rules::Match::Site);
            sites.map(|r| status::SiteRule { site: r.name.clone(), label: r.label }).collect()
        });
        status::set(&self.status, |s| {
            s.exclusions_error = blind;
            s.today_secs = secs;
            s.today = today;
            s.today_public = public;
            s.window_site_rules = site_rules;
            s.paused_until = paused_until;
            s.tracking_off = !self.tracking.active();
        });
        self.next_status = Instant::now() + STATUS_EVERY;
    }

    /// Keeps the file `parallax statusline` prints from. It names no excluded or hidden project.
    fn write_status_line(&mut self, today: &summary::Day, public: &[(String, f64)]) {
        let project = today.last.clone().filter(|last| public.iter().any(|(p, _)| p == last));
        let line = summary::StatusLine {
            written_at: now(),
            date: today.date.to_string(),
            today_secs: today.secs,
            project_secs: project.as_ref().and_then(|p| today.projects.get(&Some(p.clone()))).copied().unwrap_or(0.0),
            project,
            paused_until: self.paused_until,
            tracking_off: !self.tracking.active(),
        };
        let same = |old: &summary::StatusLine| summary::StatusLine { written_at: line.written_at, ..old.clone() } == line;
        // Written again while nothing changes, so the command can tell a stopped tracker by an old file.
        if self.status_line.as_ref().is_some_and(|old| same(old) && line.written_at - old.written_at < summary::STATUSLINE_FRESH_SECS / 3.0) {
            return;
        }
        let path = self.log.dir().join(summary::STATUSLINE_FILE);
        let bytes = serde_json::to_vec(&line).unwrap_or_default();
        match parallax_core::account::atomic_write_private(&path, &bytes) {
            Ok(()) => self.status_line = Some(line),
            Err(e) => diag!("parallaxd: could not write {}: {e}", path.display()),
        }
    }

    /// The day's projects that may be named where someone else could see. None while the excluded folders are unknown.
    fn public_projects(&mut self, today: &summary::Day) -> Vec<(String, f64)> {
        if self.blind() {
            return Vec::new();
        }
        let list = self.excluded.as_ref().map(|excluded| excluded.current()).unwrap_or_default();
        // Looking through the excluded folders is not done at every publish.
        let stale = !self.excluded_ids.as_ref().is_some_and(|(of, at, _)| Arc::ptr_eq(of, &list) && at.elapsed() < EXCLUDED_IDS_EVERY);
        if stale {
            let ids = list.project_ids(self.log.dir());
            self.excluded_ids = Some((list, Instant::now(), ids));
        }
        let excluded = self.excluded_ids.as_ref().map(|(_, _, ids)| ids);
        let private = summary::private_projects(self.log.dir(), excluded.unwrap_or(&Default::default()));
        let mut ranked = summary::ranked([today]);
        ranked.retain(|(project, _)| !private.contains(project));
        ranked
    }

    fn blind(&self) -> bool {
        self.excluded.as_ref().is_some_and(|excluded| !excluded.known())
    }

    fn paused(&self) -> bool {
        !self.tracking.active() || self.paused_until.is_some()
    }

    /// Whether this happened while tracking was Off or paused, whenever it arrives.
    fn left_out(&self, at: f64) -> bool {
        !self.tracking.allows(at) || self.pauses.contain(at)
    }

    fn set_backends(&mut self, b: &Backends) {
        status::set(&self.status, |s| {
            s.focus = b.focus;
            s.idle = b.idle;
        });
        if self.tracking.active() {
            self.write(Event::new(now(), None, Kind::Backends { focus: b.focus.into(), idle: b.idle.into() }));
        }
    }

    /// Writes what `look` found, if it is new.
    fn note_environment(&mut self, (vm, remote): (Vm, Remote)) {
        // Held back while paused, and written at the first look after.
        if self.tracking.active() && !self.paused() && self.environment != Some((vm, remote)) {
            self.environment = Some((vm, remote));
            self.write(Event::new(now(), None, Kind::Environment { vm, remote }));
        }
    }

    fn start_presence(&mut self) {
        // The first present after idle is timed to reach back to the input that ended it, which a full period from now
        // would leave out. Never earlier than that input, so it claims nothing of the idle stretch.
        let wait = self.returned.map(|t| t.floor() + INPUT_WINDOW_SECS - now()).filter(|s| *s > 0.0 && *s < INPUT_WINDOW_SECS);
        let wait = wait.map_or(PRESENT_EVERY, Duration::from_secs_f64);
        self.next_present = (self.active && !self.paused()).then(|| Instant::now() + wait);
    }

    fn forget_idle(&mut self) {
        (self.last_input, self.away, self.returned) = (None, None, None);
    }

    /// Text in front is written as gone before a pause, so the same text is written again when it is next reported.
    fn leave_screen(&mut self, at: f64) {
        for (i, place) in [Place::Editor, Place::Docs].into_iter().enumerate() {
            if self.screen[i].leave() {
                self.write(Event::new(at, None, Kind::ScreenText { place, blocks: Vec::new() }));
            }
        }
    }

    fn screen_text(&mut self, mut e: Event) {
        let Kind::ScreenText { place, blocks } = &mut e.kind else { return };
        let i = match place {
            Place::Editor => 0,
            Place::Docs => 1,
            Place::Unknown => return,
        };
        let Some(write) = self.screen[i].report(std::mem::take(blocks), Instant::now()) else { return };
        if write.is_empty() {
            e.project = None;
        }
        *blocks = write;
        self.write(e);
    }

    /// Writes `back` once a look made after the return has seen nothing but an unlocked, awake computer since before the
    /// idle stretch began. A look that hasn't, or a pause in it, drops it.
    fn awake(&mut self, from: f64, to: f64) {
        let Some(&Away { since, until: Some(until) }) = self.away.as_ref() else { return };
        if to < until {
            return;
        }
        self.away = None;
        if from <= since && !self.paused() && !self.left_out(since) && !self.pauses.overlap(since, until) {
            let round = |t: f64| (t * 1000.0).round() / 1000.0;
            self.write(Event::new(round(until), None, Kind::Back { since: round(since) }));
        }
    }

    fn pause(&mut self, until: f64) {
        let at = now();
        if until <= at || !self.tracking.active() {
            return;
        }
        self.flush_pending_input(at);
        self.leave_screen(at);
        self.forget_idle();
        self.paused_until = Some(until);
        self.pauses.begin(at, until);
        self.next_present = None;
        self.write(Event::new(at, None, Kind::Pause { until }));
        self.publish();
    }

    fn resume(&mut self, explicit: bool) {
        if !self.tracking.active() {
            return;
        }
        if self.paused_until.is_none() {
            // A timed pause set on another computer also stops counting here, and this is what lifts it. Nothing was
            // paused here, so nothing else changes.
            if explicit {
                self.write(Event::new(now(), None, Kind::Resume {}));
            }
            return;
        }
        self.paused_until = None;
        self.forget_idle();
        if explicit {
            let at = now();
            self.pauses.end(at);
            self.write(Event::new(at, None, Kind::Resume {}));
        }
        if let Some(mut f) = self.held_focus.take() {
            f.ts = now();
            self.write(f);
        }
        self.note_window();
        self.start_presence();
        self.publish();
    }

    fn set_tracking(&mut self, enabled: bool) -> bool {
        let at = now();
        let was_active = self.tracking.active();
        if was_active && !enabled {
            self.flush_pending_input(at);
            self.leave_screen(at);
        }
        match self.tracking.set(enabled, at) {
            Ok(false) => {
                status::set(&self.status, |s| s.tracking_error = false);
                return true;
            }
            Err(e) => {
                diag!("parallaxd: could not change tracking: {e}");
                status::set(&self.status, |s| s.tracking_error = true);
                return false;
            }
            Ok(true) => status::set(&self.status, |s| s.tracking_error = false),
        }
        debug_assert_ne!(enabled, was_active);
        self.inputs.clear();
        self.forget_idle();
        self.held_focus = None;
        self.window = None;
        self.front = None;
        self.paused_until = None;
        self.pauses.end(at);
        self.log.forget_focus();
        if enabled {
            self.write(Event::new(at, None, Kind::Resume {}));
        } else {
            self.write(Event::new(at, None, Kind::Pause { until: INDEFINITE }));
        }
        self.start_presence();
        self.publish();
        true
    }

    fn handle(&mut self, msg: Msg) -> bool {
        self.count_program();
        match msg {
            Msg::Event(_) | Msg::Hook(_) | Msg::Input(_) | Msg::Window(_) if self.blind() => {}
            // Left with the reader, which hands them over again.
            Msg::Logs(_, done) if self.blind() => {
                let _ = done.send((0, true));
            }
            Msg::Event(e) | Msg::Hook(e) if !self.tracking.allows(e.ts) || !self.tracking.allows(happened_at(&e)) => {}
            Msg::Event(e) | Msg::Hook(e) if self.paused() => {
                if matches!(e.kind, Kind::Focus { .. }) {
                    self.window = None;
                    self.held_focus = Some(e);
                }
            }
            Msg::Event(e) | Msg::Hook(e) if self.pauses.contain(e.ts) || self.pauses.contain(happened_at(&e)) => {}
            Msg::Event(e) if matches!(e.kind, Kind::DiffReview { .. } | Kind::ToolRun { .. }) && self.pauses.overlap(happened_at(&e), e.ts) => {}
            Msg::Event(e) if matches!(e.kind, Kind::ScreenText { .. }) => self.screen_text(e),
            Msg::Event(mut e) => {
                if matches!(&e.kind, Kind::EditorDocument { key: Some(_) }) && !corroborated_document(&self.today.events, &e) {
                    e.project = None;
                    e.kind = Kind::EditorDocument { key: None };
                }
                // Another window: what it is for comes next.
                if matches!(e.kind, Kind::Focus { .. }) {
                    self.window = None;
                }
                self.write(e);
            }
            Msg::Hook(e) => {
                if self.hooks {
                    self.write(e)
                }
            }
            Msg::Logs(events, done) => {
                let mut taken = 0;
                self.reading_logs = true;
                for e in events {
                    self.write_failed = false;
                    self.handle(Msg::Event(e));
                    if self.write_failed {
                        break;
                    }
                    taken += 1;
                }
                self.reading_logs = false;
                let _ = done.send((taken, self.log.sync().is_ok()));
            }
            Msg::PresenceReady => {
                diag!("parallaxd: presence detection active");
                self.active = true;
                self.tracks_input = false;
                self.forget_idle();
                self.start_presence();
                self.idled = false;
                self.note_window();
            }
            Msg::InputReady => self.tracks_input = true,
            Msg::Input(t) => {
                if self.tracks_input && !self.paused() && !self.left_out(t) {
                    self.inputs.retain(|&s| s >= t - INPUT_WINDOW_SECS);
                    self.inputs.push(t);
                    self.last_input = Some(self.last_input.map_or(t, |last| last.max(t)));
                    if let Some(away) = self.away.as_mut().filter(|a| a.until.is_none() && t > a.since) {
                        away.until = Some(t);
                        self.returned = Some(t);
                        self.start_presence();
                    }
                }
            }
            Msg::PresenceLost => {
                self.flush_pending_input(now());
                self.active = false;
                self.tracks_input = false;
                self.next_present = None;
                self.forget_idle();
                self.idled = false;
            }
            Msg::Resumed => {
                self.active = true;
                self.start_presence();
                // Idle ended it, and the same window in front sends no new focus.
                self.idled = false;
                self.note_window();
            }
            Msg::Idled => {
                self.next_present = None;
                if self.active {
                    self.active = false;
                    let at = now();
                    self.flush_pending_input(at);
                    (self.away, self.returned) = (None, None);
                    self.idled = true;
                    if !self.paused() {
                        self.write(Event::new(at, None, Kind::Idle {}));
                        self.away = self.last_input.filter(|_| self.tracks_input).map(|since| Away { since, until: None });
                    }
                }
            }
            Msg::Awake { from, to } => self.awake(from, to),
            Msg::Window(category) => {
                self.window = category;
                self.note_window();
            }
            Msg::Program(front) => self.front = front,
            Msg::SetWindowKinds(enabled, reply) => {
                let _ = reply.send(self.set_window_kinds(enabled));
            }
            Msg::Pause(until) => self.pause(until),
            Msg::Resume => self.resume(true),
            Msg::SetTracking(enabled, reply) => {
                let ok = self.set_tracking(enabled);
                if let Some(reply) = reply {
                    let _ = reply.send(ok);
                }
            }
            Msg::Quit => {
                self.flush_pending_input(now());
                if let Some(kept) = &self.programs {
                    kept.save(true);
                }
                if !self.flush() {
                    diag!("parallaxd: quitting with {} events that could not be saved", self.held.events.len());
                }
                return false;
            }
            Msg::Backends(b) => self.set_backends(&b),
        }
        true
    }

    fn write_present(&mut self, ts: f64) {
        let ts = ts.floor(); // Stable absolute-second buckets across periodic and final samples.
        let input = self.tracks_input.then(|| input_bits(ts, &self.inputs));
        self.write(Event::new(ts, None, Kind::Present { input }));
    }

    fn flush_pending_input(&mut self, at: f64) {
        if !self.paused() && self.tracks_input {
            // Idle notification can arrive after a minute of silence. Anchor the final
            // bitmap to the actual last input instead of filling or losing the idle gap.
            let completed = at.floor();
            if let Some(last) = self.inputs.iter().copied().filter(|t| t.is_finite() && *t < completed)
                .max_by(f64::total_cmp) {
                self.write_present(last.floor() + 1.0);
            }
        }
        self.inputs.clear();
    }

    fn tick(&mut self) {
        self.count_program();
        if self.paused_until.is_some_and(|u| now() >= u) {
            self.resume(false);
        }
        if let Some(t) = self.next_present {
            if Instant::now() >= t {
                let due = self.returned.take().map(|input| input.floor() + INPUT_WINDOW_SECS).filter(|due| now() - due < 5.0);
                let ts = due.map_or_else(now, |due| due.min(now().ceil()));
                self.write_present(ts);
                self.next_present = Some((t + PRESENT_EVERY).max(Instant::now()));
            }
        }
        if !self.held.is_empty() && Instant::now() >= self.next_retry && self.flush() {
            self.publish();
        }
        if self.next_environment.is_some_and(|t| Instant::now() >= t) {
            self.note_environment(environment::look());
            self.next_environment = Some(Instant::now() + LOOK_EVERY);
        }
        if Instant::now() >= self.next_status {
            self.publish();
        }
    }

    fn next_wake(&self) -> Duration {
        let mut wake = self.next_status;
        if let Some(t) = self.next_present {
            wake = wake.min(t);
        }
        if !self.held.is_empty() {
            wake = wake.min(self.next_retry);
        }
        let mut d = wake.saturating_duration_since(Instant::now());
        if let Some(u) = self.paused_until {
            d = d.min(Duration::from_secs_f64((u - now()).max(0.0)));
        }
        d
    }

    pub fn run(mut self, backends: Backends, rx: Receiver<Msg>) -> Result<()> {
        if self.tracking.active() {
            if pending_pause(self.log.dir()) == Some(INDEFINITE) {
                // Recovery if On reached disk before its boundary reached the log.
                let at = self.tracking.last_enabled_at().unwrap_or_else(now);
                self.write(Event::new(at, None, Kind::Resume {}));
            }
            self.write(Event::new(
                self.opened_at,
                None,
                Kind::Start { version: env!("CARGO_PKG_VERSION").into(), os: std::env::consts::OS.into() },
            ));
        } else if let Some(at) = self.tracking.off_since() {
            if pending_pause(self.log.dir()) != Some(INDEFINITE) {
                // Recovery if the preference reached disk immediately before a crash.
                self.write(Event::new(at, None, Kind::Pause { until: INDEFINITE }));
            }
        }
        self.set_backends(&backends);
        self.note_environment(environment::look());
        self.next_environment = Some(Instant::now() + LOOK_EVERY);
        loop {
            match rx.recv_timeout(self.next_wake()) {
                Ok(msg) => {
                    if !self.handle(msg) {
                        return Ok(());
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            self.tick();
        }
    }
}

#[cfg(test)]
mod tests {
    use parallax_core::event::{FileChange, Via};

    use super::*;

    #[test]
    fn the_status_line_file_follows_the_day_and_names_no_private_project() {
        let (mut rec, dir) = recorder("statusline");
        let at = parallax_core::day::bounds(Local::now().date_naive()).0;
        let focus = Kind::Focus { class: parallax_core::event::Class::Editor, app: None };
        for (t, kind) in [(1.0, focus), (31.0, Kind::Present { input: Some("fffffffffffffff".into()) }), (91.0, Kind::Present { input: Some("fffffffffffffff".into()) })] {
            rec.today.events.push(Event::new(at + t, Some("ada/game".into()), kind));
        }
        let read = || -> summary::StatusLine {
            serde_json::from_slice(&std::fs::read(dir.0.join(summary::STATUSLINE_FILE)).unwrap()).unwrap()
        };
        rec.publish();
        let line = read();
        assert!(line.today_secs > 0.0, "{line:?}");
        assert_eq!(line.project.as_deref(), Some("ada/game"));
        std::fs::write(dir.0.join(summary::HIDDEN_FILE), r#"["ada/game"]"#).unwrap();
        rec.publish();
        assert_eq!((read().project, read().project_secs), (None, 0.0));
        assert_eq!(read().today_secs, line.today_secs, "hiding changes no time");
    }

    #[test]
    fn a_project_the_server_says_is_hidden_is_named_nowhere() {
        let (mut rec, dir) = recorder("hidden-answer");
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", server.server_addr().to_ip().unwrap().port());
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                let answer = r#"{"markdown_reading":false,"hidden_projects":["ada/game"]}"#;
                let _ = request.respond(tiny_http::Response::from_string(answer));
            }
        });
        let account = parallax_core::account::Account { server: url, token: "t".into(), username: "ada".into() };
        parallax_core::account::save(&dir.0, &account).unwrap();
        crate::reading_pref::ReadingPref::spawn(dir.0.clone(), Default::default(), rec.status.clone());
        let started = std::time::Instant::now();
        while !dir.0.join(summary::HIDDEN_FILE).exists() {
            assert!(started.elapsed().as_secs() < 10, "the answer was not kept");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        let at = parallax_core::day::bounds(Local::now().date_naive()).0;
        let focus = || Kind::Focus { class: parallax_core::event::Class::Editor, app: None };
        let present = || Kind::Present { input: Some("fffffffffffffff".into()) };
        for (t, project, kind) in [(1.0, "ada/game", focus()), (31.0, "ada/game", present()), (91.0, "ada/open", focus()), (121.0, "ada/open", present())] {
            rec.today.events.push(Event::new(at + t, Some(project.into()), kind));
        }
        rec.publish();
        // The tray and the popup list `today_public`; the status line has its own file.
        let public: Vec<String> = rec.status.read().unwrap().today_public.iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(public, ["ada/open"]);
        assert!(!std::fs::read_to_string(dir.0.join(summary::STATUSLINE_FILE)).unwrap().contains("ada/game"));
        std::fs::remove_file(dir.0.join("account.json")).ok();
    }

    #[test]
    fn nothing_is_recorded_until_the_excluded_folders_can_be_read() {
        let (rec, dir) = recorder("unread-exclusions");
        std::fs::write(dir.0.join("exclusions.json"), "{ nope").unwrap();
        let mut rec = rec.hold_for(Arc::new(Excluded::new(dir.0.clone())));
        let save = |project: &str| Event::new(now(), Some(project.into()), Kind::FileSave { count: 1, paths: vec![] });
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Event(save("hidden")));
        rec.handle(Msg::Input(now()));
        rec.write_present(now());
        let (done, answer) = std::sync::mpsc::sync_channel(1);
        rec.handle(Msg::Logs(vec![save("from-a-log")], done));
        assert_eq!(answer.recv().unwrap(), (0, true), "the reader keeps what was not taken");
        rec.publish();
        assert!(rec.today.events.is_empty(), "{:?}", rec.today.events);
        assert!(rec.status.read().unwrap().exclusions_error.is_some());

        std::fs::remove_file(dir.0.join("exclusions.json")).unwrap();
        rec.handle(Msg::Event(save("after")));
        rec.publish();
        assert_eq!(rec.today.events.len(), 1);
        assert!(rec.status.read().unwrap().exclusions_error.is_none());
    }

    #[test]
    fn a_pause_holds_across_a_restart_until_it_ends_or_is_resumed() {
        let dir = std::env::temp_dir().join(format!("parallax-pause-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |day: &str, kinds: Vec<Kind>| {
            let text: String = kinds.into_iter().map(|k| serde_json::to_string(&Event::new(1.0, None, k)).unwrap() + "\n").collect();
            std::fs::write(dir.join(format!("events-{day}.jsonl")), text).unwrap();
        };
        let later = now() + 3600.0;
        assert_eq!(pending_pause(&dir), None);
        write("2026-11-20", vec![Kind::Pause { until: later }]);
        assert_eq!(pending_pause(&dir), Some(later));
        write("2026-11-21", vec![Kind::Idle {}]);
        assert_eq!(pending_pause(&dir), Some(later), "paused yesterday, until today");
        write("2026-11-21", vec![Kind::Idle {}, Kind::Resume {}]);
        assert_eq!(pending_pause(&dir), None);
        write("2026-11-21", vec![Kind::Resume {}, Kind::Pause { until: now() - 1.0 }]);
        assert_eq!(pending_pause(&dir), None, "it ended while parallaxd was down");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_line_has_counts_but_no_paths() {
        let changes = vec![FileChange { path: "src/private-name.rs".into(), added: 1, removed: 0 }];
        let commit = Kind::Commit {
            sha: "a".repeat(40),
            files: 1,
            added: 1,
            removed: 0,
            authored: Some(1),
            committed: Some(2),
            via: Some(Via::Commit),
            changes: changes.clone(),
            replaces: None,
            not_before: None,
        };
        let saved = Kind::FileSave { count: 1, paths: vec!["src/private-name.rs".into()] };
        let diff = Kind::Diff { files: 1, added: 1, removed: 0, changes };
        for kind in [commit, saved, diff] {
            let line = describe(&Event::new(1.0, Some("o/r".into()), kind));
            assert!(!line.contains("private-name"), "{line}");
        }
    }

    #[test]
    fn the_journal_line_for_agent_work_has_counts_and_no_paths_or_shas() {
        let edit = Event::new(1.0, Some("o/r".into()), Kind::AgentEdit { session: "s".into(), path: "secret/dir/a.rs".into(), added: 4, removed: 2 });
        assert_eq!(describe(&edit), "agent_edit added=4 removed=2 project=o/r");
        let commit = Event::new(1.0, None, Kind::AgentCommit { session: "s".into(), sha: Some("abc1234".into()) });
        assert_eq!(describe(&commit), "agent_commit");
    }

    struct TestDir(std::path::PathBuf);

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn recorder(name: &str) -> (Recorder, TestDir) {
        let dir = std::env::temp_dir().join(format!("parallax-recorder-{}-{name}", std::process::id()));
        let mut rec = Recorder::open(&dir, status::shared(), false, Arc::new(Tracking::open(dir.clone()))).unwrap();
        rec.today = Today { date: Local::now().date_naive(), events: Vec::new() };
        (rec, TestDir(dir))
    }

    fn last_present_input(rec: &Recorder) -> Option<String> {
        match &rec.today.events.last().expect("an event was written").kind {
            Kind::Present { input } => input.clone(),
            other => panic!("not a present: {other:?}"),
        }
    }

    /// A recorder with the `window_kind` setting on, and the window kinds its log holds: the category, or "-" where one
    /// ends without another.
    fn noting(name: &str) -> (Recorder, TestDir) {
        let (rec, dir) = recorder(name);
        let setting = Arc::new(window_kind::Setting::open(&dir.0));
        setting.set(true).unwrap();
        (rec.note_windows(setting), dir)
    }

    fn logged(rec: &Recorder) -> Vec<String> {
        rec.today
            .events
            .iter()
            .filter_map(|e| match e.kind {
                Kind::WindowKind { category } => {
                    assert_eq!(e.project, None);
                    Some(category.map_or("-".to_string(), |c| serde_json::to_value(c).unwrap().as_str().unwrap().to_string()))
                }
                Kind::Focus { .. } => Some("focus".to_string()),
                Kind::Idle {} => Some("idle".to_string()),
                Kind::Pause { .. } => Some("pause".to_string()),
                Kind::Resume {} => Some("resume".to_string()),
                _ => None,
            })
            .collect()
    }

    fn front(rec: &mut Recorder, category: Option<Category>) {
        let class = parallax_core::event::Class::Other;
        rec.handle(Msg::Event(Event::new(now(), None, Kind::Focus { class, app: None })));
        if category.is_some() {
            rec.handle(Msg::Window(category));
        }
    }

    /// A recorder keeping programs, with the setting as given.
    fn keeping(name: &str, on: bool) -> (Recorder, TestDir, Arc<programs::Kept>) {
        let (rec, dir) = recorder(name);
        let kept = programs::Kept::open(&dir.0);
        kept.setting.set(on).unwrap();
        (rec.keep_programs(kept.clone()), dir, kept)
    }

    // As if the recorder last looked this long ago, then what arrives next.
    fn after(rec: &mut Recorder, seconds: f64, msg: Msg) {
        if let Some(counted) = &mut rec.counted {
            counted.0 -= seconds;
        }
        rec.handle(msg);
    }

    // Whole seconds kept, by program: the hour can turn during a test.
    fn seconds(kept: &programs::Kept) -> std::collections::BTreeMap<String, f64> {
        let today = Local::now().date_naive();
        let mut sum = std::collections::BTreeMap::new();
        for row in [today.pred_opt().unwrap(), today].into_iter().flat_map(|day| kept.day(day)) {
            *sum.entry(row.program).or_insert(0.0) += row.seconds;
        }
        sum.values_mut().for_each(|s: &mut f64| *s = s.round());
        sum
    }

    fn program(name: &str) -> Msg {
        Msg::Program(Some((name.into(), None)))
    }

    #[test]
    fn a_program_is_counted_only_while_the_person_is_there_and_tracking_is_on() {
        let (mut rec, _dir, kept) = keeping("programs-count", true);
        rec.handle(program("code"));
        after(&mut rec, 10.0, program("code"));
        assert!(seconds(&kept).is_empty(), "nothing until a presence backend says the person is there");
        rec.handle(Msg::PresenceReady);
        after(&mut rec, 10.0, program("chrome"));
        after(&mut rec, 5.0, Msg::Idled);
        after(&mut rec, 20.0, Msg::Resumed);
        after(&mut rec, 3.0, Msg::Pause(now() + 1000.0));
        after(&mut rec, 20.0, Msg::Resume);
        // Asleep: a gap far longer than the recorder's own looks.
        after(&mut rec, 3600.0, program("chrome"));
        assert!(rec.set_tracking(false));
        after(&mut rec, 20.0, program("code"));
        assert!(rec.set_tracking(true));
        after(&mut rec, 20.0, program("code"));
        after(&mut rec, 2.0, Msg::Program(None));
        after(&mut rec, 20.0, program("code"));
        let got = seconds(&kept);
        assert_eq!(got.get("VS Code"), Some(&12.0), "{got:?}");
        assert_eq!(got.get("Chrome"), Some(&8.0), "{got:?}");
    }

    #[test]
    fn nothing_is_kept_while_the_setting_is_off() {
        let (mut rec, dir, kept) = keeping("programs-off", false);
        rec.handle(Msg::PresenceReady);
        rec.handle(program("code"));
        after(&mut rec, 10.0, program("code"));
        kept.save(true);
        assert!(!dir.0.join(programs::FILE).exists());
        kept.setting.set(true).unwrap();
        after(&mut rec, 10.0, program("code"));
        assert!(seconds(&kept).is_empty(), "nothing from before it was turned on");
    }

    #[test]
    fn a_programs_name_is_in_its_own_file_and_in_nothing_else_the_tracker_keeps() {
        let (mut rec, dir, kept) = keeping("programs-private", true);
        rec.handle(Msg::PresenceReady);
        front(&mut rec, None);
        rec.handle(program("zzsentinel"));
        after(&mut rec, 10.0, program("zzsentinel"));
        rec.handle(Msg::Idled);
        rec.handle(Msg::Quit);
        assert_eq!(seconds(&kept).get("Zzsentinel"), Some(&10.0));
        let mut own = 0;
        for entry in std::fs::read_dir(&dir.0).unwrap() {
            let entry = entry.unwrap();
            let text = String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap_or_default()).to_lowercase();
            if entry.file_name() == programs::FILE {
                own += 1;
                assert!(text.contains("zzsentinel"));
            } else {
                // The event logs are all that is uploaded.
                assert!(!text.contains("zzsentinel"), "{:?}", entry.file_name());
            }
        }
        assert_eq!(own, 1);
        assert!(!format!("{:?}", rec.status.read().unwrap()).to_lowercase().contains("zzsentinel"));
        assert!(!rec.today.events.iter().any(|e| serde_json::to_string(e).unwrap().to_lowercase().contains("zzsentinel")));
    }

    #[test]
    fn a_window_kind_is_written_at_each_change_and_again_after_each_focus() {
        let (mut rec, _dir) = noting("kinds-change");
        rec.handle(Msg::Window(None));
        front(&mut rec, None);
        assert_eq!(logged(&rec), ["focus"], "nothing for a window that is not known");
        for category in [Some(Category::Video), Some(Category::Video), Some(Category::Chat), None, None, Some(Category::Mail)] {
            rec.handle(Msg::Window(category));
        }
        front(&mut rec, Some(Category::Mail));
        front(&mut rec, None);
        rec.handle(Msg::Window(None));
        assert_eq!(logged(&rec), ["focus", "video", "chat", "-", "mail", "focus", "mail", "focus"]);
        assert!(!rec.today.events.iter().any(|e| matches!(e.kind, Kind::Present { .. })), "no other event comes of it");
    }

    #[test]
    fn idle_ends_a_window_kind_and_the_same_window_has_it_again_after() {
        let (mut rec, _dir) = noting("kinds-idle");
        rec.handle(Msg::PresenceReady);
        front(&mut rec, Some(Category::Video));
        rec.handle(Msg::Idled);
        rec.handle(Msg::Window(Some(Category::Social)));
        assert_eq!(logged(&rec), ["focus", "video", "idle"], "nothing while idle");
        rec.handle(Msg::Resumed);
        rec.handle(Msg::Resumed);
        assert_eq!(logged(&rec), ["focus", "video", "idle", "social"]);
    }

    #[test]
    fn nothing_is_written_while_paused_and_the_window_in_front_has_it_after() {
        let (mut rec, _dir) = noting("kinds-pause");
        front(&mut rec, Some(Category::Video));
        rec.handle(Msg::Pause(now() + 1000.0));
        rec.handle(Msg::Window(Some(Category::Chat)));
        assert_eq!(logged(&rec), ["focus", "video", "pause"]);
        rec.handle(Msg::Resume);
        assert_eq!(logged(&rec), ["focus", "video", "pause", "resume", "chat"], "the same window as before the pause");

        rec.handle(Msg::Pause(now() + 1000.0));
        front(&mut rec, Some(Category::Game));
        rec.handle(Msg::Resume);
        assert_eq!(logged(&rec)[5..], ["pause", "resume", "focus", "game"], "another window, held until the resume");

        rec.handle(Msg::Pause(now() + 1000.0));
        front(&mut rec, None);
        rec.handle(Msg::Resume);
        assert_eq!(logged(&rec)[9..], ["pause", "resume", "focus"], "the category of the window left is not carried over");
    }

    #[test]
    fn a_resume_with_no_pause_here_is_written_and_changes_nothing_else() {
        let (mut rec, _dir) = recorder("resume-elsewhere");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        let input = now() - 5.0;
        rec.handle(Msg::Input(input));
        rec.held_focus = Some(Event::new(1.0, None, Kind::Idle {}));
        rec.handle(Msg::Resume);
        assert_eq!(logged(&rec), ["resume"]);
        assert_eq!((rec.inputs.as_slice(), rec.last_input), (&[input][..], Some(input)), "input is kept");
        assert!(rec.held_focus.is_some());
        // An expiring pause writes nothing, and neither does a resume while tracking is off.
        rec.resume(false);
        assert_eq!(logged(&rec), ["resume"]);
        assert!(rec.set_tracking(false));
        rec.handle(Msg::Resume);
        assert_eq!(logged(&rec), ["resume", "pause"]);
    }

    #[test]
    fn off_writes_no_window_kind_and_keeps_none_for_later() {
        let (mut rec, _dir) = noting("kinds-off");
        front(&mut rec, Some(Category::Video));
        assert!(rec.set_tracking(false));
        rec.handle(Msg::Window(Some(Category::Chat)));
        assert!(rec.set_tracking(true));
        assert_eq!(logged(&rec), ["focus", "video", "pause", "resume"], "the focus reader says it again after On");
    }

    #[test]
    fn turning_the_setting_off_ends_a_known_category_first() {
        let (mut rec, dir) = noting("kinds-setting");
        front(&mut rec, Some(Category::Video));
        assert!(rec.set_window_kinds(false));
        assert!(!rec.status.read().unwrap().window_kinds);
        rec.handle(Msg::Window(Some(Category::Chat)));
        front(&mut rec, Some(Category::Chat));
        assert_eq!(logged(&rec), ["focus", "video", "-", "focus"]);
        assert!(!window_kind::Setting::open(&dir.0).on());
        assert!(rec.set_window_kinds(true));
        assert_eq!(logged(&rec)[4..], ["chat"]);

        let (mut plain, _dir) = recorder("kinds-never-on");
        front(&mut plain, Some(Category::Video));
        assert_eq!(logged(&plain), ["focus"], "off until turned on");
    }

    #[test]
    fn a_window_kind_is_an_aside_and_its_journal_line_is_its_name_alone() {
        let (mut rec, _dir) = noting("kinds-aside");
        front(&mut rec, Some(Category::Video));
        let written = rec.today.events.last().unwrap().clone();
        assert_eq!(describe(&written), "window_kind");
        assert!(written.kind.is_aside());
    }

    #[test]
    fn a_present_carries_the_seconds_with_input() {
        let (mut rec, _dir) = recorder("bits");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        for t in [930.0, 940.0, 941.7, 941.9, 999.5, 1000.0] {
            rec.handle(Msg::Input(t));
        }
        rec.write_present(1000.0);
        assert_eq!(last_present_input(&rec).as_deref(), Some("800000000000003"));
        rec.write_present(1001.0);
        assert_eq!(last_present_input(&rec).as_deref(), Some("c00000000000001"));
    }

    #[test]
    fn idling_keeps_the_last_second_instead_of_backfilling_silence() {
        let (mut rec, _dir) = recorder("idle-flush");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        let t = now().floor() - 80.0;
        rec.handle(Msg::Input(t + 0.25));
        rec.handle(Msg::Idled);
        let events = &rec.today.events;
        let present = events.iter().find(|e| matches!(&e.kind, Kind::Present { .. })).unwrap();
        assert_eq!(present.ts, t + 1.0);
        assert!(matches!(&present.kind, Kind::Present { input: Some(mask) } if parallax_core::event::decode_input_mask(mask).is_some_and(|bits| bits.count_ones() == 1)));
        assert!(matches!(events.last().unwrap().kind, Kind::Idle {}));
    }

    #[test]
    fn a_backend_without_input_gets_presents_without_the_field() {
        let (mut rec, _dir) = recorder("none");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::Input(999.0));
        rec.write_present(1000.0);
        assert_eq!(last_present_input(&rec), None);

        rec.handle(Msg::InputReady);
        rec.handle(Msg::Input(999.0));
        rec.write_present(1000.0);
        assert_eq!(last_present_input(&rec).as_deref(), Some("800000000000000"));

        rec.handle(Msg::PresenceLost);
        rec.handle(Msg::PresenceReady);
        rec.write_present(1000.0);
        assert_eq!(last_present_input(&rec), None);
    }

    #[test]
    fn input_while_paused_is_not_kept() {
        let (mut rec, _dir) = recorder("paused");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Pause(now() + 1000.0));
        rec.handle(Msg::Input(990.0));
        rec.handle(Msg::Resume);
        rec.write_present(1000.0);
        assert_eq!(last_present_input(&rec).as_deref(), Some("000000000000000"));
    }

    fn save(ts: f64, project: &str) -> Event {
        Event::new(ts, Some(project.into()), Kind::FileSave { count: 1, paths: vec![] })
    }

    fn projects(rec: &Recorder) -> Vec<&str> {
        rec.today.events.iter().filter_map(|e| e.project.as_deref()).collect()
    }

    #[test]
    fn activity_from_a_timed_pause_that_arrives_after_resume_is_not_kept() {
        let (mut rec, _dir) = recorder("late-after-pause");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Pause(now() + 1000.0));
        std::thread::sleep(Duration::from_millis(5));
        let during = now();
        std::thread::sleep(Duration::from_millis(5));
        rec.handle(Msg::Resume);
        std::thread::sleep(Duration::from_millis(5));

        rec.handle(Msg::Event(save(during, "late-save")));
        let beat = Kind::AiHeartbeat {
            at: during,
            sent: false,
            agent: None,
            path: Some("src/a.rs".into()),
            language: None,
            write: true,
            ai_lines: None,
        };
        // parallaxd stamps a heartbeat with the time it got it, `at` says when it happened.
        rec.handle(Msg::Event(Event::new(now(), Some("late-heartbeat".into()), beat)));
        rec.handle(Msg::Input(during));
        assert!(rec.inputs.is_empty(), "input seen during the pause is not kept");
        assert_eq!(projects(&rec), Vec::<&str>::new());
        rec.handle(Msg::Event(save(now(), "after")));
        assert_eq!(projects(&rec), ["after"]);
    }

    #[test]
    fn a_pause_that_ended_before_a_restart_still_keeps_its_activity_out() {
        let dir = std::env::temp_dir().join(format!("parallax-recorder-{}-old-pause", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let at = now().floor();
        let journal = [
            Event::new(at - 600.0, None, Kind::Pause { until: at + 600.0 }),
            Event::new(at - 300.0, None, Kind::Resume {}),
            Event::new(at - 200.0, None, Kind::Pause { until: at - 100.0 }),
        ];
        let text: String = journal.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
        std::fs::write(dir.join(format!("events-{}.jsonl", Local::now().date_naive())), text).unwrap();
        let mut rec = Recorder::open(&dir, status::shared(), false, Arc::new(Tracking::open(dir.clone()))).unwrap();
        rec.today = Today { date: Local::now().date_naive(), events: Vec::new() };
        let _guard = TestDir(dir);

        for (ts, project) in [(at - 601.0, "before"), (at - 450.0, "first"), (at - 250.0, "between"), (at - 150.0, "second"), (at - 50.0, "after")] {
            rec.handle(Msg::Event(save(ts, project)));
        }
        let commit = |when: f64| Kind::Commit {
            sha: "a".repeat(40),
            files: 1,
            added: 1,
            removed: 0,
            authored: None,
            committed: Some(when as i64),
            via: None,
            changes: vec![],
            replaces: None,
            not_before: None,
        };
        rec.handle(Msg::Event(Event::new(now(), Some("late-commit".into()), commit(at - 400.0))));
        assert_eq!(projects(&rec), ["before", "between", "after"]);
    }

    #[test]
    fn today_counts_from_the_window_that_was_in_front_before_midnight() {
        let dir = std::env::temp_dir().join(format!("parallax-recorder-{}-midnight", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let today = Local::now().date_naive();
        let start = parallax_core::day::bounds(today).0;
        let journal = |day: NaiveDate, events: &[Event]| {
            let text: String = events.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
            std::fs::write(dir.join(format!("events-{day}.jsonl")), text).unwrap();
        };
        let focus = Kind::Focus { class: parallax_core::event::Class::Editor, app: None };
        // In front since long before midnight and never changed. parallaxd restarted after it, so today's log has no copy.
        journal(today.pred_opt().unwrap(), &[Event::new(start - 6.0 * 3600.0, Some("demo/project".into()), focus)]);
        let typed = |i: u32| Event::new(start + 60.0 * f64::from(i), None, Kind::Present { input: Some("fffffffffffffff".into()) });
        journal(today, &(1..=5).map(typed).collect::<Vec<_>>());

        let rec = Recorder::open(&dir, status::shared(), false, Arc::new(Tracking::open(dir.clone()))).unwrap();
        let _guard = TestDir(dir);
        let secs = rec.today.figures().secs;
        assert!((secs - 300.0).abs() < 1.0, "{secs}");
    }

    #[test]
    fn running_over_midnight_keeps_the_window_that_was_in_front() {
        let (mut rec, _dir) = recorder("rollover");
        let today = Local::now().date_naive();
        let start = parallax_core::day::bounds(today).0;
        let focus = Kind::Focus { class: parallax_core::event::Class::Editor, app: None };
        let events = vec![Event::new(start - 600.0, Some("demo/project".into()), focus)];
        rec.today = Today { date: today.pred_opt().unwrap(), events };
        for i in 1..=5 {
            rec.today.push(Event::new(start + 60.0 * f64::from(i), None, Kind::Present { input: Some("fffffffffffffff".into()) }));
        }
        let secs = rec.today.figures().secs;
        assert!((secs - 300.0).abs() < 1.0, "{secs}");
    }

    #[test]
    fn tracking_off_keeps_history_and_blocks_events_and_timed_resume() {
        let (mut rec, dir) = recorder("tracking-off");
        let event = |at, project: &str| Event::new(at, Some(project.into()), Kind::FileSave { count: 1, paths: vec![] });
        rec.handle(Msg::Event(event(now() - 1.0, "before")));
        assert!(rec.set_tracking(false));
        let off = rec.tracking.off_since().unwrap();
        rec.handle(Msg::Event(event(off, "during")));
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Input(off));
        rec.handle(Msg::Idled);
        rec.handle(Msg::Backends(Backends::NONE));
        assert_eq!(rec.today.events.len(), 2, "Off writes its boundary, not activity");
        rec.handle(Msg::Pause(now() + 10.0));
        rec.handle(Msg::Resume);
        rec.tick();
        assert!(rec.status.read().unwrap().tracking_off);
        assert!(rec.set_tracking(true));
        // New events resume after a separate control boundary.
        rec.handle(Msg::Event(event(rec.tracking.last_enabled_at().unwrap() + 1.0, "after")));
        let all = log_files(&dir.0).iter().flat_map(|p| load_events(p).unwrap()).collect::<Vec<_>>();
        assert_eq!(all.iter().filter_map(|e| e.project.as_deref()).collect::<Vec<_>>(), ["before", "after"]);
        assert!(matches!(all[1].kind, Kind::Pause { until: INDEFINITE }));
        assert!(matches!(all[2].kind, Kind::Resume {}));
    }

    /// Puts a folder where today's log belongs, so that every write fails as it does on a full disk.
    fn block(dir: &Path) -> std::path::PathBuf {
        let log = dir.join(format!("events-{}.jsonl", Local::now().format("%Y-%m-%d")));
        std::fs::create_dir_all(&log).unwrap();
        log
    }

    #[test]
    fn events_that_could_not_be_saved_are_held_and_written_in_order() {
        let (mut rec, dir) = recorder("held");
        let log = block(&dir.0);

        rec.handle(Msg::Event(save(now(), "first")));
        rec.handle(Msg::Event(save(now(), "second")));
        rec.handle(Msg::Pause(now() + 1000.0));
        assert!(rec.status.read().unwrap().save_error.is_some());
        assert_eq!(projects(&rec), Vec::<&str>::new(), "nothing counts until it is on disk");
        assert!(rec.next_wake() <= RETRY_EVERY);

        std::fs::remove_dir(&log).unwrap();
        rec.next_retry = Instant::now();
        rec.tick();
        assert_eq!(rec.status.read().unwrap().save_error, None);
        assert!(rec.held.is_empty() && rec.held.bytes == 0);
        let events = load_events(&log).unwrap();
        assert_eq!(events.iter().filter_map(|e| e.project.as_deref()).collect::<Vec<_>>(), ["first", "second"]);
        assert!(matches!(events.last().unwrap().kind, Kind::Pause { .. }));
        let text = std::fs::read_to_string(&log).unwrap();
        parallax_core::event::verify_chain(text.lines(), None).unwrap();
    }

    #[test]
    fn the_next_write_that_works_clears_the_error_without_waiting() {
        let (mut rec, dir) = recorder("cleared");
        let log = block(&dir.0);
        rec.handle(Msg::Event(save(now(), "first")));
        assert!(rec.status.read().unwrap().save_error.is_some());
        std::fs::remove_dir(&log).unwrap();
        rec.handle(Msg::Event(save(now(), "second")));
        assert_eq!(rec.status.read().unwrap().save_error, None);
        assert_eq!(projects(&rec), ["first", "second"]);
    }

    #[test]
    fn events_from_agent_logs_are_left_for_the_reader_to_send_again() {
        let (mut rec, dir) = recorder("from-logs");
        block(&dir.0);
        let (done, answer) = std::sync::mpsc::sync_channel(1);
        rec.handle(Msg::Logs(vec![save(now(), "from-a-log")], done));
        assert_eq!(answer.recv().unwrap().0, 0);
        assert!(rec.held.is_empty(), "held here too, it would be written twice");
        assert!(rec.status.read().unwrap().save_error.is_some());
    }

    #[test]
    fn what_is_held_is_bounded_and_keeps_pauses_and_the_window_in_front() {
        let focus = |project: &str| {
            Event::new(1.0, Some(project.into()), Kind::Focus { class: parallax_core::event::Class::Editor, app: None })
        };
        let mut held = Held::default();
        let max = 3 * serde_json::to_string(&save(1.0, "p0")).unwrap().len();
        for i in 0..50 {
            held.push(save(1.0, &format!("p{}", i % 10)), max);
        }
        held.push(focus("old"), max);
        held.push(focus("new"), max);
        assert_eq!(held.events.len(), 3);
        assert!(held.bytes <= max);
        assert_eq!(held.lost, 49);
        held.push(Event::new(2.0, None, Kind::Pause { until: 3.0 }), max);

        let mut written = Vec::new();
        while let Some(e) = held.front() {
            written.push((e.kind.name().to_string(), e.project));
            held.pop();
        }
        let names: Vec<_> = written.iter().map(|(kind, project)| (kind.as_str(), project.as_deref())).collect();
        assert_eq!(
            names,
            [("file_save", Some("p0")), ("file_save", Some("p1")), ("file_save", Some("p2")), ("focus", Some("new")), ("pause", None)]
        );
        assert!(held.is_empty() && held.bytes == 0);
    }

    #[test]
    fn the_machine_is_noted_at_first_and_on_change() {
        let (mut rec, _dir) = recorder("environment");
        let noted = |rec: &Recorder| rec.today.events.iter().filter(|e| matches!(e.kind, Kind::Environment { .. })).count();
        rec.note_environment((Vm::None, Remote::NotSeen));
        rec.note_environment((Vm::None, Remote::NotSeen));
        assert_eq!(noted(&rec), 1);
        rec.note_environment((Vm::None, Remote::Rdp));
        rec.note_environment((Vm::None, Remote::NotSeen));
        assert_eq!(noted(&rec), 3);
        rec.pause(now() + 600.0);
        rec.note_environment((Vm::None, Remote::Ssh));
        assert_eq!(noted(&rec), 3);
        rec.resume(true);
        rec.note_environment((Vm::None, Remote::Ssh));
        assert_eq!(noted(&rec), 4);
    }

    #[test]
    fn a_full_disk_is_named_and_other_errors_are_shown_as_they_are() {
        let full = anyhow::Error::from(std::io::Error::from(ErrorKind::StorageFull));
        assert_eq!(save_reason(&full), "disk full");
        #[cfg(windows)]
        let codes = [39, 112];
        #[cfg(unix)]
        let codes = [28];
        for code in codes {
            assert_eq!(save_reason(&std::io::Error::from_raw_os_error(code).into()), "disk full", "os error {code}");
        }
        let denied = anyhow::Error::from(std::io::Error::from(ErrorKind::PermissionDenied));
        assert_eq!(save_reason(&denied), denied.to_string());
    }

    /// A recorder that has seen one input, gone idle and had input come back. Gives the two inputs' times.
    fn away(name: &str) -> (Recorder, TestDir, f64, f64) {
        let (mut rec, dir) = recorder(name);
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        let since = now() - 90.0;
        rec.handle(Msg::Input(since));
        rec.handle(Msg::Idled);
        let until = now();
        rec.handle(Msg::Input(until));
        rec.handle(Msg::Resumed);
        (rec, dir, since, until)
    }

    fn backs(rec: &Recorder) -> Vec<(f64, f64)> {
        rec.today.events.iter().filter_map(|e| match e.kind { Kind::Back { since } => Some((since, e.ts)), _ => None }).collect()
    }

    #[test]
    fn back_is_written_once_a_look_after_the_return_saw_the_whole_stretch_unlocked_and_awake() {
        let (mut rec, _dir, since, until) = away("back");
        assert!(backs(&rec).is_empty(), "nothing before a look made after the return");
        rec.handle(Msg::Awake { from: since - 100.0, to: until - 0.3 });
        assert!(backs(&rec).is_empty());
        rec.handle(Msg::Awake { from: since - 100.0, to: until + 0.3 });
        rec.handle(Msg::Awake { from: since - 100.0, to: until + 0.8 });
        let [(got_since, ts)] = backs(&rec)[..] else { panic!("one back: {:?}", backs(&rec)) };
        assert!((got_since - since).abs() < 0.001 && (ts - until).abs() < 0.001);
    }

    #[test]
    fn the_present_after_a_return_carries_the_input_that_ended_the_idle_stretch() {
        let (mut rec, _dir, since, until) = away("back-present");
        let due = until.floor() + INPUT_WINDOW_SECS;
        let wait = rec.next_present.expect("a present is due").saturating_duration_since(Instant::now()).as_secs_f64();
        assert!((wait - (due - now())).abs() < 1.0, "{wait}");
        rec.handle(Msg::Awake { from: since - 1.0, to: until + 0.5 });
        rec.next_present = Some(Instant::now());
        rec.tick();
        let present = rec.today.events.last().unwrap();
        // The test doesn't wait the minute out, so the present is stamped as early as the clock allows.
        let Kind::Present { input: Some(mask) } = &present.kind else { panic!("{:?}", present.kind) };
        let second = (until.floor() - (present.ts - INPUT_WINDOW_SECS)) as u32;
        assert!(parallax_core::event::decode_input_mask(mask).unwrap() >> second & 1 == 1, "{mask} {second}");
        assert!(present.ts >= until.floor() + 1.0);

        // Resumed before the input, as Wayland may send them.
        let (mut rec, _dir) = recorder("back-resumed-first");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Input(now() - 90.0));
        rec.handle(Msg::Idled);
        rec.handle(Msg::Resumed);
        let until = now();
        rec.handle(Msg::Input(until));
        let wait = rec.next_present.unwrap().saturating_duration_since(Instant::now()).as_secs_f64();
        assert!((wait - (until.floor() + INPUT_WINDOW_SECS - now())).abs() < 1.0, "{wait}");
    }

    #[test]
    fn no_back_after_a_lock_sleep_unknown_state_or_while_still_locked() {
        // The run restarted inside the stretch: it was locked, unknown or asleep in between.
        let (mut rec, _dir, since, until) = away("back-broken");
        rec.handle(Msg::Awake { from: since + 20.0, to: until + 0.5 });
        rec.handle(Msg::Awake { from: since - 100.0, to: until + 1.0 });
        assert!(backs(&rec).is_empty(), "and a later look does not bring it back");

        // No look at all after the return: locked or unknown from then on.
        let (rec, _dir, ..) = away("back-never");
        assert!(backs(&rec).is_empty());
    }

    #[test]
    fn no_back_across_a_pause_tracking_off_lost_presence_or_a_restart() {
        type Break = fn(&mut Recorder);
        let breaks: [(&str, Break); 4] = [
            ("back-pause", |r| { r.handle(Msg::Pause(now() + 100.0)); r.handle(Msg::Resume); }),
            ("back-off", |r| { r.handle(Msg::SetTracking(false, None)); r.handle(Msg::SetTracking(true, None)); }),
            ("back-lost", |r| { r.handle(Msg::PresenceLost); r.handle(Msg::PresenceReady); r.handle(Msg::InputReady); }),
            ("back-timed", |r| { r.pause(now() + 0.01); std::thread::sleep(Duration::from_millis(30)); r.tick(); }),
        ];
        for (name, interrupt) in breaks {
            // Between idle and the return.
            let (mut rec, _dir) = recorder(name);
            rec.handle(Msg::PresenceReady);
            rec.handle(Msg::InputReady);
            let since = now() - 90.0;
            rec.handle(Msg::Input(since));
            rec.handle(Msg::Idled);
            interrupt(&mut rec);
            rec.handle(Msg::Input(now()));
            rec.handle(Msg::Awake { from: since - 1.0, to: now() + 1.0 });
            assert!(backs(&rec).is_empty(), "{name}");
        }
        // parallaxd started during the idle stretch: it saw no input before it.
        let (mut rec, _dir) = recorder("back-restart");
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Idled);
        rec.handle(Msg::Input(now()));
        rec.handle(Msg::Awake { from: now() - 200.0, to: now() + 1.0 });
        assert!(backs(&rec).is_empty());
    }

    #[test]
    fn a_pause_takes_text_back_and_the_log_lines_give_no_keys() {
        use parallax_core::event::TextBlock;
        let (mut rec, _dir) = recorder("screen-describe");
        let block = TextBlock { key: "feedfacefeedface".into(), words: 12 };
        let text = Event::new(now(), Some("o/r".into()), Kind::ScreenText { place: Place::Editor, blocks: vec![block] });
        assert_eq!(describe(&text), "screen_text place=Editor blocks=1 words=12 project=o/r");
        assert_eq!(describe(&Event::new(100.0, None, Kind::Back { since: 10.0 })), "back idle=90s");
        rec.handle(Msg::Event(text.clone()));
        rec.pause(now() + 100.0);
        rec.handle(Msg::Event(text.clone()));
        rec.resume(true);
        rec.handle(Msg::Event(Event::new(now(), Some("o/r".into()), text.kind)));
        let lengths: Vec<usize> = rec.today.events.iter().filter_map(|e| match &e.kind { Kind::ScreenText { blocks, .. } => Some(blocks.len()), _ => None }).collect();
        assert_eq!(lengths, [1, 0, 1]);
    }

    #[test]
    fn pausing_a_short_session_preserves_its_counted_time() {
        let (mut rec, _dir) = recorder("short-session");
        let start = now() - 8.0;
        rec.handle(Msg::PresenceReady);
        rec.handle(Msg::InputReady);
        rec.handle(Msg::Event(Event::new(
            start,
            Some("demo/project".into()),
            Kind::Focus { class: parallax_core::event::Class::Editor, app: None },
        )));
        for second in 1..7 {
            rec.handle(Msg::Input(start + f64::from(second)));
        }
        rec.handle(Msg::Pause(now() + 300.0));

        assert!(matches!(rec.today.events.last().unwrap().kind, Kind::Pause { .. }));
        assert!(
            total_credit_secs(&Rule::CURRENT.apply(&rec.today.events)) > 0.0,
            "the local report should include progress made before the first periodic sample"
        );
    }
}
