//! How much counted time had a window of each `Category` in front (docs/window-kinds.md). Kept apart from the counting
//! rule: it reads what the rule already counted and changes none of it.

use std::collections::BTreeMap;

use crate::event::{decode_input_mask, Category, Event, Kind, INPUT_WINDOW_SECS};
use crate::{total_secs, union, Interval};

/// A stretch the rule counted for one computer, after computers that overlap were carved apart.
pub struct Counted {
    pub start: f64,
    pub end: f64,
    pub project: Option<String>,
}

pub struct Computer<'a> {
    /// Its log, in time order with the journal's order kept between equal times. Only `window_kind`, `focus`, `idle`,
    /// `pause`, `start`, `backends` and `present` are read.
    pub events: &'a [Event],
    pub counted: &'a [Counted],
}

#[derive(Debug, Default, PartialEq)]
pub struct WindowTime {
    /// All the counted seconds looked at.
    pub counted: f64,
    /// Those with a window of any category in front. The rest is not known: the setting was off, or the window is on no
    /// list. Never read it as time spent focused.
    pub known: f64,
    /// Seconds by project and category. For a category that may be away, only those in a minute that also had input.
    pub by: BTreeMap<(Option<String>, Category), f64>,
}

/// Which category the computer had in front, as disjoint stretches in time order.
fn held(events: &[Event]) -> Vec<(Interval, Category)> {
    let mut out = Vec::new();
    let mut open: Option<(f64, Category)> = None;
    for e in events {
        let next = match &e.kind {
            Kind::WindowKind { category } => category.filter(|c| *c != Category::Unknown),
            Kind::Focus { .. } | Kind::Idle {} | Kind::Start { .. } | Kind::Pause { .. } => None,
            Kind::Backends { focus, .. } if focus.is_empty() || focus == "none" => None,
            _ => continue,
        };
        if let Some((from, category)) = open.take() {
            if e.ts > from {
                out.push(((from, e.ts), category));
            }
        }
        open = next.map(|category| (e.ts, category));
    }
    if let Some((from, category)) = open {
        out.push(((from, f64::INFINITY), category));
    }
    out
}

/// The minutes the computer reported input in: the 60 seconds before a `present` with any input, or before one from a
/// computer that can't say which seconds.
fn input_minutes(events: &[Event]) -> Vec<Interval> {
    let minutes = events.iter().filter_map(|e| {
        let Kind::Present { input } = &e.kind else { return None };
        let any = input.as_deref().is_none_or(|mask| decode_input_mask(mask).is_some_and(|bits| bits != 0));
        any.then_some((e.ts - INPUT_WINDOW_SECS, e.ts))
    });
    union(minutes.collect())
}

/// The parts of sorted, disjoint `list` that lie in [lo, hi).
fn inside(list: &[Interval], (lo, hi): Interval) -> f64 {
    let first = list.partition_point(|iv| iv.1 <= lo);
    list[first..].iter().take_while(|iv| iv.0 < hi).map(|iv| iv.1.min(hi) - iv.0.max(lo)).sum()
}

/// The counted seconds of `range`, by project and by what was in front.
pub fn window_time(computers: &[Computer], range: Interval) -> WindowTime {
    let mut out = WindowTime::default();
    for computer in computers {
        let held = held(computer.events);
        let input = input_minutes(computer.events);
        for span in computer.counted {
            let (lo, hi) = (span.start.max(range.0), span.end.min(range.1));
            if hi <= lo {
                continue;
            }
            out.counted += total_secs(&[(lo, hi)]);
            let first = held.partition_point(|h| h.0 .1 <= lo);
            for &((from, to), category) in held[first..].iter().take_while(|h| h.0 .0 < hi) {
                let part = (from.max(lo), to.min(hi));
                out.known += part.1 - part.0;
                let secs = if category.may_be_away() { inside(&input, part) } else { part.1 - part.0 };
                if secs > 0.0 {
                    *out.by.entry((span.project.clone(), category)).or_default() += secs;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ts: f64, kind: Kind) -> Event {
        Event::new(ts, None, kind)
    }

    fn kind(ts: f64, category: Category) -> Event {
        at(ts, Kind::WindowKind { category: Some(category) })
    }

    fn input(ts: f64, mask: Option<&str>) -> Event {
        at(ts, Kind::Present { input: mask.map(String::from) })
    }

    fn focus(ts: f64) -> Event {
        at(ts, Kind::Focus { class: crate::event::Class::Editor, app: None })
    }

    fn seen(events: &[Event], from: f64, to: f64) -> WindowTime {
        let counted = [Counted { start: from, end: to, project: Some("game".into()) }];
        window_time(&[Computer { events, counted: &counted }], (0.0, 1e9))
    }

    fn secs(time: &WindowTime, category: Category) -> f64 {
        time.by.get(&(Some("game".into()), category)).copied().unwrap_or(0.0)
    }

    #[test]
    fn a_category_holds_until_what_ends_it() {
        let pause = Kind::Pause { until: 1e12 };
        let backends = Kind::Backends { focus: "none".into(), idle: String::new() };
        let start = Kind::Start { version: String::new(), os: String::new() };
        for end in [focus(100.0).kind, Kind::Idle {}, pause, backends, start, Kind::WindowKind { category: None }] {
            let name = end.name();
            let time = seen(&[kind(40.0, Category::Design), at(100.0, end)], 0.0, 500.0);
            assert_eq!((secs(&time, Category::Design), time.known, time.counted), (60.0, 60.0, 500.0), "{name}");
        }
        // Another computer's kind of event, or one written beside it, ends nothing.
        let time = seen(&[kind(40.0, Category::Design), at(50.0, Kind::Resume {}), at(60.0, Kind::Note {})], 0.0, 500.0);
        assert_eq!(secs(&time, Category::Design), 460.0);
        // The next category takes over, and one written with its focus at the same time holds.
        let time = seen(&[kind(0.0, Category::Mail), focus(100.0), kind(100.0, Category::Meeting)], 0.0, 500.0);
        assert_eq!((secs(&time, Category::Mail), secs(&time, Category::Meeting)), (100.0, 400.0));
        let time = seen(&[kind(40.0, Category::Unknown)], 0.0, 500.0);
        assert_eq!((time.known, time.by.len()), (0.0, 0));
    }

    #[test]
    fn what_may_be_away_needs_input_in_the_minute_and_labels_do_not() {
        // Minutes before 60 and 180 had input (one by mask, one whole), the one before 120 had none.
        let presence = [input(60.0, Some("000000000000001")), input(120.0, Some("000000000000000")), input(180.0, None)];
        for (category, expected) in [(Category::Video, 120.0), (Category::Social, 120.0), (Category::Deploying, 240.0)] {
            let mut events = vec![kind(0.0, category)];
            events.extend(presence.iter().cloned());
            let time = seen(&events, 0.0, 240.0);
            assert_eq!((secs(&time, category), time.known), (expected, 240.0), "{category:?}");
        }
        // The edges of a minute: 30 s of the counted stretch lie in the minute before 60.
        let time = seen(&[kind(0.0, Category::Chat), input(60.0, None)], 30.0, 90.0);
        assert_eq!(secs(&time, Category::Chat), 30.0);
    }

    #[test]
    fn only_counted_time_of_the_range_is_looked_at_for_each_computer() {
        let events = [kind(0.0, Category::Planning)];
        let counted = [
            Counted { start: 10.0, end: 50.0, project: Some("game".into()) },
            Counted { start: 90.0, end: 130.0, project: None },
        ];
        let other = [Counted { start: 50.0, end: 60.0, project: Some("game".into()) }];
        let time = window_time(&[Computer { events: &events, counted: &counted }, Computer { events: &[], counted: &other }], (20.0, 100.0));
        assert_eq!((time.counted, time.known), (50.0, 40.0));
        assert_eq!(time.by.into_iter().collect::<Vec<_>>(), [((None, Category::Planning), 10.0), ((Some("game".into()), Category::Planning), 30.0)]);
    }
}
