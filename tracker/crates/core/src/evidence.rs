//! Source-time evidence mathematics. No screenshots or prompt contents are held here.
//! Policy: all ranges are half-open [start_ms, end_ms). Invalid/empty ranges
//! are ignored for arithmetic; submitted reviewer decisions reject them.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRange {
    pub start_ms: i64,
    pub end_ms: i64,
}

impl SourceRange {
    pub fn new(start_ms: i64, end_ms: i64) -> Option<Self> {
        (end_ms > start_ms).then_some(Self { start_ms, end_ms })
    }
}

pub fn normalize(ranges: &[SourceRange]) -> Vec<SourceRange> {
    let mut sorted: Vec<SourceRange> = ranges.iter().copied().filter(|r| r.end_ms > r.start_ms).collect();
    sorted.sort_by_key(|r| (r.start_ms, r.end_ms));
    let mut out: Vec<SourceRange> = Vec::new();
    for range in sorted {
        if let Some(last) = out.last_mut() {
            if range.start_ms <= last.end_ms {
                last.end_ms = last.end_ms.max(range.end_ms);
                continue;
            }
        }
        out.push(range);
    }
    out
}

pub fn intersect(a: &[SourceRange], b: &[SourceRange]) -> Vec<SourceRange> {
    let (a, b) = (normalize(a), normalize(b));
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        let start_ms = a[i].start_ms.max(b[j].start_ms);
        let end_ms = a[i].end_ms.min(b[j].end_ms);
        if let Some(range) = SourceRange::new(start_ms, end_ms) {
            out.push(range);
        }
        if a[i].end_ms <= b[j].end_ms { i += 1; } else { j += 1; }
    }
    normalize(&out)
}

pub fn subtract(base: &[SourceRange], cuts: &[SourceRange]) -> Vec<SourceRange> {
    let (base, cuts) = (normalize(base), normalize(cuts));
    let mut out = Vec::new();
    for range in base {
        let mut pos = range.start_ms;
        for cut in &cuts {
            if cut.end_ms <= pos { continue; }
            if cut.start_ms >= range.end_ms { break; }
            if cut.start_ms > pos {
                out.push(SourceRange { start_ms: pos, end_ms: cut.start_ms.min(range.end_ms) });
            }
            pos = pos.max(cut.end_ms);
            if pos >= range.end_ms { break; }
        }
        if pos < range.end_ms {
            out.push(SourceRange { start_ms: pos, end_ms: range.end_ms });
        }
    }
    normalize(&out)
}

pub fn duration_ms(ranges: &[SourceRange]) -> i64 {
    normalize(ranges).iter().fold(0i64, |sum, r| sum.saturating_add(r.end_ms.saturating_sub(r.start_ms)))
}

/// The time a claim is worked out from. Ranges may overlap and come in any order.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaimInput<'a> {
    pub supported_human: &'a [SourceRange],
    /// Time that may be human work but needs a reviewer. Supported time wins where they overlap.
    pub pending_human: &'a [SourceRange],
    pub project: &'a [SourceRange],
    pub selection: &'a [SourceRange],
    /// What the recorder captured.
    pub captured: &'a [SourceRange],
    /// What the footage a reviewer receives still covers: less than `captured` where removed footage leaves a hole.
    pub shown: &'a [SourceRange],
    pub cuts: &'a [SourceRange],
}

/// Coverage is a statement that evidence exists, not proof of attention. Without a recording nothing can be submitted,
/// while personal tracking does not depend on this at all.
///
/// `eligible_ms` is always `uncovered_ms + cut_ms + unshown_ms + submitted_ms`. Pending time is in none of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimPreview {
    pub eligible: Vec<SourceRange>,
    /// Eligible, but never captured.
    pub uncovered: Vec<SourceRange>,
    /// Captured and not cut, but no longer covered by the footage that is sent.
    pub unshown: Vec<SourceRange>,
    pub submitted: Vec<SourceRange>,
    /// Shown to the reviewer to decide on. Never part of the claim.
    pub pending: Vec<SourceRange>,
    pub eligible_ms: i64,
    pub uncovered_ms: i64,
    pub cut_ms: i64,
    pub unshown_ms: i64,
    pub submitted_ms: i64,
    pub pending_ms: i64,
}

pub fn preview_recorded_claim(input: &ClaimInput) -> ClaimPreview {
    let scope = intersect(input.project, input.selection);
    let shown = intersect(input.captured, input.shown);
    let eligible = intersect(input.supported_human, &scope);
    let covered = intersect(&eligible, input.captured);
    let uncovered = subtract(&eligible, input.captured);
    let kept = subtract(&covered, input.cuts);
    let unshown = subtract(&kept, &shown);
    let submitted = intersect(&kept, &shown);
    let candidates = subtract(&intersect(input.pending_human, &scope), input.supported_human);
    let pending = subtract(&intersect(&candidates, &shown), input.cuts);
    ClaimPreview {
        eligible_ms: duration_ms(&eligible),
        uncovered_ms: duration_ms(&uncovered),
        cut_ms: duration_ms(&covered) - duration_ms(&kept),
        unshown_ms: duration_ms(&unshown),
        submitted_ms: duration_ms(&submitted),
        pending_ms: duration_ms(&pending),
        eligible,
        uncovered,
        unshown,
        submitted,
        pending,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeReviewDecision {
    pub submission_revision: String,
    /// Exact ranges of the submitted time.
    pub accepted: Vec<SourceRange>,
    /// Exact ranges of the pending time that the reviewer resolved as work. Kept apart from `accepted`.
    pub accepted_pending: Vec<SourceRange>,
    pub reason: String,
}

pub fn validate_review(submission_revision: &str, claim: &ClaimPreview, review: &RangeReviewDecision) -> Result<(), &'static str> {
    if submission_revision.is_empty() || review.submission_revision != submission_revision { return Err("stale submission revision"); }
    if review.accepted.iter().chain(&review.accepted_pending).any(|r| r.end_ms <= r.start_ms) { return Err("invalid accepted range"); }
    if !subtract(&review.accepted, &claim.submitted).is_empty() { return Err("accepted range outside submission"); }
    if !subtract(&review.accepted_pending, &claim.pending).is_empty() { return Err("accepted range outside pending time"); }
    Ok(())
}

/// What a decision leaves of a claim. `accepted_ms + reduced_ms` is always the submitted time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewOutcome {
    pub accepted_ms: i64,
    pub reduced: Vec<SourceRange>,
    pub reduced_ms: i64,
    pub accepted_pending_ms: i64,
}

pub fn review_outcome(submission_revision: &str, claim: &ClaimPreview, review: &RangeReviewDecision) -> Result<ReviewOutcome, &'static str> {
    validate_review(submission_revision, claim, review)?;
    let reduced = subtract(&claim.submitted, &review.accepted);
    Ok(ReviewOutcome {
        accepted_ms: duration_ms(&review.accepted),
        reduced_ms: duration_ms(&reduced),
        reduced,
        accepted_pending_ms: duration_ms(&review.accepted_pending),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn iv(a: i64, b: i64) -> SourceRange { SourceRange::new(a, b).unwrap() }

    #[test]
    fn overlap_and_duplicate_cuts_are_subtracted_once() {
        assert_eq!(subtract(&[iv(0, 60)], &[iv(10, 30), iv(20, 40), iv(20, 40)]), vec![iv(0, 10), iv(40, 60)]);
        assert_eq!(duration_ms(&[iv(0, 30), iv(20, 60), iv(0, 60)]), 60);
    }

    #[test]
    fn cuts_in_agent_only_time_do_not_reduce_the_human_claim_again() {
        let all = [iv(0, 60_000)];
        let p = preview_recorded_claim(&ClaimInput {
            supported_human: &[iv(0, 50_000)],
            project: &all,
            selection: &all,
            captured: &all,
            shown: &all,
            cuts: &[iv(20_000, 28_000), iv(52_000, 55_000)],
            ..Default::default()
        });
        assert_eq!((p.eligible_ms, p.cut_ms, p.submitted_ms), (50_000, 8_000, 42_000));
    }

    #[test]
    fn no_recording_does_not_manufacture_coverage() {
        let all = [iv(0, 6_000)];
        let p = preview_recorded_claim(&ClaimInput {
            supported_human: &[iv(0, 5_000)],
            pending_human: &[iv(5_000, 6_000)],
            project: &all,
            selection: &all,
            shown: &all,
            ..Default::default()
        });
        assert_eq!((p.submitted_ms, p.pending_ms), (0, 0));
        assert_eq!(p.uncovered, vec![iv(0, 5_000)]);
    }

    #[test]
    fn pending_time_is_never_part_of_the_claim() {
        let all = [iv(0, 100)];
        let p = preview_recorded_claim(&ClaimInput {
            supported_human: &[iv(0, 40)],
            pending_human: &[iv(30, 90)],
            project: &all,
            selection: &all,
            captured: &all,
            shown: &[iv(0, 80)],
            cuts: &[iv(50, 60)],
        });
        assert_eq!((p.eligible_ms, p.submitted_ms), (40, 40));
        assert_eq!(p.pending, vec![iv(40, 50), iv(60, 80)]);
    }

    #[test]
    fn review_is_bound_to_one_packet_revision_and_cannot_expand_claim() {
        let all = [iv(0, 40)];
        let claim = |from| {
            preview_recorded_claim(&ClaimInput {
                supported_human: &[iv(from, 30)],
                pending_human: &[iv(30, 40)],
                project: &all,
                selection: &all,
                captured: &all,
                shown: &all,
                cuts: &[],
            })
        };
        let d = RangeReviewDecision {
            submission_revision: "revision-1".into(),
            accepted: vec![iv(10, 20)],
            accepted_pending: vec![iv(32, 35)],
            reason: "confirmed".into(),
        };
        let outcome = review_outcome("revision-1", &claim(0), &d).unwrap();
        assert_eq!((outcome.accepted_ms, outcome.reduced_ms, outcome.accepted_pending_ms), (10, 20, 3));
        assert!(validate_review("revision-2", &claim(0), &d).is_err());
        assert!(validate_review("revision-1", &claim(11), &d).is_err());

        let pending_as_claim = RangeReviewDecision { accepted: vec![iv(25, 35)], ..d };
        assert_eq!(validate_review("revision-1", &claim(0), &pending_as_claim), Err("accepted range outside submission"));
    }
}
