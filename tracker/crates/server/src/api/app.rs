//! JSON for the React pages under /app. The shapes are the contract in site/src/app/types.ts.
//! The numbers come from the same queries as the rest of the server (web/pages.rs,
//! live.rs, streak.rs, api/stats.rs). Every route reads only the signed-in user's own data.
//!
//! Errors are written here as JSON on purpose. An `AppError` returned from a handler would carry an
//! `ErrorMessage` extension, and `web::layer` would swap its body for the HTML error page.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Days, NaiveDate};
use chrono_tz::Tz;
use parallax_core::credit::{reading_review_gaps, Credit, Rule, TURN_MAX_SECS};
use parallax_core::event::{Event, Kind};
use parallax_core::union;
use serde::{Deserialize, Serialize};

use crate::aliases::{self, canon_commits, canon_projects};
use crate::api::project_management::shown_repo;
use crate::api::stats::{languages, load_agent_runs, load_carved, load_spans};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day, offsets, MAX_SPAN};
use crate::live;
use crate::streak;
use crate::util::{err, now, Res};
use crate::web::avatar;
use crate::web::pages::{tool_name, total_since, user_days};
use crate::St;

const COMMITS: i64 = 15;
const DASHBOARD_HISTORY_ROW_BUDGET: i64 = 20_000;

#[derive(Serialize)]
struct UserBody {
    username: String,
    display_name: Option<String>,
    avatar: Option<String>,
    role: String,
    timezone: String,
    is_public: bool,
}

#[derive(Serialize)]
struct MeBody {
    user: UserBody,
    csrf: String,
    /// Whether the site links to the programs tool: the person is a member of a program.
    programs: bool,
}

#[derive(Serialize)]
struct DayTotal {
    date: String,
    counted_s: f64,
    agent_s: f64,
}

#[derive(Serialize)]
struct HistoryEntry {
    date: String,
    hour: i32,
    project: String,
    language: String,
    editor: String,
    os: String,
    kind: String,
    counted_s: f64,
    agent_s: f64,
}

#[derive(Serialize)]
struct Totals {
    counted_s: f64,
    agent_s: f64,
}

#[derive(Serialize)]
struct ClassTotal {
    id: &'static str,
    seconds: f64,
}

#[derive(Serialize)]
struct NamedTotal {
    name: String,
    seconds: f64,
}

#[derive(Serialize)]
struct TodaySpan {
    start_h: f64,
    end_h: f64,
    class: &'static str,
}

#[derive(Serialize)]
struct TodayPeriod {
    start_h: f64,
    end_h: f64,
}

#[derive(Serialize)]
struct TodayProject {
    name: String,
    seconds: f64,
    linkable: bool,
    repo_url: Option<String>,
    repo_suggested: bool,
}

#[derive(Serialize)]
struct TodayDetail {
    day_start_ts: f64,
    day_end_ts: f64,
    timezone: &'static str,
    agent: Vec<TodayPeriod>,
    #[serde(skip_serializing_if = "Option::is_none")]
    you: Option<Vec<TodayPeriod>>,
    projects: Vec<TodayProject>,
}

fn local_day_bounds(tz: Tz, day: NaiveDate) -> (f64, f64) {
    (day_start(tz, day), day.succ_opt().map_or_else(|| day_start(tz, day) + 86_400.0, |next| day_start(tz, next)))
}

fn today_agent_periods(day_start_ts: f64, runs: Vec<(f64, f64)>) -> Vec<TodayPeriod> {
    union(runs)
        .into_iter()
        .map(|(start, end)| TodayPeriod { start_h: (start - day_start_ts) / 3600.0, end_h: (end - day_start_ts) / 3600.0 })
        .collect()
}

fn https_repository(raw: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(raw).ok()?;
    (parsed.scheme() == "https" && parsed.host_str().is_some() && parsed.username().is_empty()
        && parsed.password().is_none() && parsed.path() != "/")
        .then(|| parsed.into())
}

#[derive(Serialize)]
struct Device {
    id: i64,
    name: String,
    os: String,
    version: String,
    needs_update: bool,
    min_version: Option<String>,
    online: bool,
    last_seen_s_ago: Option<f64>,
    events: i64,
    focus_backend: Option<String>,
    idle_backend: Option<String>,
}

#[derive(Serialize)]
struct DashboardBody {
    generated_at: f64,
    history: Vec<HistoryEntry>,
    today: DayTotal,
    week: Totals,
    all_time_counted_s: f64,
    streak_days: u32,
    days: Vec<DayTotal>,
    projects: Vec<NamedTotal>,
    classes: Vec<ClassTotal>,
    languages: Vec<NamedTotal>,
    today_spans: Vec<TodaySpan>,
    today_detail: TodayDetail,
    devices: Vec<Device>,
}

#[derive(Serialize)]
struct Commit {
    short: String,
    url: Option<String>,
    at: f64,
    files: i32,
    added: i32,
    removed: i32,
}

#[derive(Serialize)]
struct ProjectBody {
    name: String,
    repo_url: Option<String>,
    repo_suggested: bool,
    hidden: bool,
    archived: bool,
    first_seen: f64,
    last_seen: f64,
    total_counted_s: f64,
    week_counted_s: f64,
    week_agent_s: f64,
    commit_count: i64,
    days: Vec<DayTotal>,
    classes: Vec<ClassTotal>,
    languages: Vec<NamedTotal>,
    commits: Vec<Commit>,
    color: String,
    description: String,
    tags: Vec<String>,
}

#[derive(Deserialize)]
pub struct ProjectQ {
    name: Option<String>,
}

/// Anything outside the contract's class list is shown as "other", as `kind()` does for the server-rendered pages.
fn class_id(class: &str) -> &'static str {
    match class {
        "interaction" => "interaction",
        "docs" => "docs",
        "typing" => "typing",
        "reading" => "reading",
        "editing" => "editing",
        "testing" => "testing",
        "terminal" => "terminal",
        "bridge" => "bridge",
        "trip" => "trip",
        _ => "other",
    }
}

/// Sums counted seconds per contract class id, largest first, dropping zeros.
fn class_totals(m: &BTreeMap<String, f64>) -> Vec<ClassTotal> {
    let mut merged: BTreeMap<&'static str, f64> = BTreeMap::new();
    for (class, secs) in m {
        *merged.entry(class_id(class)).or_default() += secs;
    }
    let mut out: Vec<ClassTotal> = merged.into_iter().filter(|r| r.1 > 0.0).map(|(id, seconds)| ClassTotal { id, seconds }).collect();
    out.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));
    out
}

/// Aggregate the stored intervals used to rebuild `user_days` into local hours.
/// The latest 30 days stay complete for exact dashboard-total parity; the remaining
/// row budget is used for the newest older entries.
async fn dashboard_history(
    st: &St,
    user_id: i64,
    tz: Tz,
    first: NaiveDate,
    recent_first: NaiveDate,
    through: f64,
) -> Res<Vec<HistoryEntry>> {
    let start = day_start(tz, first);
    let (zone_from, zone_to, zone_east) = offsets(tz, start, through);
    let c = st.pool.get().await?;
    let rows = c.query(
        r#"
        WITH RECURSIVE zone AS (
            SELECT * FROM unnest($4::float8[], $8::float8[], $9::float8[]) AS z(from_ts, to_ts, east_s)
        ),
        raw AS (
            SELECT 0::int AS stream, s.device_id,
                   COALESCE(a.canonical, s.project, '')::text AS project,
                   s.class::text AS class,
                   CASE WHEN s.rule IN ('credit_v1', 'credit_v3', 'credit_v4', 'credit_v5', 'credit_v6', 'credit_v7', 'credit_v8', 'credit_v9', 'credit_v11') THEN
                       CASE s.class
                           WHEN 'typing' THEN 0 WHEN 'editing' THEN 1 WHEN 'terminal' THEN 2 WHEN 'testing' THEN 3
                           WHEN 'reading' THEN 4 WHEN 'bridge' THEN 5 WHEN 'trip' THEN 6 ELSE 7
                       END
                   ELSE 8 + CASE s.class
                           WHEN 'interaction' THEN 0 WHEN 'editing' THEN 1 WHEN 'terminal' THEN 2 WHEN 'testing' THEN 3
                           WHEN 'docs' THEN 4 WHEN 'typing' THEN 5 WHEN 'reading' THEN 6 WHEN 'bridge' THEN 7
                           WHEN 'trip' THEN 8 ELSE 9
                       END
                   END::int AS priority,
                   GREATEST(s.start_ts, $2::float8) AS start_ts,
                   LEAST(s.end_ts, $3::float8) AS end_ts
            FROM spans s
            LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
            WHERE s.user_id = $1 AND s.start_ts >= $2::float8 - $5::float8
              AND s.start_ts < $3::float8 AND s.end_ts > $2::float8

            UNION ALL

            SELECT 1::int AS stream, s.device_id,
                   COALESCE(a.canonical, s.project, '')::text AS project,
                   'other'::text AS class, 0::int AS priority,
                   GREATEST(s.start_ts, $2::float8) AS start_ts,
                   LEAST(s.end_ts, $3::float8) AS end_ts
            FROM agent_spans s
            LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
            WHERE s.user_id = $1 AND s.start_ts >= $2::float8 - $5::float8
              AND s.start_ts < $3::float8 AND s.end_ts > $2::float8
        ),
        split(stream, device_id, project, class, priority, source_end, segment_start, segment_end, local_start) AS (
            SELECT r.stream, r.device_id, r.project, r.class, r.priority, r.end_ts, r.start_ts,
                   LEAST(r.end_ts, z.to_ts, (floor((r.start_ts + z.east_s) / 3600) + 1) * 3600 - z.east_s),
                   to_timestamp(r.start_ts + z.east_s) AT TIME ZONE 'UTC'
            FROM raw r
            JOIN zone z ON r.start_ts >= z.from_ts AND r.start_ts < z.to_ts
            WHERE r.end_ts > r.start_ts

            UNION ALL

            SELECT s.stream, s.device_id, s.project, s.class, s.priority, s.source_end, s.segment_end,
                   LEAST(s.source_end, z.to_ts, (floor((s.segment_end + z.east_s) / 3600) + 1) * 3600 - z.east_s),
                   to_timestamp(s.segment_end + z.east_s) AT TIME ZONE 'UTC'
            FROM split s
            JOIN zone z ON s.segment_end >= z.from_ts AND s.segment_end < z.to_ts
            WHERE s.segment_end < s.source_end
        ),
        hourly AS (
            SELECT s.*,
                   s.local_start::date AS local_date,
                   EXTRACT(HOUR FROM s.local_start)::int AS local_hour
            FROM split s
            WHERE s.segment_end > s.segment_start
        ),
        occupied AS (
            SELECT h.*,
                   COALESCE(
                       range_agg(numrange(h.segment_start::numeric, h.segment_end::numeric, '[)')) OVER (
                           PARTITION BY h.stream, h.local_date, h.local_hour
                           ORDER BY h.priority, h.device_id, h.project COLLATE "C", h.segment_start, h.segment_end
                           ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING
                       ),
                       '{}'::nummultirange
                   ) AS covered
            FROM hourly h
        ),
        carved AS (
            SELECT o.stream, o.local_date, o.local_hour, o.project,
                   CASE WHEN o.stream = 1 THEN 'other'
                        WHEN o.class IN ('interaction', 'docs', 'typing', 'reading', 'editing', 'testing', 'terminal', 'bridge', 'trip')
                            THEN o.class
                        ELSE 'other'
                   END AS kind,
                   upper(piece.seconds) - lower(piece.seconds) AS seconds
            FROM occupied o
            CROSS JOIN LATERAL unnest(
                nummultirange(numrange(o.segment_start::numeric, o.segment_end::numeric, '[)')) - o.covered
            ) AS piece(seconds)
        ),
        grouped AS (
            SELECT local_date, local_hour, project, kind,
                   COALESCE(sum(seconds) FILTER (WHERE stream = 0), 0)::float8 AS counted_s,
                   COALESCE(sum(seconds) FILTER (WHERE stream = 1), 0)::float8 AS agent_s
            FROM carved
            GROUP BY local_date, local_hour, project, kind
        ),
        recent AS (
            SELECT * FROM grouped WHERE local_date >= $7::date
        ),
        older AS (
            SELECT g.* FROM grouped g
            WHERE g.local_date < $7::date
            ORDER BY g.local_date DESC, g.local_hour DESC, g.project COLLATE "C", g.kind
            LIMIT GREATEST($6::bigint - (SELECT count(*) FROM recent), 0::bigint)
        ),
        capped AS (
            SELECT * FROM recent
            UNION ALL
            SELECT * FROM older
        )
        SELECT local_date, local_hour, project, kind, counted_s, agent_s
        FROM capped
        ORDER BY local_date, local_hour, project COLLATE "C", kind
        "#,
        &[&user_id, &start, &through, &zone_from, &MAX_SPAN, &DASHBOARD_HISTORY_ROW_BUDGET, &recent_first, &zone_to, &zone_east],
    ).await?;
    Ok(rows.iter().map(|r| HistoryEntry {
        date: r.get::<_, NaiveDate>(0).to_string(),
        hour: r.get(1),
        project: r.get(2),
        language: String::new(),
        editor: String::new(),
        os: String::new(),
        kind: r.get(3),
        counted_s: r.get(4),
        agent_s: r.get(5),
    }).collect())
}

/// Largest first, zeros dropped.
fn named(list: Vec<(String, f64)>) -> Vec<NamedTotal> {
    let mut v: Vec<NamedTotal> = list.into_iter().filter(|r| r.1 > 0.0).map(|(name, seconds)| NamedTotal { name, seconds }).collect();
    v.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));
    v
}

fn named_from_map(m: BTreeMap<String, f64>) -> Vec<NamedTotal> {
    named(m.into_iter().collect())
}

pub(crate) fn signed(s: Option<Session>) -> Res<Session> {
    s.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "sign in first"))
}

/// The 30 local days ending today, oldest first.
fn last_30(today: NaiveDate) -> Vec<NaiveDate> {
    (0..30).rev().filter_map(|i| today.checked_sub_days(Days::new(i))).collect()
}

fn day_total(d: NaiveDate, per_day: &BTreeMap<NaiveDate, (f64, f64)>) -> DayTotal {
    let (counted, agent) = per_day.get(&d).copied().unwrap_or_default();
    DayTotal { date: d.to_string(), counted_s: counted, agent_s: agent }
}

/// The avatar is drawn as an SVG fragment (other sites' pictures are blocked by the CSP), so it is wrapped as a complete 5 by 5 SVG.
fn avatar_svg(username: &str) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 5 5' shape-rendering='crispEdges'>{}</svg>", avatar(username))
}

/// Every response, including errors, is JSON that is never cached.
pub(crate) fn reply<T: Serialize>(r: Res<T>) -> Response {
    let mut res = match r {
        Ok(body) => Json(body).into_response(),
        Err(e) => (e.status, Json(e.body)).into_response(),
    };
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn me_body(st: &St, s: Option<Session>) -> Res<MeBody> {
    let s = signed(s)?;
    let programs = crate::programs::menu(&st.pool, s.user.id).await?;
    let u = &s.user;
    Ok(MeBody {
        user: UserBody {
            username: u.username.clone(),
            display_name: u.display_name.clone(),
            avatar: Some(avatar_svg(&u.username)),
            role: u.role.clone(),
            timezone: u.timezone.clone(),
            is_public: u.is_public,
        },
        csrf: s.csrf(),
        programs,
    })
}

pub async fn me(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(me_body(&st, s).await)
}

#[derive(Deserialize)]
pub struct TrackingComparisonQ {
    date: String,
    rule: String,
}

#[derive(Serialize)]
struct TrackingComparison {
    date: String,
    timezone: String,
    rule: &'static str,
    counted_s: Option<f64>,
    current_s: Option<f64>,
    reading_review_s: f64,
}

fn tracking_comparison_totals(
    devices: &BTreeMap<i64, Vec<Event>>,
    rule: Rule,
    start: f64,
    end: f64,
) -> (Option<f64>, f64) {
    // In the order the devices were added, which the map keeps.
    let logs: Vec<&[Event]> = devices.values().map(Vec::as_slice).collect();
    let spans = rule.apply_joined(&logs);
    let mut flagged = Vec::new();
    if rule == Rule::CURRENT {
        // As the review page shows them: time counted on any computer, where the rule joins them, is no gap.
        for (at, events) in logs.iter().enumerate() {
            let own: Vec<Credit> = spans.iter().filter(|(d, _)| rule.joins() || *d == at).map(|(_, c)| c.clone()).collect();
            flagged.extend(reading_review_gaps(events, &own).into_iter().map(|gap| (gap.start, gap.end)));
        }
    }
    let intervals: Vec<(f64, f64)> = spans.iter().map(|(_, s)| (s.start, s.end)).collect();
    let clipped_seconds = |spans: Vec<(f64, f64)>| {
        union(spans.into_iter().map(|(lo, hi)| (lo.max(start), hi.min(end)))
            .filter(|(lo, hi)| hi > lo).collect())
            .into_iter().map(|(lo, hi)| hi - lo).sum::<f64>()
    };
    let total = clipped_seconds(intervals);
    let review_s = clipped_seconds(flagged);
    // Presence windows are stamped at their end and may cross midnight.
    // A zero with events is distinct from a day with no replayable data.
    let reported = total > 0.0 || devices.values().flatten().any(|e| {
        (start <= e.ts && e.ts < end)
            || (end <= e.ts && e.ts < end + 60.0 && matches!(&e.kind, Kind::Present { .. }))
    });
    (reported.then_some(total), review_s)
}

async fn tracking_comparison_body(
    st: &St,
    s: Option<Session>,
    q: TrackingComparisonQ,
) -> Res<TrackingComparison> {
    let s = signed(s)?;
    let u = &s.user;
    let tz = u.tz();
    let day = NaiveDate::parse_from_str(&q.date, "%Y-%m-%d")
        .map_err(|_| err(StatusCode::BAD_REQUEST, "Choose a date as YYYY-MM-DD."))?;
    if day < NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch")
        || day > local_day(tz, now())
    {
        return Err(err(StatusCode::BAD_REQUEST, "Choose a day from 1970 through today."));
    }
    let rule = match q.rule.as_str() {
        "v8" => Rule::V8,
        "v9" => Rule::V9,
        "v10" => Rule::V10,
        "v11" => Rule::V11,
        "parallax_1" => Rule::Parallax1,
        _ => return Err(err(StatusCode::BAD_REQUEST, "Choose V8, V9, V10, V11, or parallax_1.")),
    };
    crate::limits::check(st, crate::limits::Bucket::TrackingComparison, &u.id.to_string())?;

    let (start, end) = local_day_bounds(tz, day);
    // A day plus rule context, which holds every resume that can end another computer's pause in the day: a timed pause
    // lasts 25 h at most. Seed focus and the latest pause/resume state
    // even when that state precedes the window; tracking off can be indefinite.
    // Up to V10 the pause with the latest deadline holds, in V11 the one written last.
    let from = start - 28.0 * 3600.0;
    // parallax_1 counts from what comes up to a turn and a trip after a second.
    let to = end + TURN_MAX_SECS + 3600.0;
    const MAX_EVENTS: i64 = 25_000;
    let limit = MAX_EVENTS + 1;
    let c = st.pool.get().await?;
    let rows = c.query(
        "WITH selected AS MATERIALIZED (
         SELECT d.id, a.seq, a.body
         FROM devices d
         CROSS JOIN LATERAL (
             (SELECT seq, body FROM events WHERE device_id = d.id AND ts >= $2 AND ts < $3
              ORDER BY ts, seq LIMIT $4)
             UNION ALL
             (SELECT seq, body FROM events WHERE device_id = d.id AND ts < $2 AND kind = 'focus'
              ORDER BY ts DESC, seq DESC LIMIT 1)
             UNION ALL
             (SELECT seq, body FROM events WHERE device_id = d.id AND ts < $2 AND (kind = 'start' OR
              (kind = 'backends' AND COALESCE(body->>'focus', '') IN ('', 'none'))) ORDER BY ts DESC, seq DESC LIMIT 1)
             UNION ALL
             (SELECT e.seq, e.body FROM events e WHERE e.device_id = d.id AND e.ts < $2 AND e.kind = 'pause'
              AND CASE WHEN jsonb_typeof(e.body->'until') = 'number' THEN (e.body->>'until')::numeric END > $2::float8::numeric
              AND NOT EXISTS (SELECT 1 FROM events r WHERE r.device_id = e.device_id AND r.kind = 'resume'
                              AND r.ts < $2 AND (r.ts, r.seq) > (e.ts, e.seq))
              ORDER BY (e.body->>'until')::numeric DESC LIMIT 1)
             UNION ALL
             (SELECT seq, body FROM events WHERE device_id = d.id AND ts < $2 AND kind IN ('pause', 'resume')
              ORDER BY ts DESC, seq DESC LIMIT 1)
             UNION ALL
             (SELECT h.seq, h.body FROM events h WHERE h.device_id = d.id AND h.ts < $2 AND h.kind = 'heartbeat'
               AND h.project IS NOT NULL AND COALESCE(h.body->>'path', '') <> ''
               AND CASE WHEN jsonb_typeof(h.body->'at') = 'number'
                        THEN abs(h.ts::numeric - (h.body->>'at')::numeric) <= 600 ELSE false END
               AND (COALESCE((h.body->'ai_lines') > '0'::jsonb AND jsonb_typeof(h.body->'ai_lines') = 'number', false) = false
                    OR COALESCE((h.body->'human_lines') > '0'::jsonb AND jsonb_typeof(h.body->'human_lines') = 'number', false))
               ORDER BY (h.body->>'at')::numeric DESC, h.seq DESC LIMIT 1)
         ) a
         WHERE d.user_id = $1
         ORDER BY d.id, a.seq LIMIT $4
         )
         SELECT id, CASE WHEN sum(octet_length(body::text)) OVER () <= 8388608 THEN body ELSE NULL END
         FROM selected ORDER BY id, seq",
        &[&u.id, &from, &to, &limit],
    ).await?;
    if rows.len() > MAX_EVENTS as usize {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "Too many events to compare this day online. Try the local report command."));
    }
    let mut devices: BTreeMap<i64, Vec<Event>> = BTreeMap::new();
    for row in rows {
        let Some(body) = row.get::<_, Option<serde_json::Value>>(1) else {
            return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "Too much data to compare this day online. Try the local report command."));
        };
        if let Ok(event) = serde_json::from_value(body) {
            devices.entry(row.get(0)).or_default().push(event);
        }
    }
    drop(c);
    // Rule replay is CPU work. Keep it off the async request executor.
    let (counted_s, current_s, reading_review_s) = tokio::task::spawn_blocking(move || {
        let (current, review) = tracking_comparison_totals(&devices, Rule::CURRENT, start, end);
        let counted = if rule == Rule::CURRENT { current } else {
            tracking_comparison_totals(&devices, rule, start, end).0
        };
        (counted, current, review)
    }).await.map_err(anyhow::Error::from)?;

    Ok(TrackingComparison {
        date: day.to_string(),
        timezone: tz.name().to_string(),
        rule: match rule { Rule::V8 => "v8", Rule::V9 => "v9", Rule::V10 => "v10", Rule::V11 => "v11", _ => "parallax_1" },
        counted_s,
        current_s,
        reading_review_s,
    })
}

pub async fn tracking_comparison(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Query(q): Query<TrackingComparisonQ>,
) -> Response {
    reply(tracking_comparison_body(&st, s, q).await)
}

async fn dashboard_body(st: &St, s: Option<Session>) -> Res<DashboardBody> {
    let s = signed(s)?;
    let u = &s.user;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let first = today.checked_sub_days(Days::new(29)).unwrap_or(today);
    let history_first = today.checked_sub_days(Days::new(364)).unwrap_or(today);
    let history_through = (t + 60.0).min(local_day_bounds(tz, today).1);
    let history = dashboard_history(st, u.id, tz, history_first, first, history_through).await?;

    let rows = user_days(st, u.id, first).await?;
    let mut per_day: BTreeMap<NaiveDate, (f64, f64)> = BTreeMap::new();
    let mut projects: BTreeMap<String, f64> = BTreeMap::new();
    let mut classes: BTreeMap<String, f64> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.day <= today) {
        let e = per_day.entry(r.day).or_default();
        if r.class == "agent" {
            e.1 += r.seconds;
        } else {
            e.0 += r.seconds;
            *projects.entry(r.project.clone()).or_default() += r.seconds;
            *classes.entry(r.class.clone()).or_default() += r.seconds;
        }
    }
    let mut days: Vec<DayTotal> = last_30(today).into_iter().map(|d| day_total(d, &per_day)).collect();
    let mut today_total = day_total(today, &per_day);

    let week_rows = live::week(st, u.id, today).await?;
    let week = Totals { counted_s: week_rows.iter().map(|d| d.1).sum(), agent_s: week_rows.iter().map(|d| d.2).sum() };
    let all_time_counted_s = total_since(st, u.id, None).await?;
    let streak_days = {
        let c = st.pool.get().await?;
        streak::current(&c, u.id, today).await?
    };

    let (lo, hi) = (day_start(tz, first), t + 60.0);
    let spans = load_spans(st, u.id, lo, hi).await?;
    let credited = union(spans.iter().map(|sp| (sp.start, sp.end)).collect());
    let langs = languages(st, u.id, &credited, lo, hi).await?;

    let (day0, day1) = local_day_bounds(tz, today);
    let through = (t + 60.0).min(day1);
    let mut today_spans = Vec::new();
    let mut today_project_totals = BTreeMap::new();
    for sp in load_carved(st, u.id, day0, through).await?.into_iter().filter(|sp| sp.class != "agent") {
        *today_project_totals.entry(sp.project.unwrap_or_default()).or_insert(0.0) += sp.end - sp.start;
        today_spans.push(TodaySpan { start_h: (sp.start - day0) / 3600.0, end_h: (sp.end - day0) / 3600.0, class: class_id(&sp.class) });
    }
    today_spans.sort_by(|a, b| a.start_h.total_cmp(&b.start_h));
    let runs = load_agent_runs(st, u.id, day0, through).await?;
    let agent_periods = today_agent_periods(day0, runs.into_iter().map(|run| (run.start, run.end)).collect());
    // An upload can land between our aggregate read and interval reads. Use the
    // same interval snapshot for the visible headlines wherever detail exists.
    // Keep old materialized totals available if an older upload has no intervals.
    if !today_spans.is_empty() {
        today_total.counted_s = today_project_totals.values().sum();
    }
    if !agent_periods.is_empty() {
        today_total.agent_s = agent_periods.iter().map(|period| (period.end_h - period.start_h) * 3600.0).sum();
    }
    if let Some(day) = days.last_mut() {
        day.counted_s = today_total.counted_s;
        day.agent_s = today_total.agent_s;
    }
    let names: Vec<String> = today_project_totals.keys().filter(|name| !name.is_empty()).cloned().collect();
    let repo_rows: BTreeMap<String, (Option<String>, bool)> = if names.is_empty() {
        BTreeMap::new()
    } else {
        let c = st.pool.get().await?;
        c.query(&format!("SELECT p.id, p.repo_url, p.private_repo_url FROM {} p WHERE p.id = ANY($2)", canon_projects!()), &[&u.id, &names])
            .await?
            .into_iter()
            .map(|row| {
                let suggested = row.get::<_, Option<String>>(1).as_deref().and_then(https_repository);
                (row.get(0), shown_repo(suggested, row.get(2)))
            })
            .collect()
    };
    let projects_today = named_from_map(today_project_totals)
        .into_iter()
        .map(|p| TodayProject {
            linkable: repo_rows.contains_key(&p.name),
            repo_url: repo_rows.get(&p.name).and_then(|(url, _)| url.clone()),
            repo_suggested: repo_rows.get(&p.name).is_some_and(|(_, suggested)| *suggested),
            name: p.name,
            seconds: p.seconds,
        })
        .collect();
    let today_detail = TodayDetail {
        day_start_ts: day0,
        day_end_ts: day1,
        timezone: tz.name(),
        agent: agent_periods,
        you: crate::signals::user_observed_input(st, u.id, day0, day1).await?
            .map(|intervals| today_agent_periods(day0, intervals)),
        projects: projects_today,
    };

    let devices = {
        let c = st.pool.get().await?;
        c.query(
            "SELECT id, name, os, client_version, event_count, backends->>'focus', backends->>'idle',
                    extract(epoch FROM now() - last_seen_at)::float8
             FROM devices WHERE user_id = $1 AND revoked_at IS NULL ORDER BY id",
            &[&u.id],
        )
        .await?
        .iter()
        .map(|r| {
            let age: Option<f64> = r.get(7);
            let version = r.get::<_, Option<String>>(3).unwrap_or_default();
            Device {
                id: r.get(0),
                name: r.get(1),
                os: r.get(2),
                needs_update: crate::agent_version::needs_update(
                    (!version.is_empty()).then_some(version.as_str()),
                    st.config.min_agent_version.as_deref(),
                ),
                min_version: st.config.min_agent_version.clone(),
                version,
                online: age.is_some_and(|a| a < 600.0),
                last_seen_s_ago: age,
                events: r.get(4),
                focus_backend: r.get(5),
                idle_backend: r.get(6),
            }
        })
        .collect()
    };

    Ok(DashboardBody {
        generated_at: t,
        history,
        today: today_total,
        week,
        all_time_counted_s,
        streak_days,
        days,
        projects: named_from_map(projects),
        classes: class_totals(&classes),
        languages: named(langs),
        today_spans,
        today_detail,
        devices,
    })
}

pub async fn dashboard(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(dashboard_body(&st, s).await)
}

async fn project_body(st: &St, s: Option<Session>, q: ProjectQ) -> Res<ProjectBody> {
    let s = signed(s)?;
    let u = &s.user;
    let not_found = || err(StatusCode::NOT_FOUND, "no such project");
    let name = q.name.filter(|n| !n.is_empty()).ok_or_else(not_found)?;

    let c = st.pool.get().await?;
    let map = aliases::map(&c, u.id).await?;
    let project = aliases::canonical(&map, &name).to_string();
    let row = c
        .query_opt(&format!("SELECT repo_url, hidden, first_seen, last_seen, archived, private_repo_url FROM {} p WHERE p.id = $2", canon_projects!()), &[&u.id, &project])
        .await?
        .ok_or_else(not_found)?;
    let (repo_col, hidden, first_seen, last_seen): (Option<String>, bool, f64, f64) = (row.get(0), row.get(1), row.get(2), row.get(3));
    let (repo, repo_suggested) = shown_repo(repo_col, row.get(5));
    let archived: bool = row.get(4);

    let tz = u.tz();
    let today = local_day(tz, now());
    let month_ago = today.checked_sub_days(Days::new(29)).unwrap_or(today);
    let mut per_day: BTreeMap<NaiveDate, (f64, f64)> = BTreeMap::new();
    let mut class_map: BTreeMap<String, f64> = BTreeMap::new();
    for r in c
        .query(
            "SELECT day, class, sum(seconds)::float8 FROM user_days WHERE user_id = $1 AND project = $2 AND day >= $3 AND day <= $4
             GROUP BY day, class",
            &[&u.id, &project, &month_ago, &today],
        )
        .await?
    {
        let (day, class, secs): (NaiveDate, String, f64) = (r.get(0), r.get(1), r.get(2));
        let e = per_day.entry(day).or_default();
        if class == "agent" {
            e.1 += secs;
        } else {
            e.0 += secs;
            *class_map.entry(class).or_default() += secs;
        }
    }
    let total_counted_s: f64 = c
        .query_one(
            "SELECT COALESCE(sum(seconds) FILTER (WHERE class <> 'agent'), 0)::float8 FROM user_days WHERE user_id = $1 AND project = $2",
            &[&u.id, &project],
        )
        .await?
        .get(0);
    let commit_count: i64 = c.query_one(&format!("SELECT count(*) FROM {} c WHERE c.project = $2", canon_commits!()), &[&u.id, &project]).await?.get(0);
    let commit_rows: Vec<(String, f64, i32, i32, i32)> = c
        .query(
            &format!("SELECT sha, ts, files, added, removed FROM {} c WHERE c.project = $2 ORDER BY ts DESC, sha LIMIT $3", canon_commits!()),
            &[&u.id, &project, &COMMITS],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
        .collect();
    let label = crate::api::labels::load(&c, u.id).await?.remove(&project).unwrap_or_default();
    drop(c);

    let week_from = today.checked_sub_days(Days::new(6)).unwrap_or(today);
    let (week_counted_s, week_agent_s) = per_day.range(week_from..).fold((0.0, 0.0), |acc, (_, v)| (acc.0 + v.0, acc.1 + v.1));
    let days: Vec<DayTotal> = last_30(today).into_iter().map(|d| day_total(d, &per_day)).collect();

    let (lo, hi) = (day_start(tz, month_ago), now() + 60.0);
    let spans = load_spans(st, u.id, lo, hi).await?;
    let credited = union(spans.iter().filter(|sp| sp.project.as_deref() == Some(project.as_str())).map(|sp| (sp.start, sp.end)).collect());
    let langs = languages(st, u.id, &credited, lo, hi).await?;

    let github = repo.as_deref().filter(|r| r.starts_with("https://github.com/"));
    let commits: Vec<Commit> = commit_rows
        .into_iter()
        .map(|(sha, ts, files, added, removed)| Commit {
            short: sha.chars().take(7).collect(),
            url: github.map(|g| format!("{g}/commit/{sha}")),
            at: ts,
            files,
            added,
            removed,
        })
        .collect();

    Ok(ProjectBody {
        name: project,
        repo_url: repo,
        repo_suggested,
        hidden,
        archived,
        first_seen,
        last_seen,
        total_counted_s,
        week_counted_s,
        week_agent_s,
        commit_count,
        days,
        classes: class_totals(&class_map),
        languages: named(langs),
        commits,
        color: label.color,
        description: label.description,
        tags: label.tags,
    })
}

pub async fn project(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<ProjectQ>) -> Response {
    reply(project_body(&st, s, q).await)
}

#[derive(Deserialize)]
pub struct PromptsQ {
    from: Option<String>,
    to: Option<String>,
    project: Option<String>,
}

#[derive(Serialize)]
struct ToolPrompts {
    id: String,
    name: String,
    prompts: i64,
}

#[derive(Serialize)]
struct DayPrompts {
    date: String,
    prompts: i64,
}

#[derive(Serialize)]
struct PromptsBody {
    generated_at: f64,
    from: String,
    to: String,
    project: Option<String>,
    reported: bool,
    total_prompts: Option<i64>,
    avg_words: Option<f64>,
    per_tool: Vec<ToolPrompts>,
    per_day: Vec<DayPrompts>,
}

/// The longest range a request may ask for, counted in days from `from` to `to` inclusive.
const PROMPT_SPAN_DAYS: i64 = 366;

/// `to` defaults to today and `from` to 29 days before it. Anything else that is not a date, a range that runs backwards,
/// or a span over `PROMPT_SPAN_DAYS` is a 400.
pub(crate) fn date_range(from: &Option<String>, to: &Option<String>, today: NaiveDate) -> Res<(NaiveDate, NaiveDate)> {
    let date = |s: &str, what: &str| {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| err(StatusCode::BAD_REQUEST, &format!("{what} must be a date as YYYY-MM-DD")))
    };
    fn given(s: &Option<String>) -> Option<&str> {
        s.as_deref().filter(|s| !s.is_empty())
    }
    let to = match given(to) {
        Some(s) => date(s, "to")?,
        None => today,
    };
    let from = match given(from) {
        Some(s) => date(s, "from")?,
        None => to.checked_sub_days(Days::new(29)).unwrap_or(to),
    };
    if from > to {
        return Err(err(StatusCode::BAD_REQUEST, "from is after to"));
    }
    if (to - from).num_days() >= PROMPT_SPAN_DAYS {
        return Err(err(StatusCode::BAD_REQUEST, "the range may span at most 366 days"));
    }
    Ok((from, to))
}

async fn prompts_body(st: &St, s: Option<Session>, q: PromptsQ) -> Res<PromptsBody> {
    let s = signed(s)?;
    let u = &s.user;
    let today = local_day(u.tz(), now());
    let (from, to) = date_range(&q.from, &q.to, today)?;
    let project = q.project.filter(|p| !p.is_empty());

    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT day, harness, sum(prompts)::int8, sum(prompt_words)::int8, sum(prompts) FILTER (WHERE prompt_words IS NOT NULL)::int8
             FROM user_tool_days WHERE user_id = $1 AND day >= $2 AND day <= $3 AND ($4::text IS NULL OR project = $4)
             GROUP BY day, harness",
            &[&u.id, &from, &to, &project],
        )
        .await?;

    let mut per_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    let mut per_tool: BTreeMap<String, i64> = BTreeMap::new();
    let (mut words, mut worded) = (0i64, 0i64);
    for r in &rows {
        let (day, harness, prompts, prompt_words, worded_prompts): (NaiveDate, String, i64, Option<i64>, Option<i64>) =
            (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4));
        *per_day.entry(day).or_default() += prompts;
        *per_tool.entry(harness).or_default() += prompts;
        words += prompt_words.unwrap_or(0);
        worded += worded_prompts.unwrap_or(0);
    }

    let reported = !per_day.is_empty();
    let total_prompts = reported.then(|| per_day.values().sum());
    let avg_words = (worded > 0).then(|| words as f64 / worded as f64);

    let mut tools: Vec<ToolPrompts> = per_tool.into_iter().map(|(id, prompts)| ToolPrompts { name: tool_name(&id), id, prompts }).collect();
    tools.sort_by(|a, b| b.prompts.cmp(&a.prompts).then(a.id.cmp(&b.id)));

    let span = (to - from).num_days();
    let per_day: Vec<DayPrompts> = (0..=span)
        .filter_map(|i| from.checked_add_days(Days::new(i as u64)))
        .map(|d| DayPrompts { date: d.to_string(), prompts: per_day.get(&d).copied().unwrap_or(0) })
        .collect();

    Ok(PromptsBody {
        generated_at: now(),
        from: from.to_string(),
        to: to.to_string(),
        project,
        reported,
        total_prompts,
        avg_words,
        per_tool: tools,
        per_day,
    })
}

pub async fn prompts(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<PromptsQ>) -> Response {
    reply(prompts_body(&st, s, q).await)
}


#[cfg(test)]
mod today_graph_tests {
    use super::*;

    #[test]
    fn timeline_day_includes_both_repeated_hours_and_excludes_skipped_hours() {
        let tz = chrono_tz::Europe::Berlin;
        let duration = |month, day| {
            let (start, end) = local_day_bounds(tz, NaiveDate::from_ymd_opt(2026, month, day).unwrap());
            end - start
        };
        assert_eq!(duration(3, 29), 23.0 * 3600.0);
        assert_eq!(duration(10, 25), 25.0 * 3600.0);
        assert_eq!(duration(11, 28), 24.0 * 3600.0);
    }

    #[test]
    fn repository_shortcuts_require_a_real_https_host_and_path_without_credentials() {
        assert_eq!(https_repository("https://github.com/a/b").as_deref(), Some("https://github.com/a/b"));
        for url in ["http://github.com/a/b", "https://github.com", "https://secret@github.com/a/b", "javascript:alert(1)", "not a link"] {
            assert!(https_repository(url).is_none());
        }
    }

    #[test]
    fn agent_runtime_merges_overlapping_devices_without_exposing_metadata() {
        let day0 = 1000.0;
        let periods = today_agent_periods(day0, vec![(day0 + 60.0, day0 + 90.0), (day0 + 15.0, day0 + 75.0)]);
        assert_eq!(periods.len(), 1);
        assert_eq!(periods[0].start_h * 3600.0, 15.0);
        assert_eq!(periods[0].end_h * 3600.0, 90.0);
        assert!(today_agent_periods(day0, Vec::new()).is_empty());
    }
}
