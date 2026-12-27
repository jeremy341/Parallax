//! What a reviewer would get of a recording once its cuts and covered areas are applied.
//!
//! Times are Unix milliseconds of the moment on the screen, never of the playback. The names follow the submission
//! contract (`tracker/docs/submission-contract-v2.md`), so that a packet can be filled from a `Review`.
//!
//! Captured time lies between two pictures that follow each other. When one of them goes, that time goes too: nothing
//! else shows it, and a picture that stays must not stand in for one that was removed. So a cut always reaches from the
//! last picture that stays before it to the first one after it.
//! Nothing here reads a file, a picture or a name.

use serde::{Deserialize, Serialize};

use super::footage::{Cover, Miss};

/// Half-open: `end_ms` is the first moment after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub start_ms: i64,
    pub end_ms: i64,
}

impl Range {
    pub fn new(start_ms: i64, end_ms: i64) -> Option<Self> {
        (start_ms < end_ms).then_some(Self { start_ms, end_ms })
    }

    pub fn holds(&self, at_ms: i64) -> bool {
        (self.start_ms..self.end_ms).contains(&at_ms)
    }

    pub fn within(&self, other: &Range) -> Option<Range> {
        Range::new(
            self.start_ms.max(other.start_ms),
            self.end_ms.min(other.end_ms),
        )
    }
}

/// Sorted, without overlaps, and joined where one ends as the next begins.
pub(super) fn joined(mut ranges: Vec<Range>) -> Vec<Range> {
    ranges.sort_unstable();
    let mut out: Vec<Range> = Vec::new();
    for range in ranges {
        match out.last_mut() {
            Some(last) if range.start_ms <= last.end_ms => {
                last.end_ms = last.end_ms.max(range.end_ms);
            }
            _ => out.push(range),
        }
    }
    out
}

/// What is left of `range` without `gone`, which is joined.
fn without(range: Range, gone: &[Range]) -> Vec<Range> {
    let mut out = Vec::new();
    let mut from = range.start_ms;
    for hole in gone.iter().filter_map(|hole| hole.within(&range)) {
        out.extend(Range::new(from, hole.start_ms));
        from = from.max(hole.end_ms);
    }
    out.extend(Range::new(from, range.end_ms));
    out
}

fn length_ms(joined: &[Range]) -> i64 {
    joined.iter().map(|r| r.end_ms - r.start_ms).sum()
}

/// Time the user made private.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    pub range: Range,
    /// Its pictures no longer exist, so it cannot be undone.
    pub deleted: bool,
}

/// An area of the picture that is painted over, in pixels of the picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    pub range: Range,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Size of the picture it was drawn on. On any other size it could miss what it should hide.
    pub of_width: u32,
    pub of_height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edits {
    pub cuts: Vec<Cut>,
    pub masks: Vec<Mask>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shot {
    /// The recorder's number for it. A reviewer never sees it.
    pub n: u32,
    pub at_ms: i64,
    pub width: u32,
    pub height: u32,
}

/// Why a picture is not in the review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Cut,
    /// The covered areas leave nothing to see, or were drawn on a picture of another size.
    Covered,
    /// No picture next to it stays, so it shows no captured time.
    Alone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Picture {
    pub at_ms: i64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gap {
    pub range: Range,
    pub reason: Cover,
}

/// Everything a reviewer would get, and nothing else: no window title, app, project, file name or picture number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Review {
    pub span: Range,
    pub pictures: Vec<Picture>,
    /// Captured time that is left. Not counted time: that is up to the tracker.
    pub covered: Vec<Range>,
    pub covered_ms: i64,
    pub cuts: Vec<Range>,
    pub masks: Vec<Mask>,
    pub gaps: Vec<Gap>,
}

/// What was captured, from the logs alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub span: Range,
    /// In order of time
    pub shots: Vec<Shot>,
    pub stretches: Vec<Gap>,
}

/// The masks that apply to a picture.
pub fn masks_on<'a>(shot: &Shot, masks: &'a [Mask]) -> Vec<&'a Mask> {
    let at = shot.at_ms;
    masks.iter().filter(|m| m.range.holds(at)).collect()
}

/// How many pixels of a picture the masks cover together.
fn covered_pixels(shot: &Shot, masks: &[&Mask]) -> u64 {
    let edges = |ends: fn(&Mask) -> [u32; 2], limit: u32| {
        let mut all: Vec<u32> = masks.iter().flat_map(|m| ends(m)).collect();
        all.iter_mut().for_each(|edge| *edge = (*edge).min(limit));
        all.sort_unstable();
        all.dedup();
        all
    };
    let across = edges(|m| [m.x, m.x.saturating_add(m.width)], shot.width);
    let down = edges(|m| [m.y, m.y.saturating_add(m.height)], shot.height);
    let mut pixels = 0;
    for x in across.windows(2) {
        for y in down.windows(2) {
            let is_in = |m: &&Mask| {
                (m.x..m.x.saturating_add(m.width)).contains(&x[0])
                    && (m.y..m.y.saturating_add(m.height)).contains(&y[0])
            };
            if masks.iter().any(is_in) {
                pixels += u64::from(x[1] - x[0]) * u64::from(y[1] - y[0]);
            }
        }
    }
    pixels
}

/// How much of a picture is hidden, in whole percent, rounded down. Nothing if a mask does not fit it.
fn hidden_percent(shot: &Shot, masks: &[&Mask]) -> Option<u8> {
    let fits = |m: &&Mask| (m.of_width, m.of_height) == (shot.width, shot.height);
    let all = u64::from(shot.width) * u64::from(shot.height);
    if !masks.iter().all(fits) || all == 0 {
        return None;
    }
    Some((covered_pixels(shot, masks) * 100 / all) as u8)
}

pub struct Outcome {
    pub review: Review,
    /// The number of each picture that is left out, and why
    pub left_out: Vec<(u32, Why)>,
    /// The number of each picture that stays, in the order of `review.pictures`
    pub sent: Vec<Shot>,
    /// The largest part of any one picture that is covered, in percent
    pub most_covered: u8,
}

impl Source {
    pub fn captured_ms(&self) -> i64 {
        length_ms(&self.captured())
    }

    pub fn captured(&self) -> Vec<Range> {
        let captured = self
            .stretches
            .iter()
            .filter(|s| s.reason == Cover::Captured);
        joined(captured.map(|s| s.range).collect())
    }

    pub fn review(&self, edits: &Edits) -> Outcome {
        let captured = self.captured();
        let is_cut = |at: i64| edits.cuts.iter().any(|cut| cut.range.holds(at));
        let touches_cut =
            |step: &Range| (edits.cuts.iter()).any(|cut| cut.range.within(step).is_some());
        let hidden: Vec<Option<u8>> = (self.shots.iter())
            .map(|shot| hidden_percent(shot, &masks_on(shot, &edits.masks)))
            .collect();
        let gone: Vec<Option<Why>> = (self.shots.iter().zip(&hidden))
            .map(|(shot, hidden)| match hidden {
                _ if is_cut(shot.at_ms) => Some(Why::Cut),
                None | Some(100) => Some(Why::Covered),
                Some(_) => None,
            })
            .collect();

        let (mut covered, mut lost) = (Vec::new(), Vec::new());
        let mut shows_time = vec![false; self.shots.len()];
        for i in 1..self.shots.len() {
            let step = Range::new(self.shots[i - 1].at_ms, self.shots[i].at_ms);
            let is_captured = |step: &Range| captured.iter().any(|c| c.within(step) == Some(*step));
            let Some(step) = step.filter(is_captured) else {
                continue;
            };
            if gone[i - 1].is_none() && gone[i].is_none() && !touches_cut(&step) {
                covered.push(step);
                shows_time[i - 1] = true;
                shows_time[i] = true;
            } else {
                lost.push(step);
            }
        }
        let covered = joined(covered);
        // Once the pictures of a cut are deleted they read as lost. It is still the same cut, and not a gap beside it.
        let is_lost = |s: &&Gap| s.reason == Cover::Missing(Miss::Lost) && touches_cut(&s.range);
        lost.extend(self.stretches.iter().filter(is_lost).map(|s| s.range));
        let asked = edits.cuts.iter();
        lost.extend(asked.filter_map(|cut| cut.range.within(&self.span)));
        let cuts = joined(lost);

        let mut left_out = Vec::new();
        let mut sent = Vec::new();
        let mut most_covered = 0;
        for (i, shot) in self.shots.iter().enumerate() {
            match gone[i] {
                None if shows_time[i] => {
                    sent.push(*shot);
                    most_covered = most_covered.max(hidden[i].unwrap_or(0));
                }
                why => left_out.push((shot.n, why.unwrap_or(Why::Alone))),
            }
        }

        // The reason for a gap inside a cut would say something about the private time.
        let hidden_or_covered = joined([covered.clone(), cuts.clone()].concat());
        let gaps = (self.stretches.iter())
            .filter(|s| s.reason != Cover::Captured)
            .flat_map(|s| {
                let left = without(s.range, &hidden_or_covered).into_iter();
                left.map(|range| Gap {
                    range,
                    reason: s.reason,
                })
            })
            .collect();
        // Only as long as there are pictures under them, so that they say nothing about the ones that went.
        let masks = (edits.masks.iter())
            .filter_map(|mask| {
                let mut on = sent.iter().filter(|shot| mask.range.holds(shot.at_ms));
                let first = on.next()?;
                let last = on.next_back().unwrap_or(first);
                Some(Mask {
                    range: Range::new(first.at_ms, last.at_ms + 1)?,
                    ..mask.clone()
                })
            })
            .collect();
        let pictures = (sent.iter())
            .map(|shot| Picture {
                at_ms: shot.at_ms,
                width: shot.width,
                height: shot.height,
            })
            .collect();
        Outcome {
            review: Review {
                span: self.span,
                pictures,
                covered_ms: length_ms(&covered),
                covered,
                cuts,
                masks,
                gaps,
            },
            left_out,
            sent,
            most_covered,
        }
    }
}
