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
/// And how far before the margin it reads screen text: a part pays nothing when it was shown within a day.
const TEXT_SECS: f64 = 24.0 * 3600.0;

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
        .filter(|(i, e)| {
            let text = matches!(e.kind, Kind::ScreenText { .. }) && e.ts >= from - TEXT_SECS && e.ts < to;
            (e.ts >= from && e.ts < to) || text || session(e) || state.contains(&Some(*i))
        })
        .map(|(_, e)| e)
        .collect()
}

/// `around`, read from the logs in `dir`.
pub fn load(dir: &Path, date: NaiveDate) -> std::io::Result<Vec<Event>> {
    assemble(date, |day| journal(dir, day))
}

/// One day's journal file, empty when there is none.
pub(crate) fn journal(dir: &Path, day: NaiveDate) -> std::io::Result<Vec<Event>> {
    let path = dir.join(format!("events-{day}.jsonl"));
    if path.exists() { load_events(&path) } else { Ok(Vec::new()) }
}

/// `load`, with the journal files read by `read`: a caller counting many days reads each file once.
pub(crate) fn assemble(date: NaiveDate, mut read: impl FnMut(NaiveDate) -> std::io::Result<Vec<Event>>) -> std::io::Result<Vec<Event>> {
    let mut events = Vec::new();
    if let Some(day) = date.pred_opt().and_then(|d| d.pred_opt()) {
        events.extend(read(day)?.into_iter().filter(|e| matches!(e.kind, Kind::ScreenText { .. })));
    }
    for day in [date.pred_opt(), Some(date), date.succ_opt()].into_iter().flatten() {
        events.extend(read(day)?);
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
    use crate::event::{Class, Place, TextBlock};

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

    /// Text shown just before midnight and read into the day, last shown under 24 hours earlier: that was just before
    /// midnight two days back, in the journal file of that day.
    #[test]
    fn text_shown_within_a_day_is_read_from_two_days_back() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        let start = bounds(date).0;
        let text = |t: f64| {
            let blocks = vec![TextBlock { key: "0123456789abcdef".into(), words: 400 }];
            Event::new(start + t, None, Kind::ScreenText { place: Place::Editor, blocks })
        };
        let dir = std::env::temp_dir().join(format!("parallax-day-text-{}", std::process::id()));
        let write = |day: NaiveDate, events: &[Event]| {
            let lines: String = events.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
            std::fs::write(dir.join(format!("events-{day}.jsonl")), lines).unwrap();
        };
        std::fs::create_dir_all(&dir).unwrap();
        // Input in the seconds [from, to) of the minute that ends at `t`.
        let present = |t: f64, from: u32, to: u32| {
            let bits: u64 = (from..to).map(|i| 1 << i).sum();
            Event::new(start + t, None, Kind::Present { input: Some(format!("{bits:015x}")) })
        };
        let yesterday = date.pred_opt().unwrap();
        let focus = Event::new(start - 100.0, Some("demo/project".into()), Kind::Focus { class: Class::Editor, app: None });
        write(yesterday, &[focus, text(-30.0), present(0.0, 20, 40)]);
        write(date, &[present(120.0, 0, 1)]);
        let secs = || total_credit_secs(&clip(Rule::Parallax1.apply(&load(&dir, date).unwrap()), date));
        let fresh = secs();
        write(yesterday.pred_opt().unwrap(), &[text(-86_410.0)]);
        let spent = secs();
        std::fs::remove_dir_all(&dir).ok();
        // The 80 s quiet stretch over midnight goes; the 30 s after each input stay.
        assert!(fresh - spent > 45.0, "{fresh} {spent}");
    }
}
