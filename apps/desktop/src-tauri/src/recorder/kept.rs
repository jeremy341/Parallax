//! What stays when the buffer moves on: clips the user saved, stretches they chose to keep, and sessions of project
//! work that the tracker saw.
//!
//! Keeping something copies no footage. It names segments, and `replay.rs` leaves those alone.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::footage::{
    captured_ms, coverage, remove_file, Clock, ClockMap, Cover, End, Entry, Miss, Origin, Run,
    Segment, Shot, Stretch, Surface,
};
use super::identity::digest;
use super::names::{children, new_name, valid_id};
use super::replay::{recent, Recorder};
use super::seal::Seal;

/// A session is kept from this long before the first sign of project work until this long after the last one. The
/// counting rule looks ten minutes around an event too, so the time it counts is on the footage.
pub(super) const AROUND_WORK_MS: i64 = 10 * 60_000;
/// Sessions are kept without anyone asking, so they go after a week unless the user says otherwise.
pub(super) const EXPIRE_MS: i64 = 7 * 24 * 3_600_000;
/// How long before that the user is told.
pub(super) const WARN_MS: i64 = 24 * 3_600_000;
const KEPT: &str = "kept";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeptKind {
    /// Saved out of the buffer by the user
    Clip,
    /// Kept from the moment the user asked until they said stop
    Manual,
    /// Project work that the tracker saw
    Session,
}

/// The file of one kept thing. It can be read without the keys, so that what no longer opens still expires and can
/// still be deleted. Only the project names in it are sealed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct KeptFile {
    version: u32,
    kind: KeptKind,
    run: String,
    first: u32,
    last: u32,
    created_at: i64,
    /// Stays until the user deletes it.
    forever: bool,
    /// Still growing. If this is read back after a start of the app, the end was not a planned one.
    open: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    projects: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(super) struct Kept {
    id: String,
    file: KeptFile,
    projects: BTreeSet<String>,
    /// Segments that begin up to this time of the run belong to it too.
    until_ms: i64,
    /// `kept_rev` at its last change, so that an older copy on its way to the disk does not replace a newer one.
    version: u64,
    /// Its file does not say the latest yet. The house writes it.
    unwritten: bool,
}

impl Kept {
    fn holds(&self, run: &str, seq: u32) -> bool {
        self.file.run == run && (self.file.first..=self.file.last).contains(&seq)
    }
}

/// The file of a kept thing that changed while capture went on. Writing it can take seconds, so the house does that
/// without holding the recorder, and then puts it in place.
pub struct Unwritten {
    id: String,
    version: u64,
    tmp: PathBuf,
    bytes: Vec<u8>,
    written: bool,
}

impl Unwritten {
    /// Onto the disk, beside the file it will replace.
    pub fn write(mut self) -> Self {
        let write = File::create(&self.tmp).and_then(|mut file| {
            file.write_all(&self.bytes)?;
            file.sync_data()
        });
        self.written = write.is_ok();
        self
    }
}

/// Something being kept while it happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keeping {
    pub kind: KeptKind,
    pub projects: Vec<String>,
}

/// Sessions that are deleted soon unless the user keeps them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expiring {
    pub count: u32,
    /// When the first of them goes, in Unix milliseconds
    pub next_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recording {
    pub id: String,
    pub kind: KeptKind,
    pub projects: Vec<String>,
    /// Unix milliseconds. Nothing if the footage cannot be read.
    pub started_at: Option<i64>,
    pub surface: Option<Surface>,
    pub frames: u32,
    pub length_ms: u64,
    pub captured_ms: u64,
    pub bytes: u64,
    /// Unix milliseconds. Nothing if it stays until it is deleted.
    pub expires_at: Option<i64>,
    /// More is still being added.
    pub ongoing: bool,
    /// Set when capture itself ended there, or the footage cannot be read.
    pub end: Option<End>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub n: u32,
    pub t_ms: u64,
    /// What else the log says about it. Nothing for footage from before that was written down.
    #[serde(flatten)]
    pub shot: Option<Shot>,
}

/// Where the footage is from and how its times map to the clocks, for checking a claim against it later.
#[derive(Debug, Clone, Serialize)]
pub struct Source {
    /// Which switching on of capture it is from. Things kept from the same one share pictures.
    pub capture_id: String,
    /// The start of this recording, in milliseconds since that switching on
    pub offset_ms: u64,
    /// `mono_ms` in it is when capture was switched on, so a picture is at `mono_ms + offset_ms + t_ms`.
    #[serde(flatten)]
    pub origin: Origin,
    pub clocks: Vec<ClockAt>,
}

/// From `t_ms` on this mapping holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClockAt {
    pub t_ms: u64,
    #[serde(flatten)]
    pub map: ClockMap,
}

/// How well capture went. With `Recording::captured_ms` the first three add up to the length.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Health {
    pub paused_ms: u64,
    /// Around a start, pause or stop, where only one side has a picture
    pub edge_ms: u64,
    /// Every other gap. The stretches say why.
    pub missing_ms: u64,
    pub longest_gap_ms: u64,
    /// The longest it took to read the pixels of a picture
    pub slowest_ms: u32,
    /// Pictures of a window that was less than half visible on the screen
    pub covered: u32,
    /// Pictures in which a window that refuses capture was left out
    pub withheld: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Playback {
    pub recording: Recording,
    pub frames: Vec<Frame>,
    pub stretches: Vec<Stretch>,
    pub source: Option<Source>,
    pub health: Health,
}

/// A sealed picture and what it takes to open it, so that opening it does not hold the recorder.
pub struct Picture {
    file: PathBuf,
    context: String,
    digest: Option<String>,
    seal: Seal,
}

impl Picture {
    pub fn open(&self) -> Result<Vec<u8>, String> {
        let jpeg = fs::read(&self.file)
            .and_then(|sealed| (self.seal.open)(&sealed, &self.context))
            .map_err(|_| "This picture is missing or cannot be opened.".to_string())?;
        match &self.digest {
            Some(known) if *known != digest(&jpeg) => {
                Err("This is not the picture that was taken: it does not match the log.".into())
            }
            _ => Ok(jpeg),
        }
    }
}

impl Recorder {
    pub(super) fn load_kept(&mut self) {
        for (name, path) in children(&self.root.join(KEPT)) {
            let id = name.strip_suffix(".json").filter(|id| valid_id(id));
            let json = fs::read(&path).unwrap_or_default();
            let Some((id, file)) = id.zip(serde_json::from_slice::<KeptFile>(&json).ok()) else {
                // Left by a crash between creating a file and filling it. Anything else is not ours to delete.
                if json.is_empty() || name.ends_with(".tmp") {
                    let _ = fs::remove_file(path);
                }
                continue;
            };
            let names = (self.seal.open)(&file.projects, id).ok();
            let run = self.runs.iter().find(|run| run.id == file.run);
            let last = run.and_then(|run| run.segments.iter().find(|s| s.seq == file.last));
            self.kept.push(Kept {
                id: id.to_string(),
                projects: names
                    .and_then(|json| serde_json::from_slice(&json).ok())
                    .unwrap_or_default(),
                until_ms: last.map_or(0, |segment| segment.end() as i64),
                file,
                version: 0,
                unwritten: false,
            });
        }
    }

    pub(super) fn is_kept(&self, run: &str, seq: u32) -> bool {
        self.kept.iter().any(|kept| kept.holds(run, seq))
    }

    fn is_ongoing(&self, kept: &Kept, now: Clock) -> bool {
        let live = self.live_run().filter(|run| run.id == kept.file.run);
        kept.file.open && live.is_some_and(|run| kept.until_ms >= run.at(now) as i64)
    }

    pub(super) fn keeping(&self, now: Clock) -> Vec<Keeping> {
        let ongoing = self.kept.iter().filter(|kept| self.is_ongoing(kept, now));
        ongoing
            .map(|kept| Keeping {
                kind: kept.file.kind,
                projects: kept.projects.iter().cloned().collect(),
            })
            .collect()
    }

    /// Whatever is still being kept at `t` keeps the newest segment too, and what is not has ended.
    pub(super) fn keep_new_segment(&mut self, t: u64) {
        let Some((id, seq)) = self.newest() else {
            return;
        };
        for i in 0..self.kept.len() {
            let kept = &mut self.kept[i];
            if kept.file.run != id || !kept.file.open {
                continue;
            }
            if kept.until_ms >= t as i64 {
                kept.file.last = seq;
            } else {
                kept.file.open = false;
            }
            self.change_later(i);
        }
    }

    fn newest(&self) -> Option<(String, u32)> {
        let run = self.live_run()?;
        Some((run.id.clone(), run.next_seq - 1))
    }

    /// Capture is over, so nothing grows any more.
    pub(super) fn settle_kept(&mut self) {
        let id = self.run_id();
        for i in 0..self.kept.len() {
            let is_growing = self.kept[i].file.open && Some(&self.kept[i].file.run) == id.as_ref();
            if is_growing {
                self.kept[i].file.open = false;
            }
            if is_growing || self.kept[i].unwritten {
                let _ = self.write_kept(i);
            }
        }
    }

    /// Cuts the last `within_ms` out of the buffer. Returns how much of it was captured.
    ///
    /// Whole segments are kept, so a clip can begin up to a minute earlier than asked. It ends now. Capture that was
    /// turned off and on again in that time makes one clip for each.
    pub fn save(&mut self, within_ms: u64, now: Clock, wall_ms: i64) -> Result<u64, String> {
        self.cut();
        let mut found = Vec::new();
        for run in &self.runs {
            let segments = recent(run, within_ms, now);
            let mut with_pictures = segments.iter().filter(|s| s.frames().next().is_some());
            if let Some(first) = with_pictures.next() {
                let last = with_pictures.next_back().unwrap_or(first);
                let captured = captured_ms(&coverage(segments.iter().copied()));
                found.push((run.id.clone(), (first.seq, last.seq), captured));
            }
        }
        if found.is_empty() {
            let why = if self.live.is_some() {
                "Nothing was captured in that time, so there is nothing to save."
            } else {
                "Capture was off in that time, so there is nothing to save."
            };
            return Err(why.to_string());
        }
        let mut captured = 0;
        for (run, segments, ms) in found {
            self.add_kept(KeptKind::Clip, run, segments, None, None, wall_ms)
                .map_err(|error| format!("Could not save the clip: {error}"))?;
            captured += ms;
        }
        Ok(captured)
    }

    /// Keeps everything from now on, until it is turned off again or capture stops.
    pub fn hold(&mut self, on: bool, now: Clock, wall_ms: i64) -> Result<(), String> {
        let failed = |error: io::Error| format!("Could not keep it: {error}");
        let open = self
            .kept
            .iter()
            .position(|kept| kept.file.kind == KeptKind::Manual && self.is_ongoing(kept, now));
        if on && open.is_none() {
            self.new_segment(self.live_at(now)).map_err(failed)?;
            self.repeat_gap(now);
            let (run, seq) = self
                .newest()
                .ok_or_else(|| "Turn capture on first.".to_string())?;
            let until = Some(i64::MAX);
            self.add_kept(KeptKind::Manual, run, (seq, seq), until, None, wall_ms)
                .map_err(failed)?;
        } else if let Some(i) = open.filter(|_| !on) {
            self.kept[i].file.open = false;
            self.write_kept(i).map_err(failed)?;
            self.cut();
        }
        Ok(())
    }

    /// The tracker saw work on a project. Keeps the footage around that moment, as far as there is any, and goes on
    /// keeping while more such signs come. Seeing the same sign twice changes nothing. True if a session began.
    pub fn work(&mut self, project: &str, at_ms: i64, now: Clock, wall_ms: i64) -> bool {
        let at = now.total_ms as i64 - (wall_ms - at_ms);
        let mut began = false;
        for i in 0..self.runs.len() {
            let run = &self.runs[i];
            let is_live = self.live_run().is_some_and(|live| live.id == run.id);
            let from = at - run.origin_ms - AROUND_WORK_MS;
            let until = at - run.origin_ms + AROUND_WORK_MS;
            // The newest segment of a live run goes on until now, whatever its last entry is.
            let ends_after = |s: &&Segment| {
                let goes_on = is_live && s.seq + 1 == run.next_seq;
                s.readable() && (goes_on || s.end() as i64 >= from)
            };
            let begins_before = |s: &&Segment| s.readable() && s.start() as i64 <= until;
            let first = run.segments.iter().find(ends_after);
            let last = run.segments.iter().rfind(begins_before);
            let Some((first, last)) = first.zip(last).map(|(a, b)| (a.seq, b.seq)) else {
                continue;
            };
            if first > last {
                continue;
            }
            let id = run.id.clone();
            let goes_on_from = self.kept.iter().position(|kept| {
                kept.file.kind == KeptKind::Session
                    && kept.file.run == id
                    && from <= kept.until_ms
                    && first <= kept.file.last + 1
                    && last + 1 >= kept.file.first
            });
            // If it cannot be written, the footage is still in the buffer and the house tries again.
            if let Some(k) = goes_on_from {
                let kept = &mut self.kept[k];
                let before = kept.file.clone();
                kept.until_ms = kept.until_ms.max(until);
                kept.file.first = before.first.min(first);
                kept.file.last = before.last.max(last);
                kept.file.open |= is_live;
                let is_new = kept.projects.insert(project.to_string());
                if is_new || kept.file != before {
                    self.change_later(k);
                }
            } else {
                let until = is_live.then_some(until);
                let segments = (first, last);
                let added = self.new_kept(
                    KeptKind::Session,
                    id,
                    segments,
                    until,
                    Some(project),
                    wall_ms,
                );
                if added.is_ok() {
                    self.change_later(self.kept.len() - 1);
                    began |= is_live;
                }
            }
        }
        if began {
            self.burst(now);
        }
        began
    }

    /// Stops adding to sessions. What they have so far stays.
    pub fn end_sessions(&mut self) {
        for i in 0..self.kept.len() {
            if self.kept[i].file.kind == KeptKind::Session && self.kept[i].file.open {
                self.kept[i].file.open = false;
                let _ = self.write_kept(i);
            }
        }
        self.cut();
    }

    /// `until_ms`: set while it goes on growing. It is on the disk when this returns.
    pub(super) fn add_kept(
        &mut self,
        kind: KeptKind,
        run: String,
        segments: (u32, u32),
        until_ms: Option<i64>,
        project: Option<&str>,
        wall_ms: i64,
    ) -> io::Result<()> {
        let path = self.new_kept(kind, run, segments, until_ms, project, wall_ms)?;
        let written = self.write_kept(self.kept.len() - 1);
        if written.is_err() {
            self.kept.pop();
            let _ = fs::remove_file(path);
        }
        written
    }

    /// Adds it with an empty file, which says which id is taken. A crash before it is filled leaves nothing.
    fn new_kept(
        &mut self,
        kind: KeptKind,
        run: String,
        (first, last): (u32, u32),
        until_ms: Option<i64>,
        project: Option<&str>,
        wall_ms: i64,
    ) -> io::Result<PathBuf> {
        let folder = self.root.join(KEPT);
        let (id, path) = new_name(&folder, wall_ms, ".json", |path| {
            File::create_new(path).map(drop)
        })?;
        self.kept.push(Kept {
            id,
            file: KeptFile {
                version: 1,
                kind,
                run,
                first,
                last,
                created_at: wall_ms,
                forever: kind != KeptKind::Session,
                open: until_ms.is_some(),
                projects: Vec::new(),
            },
            projects: project.into_iter().map(str::to_string).collect(),
            until_ms: until_ms.unwrap_or(0),
            version: 0,
            unwritten: false,
        });
        Ok(path)
    }

    fn kept_path(&self, id: &str) -> PathBuf {
        self.root.join(KEPT).join(format!("{id}.json"))
    }

    /// What goes into the file of a kept thing.
    fn kept_bytes(&mut self, i: usize) -> io::Result<Vec<u8>> {
        let kept = &mut self.kept[i];
        if !kept.projects.is_empty() {
            let names = serde_json::to_vec(&kept.projects)?;
            kept.file.projects = (self.seal.close)(&names, &kept.id)?;
        }
        Ok(serde_json::to_vec(&kept.file)?)
    }

    /// Replaces the file in one step, so that a crash leaves the old one or the new one.
    fn write_kept(&mut self, i: usize) -> io::Result<()> {
        self.kept_rev += 1;
        self.kept[i].version = self.kept_rev;
        let path = self.kept_path(&self.kept[i].id);
        let bytes = self.kept_bytes(i)?;
        let new = path.with_extension("tmp");
        let mut file = File::create(&new)?;
        file.write_all(&bytes)?;
        file.sync_data()?;
        drop(file);
        fs::rename(new, path)?;
        self.kept[i].unwritten = false;
        Ok(())
    }

    /// Like `write_kept`, but left to the house, so that capture does not wait for the disk.
    fn change_later(&mut self, i: usize) {
        self.kept_rev += 1;
        self.kept[i].version = self.kept_rev;
        self.kept[i].unwritten = true;
    }

    pub(super) fn has_unwritten(&self) -> bool {
        self.kept.iter().any(|kept| kept.unwritten)
    }

    /// The changed files. Write each without holding the recorder, then give them to `put_in_place`.
    pub fn take_unwritten(&mut self) -> Vec<Unwritten> {
        let mut out = Vec::new();
        for i in 0..self.kept.len() {
            if !self.kept[i].unwritten {
                continue;
            }
            if let Ok(bytes) = self.kept_bytes(i) {
                let kept = &self.kept[i];
                let name = format!("{}.{}.tmp", kept.id, kept.version);
                out.push(Unwritten {
                    id: kept.id.clone(),
                    version: kept.version,
                    tmp: self.root.join(KEPT).join(name),
                    bytes,
                    written: false,
                });
            }
        }
        out
    }

    /// Only the latest version of something still kept takes the place of its file. What failed is tried again, and
    /// false says that something did.
    pub fn put_in_place(&mut self, written: Vec<Unwritten>) -> bool {
        let mut whole = true;
        for file in written {
            whole &= file.written;
            let latest = |kept: &Kept| kept.id == file.id && kept.version == file.version;
            let i = self.kept.iter().position(latest).filter(|_| file.written);
            match i {
                Some(i) if fs::rename(&file.tmp, self.kept_path(&file.id)).is_ok() => {
                    self.kept[i].unwritten = false;
                }
                found => {
                    whole &= found.is_none();
                    let _ = fs::remove_file(file.tmp);
                }
            }
        }
        whole
    }

    /// What the house does with them, at once.
    #[cfg(test)]
    pub fn write_unwritten(&mut self) {
        let written = self.take_unwritten().into_iter().map(Unwritten::write);
        let written = written.collect();
        assert!(self.put_in_place(written));
    }

    pub(super) fn position(&self, id: &str) -> Result<usize, String> {
        let found = self.kept.iter().position(|kept| kept.id == id);
        found.ok_or_else(|| "That recording no longer exists.".to_string())
    }

    pub fn set_forever(&mut self, id: &str, forever: bool) -> Result<(), String> {
        let i = self.position(id)?;
        let before = std::mem::replace(&mut self.kept[i].file.forever, forever);
        self.write_kept(i).map_err(|error| {
            self.kept[i].file.forever = before;
            format!("Could not change how long it is kept: {error}")
        })
    }

    /// Stops keeping something. Its footage is then like any other in the buffer.
    fn forget(&mut self, i: usize) -> io::Result<Kept> {
        self.kept_rev += 1;
        remove_file(&self.kept_path(&self.kept[i].id))?;
        Ok(self.kept.remove(i))
    }

    /// Forgets what has reached its date and what never got a picture. True if anything went.
    pub(super) fn expire_kept(&mut self, now: Clock, wall_ms: i64) -> bool {
        let mut changed = false;
        for i in (0..self.kept.len()).rev() {
            let kept = &self.kept[i];
            let is_due = self.expires_at(kept).is_some_and(|at| at <= wall_ms);
            if !self.is_ongoing(kept, now) && (is_due || self.is_empty(kept)) {
                changed |= self.forget(i).is_ok();
            }
        }
        changed
    }

    /// Deletes a kept thing with its footage at once, also what the buffer would still hold. Footage that something
    /// else kept shares stays.
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let kept = self
            .forget(self.position(id)?)
            .map_err(|error| format!("Could not delete the recording: {error}"))?;
        let mut whole = true;
        for seq in kept.file.first..=kept.file.last {
            let there = self
                .runs
                .iter()
                .any(|run| run.id == kept.file.run && run.segments.iter().any(|s| s.seq == seq));
            if there && !self.is_kept(&kept.file.run, seq) {
                whole &= self.delete_segment(&kept.file.run, seq);
            }
        }
        self.drop_empty_runs();
        if whole {
            Ok(())
        } else {
            Err("Some of its pictures are in use. They are deleted with the buffer.".to_string())
        }
    }

    pub(super) fn segments(&self, kept: &Kept) -> (Option<&Run>, Vec<&Segment>) {
        let run = self.runs.iter().find(|run| run.id == kept.file.run);
        let segments = run.into_iter().flat_map(|run| &run.segments);
        let own = segments.filter(|s| kept.holds(&kept.file.run, s.seq));
        (run, own.collect())
    }

    /// No picture was ever in it. Pictures that got lost, or that cannot be read, are still something to tell about.
    fn is_empty(&self, kept: &Kept) -> bool {
        let is_picture = |entry: &Entry| {
            let lost = Miss::Lost;
            matches!(entry, Entry::Frame { .. })
                || matches!(entry, Entry::Miss { reason, .. } if *reason == lost)
        };
        let (_, segments) = self.segments(kept);
        segments
            .iter()
            .all(|s| s.readable() && !s.entries.iter().any(is_picture))
    }

    fn expires_at(&self, kept: &Kept) -> Option<i64> {
        if kept.file.forever {
            return None;
        }
        let (_, segments) = self.segments(kept);
        let last = segments.iter().rfind(|s| s.readable());
        let ended_at = last.and_then(|segment| segment.wall(segment.end()));
        Some(ended_at.unwrap_or(kept.file.created_at) + EXPIRE_MS)
    }

    /// What is deleted within a day. A session that still goes on moves its date with it.
    pub fn expiring(&self, now: Clock, wall_ms: i64) -> Option<Expiring> {
        let ended = self.kept.iter().filter(|kept| !self.is_ongoing(kept, now));
        let dates = ended.filter_map(|kept| self.expires_at(kept));
        let soon: Vec<i64> = dates.filter(|at| at - wall_ms <= WARN_MS).collect();
        Some(Expiring {
            count: soon.len() as u32,
            next_at: *soon.iter().min()?,
        })
    }

    /// Everything kept, newest first.
    pub fn list(&self, now: Clock) -> Vec<Recording> {
        let all = self.kept.iter();
        let mut all: Vec<Recording> = all.map(|kept| self.describe(kept, now).recording).collect();
        all.sort_by(|a, b| (b.started_at, &b.id).cmp(&(a.started_at, &a.id)));
        all
    }

    pub fn playback(&self, id: &str, now: Clock) -> Result<Playback, String> {
        Ok(self.describe(&self.kept[self.position(id)?], now))
    }

    fn describe(&self, kept: &Kept, now: Clock) -> Playback {
        let (run, all) = self.segments(kept);
        let segments: Vec<&Segment> = all.iter().copied().filter(|s| s.readable()).collect();
        let start = segments.first().map_or(0, |s| s.start());
        let length_ms = segments.last().map_or(0, |s| s.end()).saturating_sub(start);
        let frames: Vec<Frame> = segments
            .iter()
            .flat_map(|s| &s.entries)
            .filter_map(|entry| match entry {
                Entry::Frame { t, n, shot, .. } => Some(Frame {
                    n: *n,
                    // A picture asked for just before this footage began is stamped before it.
                    t_ms: t.saturating_sub(start),
                    shot: shot.clone(),
                }),
                _ => None,
            })
            .collect();
        let mut stretches = coverage(segments.iter().copied());
        for stretch in &mut stretches {
            stretch.from_ms = stretch.from_ms.saturating_sub(start);
            stretch.to_ms = stretch.to_ms.saturating_sub(start);
        }
        let known = run.filter(|_| !segments.is_empty());
        let is_live = self.live_run().is_some_and(|live| live.id == kept.file.run);
        let source = known.and_then(|run| source(run, &segments));
        let end = match segments.last().and_then(|s| s.entries.last()) {
            None => Some(End::Damaged),
            Some(Entry::Stop { reason, .. }) => Some(*reason),
            _ => (kept.file.open && !is_live).then_some(End::Interrupted),
        };
        Playback {
            recording: Recording {
                id: kept.id.clone(),
                kind: kept.file.kind,
                projects: kept.projects.iter().cloned().collect(),
                started_at: segments.first().and_then(|s| s.wall(start)),
                surface: known.map(|run| run.surface.clone()),
                frames: frames.len() as u32,
                length_ms,
                captured_ms: captured_ms(&stretches),
                bytes: all.iter().map(|s| s.bytes).sum(),
                expires_at: self.expires_at(kept),
                ongoing: self.is_ongoing(kept, now),
                end,
            },
            health: health(&frames, &stretches),
            frames,
            stretches,
            source,
        }
    }

    /// Ids and numbers come from the page, so only a picture of that very recording is found.
    pub fn picture(&self, id: &str, n: u32) -> Result<Picture, String> {
        let (run, segments) = self.segments(&self.kept[self.position(id)?]);
        let shot = segments
            .iter()
            .flat_map(|s| &s.entries)
            .find_map(|entry| match entry {
                Entry::Frame { n: known, shot, .. } if *known == n => Some(shot),
                _ => None,
            });
        let (run, shot) = run
            .zip(shot)
            .ok_or_else(|| "That picture does not exist.".to_string())?;
        let (file, context) = run.picture(n);
        Ok(Picture {
            file,
            context,
            digest: shot.as_ref().map(|shot| shot.digest.clone()),
            seal: self.seal,
        })
    }
}

fn source(run: &Run, segments: &[&Segment]) -> Option<Source> {
    let start = segments.first()?.start();
    let mut clocks: Vec<ClockAt> = Vec::new();
    for segment in segments {
        let Some(map) = segment.clock() else {
            continue;
        };
        if clocks.last().map(|last| last.map.revision) != Some(map.revision) {
            let t_ms = segment.start() - start;
            clocks.push(ClockAt { t_ms, map });
        }
    }
    Some(Source {
        capture_id: run.id.clone(),
        offset_ms: start,
        origin: run.origin.clone()?,
        clocks,
    })
}

fn health(frames: &[Frame], stretches: &[Stretch]) -> Health {
    let mut health = Health::default();
    for stretch in stretches {
        let ms = stretch.to_ms - stretch.from_ms;
        match stretch.cover {
            Cover::Captured => continue,
            Cover::Paused => health.paused_ms += ms,
            Cover::Edge => health.edge_ms += ms,
            Cover::Dropped | Cover::Missing(_) => health.missing_ms += ms,
        }
        health.longest_gap_ms = health.longest_gap_ms.max(ms);
    }
    for shot in frames.iter().filter_map(|frame| frame.shot.as_ref()) {
        health.slowest_ms = health.slowest_ms.max(shot.took_ms);
        health.covered += u32::from(shot.visible.is_some_and(|percent| percent < 50));
        health.withheld += u32::from(shot.withheld);
    }
    health
}
