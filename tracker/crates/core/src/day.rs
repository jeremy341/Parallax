//! One local day out of the journal. The rules read back over midnight (the window in front, a turn still running,
//! the seconds a present written just after it covers), so a day is counted from its neighbours' events too and what
//! falls outside it is cut off.

use std::path::Path;

use chrono::{Local, NaiveDate, TimeZone};

use crate::credit::{Credit, TURN_MAX_SECS};
use crate::event::{load_events, Event, Kind};
use crate::parallax1::TRIP_SECS;

/// How far past each end of a day an event can still bear on it: an agent turn runs this long at most, and parallax_1
/// reaches a trip further.
const MARGIN_SECS: f64 = TURN_MAX_SECS + TRIP_SECS;
/// How far before a day parallax_1 reads the sessions' events: a reply counts by the prompt hours before it.
const SESSION_SECS: f64 = 24.0 * 3600.0;

/// The local midnights the day starts and ends at, as unix seconds.
pub fn bounds(date: NaiveDate) -> (f64, f64) {
    let midnight = |d: NaiveDate| {
        Local.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap_or_default()).earliest().map_or(0.0, |t| t.timestamp() as f64)
    };
    (midnight(date), date.succ_opt().map_or(f64::MAX, midnight))
}

/// The events the rules need to count `date`, from a journal in time order.
pub fn around(events: Vec<Event>, date: NaiveDate) -> Vec<Event> {
    let (start, end) = bounds(date);
    let (from, to) = (start - MARGIN_SECS, end + MARGIN_SECS);
    // What was in front and what the computer could see stay true until they change, however long ago that was.
    let last = |wanted: fn(&Kind) -> bool| events.iter().rposition(|e| e.ts < from && wanted(&e.kind));
    let state = [
        last(|k| matches!(k, Kind::Focus { .. })),
        last(|k| matches!(k, Kind::Backends { .. })),
        last(|k| matches!(k, Kind::Start { .. })),
        last(|k| matches!(k, Kind::Idle {})),
        last(|k| matches!(k, Kind::Pause { .. } | Kind::Resume {})),
    ];
    let session = |e: &Event| e.kind.session().is_some() && e.ts >= start - SESSION_SECS && e.ts < to;
    events
        .into_iter()
        .enumerate()
        .filter(|(i, e)| (e.ts >= from && e.ts < to) || session(e) || state.contains(&Some(*i)))
        .map(|(_, e)| e)
        .collect()
}

/// `around`, read from the logs in `dir`.
pub fn load(dir: &Path, date: NaiveDate) -> std::io::Result<Vec<Event>> {
    let mut events = Vec::new();
    for day in [date.pred_opt(), Some(date), date.succ_opt()].into_iter().flatten() {
        let path = dir.join(format!("events-{day}.jsonl"));
        if path.exists() {
            events.extend(load_events(&path)?);
        }
    }
    Ok(around(events, date))
}

/// The parts of the credits that fall on `date`.
pub fn clip(credits: Vec<Credit>, date: NaiveDate) -> Vec<Credit> {
    let (start, end) = bounds(date);
    credits
        .into_iter()
        .filter(|c| c.end > start && c.start < end)
        .map(|mut c| {
            c.start = c.start.max(start);
            c.end = c.end.min(end);
            c
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credit::{total_credit_secs, Rule};
    use crate::event::Class;

    #[test]
    fn a_reply_read_after_midnight_finds_the_prompt_more_than_a_turn_before_the_day() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        let start = bounds(date).0;
        let at = |t: f64, kind: Kind| Event::new(start + t, Some("demo/project".into()), kind);
        let session = || "s".to_string();
        let mut events = vec![
            at(-4.0 * 3600.0 - 1200.0, Kind::Prompt { words: 12, pasted: false, model: None, session: session(), shape: None, version: None, via: None }),
            at(-1800.0, Kind::ReplyDone { session: session(), reply_words: 400, tools: 0, files_changed: 0, model: None }),
            at(0.0, Kind::Focus { class: Class::Editor, app: None }),
        ];
        // There, without touching anything.
        events.extend((1..=5).map(|i| at(60.0 * f64::from(i), Kind::Present { input: Some("000000000000000".into()) })));
        let read = total_credit_secs(&clip(Rule::Parallax1.apply(&around(events, date)), date));
        assert!((read - (60.0 * 400.0 / 230.0 + 60.0)).abs() < 0.01, "{read}");
    }
}
