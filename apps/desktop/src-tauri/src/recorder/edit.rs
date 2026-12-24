//! Making parts of kept footage private: time cuts, covered areas, and deleting what was cut.
//!
//! Edits belong to the footage and not to one kept recording. A clip and a session often share the same minutes, and
//! what is private in one of them is private in the other.
//! They are kept sealed in `edits/<run>.bin`. If they cannot be read, nobody gets to see a review: showing one as if
//! there were no cuts would show what was cut.
//! `edit_review.rs` has the rules, `edit_picture.rs` paints areas over. Nothing here knows about Tauri.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::edit_picture::{paint_over, to_blocks};
use super::edit_review::Gap as Known;
use super::edit_review::{masks_on, Cut, Edits, Mask, Outcome, Range, Review, Shot, Source, Why};
use super::footage::{coverage, remove_file, Entry, Miss, Run, Segment};
use super::kept::Picture;
use super::names::children;
use super::replay::Recorder;
use super::seal::Seal;

const EDITS: &str = "edits";
const VERSION: u32 = 1;
const UNREADABLE: &str =
    "The cuts and covered areas of this recording cannot be read, so it is not shown as a reviewer would see it.";

#[derive(Serialize, Deserialize)]
struct EditsFile {
    version: u32,
    edits: Edits,
}

fn edits_path(root: &Path, run: &str) -> PathBuf {
    root.join(EDITS).join(format!("{run}.bin"))
}

fn edits_context(run: &str) -> String {
    format!("{run}/edits")
}

fn read_edits(root: &Path, run: &str, seal: Seal) -> Result<Edits, String> {
    let sealed = match fs::read(edits_path(root, run)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Edits::default()),
        sealed => sealed.map_err(|_| UNREADABLE.to_string())?,
    };
    (seal.open)(&sealed, &edits_context(run))
        .ok()
        .and_then(|json| serde_json::from_slice::<EditsFile>(&json).ok())
        .filter(|file| file.version == VERSION)
        .map(|file| file.edits)
        .ok_or_else(|| UNREADABLE.to_string())
}

/// Replaces the file in one step, so that a crash leaves the old edits or the new ones.
fn write_edits(root: &Path, run: &str, edits: &Edits, seal: Seal) -> Result<(), String> {
    let path = edits_path(root, run);
    let write = || -> io::Result<()> {
        if *edits == Edits::default() {
            return remove_file(&path);
        }
        let json = serde_json::to_vec(&EditsFile {
            version: VERSION,
            edits: edits.clone(),
        })?;
        let sealed = (seal.close)(&json, &edits_context(run))?;
        fs::create_dir_all(root.join(EDITS))?;
        let new = path.with_extension("tmp");
        let mut file = File::create(&new)?;
        file.write_all(&sealed)?;
        file.sync_data()?;
        drop(file);
        fs::rename(new, &path)
    };
    write().map_err(|error| format!("Could not save the change: {error}"))
}

/// The footage is gone, so the edits go too. Call it after the footage was deleted, never before.
pub(super) fn forget_edits(root: &Path, run: &str) {
    let _ = fs::remove_file(edits_path(root, run));
}

/// Removes edits of footage that is no longer there, and what a crash left half written.
pub(super) fn sweep_edits(root: &Path, runs: &[Run]) {
    for (name, path) in children(&root.join(EDITS)) {
        let known = |run: &Run| name.strip_suffix(".bin") == Some(run.id.as_str());
        if !runs.iter().any(known) {
            let _ = fs::remove_file(path);
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Change {
    Cut {
        range: Range,
    },
    Uncut {
        range: Range,
    },
    /// The area was drawn on the picture from `at_ms`, in its pixels.
    Cover {
        range: Range,
        at_ms: i64,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Uncover {
        mask: Mask,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct LeftOut {
    n: u32,
    why: Why,
}

/// What the user sees of their own edits, and beside it what a reviewer would get.
#[derive(Debug, Clone, Serialize)]
pub struct Edited {
    /// As the user asked for them. The ones in `review` reach to the pictures that stay.
    pub cuts: Vec<Cut>,
    pub masks: Vec<Mask>,
    pub left_out: Vec<LeftOut>,
    pub captured_ms: i64,
    /// Pictures inside a cut that are still on this computer
    pub cut_pictures: u32,
    pub most_covered: u8,
    pub review: Review,
}

/// A picture as a reviewer would get it. Opening it does not hold the recorder.
pub struct ReviewPicture {
    picture: Picture,
    shot: Shot,
    masks: Vec<Mask>,
}

impl ReviewPicture {
    pub fn open(&self) -> Result<Vec<u8>, String> {
        let jpeg = self.picture.open()?;
        if self.masks.is_empty() {
            return Ok(jpeg);
        }
        let size = (self.shot.width, self.shot.height);
        // Never the picture without its covered areas instead.
        paint_over(&jpeg, size, &self.masks)
            .ok_or_else(|| "The areas of this picture could not be covered.".to_string())
    }
}

fn shots<'a>(run: &Run, segments: impl IntoIterator<Item = &'a Segment>) -> Vec<Shot> {
    let entries = segments.into_iter().flat_map(|s| &s.entries);
    entries
        .filter_map(|entry| match entry {
            Entry::Frame {
                t,
                n,
                width,
                height,
                ..
            } => Some(Shot {
                n: *n,
                at_ms: run.started_at + *t as i64,
                width: *width,
                height: *height,
            }),
            _ => None,
        })
        .collect()
}

fn source(run: &Run, segments: &[&Segment]) -> Option<Source> {
    let readable = || segments.iter().copied().filter(|s| s.readable());
    let times = || readable().flat_map(|s| &s.entries).map(Entry::t);
    let at = |t: u64| run.started_at + t as i64;
    let known = |s: super::footage::Stretch| {
        Some(Known {
            range: Range::new(at(s.from_ms), at(s.to_ms))?,
            reason: s.cover,
        })
    };
    Some(Source {
        span: Range::new(at(times().min()?), at(times().max()?))?,
        shots: shots(run, readable()),
        stretches: coverage(readable()).into_iter().filter_map(known).collect(),
    })
}

impl Run {
    /// Deletes pictures inside a segment. The log is only ever added to, so it goes on naming them; without its file a
    /// picture reads as lost, now and after the next start. Returns the bytes this freed and whether all of them went.
    fn erase(&mut self, doomed: &[u32]) -> (u64, bool) {
        let files = doomed.iter().map(|&n| (n, self.picture(n).0));
        let gone: Vec<u32> = files
            .filter(|(_, file)| remove_file(file).is_ok())
            .map(|(n, _)| n)
            .collect();
        let mut freed = 0;
        for segment in &mut self.segments {
            for entry in &mut segment.entries {
                let Entry::Frame { t, n, bytes, .. } = *entry else {
                    continue;
                };
                if gone.contains(&n) {
                    let reason = Miss::Lost;
                    *entry = Entry::Miss { t, reason };
                    segment.bytes = segment.bytes.saturating_sub(bytes);
                    freed += bytes;
                }
            }
        }
        (freed, gone.len() == doomed.len())
    }
}

impl Recorder {
    fn source(&self, id: &str) -> Result<(&Run, Source), String> {
        let (run, segments) = self.segments(&self.kept[self.position(id)?]);
        run.and_then(|run| Some((run, source(run, &segments)?)))
            .ok_or_else(|| "This recording cannot be read, so it cannot be edited.".to_string())
    }

    fn outcome(&self, id: &str) -> Result<(Source, Edits, Outcome), String> {
        let (run, source) = self.source(id)?;
        let edits = read_edits(&self.root, &run.id, self.seal)?;
        let outcome = source.review(&edits);
        Ok((source, edits, outcome))
    }

    pub fn edited(&self, id: &str) -> Result<Edited, String> {
        let (source, edits, outcome) = self.outcome(id)?;
        // The same footage can be in another kept recording, with edits this one has nothing to do with. The last
        // picture is at the very end of the span, so that moment counts too.
        let is_here = |range: &Range| {
            range.start_ms <= source.span.end_ms && range.end_ms > source.span.start_ms
        };
        let cut = |(_, why): &&(u32, Why)| *why == Why::Cut;
        Ok(Edited {
            captured_ms: source.captured_ms(),
            cut_pictures: outcome.left_out.iter().filter(cut).count() as u32,
            most_covered: outcome.most_covered,
            cuts: edits
                .cuts
                .into_iter()
                .filter(|c| is_here(&c.range))
                .collect(),
            masks: edits
                .masks
                .into_iter()
                .filter(|m| is_here(&m.range))
                .collect(),
            left_out: (outcome.left_out.into_iter())
                .map(|(n, why)| LeftOut { n, why })
                .collect(),
            review: outcome.review,
        })
    }

    pub fn edit(&mut self, id: &str, change: Change) -> Result<Edited, String> {
        let (run, source) = self.source(id)?;
        let run = run.id.clone();
        let mut edits = read_edits(&self.root, &run, self.seal)?;
        // Up to and with the last picture, which is at the very end.
        let whole = Range {
            start_ms: source.span.start_ms,
            end_ms: source.span.end_ms + 1,
        };
        let here = |range: Range| {
            range
                .within(&whole)
                .ok_or_else(|| "That time is not part of this recording.".to_string())
        };
        match change {
            Change::Cut { range } => {
                let range = here(range)?;
                if !edits.cuts.iter().any(|cut| cut.range == range) {
                    edits.cuts.push(Cut {
                        range,
                        deleted: false,
                    });
                    edits.cuts.sort_by_key(|cut| cut.range);
                }
            }
            Change::Uncut { range } => {
                if edits.cuts.iter().any(|c| c.range == range && c.deleted) {
                    return Err("The pictures of that cut are deleted, so it stays.".to_string());
                }
                edits.cuts.retain(|cut| cut.range != range);
            }
            Change::Cover {
                range,
                at_ms,
                x,
                y,
                width,
                height,
            } => {
                let on = source.shots.iter().find(|shot| shot.at_ms == at_ms);
                let on = on.ok_or_else(|| "That picture does not exist.".to_string())?;
                if width == 0 || height == 0 || x >= on.width || y >= on.height {
                    return Err("That area is outside the picture.".to_string());
                }
                let (x, width) = to_blocks(x, width, on.width);
                let (y, height) = to_blocks(y, height, on.height);
                if (width, height) == (on.width, on.height) {
                    return Err("That covers the whole picture. Cut the time instead.".to_string());
                }
                let mask = Mask {
                    range: here(range)?,
                    x,
                    y,
                    width,
                    height,
                    of_width: on.width,
                    of_height: on.height,
                };
                if !edits.masks.contains(&mask) {
                    edits.masks.push(mask);
                }
            }
            Change::Uncover { mask } => edits.masks.retain(|known| *known != mask),
        }
        write_edits(&self.root, &run, &edits, self.seal)?;
        self.edited(id)
    }

    /// Deletes the pictures inside the cuts of this recording for good, also for every other kept recording that shares
    /// them and for the buffer.
    pub fn erase_cut(&mut self, id: &str) -> Result<Edited, String> {
        let (source, mut edits, outcome) = self.outcome(id)?;
        let cut = outcome.left_out.iter().filter(|(_, why)| *why == Why::Cut);
        let doomed: Vec<u32> = cut.map(|(n, _)| *n).collect();
        let run = self.source(id)?.0.id.clone();
        let Some(run) = self.runs.iter_mut().find(|r| r.id == run) else {
            return Err("That recording no longer exists.".to_string());
        };
        let (freed, whole) = run.erase(&doomed);
        // A cut made in a longer recording can hold pictures that this one does not have. Those are still there.
        let left = shots(run, &run.segments);
        let run = run.id.clone();
        self.used = self.used.saturating_sub(freed);
        self.kept_rev += 1;
        for cut in &mut edits.cuts {
            let is_here =
                source.span.start_ms < cut.range.end_ms && cut.range.start_ms <= source.span.end_ms;
            cut.deleted |= is_here && !left.iter().any(|shot| cut.range.holds(shot.at_ms));
        }
        write_edits(&self.root, &run, &edits, self.seal)?;
        if !whole {
            return Err(
                "Some of the pictures are in use and were not deleted. Try again.".to_string(),
            );
        }
        self.edited(id)
    }

    /// The only way to a picture as a reviewer would get it. One that was cut is not found, whatever time is asked for.
    pub fn review_picture(&self, id: &str, at_ms: i64) -> Result<ReviewPicture, String> {
        let (_, edits, outcome) = self.outcome(id)?;
        let shot = outcome.sent.into_iter().find(|shot| shot.at_ms == at_ms);
        let shot = shot.ok_or_else(|| "A reviewer would not get that picture.".to_string())?;
        Ok(ReviewPicture {
            picture: self.picture(id, shot.n)?,
            masks: masks_on(&shot, &edits.masks).into_iter().cloned().collect(),
            shot,
        })
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
