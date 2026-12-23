//! What a recording is: the states it moves through, the files it leaves and what they prove was captured.
//!
//! A recording is one folder: numbered JPEG frames and `log.jsonl`, one line per thing that happened. Times are
//! milliseconds since the recording started, on a clock that keeps counting while the computer sleeps. The log is the
//! only source for what was captured and what was not, so a crash loses at most the picture being taken.
//! Nothing here reads the screen or knows about Tauri.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};
use serde::{Deserialize, Serialize};

/// Six frames a minute, the cadence Lookout and Lapse use.
pub const INTERVAL_MS: u64 = 10_000;
/// Two frames further apart than this do not vouch for the time between them.
const LATE_MS: u64 = INTERVAL_MS * 3 / 2;
/// After this long without a picture the recording pauses and waits for the user.
const AUTO_PAUSE_MS: u64 = 10 * 60_000;
const ASLEEP_MS: u64 = 2_000;
/// All recordings together. At the limit recording stops; nothing is deleted to make room.
pub const LIMIT_BYTES: u64 = 2_000_000_000;
const LOG: &str = "log.jsonl";
/// A picture on its way to the disk. It gets its number once it is known to belong to the recording.
const NEXT: &str = "next.jpg";

/// `total_ms` counts while the computer sleeps, `awake_ms` does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub total_ms: u64,
    pub awake_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Screen,
    Window,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Surface {
    pub kind: SurfaceKind,
    pub name: String,
    pub app: Option<String>,
}

/// Why there is no picture for a moment when there should have been one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Miss {
    Asleep,
    /// The app did not get to run in time.
    Stalled,
    /// Locked, or showing a prompt that Windows keeps to itself.
    Locked,
    /// Minimized, hidden or on another virtual desktop.
    Hidden,
    /// The window asks Windows not to let it be captured.
    Blocked,
    NotResponding,
    ScreenMissing,
    /// Every pixel had the same colour.
    Blank,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PausedBy {
    User,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    User,
    WindowClosed,
    StorageFull,
    WriteFailed,
    AppQuit,
    /// The log has no end: the app or the computer stopped without warning.
    Interrupted,
    /// The log cannot be read.
    Damaged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Entry {
    Start {
        version: u32,
        /// Unix milliseconds
        started_at: i64,
        interval_ms: u64,
        surface: Surface,
    },
    Frame {
        t: u64,
        n: u32,
        width: u32,
        height: u32,
    },
    Miss {
        t: u64,
        reason: Miss,
    },
    Pause {
        t: u64,
        by: PausedBy,
    },
    Resume {
        t: u64,
    },
    Stop {
        t: u64,
        reason: End,
    },
}

impl Entry {
    fn t(&self) -> u64 {
        match self {
            Entry::Start { .. } => 0,
            Entry::Frame { t, .. }
            | Entry::Miss { t, .. }
            | Entry::Pause { t, .. }
            | Entry::Resume { t }
            | Entry::Stop { t, .. } => *t,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// Between two frames taken on time.
    Captured,
    Paused,
    /// Before the first frame, or between the last one and a pause or stop.
    Edge,
    #[serde(untagged)]
    Missing(Miss),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Segment {
    pub from_ms: u64,
    pub to_ms: u64,
    pub cover: Cover,
}

/// What each stretch of a recording holds, from its log alone.
fn coverage(entries: &[Entry]) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for pair in entries.windows(2) {
        let (from_ms, to_ms) = (pair[0].t(), pair[1].t());
        if to_ms <= from_ms {
            continue;
        }
        let cover = match (&pair[0], &pair[1]) {
            (Entry::Pause { .. }, _) => Cover::Paused,
            (Entry::Miss { reason, .. }, _) | (_, Entry::Miss { reason, .. }) => {
                Cover::Missing(*reason)
            }
            _ if to_ms - from_ms > LATE_MS => Cover::Missing(Miss::Stalled),
            (Entry::Frame { .. }, Entry::Frame { .. }) => Cover::Captured,
            _ => Cover::Edge,
        };
        match out.last_mut() {
            Some(last) if last.cover == cover && last.to_ms == from_ms => last.to_ms = to_ms,
            _ => out.push(Segment {
                from_ms,
                to_ms,
                cover,
            }),
        }
    }
    out
}

fn captured_ms(segments: &[Segment]) -> u64 {
    segments
        .iter()
        .filter(|s| s.cover == Cover::Captured)
        .map(|s| s.to_ms - s.from_ms)
        .sum()
}

#[cfg_attr(not(windows), allow(dead_code))]
pub enum Grab {
    Frame {
        jpeg: Vec<u8>,
        width: u32,
        height: u32,
    },
    Miss(Miss),
    /// The surface no longer exists.
    Gone,
}

struct Session {
    id: String,
    dir: PathBuf,
    log: File,
    surface: Surface,
    started_at: i64,
    origin_ms: u64,
    paused: Option<PausedBy>,
    missing: Option<Miss>,
    frames: u32,
    captured_ms: u64,
    /// The last frame, while nothing has come between it and the next one.
    run_ms: Option<u64>,
    /// The last moment a picture was taken or the user asked for one.
    good_ms: u64,
    last_tick: Clock,
    due_ms: u64,
}

impl Session {
    fn at(&self, now: Clock) -> u64 {
        now.total_ms.saturating_sub(self.origin_ms)
    }
}

/// One picture being taken. It is saved without holding the recorder, because a busy disk can take seconds and a pause
/// or stop must not wait for it.
pub struct Tick {
    epoch: u64,
    now: Clock,
    file: PathBuf,
    room: u64,
}

impl Tick {
    /// A window that hangs can hold a picture up for minutes. Such a picture does not show the moment it was asked for.
    pub fn in_time(&self, grab: Grab, now: Clock) -> Grab {
        let took = now.total_ms.saturating_sub(self.now.total_ms);
        match grab {
            Grab::Frame { .. } if took > INTERVAL_MS => Grab::Miss(Miss::Stalled),
            grab => grab,
        }
    }

    pub fn save(&self, grab: &Grab) -> io::Result<()> {
        match grab {
            Grab::Frame { jpeg, .. } if jpeg.len() as u64 <= self.room => {
                let mut file = File::create(&self.file)?;
                file.write_all(jpeg)?;
                file.sync_data()
            }
            _ => Ok(()),
        }
    }
}

/// A recording that ended without the user asking for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    pub id: String,
    pub reason: End,
    pub frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Active {
    pub id: String,
    pub surface: Surface,
    pub started_at: i64,
    pub paused_by: Option<PausedBy>,
    /// Why no picture is being taken right now, although the recording is on.
    pub missing: Option<Miss>,
    pub frames: u32,
    pub captured_ms: u64,
    /// Time since the last frame, when it still counts towards the next one.
    pub since_frame_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recording {
    pub id: String,
    pub started_at: Option<i64>,
    pub surface: Option<Surface>,
    pub frames: u32,
    pub length_ms: u64,
    pub captured_ms: u64,
    pub bytes: u64,
    pub end: End,
}

#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub n: u32,
    pub t_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Playback {
    pub recording: Recording,
    pub frames: Vec<Frame>,
    pub segments: Vec<Segment>,
}

pub struct Recorder {
    root: PathBuf,
    limit: u64,
    used: u64,
    /// Changes whenever the user or a rule changes the state. A frame taken under an older value is thrown away.
    epoch: u64,
    session: Option<Session>,
    ended: Option<Ended>,
}

impl Recorder {
    pub fn new(root: PathBuf, limit: u64) -> Self {
        // A picture that a crash kept from being logged belongs to nothing.
        for folder in fs::read_dir(&root).into_iter().flatten().flatten() {
            let _ = fs::remove_file(folder.path().join(NEXT));
        }
        let used = folder_bytes(&root);
        Self {
            root,
            limit,
            used,
            epoch: 0,
            session: None,
            ended: None,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn used(&self) -> u64 {
        self.used
    }

    pub fn limit(&self) -> u64 {
        self.limit
    }

    pub fn ended(&self) -> Option<&Ended> {
        self.ended.as_ref()
    }

    pub fn dismiss(&mut self) {
        self.ended = None;
    }

    pub fn active(&self, now: Clock) -> Option<Active> {
        self.session.as_ref().map(|s| Active {
            id: s.id.clone(),
            surface: s.surface.clone(),
            started_at: s.started_at,
            paused_by: s.paused,
            missing: s.missing,
            frames: s.frames,
            captured_ms: s.captured_ms,
            since_frame_ms: s.run_ms.map(|last| s.at(now).saturating_sub(last)),
        })
    }

    pub fn start(
        &mut self,
        surface: Surface,
        now: Clock,
        started_at: i64,
    ) -> Result<String, String> {
        if self.session.is_some() {
            return Err("A recording is already running.".to_string());
        }
        if self.used >= self.limit {
            return Err(
                "Your recordings fill the space set aside for them. Delete one first.".to_string(),
            );
        }
        let refused = |error: io::Error| format!("Could not create the recording: {error}");
        let (id, dir) = self.create_folder(started_at).map_err(refused)?;
        let mut log = OpenOptions::new()
            .append(true)
            .create_new(true)
            .open(dir.join(LOG))
            .map_err(refused)?;
        let first = Entry::Start {
            version: 1,
            started_at,
            interval_ms: INTERVAL_MS,
            surface: surface.clone(),
        };
        self.used += append(&mut log, &first).map_err(refused)?;
        self.epoch += 1;
        self.ended = None;
        self.session = Some(Session {
            id: id.clone(),
            dir,
            log,
            surface,
            started_at,
            origin_ms: now.total_ms,
            paused: None,
            missing: None,
            frames: 0,
            captured_ms: 0,
            run_ms: None,
            good_ms: 0,
            last_tick: now,
            due_ms: now.total_ms,
        });
        Ok(id)
    }

    fn create_folder(&self, started_at: i64) -> io::Result<(String, PathBuf)> {
        fs::create_dir_all(&self.root)?;
        let stamp = Local
            .timestamp_millis_opt(started_at)
            .single()
            .map(|at| at.format("%Y%m%d-%H%M%S").to_string())
            .unwrap_or_else(|| started_at.unsigned_abs().to_string());
        let mut id = stamp.clone();
        let mut n = 1;
        loop {
            let dir = self.root.join(&id);
            match fs::create_dir(&dir) {
                Ok(()) => return Ok((id, dir)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    n += 1;
                    id = format!("{stamp}-{n}");
                }
                Err(error) => return Err(error),
            }
        }
    }

    pub fn pause(&mut self, by: PausedBy, now: Clock) {
        let recording = self.session.as_ref().filter(|s| s.paused.is_none());
        let Some(t) = recording.map(|s| s.at(now)) else {
            return;
        };
        self.epoch += 1;
        if let Some(s) = self.write(&Entry::Pause { t, by }) {
            s.paused = Some(by);
            s.missing = None;
            s.run_ms = None;
        }
    }

    pub fn resume(&mut self, now: Clock) {
        let paused = self.session.as_ref().filter(|s| s.paused.is_some());
        let Some(t) = paused.map(|s| s.at(now)) else {
            return;
        };
        self.epoch += 1;
        if let Some(s) = self.write(&Entry::Resume { t }) {
            s.paused = None;
            s.good_ms = t;
            s.last_tick = now;
            s.due_ms = now.total_ms;
        }
    }

    pub fn stop(&mut self, reason: End, now: Clock) {
        let Some(t) = self.session.as_ref().map(|s| s.at(now)) else {
            return;
        };
        if self.write(&Entry::Stop { t, reason }).is_some() {
            self.finish(reason);
        }
    }

    fn finish(&mut self, reason: End) {
        self.epoch += 1;
        if let Some(s) = self.session.take() {
            // The user knows about their own stop. Anything else is said until it is dismissed.
            self.ended = (reason != End::User).then_some(Ended {
                id: s.id,
                reason,
                frames: s.frames,
            });
        }
    }

    /// Adds a line to the log. If that fails the recording is over: it could not say what it captured.
    fn write(&mut self, entry: &Entry) -> Option<&mut Session> {
        match append(&mut self.session.as_mut()?.log, entry) {
            Ok(bytes) => self.used += bytes,
            Err(_) => self.finish(End::WriteFailed),
        }
        self.session.as_mut()
    }

    /// Milliseconds until the next frame of recording `id`. `Some(None)` while paused, `None` once it is over.
    pub fn next_frame(&self, id: &str, now: Clock) -> Option<Option<u64>> {
        let s = self.session.as_ref().filter(|s| s.id == id)?;
        let wait = s.due_ms.saturating_sub(now.total_ms);
        Some(s.paused.is_none().then_some(wait))
    }

    /// Call before reading the screen. Returns what `end_tick` needs, or nothing if no picture may be taken.
    pub fn begin_tick(&mut self, now: Clock) -> Option<Tick> {
        let s = self.session.as_mut().filter(|s| s.paused.is_none())?;
        let passed = now.total_ms.saturating_sub(s.last_tick.total_ms);
        let awake = now.awake_ms.saturating_sub(s.last_tick.awake_ms);
        s.last_tick = now;
        // On the ten-second grid, or on a new one when this tick is more than a frame late.
        let grid = s.due_ms + INTERVAL_MS;
        s.due_ms = if now.total_ms < grid {
            grid
        } else {
            now.total_ms + INTERVAL_MS
        };
        if passed.saturating_sub(awake) >= ASLEEP_MS {
            self.miss(Miss::Asleep, now);
        } else if passed > LATE_MS {
            self.miss(Miss::Stalled, now);
        }
        let recording = self.session.as_ref().filter(|s| s.paused.is_none());
        recording.map(|s| Tick {
            epoch: self.epoch,
            now,
            file: s.dir.join(NEXT),
            room: self.limit.saturating_sub(self.used),
        })
    }

    /// Whether a picture is still wanted: nothing was paused, resumed or stopped since `begin_tick`.
    pub fn wants(&self, tick: &Tick) -> bool {
        tick.epoch == self.epoch
    }

    /// Keeps a picture, unless the recording was paused, resumed or stopped after `begin_tick`. `saved` is what
    /// `Tick::save` returned.
    pub fn end_tick(&mut self, tick: Tick, grab: Grab, saved: io::Result<()>) {
        if self.wants(&tick) {
            match grab {
                Grab::Miss(reason) => self.miss(reason, tick.now),
                Grab::Gone => self.stop(End::WindowClosed, tick.now),
                Grab::Frame {
                    jpeg,
                    width,
                    height,
                } => self.keep(&tick, jpeg.len() as u64, width, height, saved),
            }
        }
        // Still there when the picture was not kept.
        let _ = fs::remove_file(&tick.file);
    }

    fn miss(&mut self, reason: Miss, now: Clock) {
        let Some(t) = self.session.as_ref().map(|s| s.at(now)) else {
            return;
        };
        let Some(s) = self.write(&Entry::Miss { t, reason }) else {
            return;
        };
        s.missing = Some(reason);
        s.run_ms = None;
        if t.saturating_sub(s.good_ms) >= AUTO_PAUSE_MS {
            self.pause(PausedBy::Auto, now);
        }
    }

    fn keep(&mut self, tick: &Tick, size: u64, width: u32, height: u32, saved: io::Result<()>) {
        let Some(s) = self.session.as_ref() else {
            return;
        };
        let (t, n) = (s.at(tick.now), s.frames + 1);
        if size > tick.room {
            return self.stop(End::StorageFull, tick.now);
        }
        if saved
            .and_then(|()| fs::rename(&tick.file, frame_path(&s.dir, n)))
            .is_err()
        {
            return self.stop(End::WriteFailed, tick.now);
        }
        self.used += size;
        if let Some(s) = self.write(&Entry::Frame {
            t,
            n,
            width,
            height,
        }) {
            s.captured_ms += s.run_ms.map_or(0, |last| t.saturating_sub(last));
            s.frames = n;
            s.missing = None;
            s.run_ms = Some(t);
            s.good_ms = t;
        }
    }

    /// Finished recordings, newest first.
    pub fn list(&self) -> Result<Vec<Recording>, String> {
        let folders = match fs::read_dir(&self.root) {
            Ok(folders) => folders,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("Could not read your recordings: {error}")),
        };
        let mut ids: Vec<String> = folders
            .filter_map(|folder| folder.ok()?.file_name().into_string().ok())
            .filter(|id| valid_id(id) && !self.is_active(id))
            .collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        let read_one = |id: &String| read(&self.root.join(id), id).recording;
        Ok(ids.iter().map(read_one).collect())
    }

    pub fn playback(&self, id: &str) -> Result<Playback, String> {
        Ok(read(&self.folder(id)?, id))
    }

    pub fn frame_file(&self, id: &str, n: u32) -> Result<PathBuf, String> {
        Ok(frame_path(&self.folder(id)?, n))
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let folder = self.folder(id)?;
        let result = fs::remove_dir_all(&folder);
        self.used = folder_bytes(&self.root);
        result.map_err(|error| format!("Could not delete all of the recording: {error}"))?;
        if self.ended.as_ref().is_some_and(|ended| ended.id == id) {
            self.ended = None;
        }
        Ok(())
    }

    fn is_active(&self, id: &str) -> bool {
        self.session.as_ref().is_some_and(|s| s.id == id)
    }

    /// The folder of a finished recording. Ids come from the page, so they may only name a folder in the root.
    fn folder(&self, id: &str) -> Result<PathBuf, String> {
        if self.is_active(id) {
            return Err("Stop the recording first.".to_string());
        }
        let folder = self.root.join(id);
        if !valid_id(id) || !folder.is_dir() {
            return Err("That recording no longer exists.".to_string());
        }
        Ok(folder)
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

fn frame_path(dir: &Path, n: u32) -> PathBuf {
    dir.join(format!("{n:06}.jpg"))
}

/// Not forced to the disk, because that can take seconds: a power cut may cost the last few lines.
fn append(log: &mut File, entry: &Entry) -> io::Result<u64> {
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    log.write_all(&line)?;
    Ok(line.len() as u64)
}

fn folder_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => folder_bytes(&entry.path()),
            // Windows lists an old size for a file that is still open.
            Ok(_) if entry.file_name() == LOG => fs::metadata(entry.path()).map_or(0, |m| m.len()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Reads a recording as far as its log can be read. A line cut short by a crash ends it.
fn read(dir: &Path, id: &str) -> Playback {
    let log = fs::read(dir.join(LOG)).unwrap_or_default();
    let entries: Vec<Entry> = String::from_utf8_lossy(&log)
        .lines()
        .map_while(|line| serde_json::from_str(line).ok())
        .collect();
    let start = match entries.first() {
        Some(Entry::Start {
            started_at,
            surface,
            ..
        }) => Some((*started_at, surface.clone())),
        _ => None,
    };
    let end = match (&start, entries.last()) {
        (None, _) => End::Damaged,
        (_, Some(Entry::Stop { reason, .. })) => *reason,
        _ => End::Interrupted,
    };
    let frames: Vec<Frame> = entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Frame { t, n, .. } => Some(Frame { n: *n, t_ms: *t }),
            _ => None,
        })
        .collect();
    let segments = coverage(&entries);
    let (started_at, surface) = start.unzip();
    Playback {
        recording: Recording {
            id: id.to_string(),
            started_at,
            surface,
            frames: frames.len() as u32,
            length_ms: entries.last().map_or(0, Entry::t),
            captured_ms: captured_ms(&segments),
            bytes: folder_bytes(dir),
            end,
        },
        frames,
        segments,
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
