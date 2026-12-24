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
    captured_ms, coverage, remove_file, Clock, End, Entry, Miss, Run, Segment, Stretch, Surface,
};
use super::names::{children, new_name, valid_id};
use super::replay::{recent, Recorder};
use super::seal::Seal;

/// A session is kept from this long before the first sign of project work until this long after the last one. The
/// counting rule looks ten minutes around an event too, so the time it counts is on the footage.
pub(super) const AROUND_WORK_MS: i64 = 10 * 60_000;
/// Sessions are kept without anyone asking, so they go after a week unless the user says otherwise.
pub(super) const EXPIRE_MS: i64 = 7 * 24 * 3_600_000;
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
}

impl Kept {
    fn holds(&self, run: &str, seq: u32) -> bool {
        self.file.run == run && (self.file.first..=self.file.last).contains(&seq)
    }
}

/// Something being kept while it happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keeping {
    pub kind: KeptKind,
    pub projects: Vec<String>,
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
}

#[derive(Debug, Clone, Serialize)]
pub struct Playback {
    pub recording: Recording,
    pub frames: Vec<Frame>,
    pub stretches: Vec<Stretch>,
}

/// A sealed picture and what it takes to open it, so that opening it does not hold the recorder.
pub struct Picture {
    file: PathBuf,
    context: String,
    seal: Seal,
}

impl Picture {
    pub fn open(&self) -> Result<Vec<u8>, String> {
        fs::read(&self.file)
            .and_then(|sealed| (self.seal.open)(&sealed, &self.context))
            .map_err(|_| "This picture is missing or cannot be opened.".to_string())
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
    pub(super) fn keep_new_segment(&mut self, t: u64) -> io::Result<()> {
        let Some((id, seq)) = self.newest() else {
            return Ok(());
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
            self.write_kept(i)?;
        }
        Ok(())
    }

    fn newest(&self) -> Option<(String, u32)> {
        let run = self.live_run()?;
        Some((run.id.clone(), run.next_seq - 1))
    }

    /// Capture is over, so nothing grows any more.
    pub(super) fn settle_kept(&mut self) {
        let id = self.run_id();
        for i in 0..self.kept.len() {
            if self.kept[i].file.open && Some(&self.kept[i].file.run) == id.as_ref() {
                self.kept[i].file.open = false;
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
            return Err(
                "Nothing was captured in that time, so there is nothing to save.".to_string(),
            );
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
            // If it cannot be written, the footage is still in the buffer and the next sign tries again.
            if let Some(k) = goes_on_from {
                let kept = &mut self.kept[k];
                let before = kept.file.clone();
                kept.until_ms = kept.until_ms.max(until);
                kept.file.first = before.first.min(first);
                kept.file.last = before.last.max(last);
                kept.file.open |= is_live;
                let is_new = kept.projects.insert(project.to_string());
                if is_new || kept.file != before {
                    let _ = self.write_kept(k);
                }
            } else {
                let until = is_live.then_some(until);
                let segments = (first, last);
                let added = self.add_kept(
                    KeptKind::Session,
                    id,
                    segments,
                    until,
                    Some(project),
                    wall_ms,
                );
                began |= is_live && added.is_ok();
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

    /// `until_ms`: set while it goes on growing.
    pub(super) fn add_kept(
        &mut self,
        kind: KeptKind,
        run: String,
        (first, last): (u32, u32),
        until_ms: Option<i64>,
        project: Option<&str>,
        wall_ms: i64,
    ) -> io::Result<()> {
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
        });
        let written = self.write_kept(self.kept.len() - 1);
        if written.is_err() {
            self.kept.pop();
            let _ = fs::remove_file(path);
        }
        written
    }

    fn kept_path(&self, id: &str) -> PathBuf {
        self.root.join(KEPT).join(format!("{id}.json"))
    }

    /// Replaces the file in one step, so that a crash leaves the old one or the new one.
    fn write_kept(&mut self, i: usize) -> io::Result<()> {
        self.kept_rev += 1;
        let path = self.kept_path(&self.kept[i].id);
        let kept = &mut self.kept[i];
        if !kept.projects.is_empty() {
            let names = serde_json::to_vec(&kept.projects)?;
            kept.file.projects = (self.seal.close)(&names, &kept.id)?;
        }
        let new = path.with_extension("tmp");
        let mut file = File::create(&new)?;
        file.write_all(&serde_json::to_vec(&kept.file)?)?;
        file.sync_data()?;
        drop(file);
        fs::rename(new, path)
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
        let (run, segments) = self.segments(kept);
        let last = segments.iter().rfind(|s| s.readable());
        let ended_at = run
            .zip(last)
            .map(|(run, segment)| run.started_at + segment.end() as i64);
        Some(ended_at.unwrap_or(kept.file.created_at) + EXPIRE_MS)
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
        let length_ms = segments.last().map_or(0, |s| s.end()) - start;
        let frames: Vec<Frame> = segments
            .iter()
            .flat_map(|s| s.frames())
            .map(|(n, t)| Frame { n, t_ms: t - start })
            .collect();
        let mut stretches = coverage(segments.iter().copied());
        for stretch in &mut stretches {
            stretch.from_ms -= start;
            stretch.to_ms -= start;
        }
        let known = run.filter(|_| !segments.is_empty());
        let is_live = self.live_run().is_some_and(|live| live.id == kept.file.run);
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
                started_at: known.map(|run| run.started_at + start as i64),
                surface: known.map(|run| run.surface.clone()),
                frames: frames.len() as u32,
                length_ms,
                captured_ms: captured_ms(&stretches),
                bytes: all.iter().map(|s| s.bytes).sum(),
                expires_at: self.expires_at(kept),
                ongoing: self.is_ongoing(kept, now),
                end,
            },
            frames,
            stretches,
        }
    }

    /// Ids and numbers come from the page, so only a picture of that very recording is found.
    pub fn picture(&self, id: &str, n: u32) -> Result<Picture, String> {
        let (run, segments) = self.segments(&self.kept[self.position(id)?]);
        let is_in = |s: &&Segment| s.frames().any(|(known, _)| known == n);
        let (file, context) = run
            .filter(|_| segments.iter().any(is_in))
            .map(|run| run.picture(n))
            .ok_or_else(|| "That picture does not exist.".to_string())?;
        Ok(Picture {
            file,
            context,
            seal: self.seal,
        })
    }
}
