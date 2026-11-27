//! Versioned, deterministic wall-time accounting shared by replay, the app and submitted evidence.
//! Credit is a claim made by the current credit rule, not proof of learning or of a truthful client.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::credit::{agent_turns, Rule, PAUSE_MAX_SECS};
use crate::event::{Event, Kind, INPUT_WINDOW_SECS};
use crate::{union, Interval};

pub const REVISION: &str = "accounting-v1";
pub const COVERAGE_POLICY: &str = "present-lookback-60s-v1";
pub const HUMAN_PRIORITY: &[&str] = &[
    "typing", "editing", "terminal", "testing", "reading", "bridge", "trip",
];

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Buckets {
    pub human_only_s: f64,
    pub human_agent_s: f64,
    pub agent_only_s: f64,
    pub unknown_s: f64,
    pub observed_s: f64,
}
impl Buckets {
    pub fn counted_s(&self) -> f64 {
        self.human_only_s + self.human_agent_s
    }
    pub fn agent_s(&self) -> f64 {
        self.human_agent_s + self.agent_only_s
    }
    pub fn add(&mut self, bucket: Bucket, seconds: f64) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        match bucket {
            Bucket::HumanOnly => self.human_only_s += seconds,
            Bucket::HumanAgent => self.human_agent_s += seconds,
            Bucket::AgentOnly => self.agent_only_s += seconds,
            Bucket::Unknown => self.unknown_s += seconds,
        }
        self.observed_s += seconds;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bucket {
    HumanOnly,
    HumanAgent,
    AgentOnly,
    Unknown,
}
impl Bucket {
    pub fn counted(self) -> bool {
        matches!(self, Self::HumanOnly | Self::HumanAgent)
    }
    pub fn agent(self) -> bool {
        matches!(self, Self::HumanAgent | Self::AgentOnly)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Slice {
    pub start: f64,
    pub end: f64,
    pub bucket: Bucket,
}

/// Non-finite/empty intervals are discarded and all observations are clipped to the supplied range.
/// Duplicate, nested and reordered intervals cannot inflate any total. H and A imply observation.
pub fn partition(
    human: &[Interval],
    agent: &[Interval],
    observed: &[Interval],
    range: Interval,
) -> Vec<Slice> {
    if !range.0.is_finite() || !range.1.is_finite() || range.1 <= range.0 {
        return vec![];
    }
    let mut edges: Vec<(f64, usize, i32)> = vec![];
    for (kind, intervals) in [human, agent, observed].iter().enumerate() {
        for &(start, end) in *intervals {
            if !start.is_finite() || !end.is_finite() {
                continue;
            }
            let (start, end) = (start.max(range.0), end.min(range.1));
            if end > start {
                edges.extend([(start, kind, 1), (end, kind, -1)]);
            }
        }
    }
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut active = [0i32; 3];
    let mut out: Vec<Slice> = vec![];
    let mut previous = range.0;
    let mut i = 0;
    while i < edges.len() {
        let at = edges[i].0;
        let bucket = match (active[0] > 0, active[1] > 0, active[2] > 0) {
            (true, true, _) => Some(Bucket::HumanAgent),
            (true, false, _) => Some(Bucket::HumanOnly),
            (false, true, _) => Some(Bucket::AgentOnly),
            (false, false, true) => Some(Bucket::Unknown),
            _ => None,
        };
        if let Some(bucket) = bucket.filter(|_| at > previous) {
            if let Some(last) = out
                .last_mut()
                .filter(|s| s.bucket == bucket && s.end == previous)
            {
                last.end = at;
            } else {
                out.push(Slice {
                    start: previous,
                    end: at,
                    bucket,
                });
            }
        }
        while i < edges.len() && edges[i].0 == at {
            active[edges[i].1] += edges[i].2;
            i += 1;
        }
        previous = at;
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub start: f64,
    pub end: f64,
    pub project: Option<String>,
    pub device_id: i64,
    pub class: String,
}

pub fn human_rank(p: &Activity) -> usize {
    HUMAN_PRIORITY
        .iter()
        .position(|c| *c == p.class)
        .unwrap_or(HUMAN_PRIORITY.len())
}

/// Assign each second once. Priority, device ID and project name are independent of upload boundaries.
pub fn carve(mut pieces: Vec<Activity>, rank: impl Fn(&Activity) -> usize) -> Vec<Activity> {
    pieces.retain(|p| p.start.is_finite() && p.end.is_finite() && p.end > p.start);
    pieces.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(a.device_id.cmp(&b.device_id))
            .then(a.project.cmp(&b.project))
            .then(a.start.total_cmp(&b.start))
    });
    let mut covered: Vec<Interval> = vec![];
    let mut out = vec![];
    for p in pieces {
        let mut cur = p.start;
        let mut gaps = vec![];
        let first = covered.partition_point(|iv| iv.1 <= p.start);
        for &(start, end) in &covered[first..] {
            if start >= p.end {
                break;
            }
            if start > cur {
                gaps.push((cur, start));
            }
            cur = cur.max(end);
        }
        if cur < p.end {
            gaps.push((cur, p.end));
        }
        for (start, end) in gaps {
            let at = covered.partition_point(|iv| iv.0 < start);
            covered.insert(at, (start, end));
            out.push(Activity {
                start,
                end,
                ..p.clone()
            });
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
    out
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub bucket: Bucket,
    pub project: Option<String>,
    pub device_id: Option<i64>,
    pub class: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub range_start: f64,
    pub range_end: f64,
    pub buckets: Buckets,
    pub segments: Vec<Segment>,
    pub credit_rule: &'static str,
    pub accounting_revision: &'static str,
    pub coverage_policy: &'static str,
}

/// Attribution precedes filtering. Human/overlap belongs to the credited human project/device;
/// agent-only belongs to the deterministically selected agent project/device. Unknown belongs to
/// the observed project when one was reported. Thus project/device slices form one wall-time ledger.
pub fn calculate(
    human: Vec<Activity>,
    agent: Vec<Activity>,
    observed: Vec<Activity>,
    range: Interval,
    project: Option<&str>,
    device: Option<i64>,
) -> Report {
    let human = carve(human, human_rank);
    let agent = carve(agent, |_| 0);
    let observed = carve(observed, |_| 0);
    let intervals = |a: &[Activity]| a.iter().map(|p| (p.start, p.end)).collect::<Vec<_>>();
    let slices = partition(
        &intervals(&human),
        &intervals(&agent),
        &intervals(&observed),
        range,
    );
    let mut segments: Vec<Segment> = vec![];
    let mut buckets = Buckets::default();
    for s in slices {
        let source = match s.bucket {
            Bucket::HumanOnly | Bucket::HumanAgent => &human,
            Bucket::AgentOnly => &agent,
            Bucket::Unknown => &observed,
        };
        let first = source.partition_point(|p| p.end <= s.start);
        for p in &source[first..] {
            if p.start >= s.end {
                break;
            }
            if project.is_some_and(|project| p.project.as_deref().unwrap_or("") != project)
                || device.is_some_and(|device| p.device_id != device)
            {
                continue;
            }
            let (start, end) = (s.start.max(p.start), s.end.min(p.end));
            if end <= start {
                continue;
            }
            buckets.add(s.bucket, end - start);
            let class = s.bucket.counted().then(|| p.class.clone());
            if let Some(last) = segments.last_mut().filter(|last| {
                last.end == start
                    && last.bucket == s.bucket
                    && last.project == p.project
                    && last.device_id == Some(p.device_id)
                    && last.class == class
            }) {
                last.end = end;
            } else {
                segments.push(Segment {
                    start,
                    end,
                    bucket: s.bucket,
                    project: p.project.clone(),
                    device_id: Some(p.device_id),
                    class,
                });
            }
        }
    }
    Report {
        range_start: range.0,
        range_end: range.1,
        buckets,
        segments,
        credit_rule: Rule::CURRENT.name(),
        accounting_revision: REVISION,
        coverage_policy: COVERAGE_POLICY,
    }
}

/// Present records cover at most the preceding minute. A start, idle, pause or resume bounds that
/// lookback; paused records add no coverage. No focus tail, sleep, offline gap or whole day is invented.
/// Project is taken from the present event when supplied, otherwise the contemporaneous focus event.
/// The caller must supply events for one device, including the preceding focus/control context.
pub fn observations(events: &[Event], device_id: i64) -> Vec<Activity> {
    let mut ev: Vec<&Event> = events.iter().filter(|e| e.ts.is_finite()).collect();
    ev.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    let mut focus: Vec<(f64, Option<String>)> = vec![];
    let mut boundary = f64::NEG_INFINITY;
    let mut paused_until = f64::NEG_INFINITY;
    let mut out = vec![];
    for e in ev {
        match &e.kind {
            Kind::Start { .. } => {
                boundary = e.ts;
                focus.push((e.ts, None));
            }
            Kind::Focus { .. } => focus.push((e.ts, e.project.clone())),
            Kind::Idle {} => boundary = e.ts,
            Kind::Pause { until } => {
                boundary = e.ts;
                paused_until = until.min(e.ts + PAUSE_MAX_SECS).max(e.ts);
            }
            Kind::Resume {} => {
                boundary = e.ts;
                paused_until = e.ts;
            }
            Kind::Present { .. } if e.ts > paused_until => {
                let start = (e.ts - INPUT_WINDOW_SECS).max(boundary).max(paused_until);
                if start >= e.ts {
                    continue;
                }
                let mut cur = start;
                let mut at = focus.partition_point(|f| f.0 <= start);
                while cur < e.ts {
                    let end = focus.get(at).map_or(e.ts, |f| f.0.min(e.ts));
                    if end > cur {
                        let project = e
                            .project
                            .clone()
                            .or_else(|| at.checked_sub(1).and_then(|i| focus[i].1.clone()));
                        out.push(Activity {
                            start: cur,
                            end,
                            project,
                            device_id,
                            class: "observed".into(),
                        });
                    }
                    cur = end;
                    at += 1;
                }
            }
            _ => {}
        }
    }
    out
}

/// Explicit input bits only. None means no usable input-mask capability was observed, not zero input.
pub fn input_intervals(events: &[Event], range: Interval) -> Option<Vec<Interval>> {
    let mut reported = false;
    let mut iv = vec![];
    for e in events {
        if let Kind::Present { input: Some(bits) } = &e.kind {
            let Ok(bits) = u64::from_str_radix(bits, 16) else {
                continue;
            };
            if !e.ts.is_finite() || e.ts <= range.0 || e.ts - 60.0 >= range.1 {
                continue;
            }
            reported = true;
            for i in 0..60 {
                if bits & (1u64 << i) == 0 {
                    continue;
                }
                let start = (e.ts - 60.0 + i as f64).max(range.0);
                let end = (e.ts - 59.0 + i as f64).min(range.1);
                if end > start {
                    iv.push((start, end));
                }
            }
        }
    }
    reported.then(|| union(iv))
}

/// Replay accepted typed events, independently per device, then apply the same global partition.
/// Integrity verification is a separate operation: a valid chain is not proof that events are truthful.
pub fn replay(
    devices: &[(i64, Vec<Event>)],
    range: Interval,
    project: Option<&str>,
    device: Option<i64>,
) -> Report {
    replay_with_aliases(devices, &BTreeMap::new(), range, project, device)
}

/// Replay with the account's resolved alias-to-canonical map at the snapshot being compared.
/// Apply aliases to derived facts, never to sealed events: merge/unmerge remains reversible and
/// hash verification still describes the original log. Targets must already be canonical.
pub fn replay_with_aliases(
    devices: &[(i64, Vec<Event>)],
    aliases: &BTreeMap<String, String>,
    range: Interval,
    project: Option<&str>,
    device: Option<i64>,
) -> Report {
    let mut human = vec![];
    let mut agent = vec![];
    let mut observed = vec![];
    for (id, events) in devices {
        human.extend(Rule::CURRENT.apply(events).into_iter().map(|c| Activity {
            start: c.start,
            end: c.end,
            project: c.project,
            device_id: *id,
            class: c.class.as_str().into(),
        }));
        agent.extend(
            agent_turns(events)
                .into_iter()
                .map(|(iv, project)| Activity {
                    start: iv.0,
                    end: iv.1,
                    project: project.map(str::to_owned),
                    device_id: *id,
                    class: "agent".into(),
                }),
        );
        observed.extend(observations(events, *id));
    }
    for activity in human.iter_mut().chain(&mut agent).chain(&mut observed) {
        if let Some(canonical) = activity.project.as_ref().and_then(|p| aliases.get(p)) {
            activity.project = Some(canonical.clone());
        }
    }
    let project = project.map(|p| aliases.get(p).map_or(p, String::as_str));
    calculate(human, agent, observed, range, project, device)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn activity(start: f64, end: f64, project: &str, device_id: i64) -> Activity {
        Activity {
            start,
            end,
            project: Some(project.into()),
            device_id,
            class: "editing".into(),
        }
    }
    #[test]
    fn exclusive_union_and_unknown_are_exact() {
        let r = calculate(
            vec![activity(0., 100., "a", 1)],
            vec![activity(50., 150., "a", 1)],
            vec![activity(0., 200., "a", 1)],
            (0., 200.),
            None,
            None,
        );
        assert_eq!(
            r.buckets,
            Buckets {
                human_only_s: 50.,
                human_agent_s: 50.,
                agent_only_s: 50.,
                unknown_s: 50.,
                observed_s: 200.
            }
        );
        assert_eq!(r.buckets.counted_s(), 100.);
    }
    #[test]
    fn duplicates_order_and_filters_do_not_reassign_seconds() {
        let h = vec![
            activity(0., 100., "a", 1),
            activity(20., 120., "b", 2),
            activity(0., 100., "a", 1),
        ];
        let a = vec![activity(50., 150., "b", 2), activity(50., 150., "b", 2)];
        let all = calculate(h.clone(), a.clone(), vec![], (0., 200.), None, None);
        let one = calculate(h.clone(), a.clone(), vec![], (0., 200.), Some("a"), None);
        let two = calculate(h, a, vec![], (0., 200.), Some("b"), None);
        assert_eq!(all.buckets.counted_s(), 120.);
        assert_eq!(one.buckets.counted_s(), 100.);
        assert_eq!(two.buckets.counted_s(), 20.);
        assert_eq!(
            one.buckets.observed_s + two.buckets.observed_s,
            all.buckets.observed_s
        );
    }
    #[test]
    fn gaps_future_and_invalid_data_add_no_time() {
        let s = partition(
            &[(0., 100.), (f64::NAN, 10.), (20., 10.)],
            &[(200., 300.)],
            &[],
            (0., 250.),
        );
        assert_eq!(
            s,
            vec![
                Slice {
                    start: 0.,
                    end: 100.,
                    bucket: Bucket::HumanOnly
                },
                Slice {
                    start: 200.,
                    end: 250.,
                    bucket: Bucket::AgentOnly
                }
            ]
        );
        assert!(partition(&[(0., 100.)], &[], &[], (100., 0.)).is_empty());
    }
    #[test]
    fn presence_is_bounded_and_stops_at_idle_and_pause() {
        let e = |ts, kind| Event::new(ts, None, kind);
        let events = vec![
            e(
                0.,
                Kind::Start {
                    version: "test".into(),
                    os: "linux".into(),
                },
            ),
            e(30., Kind::Present { input: None }),
            e(100., Kind::Idle {}),
            e(110., Kind::Present { input: None }),
            e(120., Kind::Pause { until: 300. }),
            e(200., Kind::Present { input: None }),
            e(310., Kind::Present { input: None }),
        ];
        assert_eq!(
            observations(&events, 1)
                .iter()
                .map(|p| (p.start, p.end))
                .collect::<Vec<_>>(),
            vec![(0., 30.), (100., 110.), (300., 310.)]
        );
    }
    #[test]
    fn observed_project_switches_split_instead_of_guessing() {
        let events = vec![
            Event::new(
                0.,
                Some("a".into()),
                Kind::Focus {
                    class: crate::event::Class::Editor,
                },
            ),
            Event::new(
                30.,
                Some("b".into()),
                Kind::Focus {
                    class: crate::event::Class::Editor,
                },
            ),
            Event::new(60., None, Kind::Present { input: None }),
        ];
        let o = observations(&events, 1);
        assert_eq!(
            o.iter()
                .map(|p| (p.start, p.end, p.project.as_deref()))
                .collect::<Vec<_>>(),
            vec![(0., 30., Some("a")), (30., 60., Some("b"))]
        );
    }

    #[test]
    fn replay_aliases_do_not_modify_events_and_unmerge_is_exact() {
        let events = vec![
            Event::new(
                0.,
                Some("old".into()),
                Kind::Focus {
                    class: crate::event::Class::Editor,
                },
            ),
            Event::new(
                60.,
                None,
                Kind::Present {
                    input: Some("fffffffffffffff".into()),
                },
            ),
        ];
        let devices = vec![(1, events)];
        let original = serde_json::to_string(&devices).unwrap();
        let raw = replay(&devices, (0., 60.), Some("old"), None);
        assert!(raw.buckets.counted_s() > 0.);
        let aliases = BTreeMap::from([("old".into(), "canonical".into())]);
        let merged = replay_with_aliases(&devices, &aliases, (0., 60.), Some("old"), None);
        assert_eq!(merged.buckets, raw.buckets);
        assert!(merged
            .segments
            .iter()
            .all(|s| s.project.as_deref() == Some("canonical")));
        assert_eq!(original, serde_json::to_string(&devices).unwrap());
        assert_eq!(
            replay_with_aliases(&devices, &BTreeMap::new(), (0., 60.), Some("old"), None),
            raw
        );
    }
}
