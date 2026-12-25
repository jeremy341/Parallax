//! One local day out of the journal. The rules read back over midnight (the window in front, a turn still running,
//! the seconds a present written just after it covers), so a day is counted from its neighbours' events too and what
//! falls outside it is cut off.

use std::path::Path;

use chrono::{Local, NaiveDate, TimeZone};

use crate::credit::{Credit, TURN_MAX_SECS};
use crate::event::{load_events, Event, Kind};

/// How far past each end of a day an event can still bear on it: an agent turn runs this long at most.
const MARGIN_SECS: f64 = TURN_MAX_SECS;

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
    let focus = last(|k| matches!(k, Kind::Focus { .. }));
    let backends = last(|k| matches!(k, Kind::Backends { .. }));
    events
        .into_iter()
        .enumerate()
        .filter(|(i, e)| (e.ts >= from && e.ts < to) || Some(*i) == focus || Some(*i) == backends)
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
