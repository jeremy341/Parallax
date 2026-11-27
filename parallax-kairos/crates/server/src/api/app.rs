//! Same-origin, owner-only product data. No sample data or inferred telemetry dimensions.
//! All activity projections share accounting::load_data with submitted evidence and replay.
use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Days, NaiveDate, Timelike};
use chrono_tz::Tz;
use deadpool_postgres::GenericClient;
use parallax_core::accounting::{Buckets, Report, Segment};
use parallax_core::event::Kind;
use parallax_core::{accounting as core_accounting, union, Interval};
use serde::{Deserialize, Serialize};
use tokio_postgres::IsolationLevel;

use crate::accounting::{self, Data};
use crate::aliases::{self, canon_commits, canon_projects};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day};
use crate::streak;
use crate::util::{err, now, Res};
use crate::web::avatar;
use crate::St;

const COMMITS: i64 = 15;
const HISTORY_DAYS: u64 = 366;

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
}
#[derive(Serialize)]
struct DayTotal {
    date: String,
    counted_s: f64,
    agent_s: f64,
    together_s: f64,
    buckets: Buckets,
}
#[derive(Serialize)]
struct Totals {
    counted_s: f64,
    agent_s: f64,
    together_s: f64,
    buckets: Buckets,
}
impl From<Buckets> for Totals {
    fn from(b: Buckets) -> Self {
        Self {
            counted_s: b.counted_s(),
            agent_s: b.agent_s(),
            together_s: b.human_agent_s,
            buckets: b,
        }
    }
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
struct ProjectTotal {
    name: String,
    seconds: f64,
    agent_s: f64,
    together_s: f64,
    buckets: Buckets,
}
#[derive(Serialize)]
struct TodaySpan {
    start_h: f64,
    end_h: f64,
    class: &'static str,
    project: String,
}
#[derive(Serialize)]
struct Period {
    start_h: f64,
    end_h: f64,
}
#[derive(Serialize)]
struct TodayDetail {
    you: Option<Vec<Period>>,
    agent: Vec<Period>,
    projects: Vec<ProjectTotal>,
}
#[derive(Serialize)]
struct Device {
    id: i64,
    name: String,
    os: String,
    version: String,
    online: bool,
    last_seen_s_ago: Option<f64>,
    events: i64,
    focus_backend: Option<String>,
    idle_backend: Option<String>,
}
#[derive(Serialize)]
struct RangeBody {
    start_date: String,
    end_date: String,
    timezone: String,
    project: Option<String>,
    device_id: Option<i64>,
    start: f64,
    end: f64,
    available_from: f64,
}
#[derive(Serialize)]
struct Entry {
    date: String,
    hour: u32,
    project: String,
    language: String,
    editor: String,
    os: String,
    kind: &'static str,
    counted_s: f64,
    agent_s: f64,
    together_s: f64,
    buckets: Buckets,
}
#[derive(Serialize)]
struct DashboardBody {
    generated_at: f64,
    range: RangeBody,
    credit_rule: &'static str,
    accounting_revision: &'static str,
    coverage_policy: &'static str,
    buckets: Buckets,
    totals: Totals,
    history: Vec<Entry>,
    today: DayTotal,
    week: Totals,
    all_time_counted_s: f64,
    streak_days: u32,
    days: Vec<DayTotal>,
    projects: Vec<ProjectTotal>,
    project_labels: BTreeMap<String, String>,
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
    display_name: Option<String>,
    repo_url: Option<String>,
    hidden: bool,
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
    history: Vec<Entry>,
    buckets: Buckets,
    range: RangeBody,
    credit_rule: &'static str,
    accounting_revision: &'static str,
    coverage_policy: &'static str,
}
#[derive(Deserialize, Default)]
pub struct DashboardQ {
    start_date: Option<String>,
    end_date: Option<String>,
    project: Option<String>,
    device_id: Option<i64>,
}
#[derive(Deserialize)]
pub struct ProjectQ {
    name: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    device_id: Option<i64>,
}

fn signed(s: Option<Session>) -> Res<Session> {
    s.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "sign in first"))
}
fn class_id(class: &str) -> &'static str {
    match class {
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
fn reply<T: Serialize>(r: Res<T>) -> Response {
    let mut res = match r {
        Ok(body) => Json(body).into_response(),
        Err(e) => (e.status, Json(e.body)).into_response(),
    };
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}
fn avatar_svg(username: &str) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 5 5' shape-rendering='crispEdges'>{}</svg>",avatar(username))
}
pub async fn me(MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(signed(s).map(|s| MeBody {
        csrf: s.csrf(),
        user: UserBody {
            username: s.user.username.clone(),
            display_name: s.user.display_name.clone(),
            avatar: Some(avatar_svg(&s.user.username)),
            role: s.user.role.clone(),
            timezone: s.user.timezone.clone(),
            is_public: s.user.is_public,
        },
    }))
}

struct Range {
    first: NaiveDate,
    last: NaiveDate,
    start: f64,
    end: f64,
    explicit: bool,
}
impl Range {
    fn parse(q: &DashboardQ, tz: Tz, t: f64) -> Res<Self> {
        let today = local_day(tz, t);
        let date = |s: &Option<String>| {
            s.as_deref()
                .map(|v| {
                    NaiveDate::parse_from_str(v, "%Y-%m-%d")
                        .map_err(|_| err(StatusCode::BAD_REQUEST, "dates must be YYYY-MM-DD"))
                })
                .transpose()
        };
        let last = date(&q.end_date)?.unwrap_or(today);
        let first = date(&q.start_date)?.unwrap_or_else(|| {
            last.checked_sub_days(Days::new(HISTORY_DAYS - 1))
                .unwrap_or(last)
        });
        if last < first || (last - first).num_days() >= HISTORY_DAYS as i64 || last > today {
            return Err(err(
                StatusCode::BAD_REQUEST,
                "choose an ordered range of at most 366 dates ending today or earlier",
            ));
        }
        Ok(Self {
            first,
            last,
            start: day_start(tz, first),
            end: day_start(tz, last.succ_opt().unwrap_or(last)).min(t),
            explicit: q.start_date.is_some() || q.end_date.is_some(),
        })
    }
    fn body(&self, tz: Tz, project: Option<String>, device_id: Option<i64>) -> RangeBody {
        RangeBody {
            start_date: self.first.to_string(),
            end_date: self.last.to_string(),
            timezone: tz.name().into(),
            project,
            device_id,
            start: self.start,
            end: self.end,
            available_from: self.start,
        }
    }
    fn display_first(&self) -> NaiveDate {
        if self.explicit {
            self.first
        } else {
            self.last
                .checked_sub_days(Days::new(29))
                .unwrap_or(self.last)
        }
    }
}

async fn canonical(db: &impl GenericClient, user: i64, q: &DashboardQ) -> Res<Option<String>> {
    if let Some(device) = q.device_id {
        if db
            .query_opt(
                "SELECT id FROM devices WHERE id=$1 AND user_id=$2",
                &[&device, &user],
            )
            .await?
            .is_none()
        {
            return Err(err(StatusCode::NOT_FOUND, "no such device"));
        }
    }
    let Some(project) = q.project.as_ref() else {
        return Ok(None);
    };
    if project.len() > 800 || project.chars().any(char::is_control) {
        return Err(err(StatusCode::BAD_REQUEST, "invalid project"));
    }
    let map = aliases::map(db, user).await?;
    let project = aliases::canonical(&map, project).to_string();
    if !project.is_empty()
        && db
            .query_opt(
                &format!("SELECT id FROM {} p WHERE id=$2", canon_projects!()),
                &[&user, &project],
            )
            .await?
            .is_none()
    {
        return Err(err(StatusCode::NOT_FOUND, "no such project"));
    }
    Ok(Some(project))
}

fn clip(s: &Segment, start: f64, end: f64) -> Option<Segment> {
    let (start, end) = (s.start.max(start), s.end.min(end));
    (end > start).then(|| Segment {
        start,
        end,
        ..s.clone()
    })
}
fn in_range(report: &Report, start: f64, end: f64) -> Vec<Segment> {
    report
        .segments
        .iter()
        .filter_map(|s| clip(s, start, end))
        .collect()
}
fn sum(segments: &[Segment]) -> Buckets {
    let mut b = Buckets::default();
    for s in segments {
        b.add(s.bucket, s.end - s.start);
    }
    b
}
fn days(segments: &[Segment], tz: Tz, first: NaiveDate, last: NaiveDate) -> Vec<DayTotal> {
    let mut totals: BTreeMap<NaiveDate, Buckets> = BTreeMap::new();
    for s in segments {
        let mut start = s.start;
        while start < s.end {
            let day = local_day(tz, start);
            let end = day_start(tz, day.succ_opt().unwrap_or(day)).min(s.end);
            if end <= start {
                break;
            }
            totals.entry(day).or_default().add(s.bucket, end - start);
            start = end;
        }
    }
    let mut result = vec![];
    let mut day = first;
    while day <= last {
        let b = totals.get(&day).copied().unwrap_or_default();
        result.push(DayTotal {
            date: day.to_string(),
            counted_s: b.counted_s(),
            agent_s: b.agent_s(),
            together_s: b.human_agent_s,
            buckets: b,
        });
        let Some(next) = day.succ_opt() else {
            break;
        };
        day = next;
    }
    result
}
fn project_totals(segments: &[Segment]) -> Vec<ProjectTotal> {
    let mut by: BTreeMap<String, Buckets> = BTreeMap::new();
    for s in segments {
        by.entry(s.project.clone().unwrap_or_default())
            .or_default()
            .add(s.bucket, s.end - s.start);
    }
    let mut result: Vec<_> = by
        .into_iter()
        .map(|(name, b)| ProjectTotal {
            name,
            seconds: b.counted_s(),
            agent_s: b.agent_s(),
            together_s: b.human_agent_s,
            buckets: b,
        })
        .collect();
    result.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then(a.name.cmp(&b.name)));
    result
}
fn class_totals(segments: &[Segment]) -> Vec<ClassTotal> {
    let mut by: BTreeMap<&'static str, f64> = BTreeMap::new();
    for s in segments.iter().filter(|s| s.bucket.counted()) {
        *by.entry(class_id(s.class.as_deref().unwrap_or("")))
            .or_default() += s.end - s.start;
    }
    let mut out: Vec<_> = by
        .into_iter()
        .map(|(id, seconds)| ClassTotal { id, seconds })
        .collect();
    out.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));
    out
}

#[derive(Clone)]
struct Mark {
    at: f64,
    language: String,
    editor: String,
}
type HistoryKey = (String, u32, String, String, String, String, &'static str);
/// A dimension is reported only inside a matching device/project editor heartbeat's two-minute
/// observation window. Latest heartbeat wins within that window; everything else remains blank.
fn history(data: &Data, tz: Tz) -> Vec<Entry> {
    let mut marks: BTreeMap<(i64, String), Vec<Mark>> = BTreeMap::new();
    for (id, events) in &data.events {
        for e in events {
            if let Kind::Heartbeat {
                at,
                language,
                editor,
                ..
            } = &e.kind
            {
                if at.is_finite() && (e.ts - at).abs() <= parallax_core::credit::HEARTBEAT_LAG_SECS
                {
                    marks
                        .entry((*id, e.project.clone().unwrap_or_default()))
                        .or_default()
                        .push(Mark {
                            at: *at,
                            language: language.clone().unwrap_or_default(),
                            editor: editor.clone().unwrap_or_default(),
                        });
                }
            }
        }
    }
    for marks in marks.values_mut() {
        marks.sort_by(|a, b| {
            a.at.total_cmp(&b.at)
                .then(a.language.cmp(&b.language))
                .then(a.editor.cmp(&b.editor))
        });
    }
    let mut entries: BTreeMap<HistoryKey, Buckets> = BTreeMap::new();
    for s in &data.report.segments {
        let project = s.project.clone().unwrap_or_default();
        let device = s.device_id.unwrap_or_default();
        let os = data.os.get(&device).cloned().unwrap_or_default();
        let kind = class_id(s.class.as_deref().unwrap_or(""));
        let list = marks.get(&(device, project.clone()));
        let mut cuts = vec![s.start, s.end];
        if s.bucket.counted() {
            if let Some(list) = list {
                let first = list.partition_point(|m| m.at + 120. <= s.start);
                for m in list[first..].iter().take_while(|m| m.at < s.end) {
                    for t in [m.at, m.at + 120.] {
                        if t > s.start && t < s.end {
                            cuts.push(t);
                        }
                    }
                }
            }
        }
        // Minute boundaries also cover half-hour/quarter-hour timezones and DST changes. We
        // aggregate back to local hour afterwards; a repeated fall-back hour can exceed 3600s.
        let mut t = (s.start / 60.).floor() * 60. + 60.;
        while t < s.end {
            cuts.push(t);
            t += 60.;
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            if end <= start {
                continue;
            }
            let mid = (start + end) / 2.;
            let Some(local) =
                DateTime::from_timestamp(mid.floor() as i64, 0).map(|d| d.with_timezone(&tz))
            else {
                continue;
            };
            let mark = if s.bucket.counted() {
                list.and_then(|l| {
                    l.partition_point(|m| m.at <= mid)
                        .checked_sub(1)
                        .and_then(|i| l.get(i))
                })
                .filter(|m| mid < m.at + 120.)
            } else {
                None
            };
            let key = (
                local.date_naive().to_string(),
                local.hour(),
                project.clone(),
                mark.map(|m| m.language.clone()).unwrap_or_default(),
                mark.map(|m| m.editor.clone()).unwrap_or_default(),
                os.clone(),
                kind,
            );
            entries.entry(key).or_default().add(s.bucket, end - start);
        }
    }
    entries
        .into_iter()
        .map(
            |((date, hour, project, language, editor, os, kind), b)| Entry {
                date,
                hour,
                project,
                language,
                editor,
                os,
                kind,
                counted_s: b.counted_s(),
                agent_s: b.agent_s(),
                together_s: b.human_agent_s,
                buckets: b,
            },
        )
        .collect()
}
fn language_totals(history: &[Entry], first: NaiveDate) -> Vec<NamedTotal> {
    let first = first.to_string();
    let mut by: BTreeMap<String, f64> = BTreeMap::new();
    for e in history
        .iter()
        .filter(|e| e.date >= first && !e.language.is_empty() && e.counted_s > 0.)
    {
        *by.entry(e.language.clone()).or_default() += e.counted_s;
    }
    let mut out: Vec<_> = by
        .into_iter()
        .map(|(name, seconds)| NamedTotal { name, seconds })
        .collect();
    out.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));
    out
}
fn periods(intervals: Vec<Interval>, day0: f64) -> Vec<Period> {
    union(intervals)
        .into_iter()
        .map(|(s, e)| Period {
            start_h: (s - day0) / 3600.,
            end_h: (e - day0) / 3600.,
        })
        .collect()
}
fn input_periods(data: &Data, start: f64, end: f64, device: Option<i64>) -> Option<Vec<Period>> {
    let mut any = false;
    let mut input = vec![];
    for (id, events) in data
        .events
        .iter()
        .filter(|(id, _)| device.is_none_or(|d| d == **id))
    {
        let Some(iv) = core_accounting::input_intervals(events, (start, end)) else {
            continue;
        };
        any = true;
        for (a, b) in iv {
            for s in data
                .report
                .segments
                .iter()
                .filter(|s| s.device_id == Some(*id) && s.end > a && s.start < b)
            {
                let (lo, hi) = (a.max(s.start), b.min(s.end));
                if hi > lo {
                    input.push((lo, hi));
                }
            }
        }
    }
    any.then(|| periods(input, start))
}

async fn devices(db: &impl GenericClient, user: i64) -> Res<Vec<Device>> {
    Ok(db.query("SELECT id,name,os,client_version,event_count,backends->>'focus',backends->>'idle',extract(epoch FROM now()-last_seen_at)::float8 FROM devices WHERE user_id=$1 AND revoked_at IS NULL ORDER BY id",&[&user]).await?.iter().map(|r|{
        let age:Option<f64>=r.get(7);Device {id:r.get(0),name:r.get(1),os:r.get(2),version:r.get::<_,Option<String>>(3).unwrap_or_default(),online:age.is_some_and(|a|a<600.),last_seen_s_ago:age,events:r.get(4),focus_backend:r.get(5),idle_backend:r.get(6)}
    }).collect())
}

/// Keep historical rollups but clip the unfinished local day at the actual request clock.
async fn lifetime(
    db: &impl GenericClient,
    user: i64,
    tz: Tz,
    today: NaiveDate,
    at: f64,
    project: Option<&str>,
) -> Res<f64> {
    let past: f64 = db.query_one("SELECT COALESCE(sum(seconds),0)::float8 FROM user_days WHERE user_id=$1 AND class<>'agent' AND day<$2 AND ($3::text IS NULL OR project=$3)", &[&user,&today,&project]).await?.get(0);
    let current = accounting::load(db, user, day_start(tz, today), at, project, None).await?;
    Ok(past + current.buckets.counted_s())
}

async fn dashboard_body(st: &St, s: Option<Session>, q: DashboardQ) -> Res<DashboardBody> {
    let s = signed(s)?;
    let u = &s.user;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let day0 = day_start(tz, today);
    let range = Range::parse(&q, tz, t)?;
    let mut c = st.pool.get().await?;
    let tx = c
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await?;
    let project = canonical(&tx, u.id, &q).await?;
    let data = accounting::load_data(
        &tx,
        u.id,
        range.start,
        range.end,
        project.as_deref(),
        q.device_id,
    )
    .await?;
    let report = &data.report;
    let recent = in_range(report, day_start(tz, range.display_first()), range.end);
    let today_segments = in_range(report, day0, t);
    let today_buckets = sum(&today_segments);
    let week = sum(&in_range(
        report,
        day_start(tz, today.checked_sub_days(Days::new(6)).unwrap_or(today)),
        t,
    ));
    let all_time_counted_s = lifetime(&tx, u.id, tz, today, t, None).await?;
    let streak_days = streak::current(&tx, u.id, today).await?;
    let devices = devices(&tx, u.id).await?;
    let project_labels = crate::project_settings::labels(&tx, u.id).await?;
    let history = history(&data, tz);
    let languages = language_totals(&history, range.display_first());
    let today_spans = today_segments
        .iter()
        .filter(|s| s.bucket.counted())
        .map(|s| TodaySpan {
            start_h: (s.start - day0) / 3600.,
            end_h: (s.end - day0) / 3600.,
            class: class_id(s.class.as_deref().unwrap_or("")),
            project: s.project.clone().unwrap_or_default(),
        })
        .collect();
    let today_detail = TodayDetail {
        you: input_periods(&data, day0, t, q.device_id),
        agent: periods(
            today_segments
                .iter()
                .filter(|s| s.bucket.agent())
                .map(|s| (s.start, s.end))
                .collect(),
            day0,
        ),
        projects: project_totals(&today_segments),
    };
    let mut range_body = range.body(tz, project, q.device_id);
    range_body.available_from = report.range_start;
    let out = DashboardBody {
        generated_at: t,
        range: range_body,
        credit_rule: report.credit_rule,
        accounting_revision: report.accounting_revision,
        coverage_policy: report.coverage_policy,
        buckets: report.buckets,
        totals: report.buckets.into(),
        history,
        today: DayTotal {
            date: today.to_string(),
            counted_s: today_buckets.counted_s(),
            agent_s: today_buckets.agent_s(),
            together_s: today_buckets.human_agent_s,
            buckets: today_buckets,
        },
        week: week.into(),
        all_time_counted_s,
        streak_days,
        days: days(&report.segments, tz, range.display_first(), range.last),
        projects: project_totals(&recent),
        project_labels,
        classes: class_totals(&recent),
        languages,
        today_spans,
        today_detail,
        devices,
    };
    tx.commit().await?;
    Ok(out)
}
pub async fn dashboard(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Query(q): Query<DashboardQ>,
) -> Response {
    reply(dashboard_body(&st, s, q).await)
}

async fn project_body(st: &St, s: Option<Session>, q: ProjectQ) -> Res<ProjectBody> {
    let s = signed(s)?;
    let u = &s.user;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let name = q
        .name
        .filter(|n| !n.is_empty())
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "no such project"))?;
    let q = DashboardQ {
        project: Some(name),
        start_date: q.start_date,
        end_date: q.end_date,
        device_id: q.device_id,
    };
    let range = Range::parse(&q, tz, t)?;
    let mut c = st.pool.get().await?;
    let tx = c
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await?;
    let project = canonical(&tx, u.id, &q).await?.unwrap_or_default();
    let row = tx
        .query_opt(
            &format!(
                "SELECT repo_url,hidden,first_seen,last_seen FROM {} p WHERE p.id=$2",
                canon_projects!()
            ),
            &[&u.id, &project],
        )
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "no such project"))?;
    let repo = row.get::<_, Option<String>>(0).filter(|r| r.starts_with("https://"));
    let display_name: Option<String> = tx.query_one(
        "SELECT display_name FROM projects WHERE user_id=$1 AND id=$2", &[&u.id,&project]
    ).await?.get(0);
    let data = accounting::load_data(
        &tx,
        u.id,
        range.start,
        range.end,
        Some(&project),
        q.device_id,
    )
    .await?;
    let report = &data.report;
    let recent = in_range(report, day_start(tz, range.display_first()), range.end);
    let week = sum(&in_range(
        report,
        day_start(tz, today.checked_sub_days(Days::new(6)).unwrap_or(today)),
        t,
    ));
    let total_counted_s = lifetime(&tx, u.id, tz, today, t, Some(&project)).await?;
    let commit_count = tx
        .query_one(
            &format!(
                "SELECT count(*) FROM {} c WHERE c.project=$2",
                canon_commits!()
            ),
            &[&u.id, &project],
        )
        .await?
        .get(0);
    let github = repo
        .as_deref()
        .filter(|r| r.starts_with("https://github.com/"));
    let commits=tx.query(&format!("SELECT sha,ts,files,added,removed FROM {} c WHERE c.project=$2 AND ts >= $3 AND ts < $4 ORDER BY ts DESC,sha LIMIT $5",canon_commits!()),&[&u.id,&project,&range.start,&range.end,&COMMITS]).await?.iter().map(|r|{
        let sha:String=r.get(0);Commit {short:sha.chars().take(7).collect(),url:github.map(|g|format!("{g}/commit/{sha}")),at:r.get(1),files:r.get(2),added:r.get(3),removed:r.get(4)}
    }).collect();
    let history = history(&data, tz);
    let languages = language_totals(&history, range.display_first());
    let mut range_body = range.body(tz, Some(project.clone()), q.device_id);
    range_body.available_from = report.range_start;
    let out = ProjectBody {
        name: project.clone(),
        display_name,
        repo_url: repo,
        hidden: row.get(1),
        first_seen: row.get(2),
        last_seen: row.get(3),
        total_counted_s,
        week_counted_s: week.counted_s(),
        week_agent_s: week.agent_s(),
        commit_count,
        days: days(&report.segments, tz, range.display_first(), range.last),
        classes: class_totals(&recent),
        languages,
        commits,
        history,
        buckets: report.buckets,
        range: range_body,
        credit_rule: report.credit_rule,
        accounting_revision: report.accounting_revision,
        coverage_policy: report.coverage_policy,
    };
    tx.commit().await?;
    Ok(out)
}
pub async fn project(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Query(q): Query<ProjectQ>,
) -> Response {
    reply(project_body(&st, s, q).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges_are_bounded_and_local_midnight_respects_dst() {
        let tz: Tz = "America/New_York".parse().unwrap();
        let t = chrono::DateTime::parse_from_rfc3339("2026-03-10T12:00:00Z")
            .unwrap()
            .timestamp() as f64;
        let q = DashboardQ {
            start_date: Some("2026-03-08".into()),
            end_date: Some("2026-03-08".into()),
            ..Default::default()
        };
        let r = Range::parse(&q, tz, t).unwrap();
        assert_eq!(r.end - r.start, 23. * 3600.);
        for q in [
            DashboardQ {
                start_date: Some("broken".into()),
                ..Default::default()
            },
            DashboardQ {
                start_date: Some("2025-01-01".into()),
                ..Default::default()
            },
            DashboardQ {
                end_date: Some("2030-01-01".into()),
                ..Default::default()
            },
        ] {
            assert!(Range::parse(&q, tz, t).is_err());
        }
    }
}
