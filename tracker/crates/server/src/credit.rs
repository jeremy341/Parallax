//! Everything that writes a user's credit locks the user row first (before any of the user's device rows), so concurrent
//! uploads from two devices of one user serialize there and each sees the other's committed events and spans.

use std::collections::{BTreeMap, HashMap};
use std::cmp::Ordering;
use std::ops::Bound::{Excluded, Unbounded};

use anyhow::Result;
use chrono::{DateTime, Days, NaiveDate, Offset, TimeZone};
use chrono_tz::Tz;
use parallax_core::credit::{agent_turns, reading_review_gaps, unsettled_labels, Credit, Rule, FILL_SECS, REVISION, TURN_MAX_SECS};
use parallax_core::event::Event;
use parallax_core::parallax1::{ANSWER_REACH_SECS, TRIP_SECS};
use parallax_core::union;
use serde_json::Value;
use tokio_postgres::Transaction;

pub const RULE: Rule = Rule::CURRENT;
// Spans that end more than SETTLE before a batch's first event are final, so a new event may only change credit that
// reaches back at most this far: the rule's typing lookback, answer window and edit evidence must each be at most
// SETTLE.
const SETTLE: f64 = 3600.0;
// parallax_1 reaches further: a turn runs as far as its computer's log goes within TURN_MAX, and a trip hangs on the time
// after it, so an event changes credit at most this long before it (props test `later_events_leave_earlier_credit_alone`).
const JOINED_SETTLE: f64 = TURN_MAX_SECS + TRIP_SECS;
/// An event sent this long after a moment can no longer change the credit at it, under either rule.
pub const SETTLED_AFTER: f64 = if JOINED_SETTLE > SETTLE { JOINED_SETTLE } else { SETTLE };
// A relabeled answer reaches this far before itself, and a trip beside it further (`unsettled_labels` allows for less).
const JOINED_RELABEL: f64 = ANSWER_REACH_SECS + TRIP_SECS;
// Credit at or after the cut may depend on events up to this far before it: a reply can be read until read_expiry
// after it finished, and bridging time leans on credit up to BRIDGE_MAX before it (and on input up to two BRIDGE_MAX
// before it), so read_expiry plus BRIDGE_MAX must be at most CONTEXT (a reply from before the loaded events has
// expired by then).
// `credit::tests::the_rule_stays_inside_what_the_server_loads` fails when the defaults outgrow either.
const CONTEXT: f64 = 2.5 * 3600.0;
// How far before the loaded events a turn's start and end are still read, to know which turns run at the edge.
const AGENT_CONTEXT: f64 = 24.0 * 3600.0;
// How far before the loaded events the edits that label a turn are still read (credit_v11): a loaded reply can belong to a
// prompt up to TURN_MAX before it, which the session's edits up to FILL before that prompt can label.
const EDIT_CONTEXT: f64 = TURN_MAX_SECS + FILL_SECS;
/// Stored spans are split to at most this length so range queries can bound start_ts.
pub const MAX_SPAN: f64 = 6.0 * 3600.0;

// Which class owns a second two devices both have: the order the live rule and every rule but credit_v10 resolve them in.
const TYPING_FIRST_PRIORITY: &[&str] = &["typing", "editing", "terminal", "testing", "reading", "bridge", "trip"];

/// credit_v10's order, for the spans it stored. It names every class, so lists of classes follow it too.
pub const PRIORITY: &[&str] = &["interaction", "editing", "terminal", "testing", "docs", "typing", "reading", "bridge", "trip"];

pub fn local_day(tz: Tz, t: f64) -> NaiveDate {
    DateTime::from_timestamp(t.floor() as i64, 0).map_or(NaiveDate::MIN, |d| d.with_timezone(&tz).date_naive())
}

/// Today in every zone chrono-tz knows, for a query to look up by the person's zone name, and today in UTC for any other.
/// Postgres doesn't know every name browsers report (prod's has no Asia/Calcutta), so a query can't work it out itself.
pub fn todays(t: f64) -> (Vec<&'static str>, Vec<NaiveDate>, NaiveDate) {
    let zones = chrono_tz::TZ_VARIANTS.iter();
    (zones.clone().map(|z| z.name()).collect(), zones.map(|&z| local_day(z, t)).collect(), local_day(chrono_tz::UTC, t))
}

/// Local midnight, or the first valid local time after it on DST-gap days.
pub fn day_start(tz: Tz, d: NaiveDate) -> f64 {
    for h in 0..4 {
        if let Some(t) = d.and_hms_opt(h, 0, 0).and_then(|n| tz.from_local_datetime(&n).earliest()) {
            return t.timestamp() as f64;
        }
    }
    d.and_hms_opt(0, 0, 0).map_or(0.0, |n| n.and_utc().timestamp() as f64)
}

/// The zone's UTC offsets over `[from, to)` as parallel start, end and seconds-east lists, the last one open ended.
/// Queries take these instead of a zone name: Postgres rejects some names chrono-tz accepts (`US/Pacific` on
/// the Debian image) and reads others (`CET`) as a fixed abbreviation.
pub fn offsets(tz: Tz, from: f64, to: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let at = |t: i64| DateTime::from_timestamp(t, 0).map_or(0, |d| d.with_timezone(&tz).offset().fix().local_minus_utc());
    let (mut lo, to) = (from.floor() as i64, to.ceil() as i64);
    let mut offset = at(lo);
    let (mut starts, mut ends, mut east) = (vec![from], Vec::new(), vec![f64::from(offset)]);
    // No zone changes its offset twice within a day, so a day's step finds every change.
    while lo < to {
        let mut hi = lo.saturating_add(86_400).min(to);
        if at(hi) != offset {
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if at(mid) == offset { lo = mid } else { hi = mid }
            }
            offset = at(hi);
            ends.push(hi as f64);
            starts.push(hi as f64);
            east.push(f64::from(offset));
        }
        lo = hi;
    }
    ends.push(f64::INFINITY);
    (starts, ends, east)
}

fn next_day(d: NaiveDate) -> NaiveDate {
    d.checked_add_days(Days::new(1)).unwrap_or(d)
}

#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub(crate) start: f64,
    pub(crate) end: f64,
    pub(crate) project: Option<String>,
    pub(crate) class: String,
    pub(crate) typing_first: bool,
}

fn split(start: f64, end: f64) -> impl Iterator<Item = (f64, f64)> {
    let n = ((end - start) / MAX_SPAN).ceil().max(1.0) as usize;
    let step = (end - start) / n as f64;
    (0..n).map(move |i| (start + step * i as f64, if i + 1 == n { end } else { start + step * (i + 1) as f64 }))
}

/// What an upload reads again: the state left by the events before `$2`, the agent events and screen text from `$3`, the
/// edits from `$4` and every event from `$2` on, for device `$1`. parallax_1 pays a part of a file or page only when no
/// screen text named it in the day before.
///
/// parallax_1 reads these for every computer of the user (props test `a_bounded_stretch_of_the_log_counts_the_same`).
/// It needs every pause and resume from `$3`, not only the last: a resume ends another computer's timed pause even when
/// this one paused again since, and one after tracking off is told apart by the mark before it. Anything older is over:
/// a resume before `$3` ends only pauses begun before it, which end within PAUSE_MAX of it, before the cut.
///
/// State can be arbitrarily old (tracking switched off is a pause with no end), so those lookups have no time bound and
/// migration 0023's partial indexes keep them from reading the whole history. The heartbeat with the newest `at` is the
/// one exception: `at` is within 600 s of `ts`, so with `n` the newest heartbeat by `ts` that qualifies, the winner has
/// `ts >= winner.at - 600 >= n.at - 600 >= n.ts - 1200`. The 1201 leaves room for `ts::numeric` rounding.
#[doc(hidden)]
pub const CONTEXT_EVENTS: &str = "(SELECT seq, body FROM events WHERE device_id = $1 AND ts < $2 AND kind = 'focus' ORDER BY ts DESC, seq DESC LIMIT 1)
             UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts < $2 AND (kind = 'start' OR
                         (kind = 'backends' AND COALESCE(body->>'focus', '') IN ('', 'none'))) ORDER BY ts DESC, seq DESC LIMIT 1)
             UNION ALL (SELECT e.seq, e.body FROM events e WHERE e.device_id = $1 AND e.ts < $2 AND e.kind = 'pause'
                         AND CASE WHEN jsonb_typeof(e.body->'until') = 'number' THEN (e.body->>'until')::numeric END > $2::float8::numeric
                         AND NOT EXISTS (SELECT 1 FROM events r WHERE r.device_id = e.device_id AND r.kind = 'resume'
                                         AND r.ts < $2 AND (r.ts, r.seq) > (e.ts, e.seq))
                         ORDER BY (e.body->>'until')::numeric DESC, e.ts, e.seq LIMIT 1)
             UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts < $3 AND kind IN ('pause', 'resume') ORDER BY ts DESC, seq DESC LIMIT 1)
             UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $3 AND ts < $2 AND kind IN ('pause', 'resume'))
             UNION ALL (SELECT h.seq, h.body FROM events h WHERE h.device_id = $1 AND h.ts < $2 AND h.kind = 'heartbeat'
                         AND h.project IS NOT NULL AND COALESCE(h.body->>'path', '') <> ''
                         AND CASE WHEN jsonb_typeof(h.body->'at') = 'number'
                                  THEN abs(h.ts::numeric - (h.body->>'at')::numeric) <= 600 ELSE false END
                         AND (COALESCE((h.body->'ai_lines') > '0'::jsonb AND jsonb_typeof(h.body->'ai_lines') = 'number', false) = false
                              OR COALESCE((h.body->'human_lines') > '0'::jsonb AND jsonb_typeof(h.body->'human_lines') = 'number', false))
                         AND h.ts >= (SELECT n.ts FROM events n WHERE n.device_id = $1 AND n.ts < $2 AND n.kind = 'heartbeat'
                         AND n.project IS NOT NULL AND COALESCE(n.body->>'path', '') <> ''
                         AND CASE WHEN jsonb_typeof(n.body->'at') = 'number'
                                  THEN abs(n.ts::numeric - (n.body->>'at')::numeric) <= 600 ELSE false END
                         AND (COALESCE((n.body->'ai_lines') > '0'::jsonb AND jsonb_typeof(n.body->'ai_lines') = 'number', false) = false
                              OR COALESCE((n.body->'human_lines') > '0'::jsonb AND jsonb_typeof(n.body->'human_lines') = 'number', false))
                                      ORDER BY n.ts DESC LIMIT 1) - 1201
                         ORDER BY (h.body->>'at')::numeric DESC, h.seq DESC LIMIT 1)
             UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $3 AND ts < $2 AND kind IN
                         ('agent_start', 'prompt', 'reply_done', 'answered', 'background_start', 'background_done', 'screen_text'))
             UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $4 AND ts < $2 AND kind = 'agent_edit')
             UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $2)";

/// Runs inside the upload transaction, which holds the user row lock and then the device's.
pub async fn recompute_device(tx: &Transaction<'_>, device_id: i64, user_id: i64, from: f64, to: f64) -> Result<()> {
    recompute(tx, user_id, &[device_id], from, to).await
}

/// Stores again what events at or after `from` can change. `changed` are the devices whose events are new: their agent time
/// and review gaps are stored again too. A rule that joins computers takes one call for any of them and replaces the spans
/// of all of them; any other takes one device at a time.
async fn recompute(tx: &Transaction<'_>, user_id: i64, changed: &[i64], from: f64, to: f64) -> Result<()> {
    let tz = lock_user(tx, user_id).await?;
    let effective_from = effective_from(tx, user_id).await?;
    // Historical uploads are retained for comparison, but cannot revise published
    // credit before the cutover. Clamp the usual incremental lookback as well.
    if effective_from.is_some_and(|at| to < at) {
        return Ok(());
    }
    let floor = effective_from.unwrap_or(f64::NEG_INFINITY);
    let joins = RULE.joins();
    let (settle, relabel) = if joins { (JOINED_SETTLE, JOINED_RELABEL) } else { (SETTLE, 0.0) };
    // A prompt, reply or answer that names no project is labeled by its session's edits, which can arrive later (credit_v11),
    // so the credit of one whose turn or FILL window reaches `from` is stored again from where it begins.
    let mut cut = from - settle;
    for &device in changed {
        cut = cut.min(unsettled(tx, device, from).await? - relabel);
    }
    let cut = cut.max(floor);
    // An agent turn that runs at the cut is rewritten from its start (below), and where it ends depends on every event
    // up to TURN_MAX after it.
    let ctx = cut - CONTEXT.max(TURN_MAX_SECS);

    // Every device whose rows from the cut are replaced, in the order added (parallax_1 gives a tie to the first).
    let devices: Vec<i64> = if joins {
        let rows = tx.query("SELECT id FROM devices WHERE user_id = $1 ORDER BY id", &[&user_id]).await?;
        rows.iter().map(|r| r.get(0)).collect()
    } else {
        changed.to_vec()
    };
    // One whose log ends this long before the context can't touch credit after the cut: nothing it holds lasts a day but a
    // pause (25 h), which is over before the cut, and tracking switched off, which stops only itself. A resume it holds
    // only ends pauses begun before it, which are over before the cut too.
    let read: Vec<i64> = if joins {
        let rows = tx
            .query(
                "SELECT id FROM devices WHERE user_id = $1 AND (id = ANY($2) OR last_event_ts IS NULL OR last_event_ts >= $3) ORDER BY id",
                &[&user_id, &changed, &(ctx - AGENT_CONTEXT)],
            )
            .await?;
        rows.iter().map(|r| r.get(0)).collect()
    } else {
        changed.to_vec()
    };
    let mut logs: Vec<Vec<Event>> = Vec::with_capacity(read.len());
    for &device in &read {
        let rows = tx
            .query(CONTEXT_EVENTS, &[&device, &ctx, &(ctx - AGENT_CONTEXT), &(ctx - EDIT_CONTEXT)])
            .await?;
        let mut rows: Vec<(i64, Value)> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
        rows.sort_by_key(|r| r.0);
        logs.push(rows.into_iter().filter_map(|(_, b)| serde_json::from_value(b).ok()).collect());
    }

    // Time the person deleted stays deleted, whatever the events around it would now be worth.
    let erased = crate::history::load(tx, user_id).await?;
    let computed = RULE.apply_joined(&logs.iter().map(Vec::as_slice).collect::<Vec<_>>());
    let credits: Vec<(i64, Piece)> = computed.iter()
        .filter(|(_, c)| c.end > cut)
        .flat_map(|(d, c)| {
            let device = read[*d];
            let kept = erased.credit((c.start.max(cut), c.end), c.project.as_deref());
            kept.into_iter().flat_map(|(s, e)| split(s, e))
                .map(move |(s, e)| (device, Piece { start: s, end: e, project: c.project.clone(), class: c.class.as_str().into(), typing_first: false }))
        })
        .filter(|(_, p)| p.end > p.start)
        .collect();

    let mut hi = replace(tx, "spans", &devices, cut, to.max(cut)).await?;
    let owners: Vec<i64> = credits.iter().map(|c| c.0).collect();
    let starts: Vec<f64> = credits.iter().map(|(_, p)| p.start).collect();
    let ends: Vec<f64> = credits.iter().map(|(_, p)| p.end).collect();
    let projects: Vec<Option<&str>> = credits.iter().map(|(_, p)| p.project.as_deref()).collect();
    let classes: Vec<&str> = credits.iter().map(|(_, p)| p.class.as_str()).collect();
    tx.execute(
        "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule)
         SELECT d, $1, s, e, p, c, $7 FROM UNNEST($2::bigint[], $3::float8[], $4::float8[], $5::text[], $6::text[]) AS t(d, s, e, p, c)",
        &[&user_id, &owners, &starts, &ends, &projects, &classes, &RULE.name()],
    )
    .await?;
    hi = credits.iter().map(|(_, p)| p.end).fold(hi, f64::max);

    let mut first = cut;
    for &device in changed {
        let Some(at) = read.iter().position(|&d| d == device) else { continue };
        let events = &logs[at];
        // A temporary review signal is stored separately and cannot affect counted spans or trust. Where computers are
        // joined, time another one counted can arrive later, so it is taken out when the signal is read, not here.
        let counted: Vec<Credit> = if joins { Vec::new() } else { computed.iter().filter(|(d, _)| *d == at).map(|(_, c)| c.clone()).collect() };
        store_review(tx, device, user_id, cut, events, &counted).await?;
        let (agent_cut, end) = store_agents(tx, device, user_id, cut, floor, events, &erased).await?;
        (first, hi) = (first.min(agent_cut), hi.max(end));
    }
    rebuild_days(tx, user_id, tz, local_day(tz, first), local_day(tz, hi)).await
}

/// Ends the devices' rows at `cut`, returning the latest end among those it took away, or `hi` if that is later.
async fn replace(tx: &Transaction<'_>, table: &str, devices: &[i64], cut: f64, hi: f64) -> Result<f64> {
    let old: Option<f64> = tx
        .query_one(
            &format!("SELECT max(end_ts) FROM {table} WHERE device_id = ANY($1) AND start_ts >= $3 AND end_ts > $2"),
            &[&devices, &cut, &(cut - MAX_SPAN)],
        )
        .await?
        .get(0);
    tx.execute(&format!("DELETE FROM {table} WHERE device_id = ANY($1) AND start_ts >= $2"), &[&devices, &cut]).await?;
    truncate(tx, table, devices, cut).await?;
    Ok(hi.max(old.unwrap_or(cut)))
}

async fn store_review(tx: &Transaction<'_>, device_id: i64, user_id: i64, cut: f64, events: &[Event], counted: &[Credit]) -> Result<()> {
    replace(tx, "reading_review_gaps", &[device_id], cut, cut).await?;
    let flags: Vec<Piece> = reading_review_gaps(events, counted).into_iter().filter(|flag| flag.end > cut)
        .flat_map(|flag| {
            split(flag.start.max(cut), flag.end).map(move |(start, end)| Piece {
                start, end, project: Some(flag.project.clone()), class: String::new(), typing_first: false,
            })
        }).filter(|p| p.end > p.start).collect();
    let starts: Vec<f64> = flags.iter().map(|p| p.start).collect();
    let ends: Vec<f64> = flags.iter().map(|p| p.end).collect();
    let projects: Vec<Option<&str>> = flags.iter().map(|p| p.project.as_deref()).collect();
    tx.execute(
        "INSERT INTO reading_review_gaps (device_id, user_id, start_ts, end_ts, project)
         SELECT $1, $2, s, e, p FROM UNNEST($3::float8[], $4::float8[], $5::text[]) AS t(s, e, p)",
        &[&device_id, &user_id, &starts, &ends, &projects],
    ).await?;
    Ok(())
}

/// Stores one device's agent time again, returning where it was stored from and the latest end touched.
async fn store_agents(tx: &Transaction<'_>, device_id: i64, user_id: i64, cut: f64, floor: f64, events: &[Event], erased: &crate::history::Erased) -> Result<(f64, f64)> {
    let turns: Vec<(Option<String>, (f64, f64))> = agent_turns(events).into_iter().map(|(iv, project)| (project.map(str::to_string), iv)).collect();
    // A turn's agent time grows until it ends, which can be up to TURN_MAX after it started, so one that runs at the
    // cut is stored again from its start.
    let agent_cut = turns.iter().filter(|(_, (s, e))| *s < cut && *e > cut).map(|(_, (s, _))| *s).fold(cut, f64::min).max(floor);
    let mut runtime: HashMap<Option<String>, Vec<(f64, f64)>> = HashMap::new();
    for (project, iv) in turns {
        runtime.entry(project).or_default().push(iv);
    }
    let agents: Vec<Piece> = runtime
        .into_iter()
        .flat_map(|(project, ivs)| union(ivs).into_iter().map(move |iv| (project.clone(), iv)))
        .filter(|(_, (_, e))| *e > agent_cut)
        .flat_map(|(project, (s, e))| {
            let kept = erased.agent((s.max(agent_cut), e), project.as_deref());
            kept.into_iter().flat_map(|(s, e)| split(s, e))
                .map(move |(s, e)| Piece { start: s, end: e, project: project.clone(), class: "agent".into(), typing_first: false })
        })
        .filter(|p| p.end > p.start)
        .collect();
    let hi = replace(tx, "agent_spans", &[device_id], agent_cut, agent_cut).await?;
    let starts: Vec<f64> = agents.iter().map(|p| p.start).collect();
    let ends: Vec<f64> = agents.iter().map(|p| p.end).collect();
    let projects: Vec<Option<&str>> = agents.iter().map(|p| p.project.as_deref()).collect();
    tx.execute(
        "INSERT INTO agent_spans (device_id, user_id, start_ts, end_ts, project)
         SELECT $1, $2, s, e, p FROM UNNEST($3::float8[], $4::float8[], $5::text[]) AS t(s, e, p)",
        &[&device_id, &user_id, &starts, &ends, &projects],
    )
    .await?;
    Ok((agent_cut, agents.iter().map(|p| p.end).fold(hi, f64::max)))
}

/// Ends at `cut` what runs across it. No stored row is longer than MAX_SPAN (a CHECK on each of these tables), so one that
/// ends after `cut` starts at `cut - MAX_SPAN` or later, and the (device_id, start_ts) index finds it.
async fn truncate(tx: &Transaction<'_>, table: &str, devices: &[i64], cut: f64) -> Result<()> {
    tx.execute(
        &format!("UPDATE {table} SET end_ts = $2 WHERE device_id = ANY($1) AND start_ts >= $3 AND end_ts > $2"),
        &[&devices, &cut, &(cut - MAX_SPAN)],
    )
    .await?;
    Ok(())
}

pub async fn lock_user(tx: &Transaction<'_>, user_id: i64) -> Result<Tz> {
    let tz: String = tx.query_one("SELECT timezone FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?.get(0);
    Ok(tz.parse().unwrap_or(chrono_tz::UTC))
}

/// When the live rule began to count for this account: each rule's start was stored at its migration for the accounts there
/// were then. Credit before it stays as the rule of its day stored it. An account made since has no such time.
async fn effective_from(tx: &Transaction<'_>, user_id: i64) -> Result<Option<f64>> {
    Ok(tx.query_one("SELECT GREATEST(v10_effective_from, v11_effective_from, p1_effective_from) FROM users WHERE id = $1", &[&user_id]).await?.get(0))
}

/// Where the credit begins that credit_v11 labels from events before `from` and a batch starting there can still relabel.
async fn unsettled(tx: &Transaction<'_>, device_id: i64, from: f64) -> Result<f64> {
    let rows = tx
        .query(
            "SELECT body FROM events WHERE device_id = $1 AND ts >= $2 AND kind IN ('prompt', 'agent_start', 'reply_done', 'answered') ORDER BY seq",
            &[&device_id, &(from - 2.0 * TURN_MAX_SECS)],
        )
        .await?;
    let events: Vec<Event> = rows.into_iter().filter_map(|r| serde_json::from_value(r.get(0)).ok()).collect();
    Ok(unsettled_labels(&events, from))
}

pub async fn rebuild_user(pool: &deadpool_postgres::Pool, user_id: i64) -> Result<()> {
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let tz = lock_user(&tx, user_id).await?;
    let devices = tx
        .query(
            "SELECT d.id, min(e.ts), max(e.ts) FROM devices d JOIN events e ON e.device_id = d.id
             WHERE d.user_id = $1 GROUP BY d.id",
            &[&user_id],
        )
        .await?;
    if RULE.joins() {
        // One pass covers them all, from the first event any of them holds.
        let ids: Vec<i64> = devices.iter().map(|r| r.get(0)).collect();
        let ends = devices.iter().map(|r| (r.get::<_, f64>(1), r.get::<_, f64>(2)));
        let (lo, hi) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        if !ids.is_empty() {
            recompute(&tx, user_id, &ids, lo, hi).await?;
        }
    } else {
        for r in &devices {
            recompute_device(&tx, r.get(0), user_id, r.get(1), r.get(2)).await?;
        }
    }
    // The per-device pass refreshes the affected days at and after the cutover.
    // For upgraded accounts, leave pre-cutover materialized days intact.
    if effective_from(&tx, user_id).await?.is_none() {
        rebuild_all(&tx, user_id, tz).await?;
    }
    tx.execute("UPDATE users SET credit_revision = $2 WHERE id = $1", &[&user_id, &REVISION]).await?;
    tx.commit().await?;
    Ok(())
}

/// Each user is tried once per call, so one that fails doesn't stop the rest.
pub async fn rebuild_stale(pool: &deadpool_postgres::Pool) -> Result<usize> {
    let mut after = 0i64;
    let mut done = 0;
    loop {
        let next = pool
            .get()
            .await?
            .query_opt("SELECT id FROM users WHERE credit_revision < $1 AND id > $2 ORDER BY id LIMIT 1", &[&REVISION, &after])
            .await?;
        let Some(row) = next else { return Ok(done) };
        after = row.get(0);
        match rebuild_user(pool, after).await {
            Ok(()) => done += 1,
            Err(e) => tracing::warn!(user_id = after, error = format!("{e:#}"), "credit rebuild failed"),
        }
    }
}

pub async fn rebuild_all(tx: &Transaction<'_>, user_id: i64, tz: Tz) -> Result<()> {
    tx.execute("DELETE FROM user_days WHERE user_id = $1", &[&user_id]).await?;
    tx.execute("DELETE FROM user_tool_days WHERE user_id = $1", &[&user_id]).await?;
    let r = tx
        .query_one(
            "SELECT min(lo), max(hi) FROM (
                SELECT min(start_ts) lo, max(end_ts) hi FROM spans WHERE user_id = $1
                UNION ALL SELECT min(start_ts), max(end_ts) FROM agent_spans WHERE user_id = $1
                UNION ALL SELECT min(e.ts), max(e.ts) FROM events e JOIN devices d ON d.id = e.device_id
                    WHERE d.user_id = $1 AND e.kind = 'prompt') x",
            &[&user_id],
        )
        .await?;
    let (lo, hi): (Option<f64>, Option<f64>) = (r.get(0), r.get(1));
    if let (Some(lo), Some(hi)) = (lo, hi) {
        rebuild_days(tx, user_id, tz, local_day(tz, lo), local_day(tz, hi)).await?;
    }
    Ok(())
}

async fn load(tx: &Transaction<'_>, table: &str, user_id: i64, lo: f64, hi: f64) -> Result<Vec<(i64, Piece)>> {
    let (class, rule) = if table == "spans" { ("s.class", "s.rule") } else { ("'agent'", "NULL::text") };
    let rows = tx
        .query(
            &format!(
                "SELECT s.device_id, s.start_ts, s.end_ts, COALESCE(a.canonical, s.project), {class}, {rule} FROM {table} s
                 LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
                 WHERE s.user_id = $1 AND s.start_ts >= $2 AND s.start_ts < $3 AND s.end_ts > $4"
            ),
            &[&user_id, &(lo - MAX_SPAN), &hi, &lo],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let p = Piece { start: r.get::<_, f64>(1).max(lo), end: r.get::<_, f64>(2).min(hi), project: r.get(3), class: r.get(4), typing_first: r.get::<_, Option<&str>>(5).is_some_and(typing_first_rule) };
            (r.get(0), p)
        })
        .filter(|(_, p)| p.end > p.start)
        .collect())
}

/// Earlier groups win, then lower device ids, then projects in name order. Where stored spans start
/// depends on how uploads cut them up, so it must not decide who gets a second.
#[derive(Clone, Copy, Debug)]
struct TimeKey(f64);

impl PartialEq for TimeKey {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0) == Ordering::Equal
    }
}

impl Eq for TimeKey {}

impl PartialOrd for TimeKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TimeKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

pub(crate) fn carve(mut pieces: Vec<(i64, Piece)>, rank: impl Fn(&Piece) -> usize) -> Vec<(i64, Piece)> {
    pieces.sort_by(|a, b| {
        rank(&a.1).cmp(&rank(&b.1)).then(a.0.cmp(&b.0)).then(a.1.project.cmp(&b.1.project)).then(a.1.start.total_cmp(&b.1.start))
    });
    let mut covered: BTreeMap<TimeKey, f64> = BTreeMap::new();
    let mut out = Vec::new();
    for (device, p) in pieces {
        if p.end <= p.start {
            continue;
        }
        let start_key = TimeKey(p.start);
        let mut cur = p.start;
        if let Some((_, &end)) = covered.range(..=start_key).next_back() {
            if end > p.start {
                cur = end;
            }
        }
        let mut gaps = Vec::new();
        for (&key, &end) in covered.range((Excluded(start_key), Unbounded)) {
            let s = key.0;
            if s >= p.end {
                break;
            }
            if s > cur {
                gaps.push((cur, s));
            }
            cur = cur.max(end);
        }
        if cur < p.end {
            gaps.push((cur, p.end));
        }
        for (s, e) in gaps {
            out.push((device, Piece { start: s, end: e, ..p.clone() }));
        }

        // Keep the covered set coalesced. Each newly covered piece then visits only
        // the intervals it joins, instead of rescanning every adjacent interval.
        let mut merged_start = p.start;
        let mut merged_end = p.end;
        if let Some((&key, &end)) = covered.range(..=start_key).next_back() {
            if end >= p.start {
                merged_start = key.0;
                merged_end = merged_end.max(end);
            }
        }
        let mut remove = Vec::new();
        for (&key, &end) in covered.range(TimeKey(merged_start)..) {
            if key.0 > merged_end {
                break;
            }
            merged_end = merged_end.max(end);
            remove.push(key);
        }
        for key in remove {
            covered.remove(&key);
        }
        covered.insert(TimeKey(merged_start), merged_end);
    }
    out
}

fn add_by_day(out: &mut BTreeMap<(NaiveDate, String, String), f64>, tz: Tz, p: &Piece) {
    let mut t = p.start;
    while t < p.end {
        let day = local_day(tz, t);
        let end = p.end.min(day_start(tz, next_day(day)));
        let end = if end <= t { p.end } else { end };
        *out.entry((day, p.project.clone().unwrap_or_default(), p.class.clone())).or_default() += end - t;
        t = end;
    }
}

pub(crate) fn typing_first_rule(rule: &str) -> bool {
    matches!(rule, "credit_v1" | "credit_v3" | "credit_v4" | "credit_v5" | "credit_v6" | "credit_v7" | "credit_v8" | "credit_v9" | "credit_v11")
}

pub(crate) fn credit_rank(p: &Piece) -> usize {
    // Keep the project winner of the rule that stored overlapping device spans. Two rules' spans meet only where one
    // straddles a cutover before it settles.
    let (priority, offset) = if p.typing_first { (TYPING_FIRST_PRIORITY, 0) } else { (PRIORITY, TYPING_FIRST_PRIORITY.len() + 1) };
    offset + priority.iter().position(|c| *c == p.class).unwrap_or(priority.len())
}

pub async fn rebuild_days(tx: &Transaction<'_>, user_id: i64, tz: Tz, first: NaiveDate, last: NaiveDate) -> Result<()> {
    let lo = day_start(tz, first);
    let hi = day_start(tz, next_day(last));
    let credit = carve(load(tx, "spans", user_id, lo, hi).await?, credit_rank);
    let agent = carve(load(tx, "agent_spans", user_id, lo, hi).await?, |_| 0);
    let mut days = BTreeMap::new();
    for (_, p) in credit.iter().chain(&agent) {
        add_by_day(&mut days, tz, p);
    }
    tx.execute("DELETE FROM user_days WHERE user_id = $1 AND day >= $2 AND day <= $3", &[&user_id, &first, &last]).await?;
    let mut ds = Vec::new();
    let mut projects = Vec::new();
    let mut classes = Vec::new();
    let mut secs = Vec::new();
    for ((d, p, c), s) in days {
        if d >= first && d <= last && s > 0.0 {
            ds.push(d);
            projects.push(p);
            classes.push(c);
            secs.push(s);
        }
    }
    tx.execute(
        "INSERT INTO user_days (user_id, day, project, class, seconds)
         SELECT $1, d, p, c, s FROM UNNEST($2::date[], $3::text[], $4::text[], $5::float8[]) AS t(d, p, c, s)",
        &[&user_id, &ds, &projects, &classes, &secs],
    )
    .await?;
    rebuild_tools(tx, user_id, tz, first, last).await
}

// Devices send what they like, so the id is checked and each day and project keeps only its busiest tools.
const TOOLS_PER_DAY: usize = 20;

fn tool_id(s: &str) -> bool {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.');
    (1..=32).contains(&s.len()) && s.bytes().all(ok) && !s.starts_with(['-', '_', '.'])
}

fn add_prompt_words(sum: Option<i64>, words: Option<i64>) -> Option<i64> {
    match (sum, words) {
        (Some(sum), Some(words)) => sum.checked_add(words),
        _ => None,
    }
}

async fn rebuild_tools(tx: &Transaction<'_>, user_id: i64, tz: Tz, first: NaiveDate, last: NaiveDate) -> Result<()> {
    let (lo, hi) = (day_start(tz, first), day_start(tz, next_day(last)));
    // A copied session log (a fork, a moved or reopened thread, a second device) sends a prompt again with the same
    // time, words and shape, and those rows stay in the chain. Each prompt counts once, as first sent.
    let rows = tx
        .query(
            "SELECT DISTINCT ON (e.ts, e.body->>'words', e.body->'shape', e.body->>'harness')
                    e.ts, e.body->>'harness', COALESCE(a.canonical, e.project, ''), e.body->>'words', e.project FROM events e JOIN devices d ON d.id = e.device_id
             LEFT JOIN project_aliases a ON a.user_id = d.user_id AND a.alias = e.project
             WHERE d.user_id = $1 AND e.kind = 'prompt' AND e.ts >= $2 AND e.ts < $3 AND e.body->>'harness' IS NOT NULL
             ORDER BY e.ts, e.body->>'words', e.body->'shape', e.body->>'harness', e.device_id, e.seq",
            &[&user_id, &lo, &hi],
        )
        .await?;
    // An upload's events are all stored before what was deleted is taken out again.
    let erased = crate::history::load(tx, user_id).await?;
    // Per key: the prompt count, and the word total only while every prompt in the key reported its words.
    let mut counts: BTreeMap<(NaiveDate, String, String), (i32, Option<i64>)> = BTreeMap::new();
    for r in &rows {
        let (ts, harness, project): (f64, String, String) = (r.get(0), r.get(1), r.get(2));
        let words: Option<i64> = r.get::<_, Option<String>>(3).and_then(|w| w.parse().ok());
        let day = local_day(tz, ts);
        if !erased.gone(ts, r.get::<_, Option<&str>>(4)) && tool_id(&harness) && day >= first && day <= last {
            let e = counts.entry((day, project, harness)).or_insert((0, Some(0)));
            e.0 += 1;
            e.1 = add_prompt_words(e.1, words);
        }
    }
    let mut list: Vec<(NaiveDate, String, String, i32, Option<i64>)> =
        counts.into_iter().map(|((d, p, h), (n, w))| (d, p, h, n, w)).collect();
    list.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)).then(b.3.cmp(&a.3)).then(a.2.cmp(&b.2)));
    let mut kept: Vec<(NaiveDate, String, String, i32, Option<i64>)> = Vec::new();
    for item in list {
        let same = kept.iter().rev().take_while(|k| (&k.0, &k.1) == (&item.0, &item.1)).count();
        if same < TOOLS_PER_DAY {
            kept.push(item);
        }
    }
    let days: Vec<NaiveDate> = kept.iter().map(|k| k.0).collect();
    let projects: Vec<&str> = kept.iter().map(|k| k.1.as_str()).collect();
    let harnesses: Vec<&str> = kept.iter().map(|k| k.2.as_str()).collect();
    let prompts: Vec<i32> = kept.iter().map(|k| k.3).collect();
    let words: Vec<Option<i64>> = kept.iter().map(|k| k.4).collect();
    tx.execute("DELETE FROM user_tool_days WHERE user_id = $1 AND day >= $2 AND day <= $3", &[&user_id, &first, &last]).await?;
    tx.execute(
        "INSERT INTO user_tool_days (user_id, day, project, harness, prompts, prompt_words)
         SELECT $1, d, p, h, n, w FROM UNNEST($2::date[], $3::text[], $4::text[], $5::int[], $6::int8[]) AS t(d, p, h, n, w)",
        &[&user_id, &days, &projects, &harnesses, &prompts, &words],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historical_typing_keeps_its_project_priority() {
        let edit = Piece { typing_first: true, ..p(1.0, 4.0, "editing") };
        let typing = Piece { typing_first: true, ..p(1.0, 4.0, "typing") };
        let result = carve(vec![(1, edit.clone()), (2, typing.clone())], credit_rank);
        assert_eq!(result[0].0, 2);
        let result = carve(vec![(1, Piece { typing_first: false, ..edit }), (2, Piece { typing_first: false, ..typing })], credit_rank);
        assert_eq!(result[0].0, 1);
    }

    fn p(s: f64, e: f64, class: &str) -> Piece {
        Piece { start: s, end: e, project: None, class: class.into(), typing_first: false }
    }

    fn carve_reference(mut pieces: Vec<(i64, Piece)>, rank: impl Fn(&Piece) -> usize) -> Vec<(i64, Piece)> {
        pieces.sort_by(|a, b| {
            rank(&a.1).cmp(&rank(&b.1)).then(a.0.cmp(&b.0)).then(a.1.project.cmp(&b.1.project)).then(a.1.start.total_cmp(&b.1.start))
        });
        let mut covered: Vec<(f64, f64)> = Vec::new();
        let mut out = Vec::new();
        for (device, p) in pieces {
            let mut cur = p.start;
            let first = covered.partition_point(|iv| iv.1 <= p.start);
            let mut gaps = Vec::new();
            for &(s, e) in &covered[first..] {
                if s >= p.end {
                    break;
                }
                if s > cur {
                    gaps.push((cur, s));
                }
                cur = cur.max(e);
            }
            if cur < p.end {
                gaps.push((cur, p.end));
            }
            for (s, e) in gaps {
                let at = covered.partition_point(|iv| iv.0 < s);
                covered.insert(at, (s, e));
                out.push((device, Piece { start: s, end: e, ..p.clone() }));
            }
        }
        out
    }

    fn carve_signature(out: Vec<(i64, Piece)>) -> Vec<(i64, f64, f64, Option<String>, String, bool)> {
        out.into_iter().map(|(id, p)| (id, p.start, p.end, p.project, p.class, p.typing_first)).collect()
    }

    fn test_rank(p: &Piece) -> usize {
        match p.class.as_str() {
            "interaction" => 0,
            "editing" => 1,
            _ => 2,
        }
    }

    #[test]
    fn carving_keeps_each_second_once() {
        let rank = |p: &Piece| PRIORITY.iter().position(|c| *c == p.class).unwrap_or(9);
        let out = carve(vec![(2, p(0.0, 100.0, "reading")), (1, p(50.0, 150.0, "editing"))], rank);
        let total: f64 = out.iter().map(|(_, p)| p.end - p.start).sum();
        assert_eq!(total, 150.0);
        assert!(out.iter().any(|(_, p)| p.class == "editing" && p.start == 50.0 && p.end == 150.0));
    }

    #[test]
    fn a_tie_between_devices_does_not_depend_on_where_spans_were_cut() {
        let rank = |p: &Piece| PRIORITY.iter().position(|c| *c == p.class).unwrap_or(9);
        let on = |s: f64, e: f64, project: &str| Piece { start: s, end: e, project: Some(project.into()), class: "editing".into(), typing_first: false };
        let whole = vec![(1, on(100.0, 400.0, "b")), (2, on(0.0, 300.0, "a"))];
        let cut = vec![(1, on(100.0, 250.0, "b")), (1, on(250.0, 400.0, "b")), (2, on(0.0, 120.0, "a")), (2, on(120.0, 300.0, "a"))];
        let per_project = |out: Vec<(i64, Piece)>| {
            let mut m = BTreeMap::new();
            for (_, p) in out {
                *m.entry(p.project.unwrap()).or_insert(0.0) += p.end - p.start;
            }
            m
        };
        let a = per_project(carve(whole, rank));
        assert_eq!(a, per_project(carve(cut, rank)));
        assert_eq!((a["a"], a["b"]), (100.0, 300.0), "the lower device keeps the shared seconds");
    }

    #[test]
    fn days_split_at_local_midnight() {
        let tz: Tz = "Asia/Kolkata".parse().unwrap();
        let d = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let mid = day_start(tz, d);
        assert_eq!(mid, 1773081000.0);
        let mut out = BTreeMap::new();
        add_by_day(&mut out, tz, &p(mid - 600.0, mid + 300.0, "editing"));
        let v: Vec<f64> = out.values().copied().collect();
        assert_eq!(v, vec![600.0, 300.0]);
    }

    #[test]
    fn tool_ids() {
        assert!(tool_id("claude-code") && tool_id("roo-code") && tool_id("qwen-code"));
        assert!(!tool_id("") && !tool_id("Claude") && !tool_id("a b") && !tool_id("-x") && !tool_id(&"a".repeat(33)));
    }

    #[test]
    fn prompt_word_totals_become_unknown_on_overflow_or_missing_input() {
        assert_eq!(add_prompt_words(Some(5), Some(7)), Some(12));
        assert_eq!(add_prompt_words(Some(i64::MAX), Some(1)), None);
        assert_eq!(add_prompt_words(None, Some(1)), None);
        assert_eq!(add_prompt_words(Some(5), None), None);
    }

    #[test]
    fn the_rule_stays_inside_what_the_server_loads() {
        use parallax_core::credit::{BRIDGE_MAX_SECS, BRIDGE_WAIT_SECS, EDITOR_PROJECT_SECS, HEARTBEAT_LAG_SECS, HERE_CARRY_SECS, TYPED_HERE_SECS};
        use parallax_core::event::INPUT_WINDOW_SECS;
        let v6 = parallax_core::credit::V6Params::default();
        let read = v6.read_expiry_secs + BRIDGE_MAX_SECS;
        assert!(read <= CONTEXT, "a reply can be read {} s after it finished and bridged {BRIDGE_MAX_SECS} s on, the server loads {CONTEXT} s", v6.read_expiry_secs);
        assert!(2.0 * BRIDGE_MAX_SECS <= CONTEXT, "a gap's anchor reads input {BRIDGE_MAX_SECS} s before it, the server loads {CONTEXT} s");
        // Where a reply still being read fits (credit_v11) is decided by the window and input just before its prompt.
        let typed = v6.read_expiry_secs + HERE_CARRY_SECS + TYPED_HERE_SECS + INPUT_WINDOW_SECS;
        assert!(typed <= CONTEXT.max(TURN_MAX_SECS), "a reply's prompt can be typed {typed} s before the cut, the server loads {} s", CONTEXT.max(TURN_MAX_SECS));
        // Whatever a new event changes, a bridge can carry up to BRIDGE_MAX further back.
        for (name, secs) in [
            ("lookback_secs", v6.lookback_secs),
            ("answer_window_secs", v6.answer_window_secs),
            ("edit_evidence_secs", v6.edit_evidence_secs),
            ("a heartbeat's lag and edit_evidence_secs", HEARTBEAT_LAG_SECS + v6.edit_evidence_secs),
            ("a heartbeat's lag and EDITOR_PROJECT_SECS", HEARTBEAT_LAG_SECS + EDITOR_PROJECT_SECS),
            // A present's input seconds run up to INPUT_WINDOW before it, and a gap's anchor reads BRIDGE_MAX after it.
            ("a gap's anchor", INPUT_WINDOW_SECS + BRIDGE_MAX_SECS),
            ("the wait after input", INPUT_WINDOW_SECS + BRIDGE_WAIT_SECS),
        ] {
            assert!(secs + BRIDGE_MAX_SECS <= SETTLE, "{name} {secs} and bridging reach back further than the settle window {SETTLE}");
        }
        assert_eq!(v6.turn_max_secs, TURN_MAX_SECS, "the server cuts agent turns with TURN_MAX_SECS");
        // A turn running after the agent cut started up to two TURN_MAX before the cut, and took its project from a start
        // up to one more TURN_MAX before that; the server reads them from AGENT_CONTEXT before its context, which is
        // itself at least TURN_MAX before the cut.
        assert!(2.0 * TURN_MAX_SECS <= AGENT_CONTEXT, "turns can run {TURN_MAX_SECS} s, the server reads {AGENT_CONTEXT} s of them");

        // parallax_1: what the props test loads (`context`) and how far back it says an event reaches.
        use parallax_core::credit::PAUSE_MAX_SECS;
        use parallax_core::parallax1 as p1;
        assert_eq!(JOINED_SETTLE, TURN_MAX_SECS + p1::TRIP_SECS);
        let context = CONTEXT.max(TURN_MAX_SECS);
        assert!(TURN_MAX_SECS <= context, "credit at a time needs every event from {TURN_MAX_SECS} s before it, the server loads {context} s");
        assert!(24.0 * 3600.0 <= context + AGENT_CONTEXT, "and a day of the sessions' events");
        for (name, secs) in [
            ("an answer", p1::ANSWER_REACH_SECS),
            ("a prompt's writing", p1::WRITING_MAX_SECS),
            ("a reply", p1::REPLY_READABLE_SECS),
            ("a window's next prompt", p1::NEXT_PROMPT_SECS),
            ("the log after input", p1::LOG_REACH_SECS),
        ] {
            assert!(secs + p1::TRIP_SECS <= JOINED_SETTLE, "{name} reaches {secs} s back, further than {JOINED_SETTLE}");
        }
        assert!(p1::ANSWER_REACH_SECS + p1::TRIP_SECS <= JOINED_RELABEL);
        assert!(p1::LAST_PROMPT_SECS + p1::BEFORE_FRONT_SECS <= context && p1::DOCS_SECS <= context && p1::WRITTEN_TO_SECS <= context + AGENT_CONTEXT);
        // A part on screen was shown at most TEXT_PAYS before, and pays only when nothing named it in the day before that.
        assert!(p1::TEXT_FRESH_SECS <= AGENT_CONTEXT && p1::TEXT_PAYS_SECS <= context && p1::DOCS_READING_SECS <= context);
        assert!(p1::TEXT_PAYS_SECS + p1::QUIET_SLACK_SECS + p1::TRIP_SECS <= JOINED_SETTLE);
        // Edits label a reply's prompt up to TURN_MAX and FILL before it.
        assert!(EDIT_CONTEXT >= TURN_MAX_SECS + FILL_SECS);
        // A device left out ended this long before the context, so even a pause it began is over before the cut. So is any
        // pause its resumes could have ended, which began before them; the same holds for the marks before AGENT_CONTEXT.
        assert!(PAUSE_MAX_SECS - AGENT_CONTEXT < context);
    }

    #[test]
    fn long_spans_are_split() {
        let parts: Vec<_> = split(0.0, 13.0 * 3600.0).collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts.last().unwrap().1, 13.0 * 3600.0);
    }

    #[test]
    fn carving_matches_the_reference_for_generated_interval_sets() {
        let mut state = 0x5eed_cafe_d15c_a11u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            state
        };
        for case in 0..128 {
            let n = 1 + (next() % 80) as usize;
            let mut pieces = Vec::with_capacity(n);
            for _ in 0..n {
                let start = (next() % 100) as f64 / 4.0 - 10.0;
                let end = start + 0.25 + (next() % 80) as f64 / 4.0;
                let class = match next() % 3 {
                    0 => "interaction",
                    1 => "editing",
                    _ => "reading",
                };
                let project = (next() % 3 != 0).then(|| format!("p{}", next() % 4));
                pieces.push((1 + (next() % 3) as i64, Piece { start, end, project, class: class.into(), typing_first: next() % 2 == 0 }));
            }
            assert_eq!(
                carve_signature(carve(pieces.clone(), test_rank)),
                carve_signature(carve_reference(pieces, test_rank)),
                "case {case}"
            );
        }
    }

    #[test]
    fn repeated_covering_spans_over_disjoint_intervals() {
        const N: usize = 2_500;
        let mut pieces = Vec::with_capacity(N * 2);
        for i in 0..N {
            let start = (i * 2) as f64;
            pieces.push((1, p(start, start + 1.0, "interaction")));
        }
        for _ in 0..N {
            pieces.push((2, p(0.0, (N * 2) as f64, "reading")));
        }
        let out = carve(pieces, |p| if p.class == "interaction" { 0 } else { 1 });
        assert_eq!(out.len(), N * 2);
        assert_eq!(out.iter().map(|(_, p)| p.end - p.start).sum::<f64>(), (N * 2) as f64);
    }
}
