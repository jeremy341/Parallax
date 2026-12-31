//! What the window in front was for during counted time (docs/window-kinds.md): a focus hint and finer labels for the
//! person, a summary for a program they allowed. Read from the events when asked, nothing stored. No total, goal,
//! streak, badge, leaderboard, check or approval reads it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::extract::{Query, State};
use axum::response::Response;
use chrono::NaiveDate;
use deadpool_postgres::GenericClient;
use parallax_core::event::{Category, Event};
use parallax_core::window_time::{window_time, Computer, Counted, WindowTime};
use parallax_core::Interval;
use serde::{Deserialize, Serialize};

use crate::aliases;
use crate::api::app::{reply, signed};
use crate::api::stats::carved;
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::util::{err, now, Res};
use crate::windows::{Window, DAYS_MAX};
use crate::St;

/// A category still in front this long after its event, with nothing to end it, is no longer looked for.
const LOOKBACK: f64 = 6.0 * 3600.0;

/// The counted time of `range` in these projects (all when none are named), and what was in front of it.
pub(crate) async fn load(c: &impl tokio_postgres::GenericClient, user_id: i64, projects: Option<&[String]>, range: Interval) -> Res<WindowTime> {
    let mut spans = carved(c, user_id, range.0, range.1).await?;
    if let Some(wanted) = projects {
        spans.retain(|s| s.project.as_ref().is_some_and(|p| wanted.contains(p)));
    }
    let mut counted: BTreeMap<i64, Vec<Counted>> = BTreeMap::new();
    for s in spans {
        counted.entry(s.device_id).or_default().push(Counted { start: s.start, end: s.end, project: s.project });
    }
    let (from, to) = (range.0 - LOOKBACK, range.1);
    let devices: Vec<i64> = counted.keys().copied().collect();
    // Only the logs of computers that wrote any are read.
    let writing: Vec<i64> = c
        .query(
            "SELECT d.id FROM unnest($1::int8[]) AS d(id) WHERE EXISTS (
                 SELECT 1 FROM events WHERE device_id = d.id AND kind = 'window_kind' AND ts >= $2 AND ts < $3)",
            &[&devices, &from, &to],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut logs: HashMap<i64, Vec<Event>> = HashMap::new();
    if !writing.is_empty() {
        // The presence that covers the last moments of the range is reported up to a minute after it.
        let rows = c
            .query(
                "SELECT device_id, body FROM events WHERE device_id = ANY($1) AND ts >= $2 AND ts < $3
                   AND kind IN ('window_kind', 'focus', 'idle', 'pause', 'start', 'backends', 'present')
                 ORDER BY device_id, ts, seq",
                &[&writing, &from, &(to + 60.0)],
            )
            .await?;
        for r in &rows {
            // One that no longer reads says nothing about the window.
            if let Ok(e) = serde_json::from_value(r.get(1)) {
                logs.entry(r.get(0)).or_default().push(e);
            }
        }
    }
    let computers: Vec<Computer> = counted
        .iter()
        .map(|(device, counted)| Computer { events: logs.get(device).map_or(&[][..], Vec::as_slice), counted })
        .collect();
    Ok(window_time(&computers, range))
}

/// The seconds of each category, without projects.
pub(crate) fn by_category(time: &WindowTime) -> BTreeMap<Category, f64> {
    let mut out = BTreeMap::new();
    for ((_, category), secs) in &time.by {
        *out.entry(*category).or_default() += secs;
    }
    out
}

/// Notes that the consent page the person just answered said programs get window kind totals: the newest projects and
/// dates of this connection are the ones ticked there.
pub(crate) async fn told(c: &impl GenericClient, grant: i64) -> Res<()> {
    c.execute(
        "UPDATE grant_windows SET window_terms = 1 WHERE id = (SELECT max(id) FROM grant_windows WHERE grant_id = $1)",
        &[&grant],
    )
    .await?;
    Ok(())
}

/// Those of `windows` (a connection's, as `windows::load` gives them) ticked on a page that said so.
pub(crate) async fn told_windows(c: &deadpool_postgres::Client, grant: i64, user_id: i64, windows: &[Window]) -> Res<Vec<Window>> {
    let map = aliases::map(c, user_id).await?;
    // What `load` left out, a hidden project, stays out.
    let shown: BTreeSet<&str> = windows.iter().flat_map(|w| &w.projects).map(String::as_str).collect();
    let rows = c
        .query("SELECT projects, from_day, to_day FROM grant_windows WHERE grant_id = $1 AND window_terms >= 1 ORDER BY id", &[&grant])
        .await?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let stored: Vec<String> = r.get(0);
            let projects: BTreeSet<String> = stored.iter().map(|p| aliases::canonical(&map, p)).filter(|p| shown.contains(p)).map(String::from).collect();
            (!projects.is_empty()).then(|| Window { projects: projects.into_iter().collect(), start: r.get(1), end: r.get(2) })
        })
        .collect())
}

#[derive(Deserialize)]
pub struct Days {
    from: Option<String>,
    to: Option<String>,
    project: Option<String>,
}

#[derive(Serialize)]
struct Seconds {
    id: Category,
    seconds: u64,
}

#[derive(Serialize)]
struct Body {
    from: String,
    to: String,
    /// Whether any computer ever wrote a window kind. The pages show nothing about them until one did.
    ever: bool,
    counted_s: u64,
    known_s: u64,
    /// Video, social, game and chat: the focus hint.
    hint: Vec<Seconds>,
    /// The finer kinds of work.
    labels: Vec<Seconds>,
}

async fn days_body(st: &St, s: Option<Session>, q: Days) -> Res<Body> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let day = |d: Option<&str>, or: NaiveDate| match d {
        None => Ok(or),
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| err(axum::http::StatusCode::BAD_REQUEST, "give days as YYYY-MM-DD")),
    };
    let to = day(q.to.as_deref(), local_day(tz, now()))?;
    let from = day(q.from.as_deref(), to)?;
    if from > to || (to - from).num_days() >= DAYS_MAX {
        return Err(err(axum::http::StatusCode::BAD_REQUEST, "the dates must be in order and span at most 366 days"));
    }
    let range = (day_start(tz, from), day_start(tz, to.succ_opt().unwrap_or(to)));
    let c = st.pool.get().await?;
    let project = match q.project.filter(|p| !p.is_empty()) {
        Some(name) => Some([aliases::canonical(&aliases::map(&c, u.id).await?, &name).to_string()]),
        None => None,
    };
    let ever: bool = c
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM devices d WHERE d.user_id = $1
                 AND EXISTS (SELECT 1 FROM events WHERE device_id = d.id AND kind = 'window_kind'))",
            &[&u.id],
        )
        .await?
        .get(0);
    let time = match ever {
        true => load(&**c, u.id, project.as_ref().map(|p| p.as_slice()), range).await?,
        false => WindowTime::default(),
    };
    let (hint, labels) = by_category(&time)
        .into_iter()
        .map(|(id, seconds)| Seconds { id, seconds: seconds as u64 })
        .filter(|s| s.seconds > 0)
        .partition(|s| s.id.may_be_away());
    Ok(Body {
        from: from.to_string(),
        to: to.to_string(),
        ever,
        counted_s: time.counted as u64,
        known_s: time.known as u64,
        hint,
        labels,
    })
}

/// `GET /api/app/windows`: the signed-in person's own, for a day (today unless named) or a range, and one project or all.
pub async fn days(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<Days>) -> Response {
    reply(days_body(&st, s, q).await)
}
