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

/// Coverage is a statement that evidence exists, not proof of attention.
/// No capture => zero recorded-evidence-eligible seconds, while legacy personal
/// tracking remains independent of this policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimPreview {
    pub eligible: Vec<SourceRange>,
    pub uncovered: Vec<SourceRange>,
    pub submitted: Vec<SourceRange>,
    pub eligible_ms: i64,
    pub uncovered_ms: i64,
    pub cut_ms: i64,
    pub submitted_ms: i64,
}

pub fn preview_recorded_claim(
    supported_human: &[SourceRange],
    selected_project: &[SourceRange],
    selected_submission: &[SourceRange],
    capture_coverage: &[SourceRange],
    privacy_cuts: &[SourceRange],
) -> ClaimPreview {
    let eligible = intersect(&intersect(supported_human, selected_project), selected_submission);
    let covered = intersect(&eligible, capture_coverage);
    let uncovered = subtract(&eligible, &covered);
    let submitted = subtract(&covered, privacy_cuts);
    ClaimPreview {
        eligible_ms: duration_ms(&eligible),
        uncovered_ms: duration_ms(&uncovered),
        cut_ms: duration_ms(&covered).saturating_sub(duration_ms(&submitted)),
        submitted_ms: duration_ms(&submitted),
        eligible,
        uncovered,
        submitted,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeReviewDecision {
    pub submission_revision: String,
    pub accepted: Vec<SourceRange>,
    pub reason: String,
}

pub fn validate_review(submission_revision: &str, submitted: &[SourceRange], review: &RangeReviewDecision) -> Result<(), &'static str> {
    if submission_revision.is_empty() || review.submission_revision != submission_revision { return Err("stale submission revision"); }
    if review.accepted.iter().any(|r| r.end_ms <= r.start_ms) { return Err("invalid accepted range"); }
    if !subtract(&review.accepted, submitted).is_empty() { return Err("accepted range outside submission"); }
    Ok(())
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
        let p = preview_recorded_claim(&[iv(0, 50_000)], &[iv(0, 60_000)], &[iv(0, 60_000)], &[iv(0, 60_000)], &[iv(20_000, 28_000), iv(52_000, 55_000)]);
        assert_eq!((p.eligible_ms, p.cut_ms, p.submitted_ms), (50_000, 8_000, 42_000));
    }

    #[test]
    fn no_recording_does_not_manufacture_coverage() {
        let p = preview_recorded_claim(&[iv(0, 5_000)], &[iv(0, 5_000)], &[iv(0, 5_000)], &[], &[]);
        assert_eq!(p.submitted_ms, 0);
        assert_eq!(p.uncovered, vec![iv(0, 5_000)]);
    }

    #[test]
    fn review_is_bound_to_one_packet_revision_and_cannot_expand_claim() {
        let d = RangeReviewDecision { submission_revision: "revision-1".into(), accepted: vec![iv(10, 20)], reason: "confirmed".into() };
        assert!(validate_review("revision-1", &[iv(0, 30)], &d).is_ok());
        assert!(validate_review("revision-2", &[iv(0, 30)], &d).is_err());
        assert!(validate_review("revision-1", &[iv(11, 30)], &d).is_err());
    }
}
