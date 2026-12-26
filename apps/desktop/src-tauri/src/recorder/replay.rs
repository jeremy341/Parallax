//! The rules of the replay buffer: when a picture is due, and which segments stay.
//!
//! While capture is on, footage goes into segments of a minute. A segment older than the buffer is long is deleted,
//! unless something in `kept.rs` needs it: a clip the user saved, a stretch they chose to keep, or a session of
//! project work that the tracker saw.
//! Nothing here reads the screen or knows about Tauri.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::edit::edits_path;
use super::edit_review::Edits;
use super::footage::{
    captured_ms, coverage, load_runs, Clock, End, Entry, Miss, Origin, Run, Segment, Shot, Surface,
    Why, FRAME_INTERVAL_MS, LATE_MS, SEGMENT_MS,
};
use super::identity::{digest, new_boot_id, Identity};
use super::kept::{Keeping, Kept};
use super::names::{children, free_name, valid_id};
use super::seal::Seal;
use super::writer::{Disk, Failure, Job, Picture};

/// Right after capture starts or a session begins, pictures come faster, so that a few seconds of work show up.
const BURST_INTERVAL_MS: u64 = if FRAME_INTERVAL_MS < 2_000 {
    FRAME_INTERVAL_MS
} else {
    2_000
};
const BURST_MS: u64 = 10_000;
const ASLEEP_MS: u64 = 2_000;
/// The pixels of a picture have to be read this soon after it was asked for, or it does not show that moment.
const READ_LIMIT_MS: u64 = 3_000;
/// Everything together. At the limit capture stops; nothing kept is deleted to make room.
pub const LIMIT_BYTES: u64 = 3_000_000_000;
/// It was this while pictures were larger. Someone who holds more than the limit from then keeps the former one.
pub const FORMER_LIMIT_BYTES: u64 = 4_000_000_000;
/// More than one picture can take. The oldest of the buffer makes way for it.
const ROOM_BYTES: u64 = 8_000_000;
/// Footage dated later than this from now was made under another clock, so its age means nothing.
const CLOCK_SLACK_MS: i64 = 60_000;
/// The time of day may drift this far from the running clock before the mapping gets a new number.
const CLOCK_STEP_MS: i64 = 1_000;

pub(super) const FOOTAGE: &str = "footage";

#[cfg_attr(not(windows), allow(dead_code))]
pub enum Grab {
    Frame {
        /// A PNG or a JPEG file
        file: Vec<u8>,
        width: u32,
        height: u32,
        seen: Seen,
    },
    Miss(Miss),
    /// No picture, because this app is not to be captured and has a window there.
    Private(String),
    /// The surface no longer exists.
    Gone,
}

/// What else is known about a picture once it is taken. See `Shot`.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    /// When the pixels had been read, on the running clock
    pub read_ms: u64,
    pub visible: Option<u8>,
    pub withheld: bool,
}

pub(super) struct Live {
    /// The log of the segment being written
    log: Option<PathBuf>,
    paused: bool,
    missing: Option<Miss>,
    /// The app that is in the way while `missing` is `Private`. Shown to the user and never written down.
    private_app: Option<String>,
    /// Why the next picture is taken early
    why: Option<Why>,
    frames: u32,
    /// The last picture, while nothing has come between it and the next one.
    run_ms: Option<u64>,
    last_tick: Clock,
    /// When the last picture that is done was asked for.
    done_ms: Option<u64>,
    due_ms: u64,
    burst_until_ms: u64,
}

/// One picture being taken. It is taken and sealed without holding the recorder and written by the writer, so that a
/// pause or stop waits neither for it nor for the disk.
pub struct Tick {
    epoch: u64,
    now: Clock,
    wall_ms: i64,
    pub why: Why,
    context: String,
    room: u64,
    seal: Seal,
}

/// A picture ready to be written
#[derive(Debug, Default)]
pub struct Stored {
    pub sealed: Vec<u8>,
    /// Of the picture file before that
    pub digest: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsaved {
    NoRoom,
    Failed,
}

impl Tick {
    /// A busy window or computer can hold a picture up. One read much later does not show the moment it was asked for.
    pub fn in_time(&self, grab: Grab) -> Grab {
        match grab {
            Grab::Frame { seen, .. }
                if seen.read_ms.saturating_sub(self.now.total_ms) > READ_LIMIT_MS =>
            {
                Grab::Miss(Miss::Stalled)
            }
            grab => grab,
        }
    }

    pub fn save(&self, grab: &Grab) -> Result<Stored, Unsaved> {
        let Grab::Frame { file, .. } = grab else {
            return Ok(Stored::default());
        };
        let sealed = (self.seal.close)(file, &self.context).map_err(|_| Unsaved::Failed)?;
        if sealed.len() as u64 > self.room {
            return Err(Unsaved::NoRoom);
        }
        Ok(Stored {
            sealed,
            digest: digest(file),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Active {
    pub id: String,
    pub surface: Surface,
    pub started_at: i64,
    pub paused: bool,
    /// Why no picture is being taken right now, although capture is on.
    pub missing: Option<Miss>,
    /// Which app is in the way when `missing` is `private`.
    #[serde(default)]
    pub private_app: Option<String>,
    pub frames: u32,
    /// Time since the last picture, when it still counts towards the next one.
    pub since_frame_ms: Option<u64>,
    /// What is being kept while it happens.
    pub keeping: Vec<Keeping>,
}

pub struct Recorder {
    pub(super) root: PathBuf,
    pub(super) seal: Seal,
    limit: u64,
    lookback_ms: u64,
    pub(super) used: u64,
    /// Changes whenever the user or a rule changes the state. A picture taken under an older value is thrown away.
    epoch: u64,
    /// Oldest first. While capture is on, the last one is being written.
    pub(super) runs: Vec<Run>,
    pub(super) live: Option<Live>,
    pub(super) kept: Vec<Kept>,
    pub(super) kept_rev: u64,
    /// Why capture ended without the user asking for it.
    ended: Option<End>,
    boot_id: String,
    identity: Option<Identity>,
    /// Writes and deletes every file.
    pub(super) disk: Arc<Disk>,
    /// Cuts and covered areas of the runs that have some, or why they cannot be read
    pub(super) edits: HashMap<String, Result<Edits, String>>,
}

impl Recorder {
    pub fn new(root: PathBuf, seal: Seal, limit: u64, lookback_ms: u64) -> Self {
        Self {
            root,
            seal,
            limit,
            lookback_ms,
            used: 0,
            epoch: 0,
            runs: Vec::new(),
            live: None,
            kept: Vec::new(),
            kept_rev: 0,
            ended: None,
            boot_id: new_boot_id(),
            identity: None,
            disk: Arc::default(),
            edits: HashMap::new(),
        }
    }

    pub fn disk(&self) -> Arc<Disk> {
        self.disk.clone()
    }

    /// Reading it can wait for the disk, so the app does that before it holds the recorder.
    pub fn set_identity(&mut self, identity: Identity) {
        self.identity = Some(identity);
    }

    /// Hears from the writer what it could not write. Capture ends then, and a picture that is not on the disk is not
    /// claimed.
    pub fn settle(&mut self, now: Clock) {
        let news = self.disk.take_news();
        if news.is_empty() {
            return;
        }
        for failure in news {
            if let Failure::Picture { run, n } = failure {
                if let Some(run) = self.runs.iter_mut().find(|r| r.id == run) {
                    self.used = self.used.saturating_sub(run.lose(&[n]));
                }
            }
        }
        self.stop(End::WriteFailed, now);
    }

    /// Reads back what an earlier start of the app left, whether it was closed or crashed. Capture stays off.
    pub fn load(&mut self, now: Clock, wall_ms: i64) {
        let folders = children(&self.root.join(FOOTAGE));
        let folders = folders.into_iter().filter(|(id, _)| valid_id(id));
        self.runs
            .extend(load_runs(folders.collect(), self.seal, now, wall_ms));
        self.runs.sort_by_key(|run| run.origin_ms);
        self.load_kept();
        self.take_over_old(now, wall_ms);
        self.count_bytes();
        self.expire(now, wall_ms);
        self.load_edits();
    }

    pub(super) fn count_bytes(&mut self) {
        let segments = self.runs.iter().flat_map(|run| &run.segments);
        self.used = segments.map(|segment| segment.bytes).sum();
    }

    /// Goes back to the former limit for someone who holds more than this one allows, which only footage from then
    /// can. Without that the next picture would delete their buffer, and capture would end as full. Asked after `load`.
    /// Log lines take a full disk a little past its limit, so it has to be past it by more than a picture.
    pub fn allow_for_what_is_held(&mut self, former: u64) {
        if self.used > self.limit.saturating_add(self.picture_room()) {
            self.limit = former;
        }
    }

    /// What is left free for the next picture.
    fn picture_room(&self) -> u64 {
        ROOM_BYTES.min(self.limit / 4)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn used(&self) -> u64 {
        self.used
    }

    /// Changes whenever something kept does.
    pub fn kept_rev(&self) -> u64 {
        self.kept_rev
    }

    pub fn limit(&self) -> u64 {
        self.limit
    }

    pub fn ended(&self) -> Option<End> {
        self.ended
    }

    pub fn dismiss(&mut self) {
        self.ended = None;
    }

    pub fn set_lookback(&mut self, lookback_ms: u64) {
        self.lookback_ms = lookback_ms;
    }

    /// The run being written, while capture is on.
    pub(super) fn live_run(&self) -> Option<&Run> {
        self.live.as_ref().and(self.runs.last())
    }

    pub fn run_id(&self) -> Option<String> {
        self.live_run().map(|run| run.id.clone())
    }

    pub(super) fn live_at(&self, now: Clock) -> u64 {
        self.runs.last().map_or(0, |run| run.at(now))
    }

    /// Nothing is being captured and nothing is waiting to be deleted.
    pub fn is_idle(&self) -> bool {
        self.live.is_none() && self.loose().next().is_none()
    }

    /// The segments that nothing kept needs.
    fn loose(&self) -> impl Iterator<Item = (&Run, &Segment)> {
        let runs = self.runs.iter();
        runs.flat_map(|run| run.segments.iter().map(move |segment| (run, segment)))
            .filter(|(run, segment)| !self.is_kept(&run.id, segment.seq))
    }

    pub fn active(&self, now: Clock) -> Option<Active> {
        let (live, run) = self.live.as_ref().zip(self.runs.last())?;
        let t = run.at(now);
        Some(Active {
            id: run.id.clone(),
            surface: run.surface.clone(),
            started_at: run.started_at,
            paused: live.paused,
            missing: live.missing,
            private_app: live.private_app.clone(),
            frames: live.frames,
            since_frame_ms: live.run_ms.map(|last| t.saturating_sub(last)),
            keeping: self.keeping(now),
        })
    }

    /// Segments of one run, in order, as far as they are on the disk. What is still on its way there, or did not get
    /// there, is not captured.
    pub(super) fn on_disk<'a>(
        &self,
        run: &str,
        segments: Vec<&'a Segment>,
    ) -> Vec<Cow<'a, Segment>> {
        let first = self.disk.first_unwritten(run);
        let mut out = Vec::new();
        for segment in segments {
            let cut = segment.entries.iter().position(
                |entry| matches!(entry, Entry::Frame { n, .. } if first.is_some_and(|k| *n >= k)),
            );
            let Some(cut) = cut else {
                out.push(Cow::Borrowed(segment));
                continue;
            };
            let mut segment = segment.clone();
            segment.entries.truncate(cut);
            out.push(Cow::Owned(segment));
            break;
        }
        out
    }

    /// How much could be saved right now.
    pub fn buffered_ms(&self, now: Clock) -> u64 {
        self.runs
            .iter()
            .map(|run| {
                let segments = self.on_disk(&run.id, recent(run, self.lookback_ms, now));
                captured_ms(&coverage(segments.iter().map(|segment| &**segment)))
            })
            .sum()
    }

    /// `source` is what the user picked, as the platform names it. Only a salted hash of it is written down.
    pub fn start(
        &mut self,
        surface: Surface,
        source: &str,
        now: Clock,
        started_at: i64,
    ) -> Result<(), String> {
        if self.live.is_some() {
            return Err("Capture is already on.".to_string());
        }
        // What the writer could not write before is not a reason to end this capture.
        self.settle(now);
        if !self.make_room() {
            return Err(
                "What you kept fills the space set aside for it. Delete something first."
                    .to_string(),
            );
        }
        let refused = |error: io::Error| format!("Could not start the buffer: {error}");
        let identity = match self.identity.take() {
            Some(identity) => identity,
            None => Identity::load(&self.root, self.seal).map_err(refused)?,
        };
        let origin = Origin {
            device_id: identity.device(),
            boot_id: self.boot_id.clone(),
            surface_id: identity.surface(source, &self.boot_id),
            mono_ms: now.total_ms,
            interval_ms: FRAME_INTERVAL_MS,
        };
        self.identity = Some(identity);
        let id = free_name(started_at, |id| self.runs.iter().any(|run| run.id == id));
        let dir = self.root.join(FOOTAGE).join(&id);
        self.runs.push(Run {
            id,
            dir,
            started_at,
            surface,
            origin_ms: now.total_ms as i64,
            origin: Some(origin),
            clock: Some((1, started_at)),
            next_seq: 1,
            segments: Vec::new(),
        });
        self.epoch += 1;
        self.ended = None;
        self.live = Some(Live {
            log: None,
            paused: false,
            missing: None,
            private_app: None,
            why: Some(Why::Start),
            frames: 0,
            run_ms: None,
            last_tick: now,
            done_ms: None,
            due_ms: now.total_ms,
            burst_until_ms: now.total_ms + BURST_MS,
        });
        if let Err(error) = self.new_segment(0) {
            self.live = None;
            self.runs.pop();
            return Err(refused(error));
        }
        Ok(())
    }

    pub fn pause(&mut self, now: Clock) {
        if !self.live.as_ref().is_some_and(|live| !live.paused) {
            return;
        }
        self.epoch += 1;
        let t = self.live_at(now);
        if let Some(live) = self.write(Entry::Pause { t }) {
            live.paused = true;
            live.missing = None;
            live.private_app = None;
            live.run_ms = None;
            self.cut();
        }
    }

    pub fn resume(&mut self, now: Clock) {
        if !self.live.as_ref().is_some_and(|live| live.paused) {
            return;
        }
        self.epoch += 1;
        let t = self.live_at(now);
        if let Some(live) = self.write(Entry::Resume { t }) {
            live.paused = false;
            live.last_tick = now;
            live.hurry(now, Why::Resume);
        }
    }

    /// Turns capture off. What is in the buffer can still be saved until it is too old.
    pub fn stop(&mut self, reason: End, now: Clock) {
        if self.live.is_none() {
            return;
        }
        let t = self.live_at(now);
        if self.write(Entry::Stop { t, reason }).is_some() {
            self.finish(reason);
        }
    }

    fn finish(&mut self, reason: End) {
        self.epoch += 1;
        self.cut();
        self.settle_kept();
        self.live = None;
        // The user knows about their own stop. Anything else is said until it is dismissed.
        self.ended = (reason != End::User).then_some(reason);
    }

    /// Ends the current segment, so that what comes next is in a new one.
    pub(super) fn cut(&mut self) {
        if let Some(live) = &mut self.live {
            live.log = None;
        }
    }

    pub(super) fn new_segment(&mut self, t: u64) -> io::Result<()> {
        self.cut();
        let Some((live, run)) = self.live.as_mut().zip(self.runs.last_mut()) else {
            return Ok(());
        };
        let log = run.log_path(run.next_seq);
        let line = run.open(t, self.seal)?.bytes;
        self.used += line.len() as u64;
        live.log = Some(log.clone());
        self.disk.push(Job::Line {
            log,
            line,
            first: true,
        });
        self.keep_new_segment(t);
        Ok(())
    }

    /// Says again why there are no pictures, for a segment that has to make sense without the ones before it.
    pub(super) fn repeat_gap(&mut self, now: Clock) {
        let t = self.live_at(now);
        let gap = self.live.as_ref().and_then(|live| match live.missing {
            _ if live.paused => Some(Entry::Pause { t }),
            missing => missing.map(|reason| Entry::Miss { t, reason }),
        });
        if let Some(gap) = gap {
            self.write(gap);
        }
    }

    /// Adds an entry. If that fails capture is over: the buffer could not say what it holds.
    fn write(&mut self, entry: Entry) -> Option<&mut Live> {
        self.write_with(entry, None)
    }

    /// Like `write`, for a picture with its sealed file, which the writer puts there before the entry that names it.
    fn write_with(&mut self, entry: Entry, sealed: Option<Vec<u8>>) -> Option<&mut Live> {
        let t = entry.t();
        let open = self.live.as_ref()?.log.is_some();
        let segment = self.runs.last().and_then(|run| run.segments.last());
        let has_room = open && segment.is_some_and(|s| t < s.start() + SEGMENT_MS);
        let ready = if has_room {
            Ok(())
        } else {
            self.new_segment(t)
        };
        let log = self.live.as_ref()?.log.clone();
        let written = ready.and_then(|()| {
            let (Some(run), Some(log)) = (self.runs.last_mut(), log) else {
                return Err(io::ErrorKind::NotFound.into());
            };
            let n = match entry {
                Entry::Frame { n, .. } => n,
                _ => 0,
            };
            let line = run.append(entry, self.seal)?;
            self.used += line.bytes.len() as u64;
            let job = match sealed {
                None => Job::Line {
                    log,
                    line: line.bytes,
                    first: false,
                },
                Some(sealed) => {
                    self.used += sealed.len() as u64;
                    Job::Picture(Box::new(Picture {
                        file: run.picture(n).0,
                        sealed,
                        log,
                        line: line.bytes,
                        run: run.id.clone(),
                        n,
                        t,
                        context: line.context,
                        seal: self.seal,
                    }))
                }
            };
            self.disk.push(job);
            Ok(())
        });
        if written.is_err() {
            self.finish(End::WriteFailed);
        }
        self.live.as_mut()
    }

    /// Milliseconds until the next picture of run `id`. `Some(None)` while paused, `None` once it is over.
    pub fn next_frame(&self, id: &str, now: Clock) -> Option<Option<u64>> {
        self.live_run().filter(|run| run.id == id)?;
        let live = self.live.as_ref()?;
        Some((!live.paused).then(|| live.due_ms.saturating_sub(now.total_ms)))
    }

    /// Asks for a picture of this moment. False if none can be taken.
    pub fn hurry(&mut self, now: Clock, why: Why) -> bool {
        let live = self.live.as_mut().filter(|live| !live.paused);
        live.map(|live| {
            live.due_ms = now.total_ms;
            live.why = Some(why);
        })
        .is_some()
    }

    /// Something else is on the screen than a moment ago, so a picture of it is taken early: at once, or if there just
    /// was one, a little later. It is put off and never left out, so what stays on the screen is always seen.
    pub fn context_changed(&mut self, now: Clock) {
        let Some(live) = self.live.as_mut().filter(|live| !live.paused) else {
            return;
        };
        let after_last = live.done_ms.map_or(0, |done| done + BURST_INTERVAL_MS);
        let due = now.total_ms.max(after_last);
        if due < live.due_ms {
            live.due_ms = due;
            // A picture the user is waiting for, or the first of a stretch, is still that.
            live.why.get_or_insert(Why::Context);
        }
    }

    /// Other apps are not to be captured from now on. A picture being taken under the old choice is thrown away.
    pub fn exclusions_changed(&mut self, now: Clock) {
        self.epoch += 1;
        self.context_changed(now);
    }

    /// Whether the picture asked for at `asked` is in, or will not come.
    pub fn is_settled(&self, asked: Clock) -> bool {
        let waiting = self.live.as_ref().filter(|live| !live.paused);
        !waiting.is_some_and(|live| live.done_ms < Some(asked.total_ms))
    }

    /// Notices that the clock of the computer was set. The next entry then begins a new segment, whose first line has
    /// the new mapping, so times before and after stay right.
    fn check_clock(&mut self, now: Clock, wall_ms: i64) {
        let t = self.live_at(now) as i64;
        let Some(run) = self.runs.last_mut() else {
            return;
        };
        let zero = wall_ms - t;
        if let Some((revision, mapped)) = run.clock {
            if (zero - mapped).abs() >= CLOCK_STEP_MS {
                run.clock = Some((revision + 1, zero));
                self.cut();
            }
        }
    }

    /// Call before reading the screen. Returns what `end_tick` needs, or nothing if no picture may be taken.
    pub fn begin_tick(&mut self, now: Clock, wall_ms: i64) -> Option<Tick> {
        self.settle(now);
        self.live.as_ref().filter(|live| !live.paused)?;
        self.check_clock(now, wall_ms);
        let live = self.live.as_mut().filter(|live| !live.paused)?;
        let passed = now.total_ms.saturating_sub(live.last_tick.total_ms);
        let awake = now.awake_ms.saturating_sub(live.last_tick.awake_ms);
        live.last_tick = now;
        let why = live.why.take().unwrap_or(Why::Interval);
        let step = if now.total_ms < live.burst_until_ms {
            BURST_INTERVAL_MS
        } else {
            FRAME_INTERVAL_MS
        };
        // On the grid, or on a new one when this tick is more than a picture late.
        let grid = live.due_ms + step;
        live.due_ms = if now.total_ms < grid {
            grid
        } else {
            now.total_ms + step
        };
        if passed.saturating_sub(awake) >= ASLEEP_MS {
            self.miss(Miss::Asleep, now);
        } else if passed > LATE_MS {
            self.miss(Miss::Stalled, now);
        }
        self.make_room();
        let (live, run) = self.live.as_ref().zip(self.runs.last())?;
        Some(Tick {
            epoch: self.epoch,
            now,
            wall_ms,
            why,
            context: run.picture(live.frames + 1).1,
            room: self
                .limit
                .saturating_sub(self.used + self.disk.stuck_bytes()),
            seal: self.seal,
        })
    }

    /// Whether a picture is still wanted: nothing was paused, resumed or stopped since `begin_tick`.
    pub fn wants(&self, tick: &Tick) -> bool {
        tick.epoch == self.epoch
    }

    /// Keeps a picture, unless capture was paused, resumed or stopped after `begin_tick`. `saved` is what `Tick::save`
    /// returned.
    pub fn end_tick(&mut self, tick: Tick, grab: Grab, saved: Result<Stored, Unsaved>) {
        self.settle(tick.now);
        if self.wants(&tick) {
            match grab {
                Grab::Miss(reason) => self.miss(reason, tick.now),
                Grab::Private(app) => {
                    self.miss(Miss::Private, tick.now);
                    if let Some(live) = &mut self.live {
                        live.private_app = Some(app);
                    }
                }
                Grab::Gone => self.stop(End::WindowClosed, tick.now),
                Grab::Frame {
                    width,
                    height,
                    seen,
                    ..
                } => self.keep(&tick, (width, height), seen, saved),
            }
            if let Some(live) = &mut self.live {
                live.done_ms = Some(tick.now.total_ms);
            }
        }
    }

    fn miss(&mut self, reason: Miss, now: Clock) {
        // One entry holds until something else happens, so a night behind the lock screen is one line.
        if self.live.as_ref().and_then(|live| live.missing) == Some(reason) {
            return;
        }
        let t = self.live_at(now);
        if let Some(live) = self.write(Entry::Miss { t, reason }) {
            live.missing = Some(reason);
            live.private_app = None;
            live.run_ms = None;
        }
    }

    fn keep(
        &mut self,
        tick: &Tick,
        (width, height): (u32, u32),
        seen: Seen,
        saved: Result<Stored, Unsaved>,
    ) {
        let Some((live, run)) = self.live.as_ref().zip(self.runs.last()) else {
            return;
        };
        let (t, n) = (run.at(tick.now), live.frames + 1);
        let Stored { sealed, digest } = match saved {
            Ok(stored) => stored,
            Err(Unsaved::NoRoom) => return self.stop(End::StorageFull, tick.now),
            Err(Unsaved::Failed) => return self.stop(End::WriteFailed, tick.now),
        };
        // The disk has not taken the last ones yet. This one is let go, and its time is a gap.
        if !self.disk.has_room_for_a_picture() {
            return self.miss(Miss::Lost, tick.now);
        }
        let bytes = sealed.len() as u64;
        let took = seen.read_ms.saturating_sub(tick.now.total_ms);
        let entry = Entry::Frame {
            t,
            n,
            width,
            height,
            bytes,
            shot: Some(Shot {
                wall_ms: tick.wall_ms,
                took_ms: u32::try_from(took).unwrap_or(u32::MAX),
                why: tick.why,
                digest,
                visible: seen.visible,
                withheld: seen.withheld,
            }),
        };
        if let Some(live) = self.write_with(entry, Some(sealed)) {
            live.frames = n;
            live.missing = None;
            live.private_app = None;
            live.run_ms = Some(t);
        }
    }

    /// Deletes the oldest of the buffer until there is room for another picture. Never touches anything kept.
    fn make_room(&mut self) -> bool {
        let room = self.picture_room();
        while self.used + self.disk.stuck_bytes() + room > self.limit {
            let writing = self.live.as_ref().is_some_and(|live| live.log.is_some());
            let newest = self.live_run().filter(|_| writing);
            let newest = newest.map(|run| (run.id.clone(), run.next_seq - 1));
            let mut loose = self.loose().map(|(run, s)| (run.id.clone(), s.seq));
            let Some((run, seq)) = loose.find(|found| Some(found) != newest.as_ref()) else {
                return false;
            };
            drop(loose);
            if !self.delete_segment(&run, seq) {
                return false;
            }
        }
        true
    }

    /// Deletes one segment. The one being written can go too: the next entry opens a new one.
    pub(super) fn delete_segment(&mut self, run: &str, seq: u32) -> bool {
        let live = self.live_run();
        if live.is_some_and(|live| live.id == run && live.next_seq == seq + 1) {
            self.cut();
        }
        let Some(run) = self.runs.iter_mut().find(|r| r.id == run) else {
            return false;
        };
        let Some((segment, files)) = run.take(seq) else {
            return true;
        };
        self.used = self.used.saturating_sub(segment.bytes);
        self.disk.push(Job::Delete(files));
        // What belonged to a log that could not be read is only known to be left over once that one is gone.
        if !segment.readable() && run.segments.iter().all(Segment::readable) {
            self.disk.push(Job::Sweep {
                dir: run.dir.clone(),
                known: run.known_files(),
            });
        }
        true
    }

    /// Deletes what is older than the buffer is long and what has reached its date. True if anything went.
    pub fn expire(&mut self, now: Clock, wall_ms: i64) -> bool {
        let forgotten = self.expire_kept(now, wall_ms);
        let oldest = now.total_ms as i64 - self.lookback_ms as i64;
        let newest = now.total_ms as i64 + CLOCK_SLACK_MS;
        let deleted = self.delete_loose(|run, segment| {
            let end = run.origin_ms + segment.end() as i64;
            !segment.readable() || end < oldest || end > newest
        });
        forgotten || deleted
    }

    /// Deletes everything that nothing kept needs, whatever its age.
    pub fn discard(&mut self) {
        self.delete_loose(|_, _| true);
    }

    fn delete_loose(&mut self, which: impl Fn(&Run, &Segment) -> bool) -> bool {
        let found: Vec<(String, u32)> = self
            .loose()
            .filter(|(run, segment)| which(run, segment))
            .map(|(run, segment)| (run.id.clone(), segment.seq))
            .collect();
        let mut deleted = false;
        for (run, seq) in &found {
            deleted |= self.delete_segment(run, *seq);
        }
        self.drop_empty_runs();
        deleted
    }

    pub(super) fn drop_empty_runs(&mut self) {
        let live = self.run_id();
        self.runs.retain(|run| {
            let stays = !run.segments.is_empty() || live.as_ref() == Some(&run.id);
            if !stays {
                // The edits only go once the footage is gone, never before.
                let edits = edits_path(&self.root, &run.id);
                self.disk.push(Job::Delete(vec![run.dir.clone(), edits]));
                self.edits.remove(&run.id);
            }
            stays
        });
    }

    /// Makes the first seconds of a session show up, however short it is.
    pub(super) fn burst(&mut self, now: Clock) {
        if let Some(live) = self.live.as_mut().filter(|live| !live.paused) {
            live.hurry(now, Why::Session);
        }
    }
}

impl Live {
    fn hurry(&mut self, now: Clock, why: Why) {
        self.due_ms = now.total_ms;
        self.why = Some(why);
        self.burst_until_ms = now.total_ms + BURST_MS;
    }
}

/// The segments of a run with anything from the last `within_ms`.
pub(super) fn recent(run: &Run, within_ms: u64, now: Clock) -> Vec<&Segment> {
    let from = now.total_ms as i64 - within_ms as i64 - run.origin_ms;
    let segments = run.segments.iter();
    segments
        .filter(|s| s.readable() && s.end() as i64 >= from)
        .collect()
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
