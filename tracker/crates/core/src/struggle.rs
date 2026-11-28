//! Parallax struggle layer, version 1 (prototype).
//!
//! Reads the same events the upstream code records and produces one claim per window: observed attended
//! seconds (input seen in the 60-bit mask), an unknown remainder, and a struggle range.
//! Every rule is hand-written and deterministic. Constants marked PLACEHOLDER are not validated.
//! Nothing here calls a model.

use std::collections::BTreeMap;

use crate::event::{Event, Kind};
use crate::{total_secs, union, Interval};

pub const RULE_VERSION: &str = "struggle-v1-prototype";

/// PLACEHOLDER: length of each claim window, in seconds.
pub const WINDOW_S: f64 = 60.0;
/// Fixed by the Present encoding in the event log: the mask covers the minute before each event.
const PRESENT_LOOKBACK_S: f64 = 60.0;
/// PLACEHOLDER: how long a focus event counts as covering time when no later focus event follows.
const FOCUS_TAIL_S: f64 = 60.0;
/// PLACEHOLDER: how long an agent start with no matching reply counts as busy.
const AGENT_TAIL_S: f64 = 600.0;
/// PLACEHOLDER: reading speed used for the rubber-stamp test. the upstream constant; not validated.
const READ_WPM: f64 = 230.0;
/// PLACEHOLDER: how many quick, empty answers in a row count as rubber-stamping.
const E2_MIN_RUN: usize = 3;
/// PLACEHOLDER: an answer with at least this many words counts as a human decision.
const P3_MIN_ANSWER_WORDS: usize = 1;

/// Rules that exist in the design but cannot run on the recorded events yet.
pub const NOT_IMPLEMENTED: &[&str] = &["E3 loop (needs command events)", "P1 attempt-observation-revision (needs command events)", "P2 novelty (needs history ledger)"];

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub rule: &'static str,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    pub rule_version: &'static str,
    pub interval: Interval,
    /// Seconds with observed input inside the window.
    pub attended_s: f64,
    /// Attended seconds not covered by any exclusion, and at least as large as `lower_s`.
    pub upper_s: f64,
    /// Attended seconds covered by a candidate-evidence rule and not excluded.
    pub lower_s: f64,
    /// Window seconds with no presence or focus signal at all.
    pub unknown_s: f64,
    /// Informational (E1): agent-busy seconds with no input. Not attended, so not subtracted.
    pub unattended_agent_s: f64,
    pub exclusions: Vec<Span>,
    pub candidates: Vec<Span>,
    pub not_implemented: &'static [&'static str],
}

/// Sorted, disjoint interval lists in, sorted disjoint interval list out.
fn intersect(a: &[Interval], b: &[Interval]) -> Vec<Interval> {
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        let s = a[i].0.max(b[j].0);
        let e = a[i].1.min(b[j].1);
        if e > s {
            out.push((s, e));
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

fn clip(a: &[Interval], lo: f64, hi: f64) -> Vec<Interval> {
    intersect(a, &[(lo, hi)])
}

/// `a` minus `b`, both sorted and disjoint.
fn subtract(a: &[Interval], b: &[Interval]) -> Vec<Interval> {
    let mut out = Vec::new();
    for &(s, e) in a {
        let mut cur = s;
        for &(bs, be) in b {
            if be <= cur {
                continue;
            }
            if bs >= e {
                break;
            }
            if bs > cur {
                out.push((cur, bs));
            }
            cur = cur.max(be);
            if cur >= e {
                break;
            }
        }
        if cur < e {
            out.push((cur, e));
        }
    }
    out
}

/// Seconds with input, from Present masks: bit i set means input in [ts - 60 + i, ts - 59 + i).
fn input_seconds(events: &[&Event]) -> Vec<Interval> {
    let mut iv = Vec::new();
    for e in events {
        if let Kind::Present { input: Some(hex) } = &e.kind {
            if let Ok(bits) = u64::from_str_radix(hex, 16) {
                for i in 0..60u32 {
                    if (bits >> i) & 1 == 1 {
                        let s = e.ts - PRESENT_LOOKBACK_S + f64::from(i);
                        iv.push((s, s + 1.0));
                    }
                }
            }
        }
    }
    union(iv)
}

/// Rubber-stamp runs: at least E2_MIN_RUN answers in a row, each with no typed words and
/// answered faster than the agent's shown text could be read.
fn rubber_stamp_spans(answers: &[(f64, f64, usize, usize)]) -> Vec<Span> {
    fn flush(run: &mut Vec<(f64, f64)>, out: &mut Vec<Span>) {
        if run.len() >= E2_MIN_RUN {
            out.push(Span { rule: "E2", start: run[0].0, end: run[run.len() - 1].1 });
        }
        run.clear();
    }
    let mut run = Vec::new();
    let mut out = Vec::new();
    for &(asked, answered, shown_words, answer_words) in answers {
        let read_s = shown_words as f64 / READ_WPM * 60.0;
        let quick = answer_words == 0 && (answered - asked) < read_s;
        if quick {
            run.push((asked, answered));
        } else {
            flush(&mut run, &mut out);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Builds one claim per window, from the first observed time to the last.
pub fn build_claims(events: &[Event]) -> Vec<Claim> {
    let mut ev: Vec<&Event> = events.iter().collect();
    ev.sort_by(|a, b| a.ts.total_cmp(&b.ts));

    let input = input_seconds(&ev);

    let presence: Vec<Interval> = ev
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Present { .. } => Some((e.ts - PRESENT_LOOKBACK_S, e.ts)),
            _ => None,
        })
        .collect();

    let focus_ts: Vec<f64> = ev
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Focus { .. } => Some(e.ts),
            _ => None,
        })
        .collect();
    let focus: Vec<Interval> = focus_ts
        .iter()
        .enumerate()
        .map(|(i, &t)| (t, focus_ts.get(i + 1).copied().unwrap_or(t + FOCUS_TAIL_S)))
        .collect();

    let mut open: BTreeMap<&str, f64> = BTreeMap::new();
    let mut agent: Vec<Interval> = Vec::new();
    for e in &ev {
        match &e.kind {
            Kind::AgentStart { session } => {
                open.entry(session.as_str()).or_insert(e.ts);
            }
            Kind::ReplyDone { session, .. } => {
                if let Some(s) = open.remove(session.as_str()) {
                    agent.push((s, e.ts));
                }
            }
            _ => {}
        }
    }
    for (_, s) in open {
        agent.push((s, s + AGENT_TAIL_S));
    }

    let answers: Vec<(f64, f64, usize, usize)> = ev
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Answered { asked, shown_words, answer_words, .. } => Some((*asked, e.ts, *shown_words, *answer_words)),
            _ => None,
        })
        .collect();

    let e2_spans = rubber_stamp_spans(&answers);
    let p3_spans: Vec<Span> = answers
        .iter()
        .filter(|a| a.3 >= P3_MIN_ANSWER_WORDS)
        .map(|a| Span { rule: "P3", start: a.0.min(a.1), end: a.0.max(a.1) })
        .collect();

    let cover = union(presence.iter().chain(focus.iter()).copied().collect());
    let agent = union(agent);
    let e2_iv = union(e2_spans.iter().map(|s| (s.start, s.end)).collect());
    let p3_iv = union(p3_spans.iter().map(|s| (s.start, s.end)).collect());

    // Window grid starts at the earliest time anything was observed or claimed.
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for e in &ev {
        lo = lo.min(e.ts);
        hi = hi.max(e.ts);
    }
    for list in [&input, &cover, &agent, &e2_iv, &p3_iv] {
        for &(s, e) in list.iter() {
            lo = lo.min(s);
            hi = hi.max(e);
        }
    }
    if !lo.is_finite() {
        return Vec::new();
    }

    let mut claims = Vec::new();
    let mut t = lo;
    while t < hi {
        let (a, b) = (t, t + WINDOW_S);
        claims.push(claim_for(a, b, &input, &cover, &agent, &e2_spans, &e2_iv, &p3_spans, &p3_iv));
        t = b;
    }
    claims
}

#[allow(clippy::too_many_arguments)]
fn claim_for(
    a: f64,
    b: f64,
    input: &[Interval],
    cover: &[Interval],
    agent: &[Interval],
    e2_spans: &[Span],
    e2_iv: &[Interval],
    p3_spans: &[Span],
    p3_iv: &[Interval],
) -> Claim {
    let att = clip(input, a, b);
    let attended_s = total_secs(&att);
    let unknown_s = ((b - a) - total_secs(&clip(cover, a, b))).max(0.0);
    let unattended_agent_s = total_secs(&subtract(&clip(agent, a, b), &att));

    let excl_iv = clip(e2_iv, a, b);
    let excluded = total_secs(&intersect(&att, &excl_iv));
    let upper_s = attended_s - excluded;

    let cand_iv = clip(p3_iv, a, b);
    let lower_s = total_secs(&subtract(&intersect(&att, &cand_iv), &excl_iv));

    let clipped = |spans: &[Span]| -> Vec<Span> {
        spans
            .iter()
            .filter(|s| s.end > a && s.start < b)
            .map(|s| Span { rule: s.rule, start: s.start.max(a), end: s.end.min(b) })
            .collect()
    };

    Claim {
        rule_version: RULE_VERSION,
        interval: (a, b),
        attended_s,
        upper_s,
        lower_s,
        unknown_s,
        unattended_agent_s,
        exclusions: clipped(e2_spans),
        candidates: clipped(p3_spans),
        not_implemented: NOT_IMPLEMENTED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Ask;

    fn ev(ts: f64, kind: Kind) -> Event {
        Event::new(ts, None, kind)
    }

    fn present(ts: f64, mask: &str) -> Event {
        ev(ts, Kind::Present { input: Some(mask.into()) })
    }

    fn answered(asked: f64, at: f64, shown: usize, words: usize) -> Event {
        ev(at, Kind::Answered { session: "s".into(), asked, why: Ask::Question, shown_words: shown, answer_words: words })
    }

    const FULL: &str = "fffffffffffffff";

    #[test]
    fn mask_bits_map_to_the_second_they_name() {
        // Bit 0 and bit 59 of a Present at 1000 are seconds [940, 941) and [999, 1000).
        let e = present(1000.0, "800000000000001");
        assert_eq!(input_seconds(&[&e]), vec![(940.0, 941.0), (999.0, 1000.0)]);
    }

    #[test]
    fn empty_log_gives_no_claims() {
        assert!(build_claims(&[]).is_empty());
    }

    #[test]
    fn claim_invariants_hold_for_every_window() {
        let events = vec![present(60.0, FULL), present(120.0, "0"), ev(100.0, Kind::Focus { class: crate::event::Class::Editor, app: None })];
        for c in build_claims(&events) {
            assert!(c.lower_s <= c.upper_s + 1e-9, "{c:?}");
            assert!(c.upper_s <= c.attended_s + 1e-9, "{c:?}");
            assert!(c.attended_s <= WINDOW_S + 1e-9, "{c:?}");
            assert!(c.unknown_s >= -1e-9, "{c:?}");
            assert!(c.attended_s + c.unknown_s <= WINDOW_S + 1e-9, "{c:?}");
        }
    }

    #[test]
    fn rubber_stamp_run_is_excluded_from_upper_bound() {
        // Presence with full input in every minute from 60 to 600.
        let mut events: Vec<Event> = (1..=10).map(|i| present(60.0 * f64::from(i), FULL)).collect();
        // Three quick empty answers: asked 0.5 s before answered, 5 shown words (read time ~1.3 s).
        events.push(answered(99.5, 100.0, 5, 0));
        events.push(answered(199.5, 200.0, 5, 0));
        events.push(answered(299.5, 300.0, 5, 0));
        let claims = build_claims(&events);
        let excluded: f64 = claims.iter().map(|c| c.attended_s - c.upper_s).sum();
        assert!((excluded - 200.5).abs() < 1e-9, "excluded {excluded}");
    }

    #[test]
    fn typed_answer_is_a_candidate_for_the_lower_bound() {
        let events = vec![present(60.0, FULL), answered(10.0, 20.0, 50, 3)];
        let claims = build_claims(&events);
        let first = &claims[0];
        assert_eq!(first.interval, (0.0, 60.0));
        assert!((first.lower_s - 10.0).abs() < 1e-9, "{first:?}");
        assert!(first.lower_s <= first.upper_s + 1e-9);
    }

    #[test]
    fn same_events_give_identical_claims() {
        let events = vec![present(60.0, FULL), answered(10.0, 20.0, 50, 3), ev(30.0, Kind::AgentStart { session: "s".into() })];
        assert_eq!(build_claims(&events), build_claims(&events));
    }

    #[test]
    fn subtract_and_intersect_behave() {
        assert_eq!(subtract(&[(0.0, 10.0)], &[(2.0, 4.0), (6.0, 7.0)]), vec![(0.0, 2.0), (4.0, 6.0), (7.0, 10.0)]);
        assert_eq!(intersect(&[(0.0, 5.0)], &[(3.0, 9.0)]), vec![(3.0, 5.0)]);
    }
}
