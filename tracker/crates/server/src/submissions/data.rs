//! What a program's server reads with its key about a person who allowed it: time, timeline, checks, pictures, and
//! claims it can freeze (`docs/program-api.md`). Only with the `review` approval, never a hidden project, and none of it
//! is kept per submission. Nothing here changes counted time or trust.

use std::collections::{BTreeMap, HashMap};

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::NaiveDate;
use parallax_core::event::Category;
use parallax_core::{total_secs, union, Interval};
use serde::Deserialize;
use serde_json::{json, Value};

use super::api::{answer, any_program, parsed, program};
use super::claims;
use super::run::{self, Record};
use super::{checks, coded, ms, time, Names, Stretch};
use crate::aliases::{self, canon_projects};
use crate::api::stats::{carved, load_agent_runs, load_pieces};
use crate::credit::{day_start, local_day, SETTLED_AFTER};
use crate::limits::Bucket;
use crate::programs::{self, Key};
use crate::util::{clean, err, hash, now, AppError, Res, DAYS_MAX};
use crate::{connections, environment, proof, receipts, signals, window_kinds, St};

/// The most projects a request or a claim can name.
const PROJECTS_MAX: usize = 50;
/// The version of the Send text that says a program's server can fetch and keep the pictures.
const SEND_TERMS: i32 = 1;
const PICTURES_LISTED: i64 = 2000;
const HOURS_MAX: f64 = 10_000.0;
/// Past any picture there is.
const FAR: f64 = 1e11;
const REF_MAX: usize = 200;
/// Their evidence lists commits, which this API does not hand out. The check is, with how much it rests on.
const FROM_COMMITS: [&str; 3] = ["large_commit", "shared_commits", "commit_dates"];

fn invalid(message: &str) -> AppError {
    coded(StatusCode::BAD_REQUEST, "invalid", message)
}

/// The same for someone who did not allow this program and someone who does not exist.
fn nobody() -> AppError {
    coded(StatusCode::NOT_FOUND, "not_found", "There is no such person connected to your program.")
}

/// A connection without the `review` approval, or with one from before it covered the whole record.
fn closed() -> AppError {
    let message = "This person has not opened their record to your program. Send them through the approval page again with the review scope.";
    coded(StatusCode::FORBIDDEN, "not_allowed", message)
}

/// The same for a project that is hidden and one that does not exist.
fn not_listed() -> AppError {
    coded(StatusCode::FORBIDDEN, "not_allowed", "One of these projects is not on this person's list.")
}

/// A person with a live connection to the key's program.
struct Person {
    id: i64,
    username: String,
    name: Option<String>,
    tz: chrono_tz::Tz,
    joined: f64,
    grant: i64,
    scopes: Vec<String>,
    record_open: bool,
    /// Every project that isn't hidden, as it is called now. Empty while the record is closed.
    projects: Vec<String>,
}

async fn person(st: &St, key: &Key, user_id: i64) -> Res<Person> {
    let c = st.pool.get().await?;
    let allowed = connections::allowed(&c, key.program_id, user_id).await?.ok_or_else(nobody)?;
    let r = c
        .query_one(
            "SELECT username, display_name, timezone, extract(epoch FROM created_at)::float8 FROM users WHERE id = $1",
            &[&user_id],
        )
        .await?;
    let record_open = allowed.record_open();
    let projects: Vec<String> = match record_open {
        true => c
            .query(concat!("SELECT id FROM ", canon_projects!(), " p WHERE NOT hidden ORDER BY id"), &[&user_id])
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect(),
        false => Vec::new(),
    };
    Ok(Person {
        id: user_id,
        username: r.get(0),
        name: r.get(1),
        tz: r.get::<_, &str>(2).parse().unwrap_or(chrono_tz::UTC),
        joined: r.get(3),
        grant: allowed.grant,
        scopes: allowed.scopes,
        record_open,
        projects,
    })
}

/// Who a request names: an account id or a username of someone connected.
async fn named(st: &St, key: &Key, user: &Value) -> Res<Person> {
    let ident = match user {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return Err(invalid("Give the person as an account id or username.")),
    };
    let numeric: Option<i64> = ident.parse().ok().filter(|_| ident.bytes().all(|b| b.is_ascii_digit()));
    let id: i64 = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT id FROM users WHERE id = $2 OR username = lower($1) ORDER BY (id = $2) DESC NULLS LAST LIMIT 1",
            &[&ident, &numeric],
        )
        .await?
        .ok_or_else(nobody)?
        .get(0);
    person(st, key, id).await
}

/// Reading renews the connection, and goes into the person's activity.
async fn read_by(st: &St, key: &Key, p: &Person, endpoint: &str) -> Res<()> {
    connections::renew(&**st.pool.get().await?, p.grant).await?;
    programs::audit_read(st, key, p.id, endpoint).await
}

/// The projects and dates one request is about.
struct Asked {
    start: NaiveDate,
    end: NaiveDate,
    range: Interval,
    projects: Vec<String>,
}

fn day(value: Option<&str>) -> Res<NaiveDate> {
    value
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .ok_or_else(|| invalid("Give start and end as days like 2026-12-01."))
}

/// `wanted` left out means every project that isn't hidden.
fn asked(p: &Person, start: Option<&str>, end: Option<&str>, wanted: Option<Vec<String>>) -> Res<Asked> {
    if !p.record_open {
        return Err(closed());
    }
    let (start, end) = (day(start)?, day(end)?);
    if start > end || (end - start).num_days() >= DAYS_MAX {
        return Err(invalid("The dates must be in order and span at most 366 days."));
    }
    let projects = match wanted {
        Some(wanted) => {
            let mut wanted: Vec<String> = wanted.iter().map(|w| clean(w, 200)).filter(|w| !w.is_empty()).collect();
            wanted.sort();
            wanted.dedup();
            if wanted.is_empty() || wanted.len() > PROJECTS_MAX {
                return Err(invalid("Name 1 to 50 projects."));
            }
            if wanted.iter().any(|w| !p.projects.contains(w)) {
                return Err(not_listed());
            }
            wanted
        }
        None => p.projects.clone(),
    };
    Ok(Asked { start, end, range: time::range(p.tz, start, end), projects })
}

#[derive(Deserialize)]
pub struct WindowQ {
    start: Option<String>,
    end: Option<String>,
    /// Comma-separated names.
    projects: Option<String>,
}

fn of_query(p: &Person, q: &WindowQ) -> Res<Asked> {
    let wanted = q.projects.as_deref().map(|list| list.split(',').map(String::from).collect());
    asked(p, q.start.as_deref(), q.end.as_deref(), wanted)
}

/// The person in the path, once the key holds.
async fn about(st: &St, h: &HeaderMap, ext: &Extensions, id: &str) -> Res<(Key, Person)> {
    let key = program(st, h, ext).await?;
    let p = person(st, &key, id.parse().map_err(|_| nobody())?).await?;
    Ok((key, p))
}

/// Whether nothing more is expected for time up to `end`. Every computer still signed in has sent what happened well
/// after it: uploads go in order, and an event can change credit only a few hours before itself. A computer that has been
/// silent keeps this false. A late upload of old events can still change a final figure; a claim's `still_matches` says so.
pub(super) async fn settled(st: &St, user_id: i64, end: f64) -> Res<bool> {
    if now() < end + SETTLED_AFTER {
        return Ok(false);
    }
    let r = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT count(*) FILTER (WHERE last_event_ts >= $2),
                    count(*) FILTER (WHERE (last_event_ts IS NULL OR last_event_ts < $2)
                        AND created_at < to_timestamp($3::float8))
             FROM devices WHERE user_id = $1 AND revoked_at IS NULL",
            &[&user_id, &(end + SETTLED_AFTER), &end],
        )
        .await?;
    Ok(r.get::<_, i64>(0) > 0 && r.get::<_, i64>(1) == 0)
}

/// Every computer of the person by the number the program knows it by, never its name.
async fn computers(c: &deadpool_postgres::Client, user_id: i64) -> Res<HashMap<i64, i64>> {
    Ok(c
        .query("SELECT id FROM devices WHERE user_id = $1 ORDER BY id", &[&user_id])
        .await?
        .iter()
        .zip(1..)
        .map(|(r, n)| (r.get(0), n))
        .collect())
}

pub async fn key(State(st): State<St>, h: HeaderMap, ext: Extensions) -> Response {
    answer(
        async {
            let key = any_program(&st, &h, &ext).await?;
            let r = st.pool.get().await?.query_one("SELECT name FROM programs WHERE id = $1", &[&key.program_id]).await?;
            let (per_second, burst) = Bucket::Program.rate();
            let reads: &[&str] = if key.verified { &["time", "timeline", "checks", "pictures", "windows", "claims"] } else { &[] };
            Ok((
                StatusCode::OK,
                json!({
                    "kind": "program_key", "prefix": key.prefix,
                    "program": { "slug": key.program, "name": r.get::<_, &str>(0), "verified": key.verified },
                    "reads": reads,
                    "only": "people who allowed this program; never their hidden projects",
                    "rate_limit": { "per_second": per_second, "burst": burst },
                }),
            ))
        }
        .await,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lookup {
    id: Option<i64>,
    email: Option<String>,
    slack_id: Option<String>,
    username: Option<String>,
}

async fn lookup_body(st: &St, h: &HeaderMap, ext: &Extensions, form: Result<Json<Value>, JsonRejection>) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let f: Lookup = parsed(form)?;
    // An email or Slack ID finds only someone who also allowed `profile`, which shows them.
    let (matches, value): (&str, String) = match (f.id, f.email, f.slack_id, f.username) {
        (Some(id), None, None, None) => ("u.id::text = $2", id.to_string()),
        (None, Some(e), None, None) => ("lower(u.email) = lower($2) AND 'profile' = ANY(g.scopes)", e.trim().to_string()),
        (None, None, Some(s), None) => ("u.slack_id = $2 AND 'profile' = ANY(g.scopes)", s.trim().to_string()),
        (None, None, None, Some(n)) => ("u.username = lower($2)", n.trim().to_string()),
        _ => return Err(invalid("Send one of id, email, slack_id or username.")),
    };
    let found: i64 = st
        .pool
        .get()
        .await?
        .query_opt(
            &format!(
                "SELECT u.id FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND {matches} AND {} ORDER BY u.id LIMIT 1",
                connections::LIVE
            ),
            &[&key.program_id, &value],
        )
        .await?
        .ok_or_else(nobody)?
        .get(0);
    let p = person(st, &key, found).await?;
    read_by(st, &key, &p, "lookup").await?;
    Ok((
        StatusCode::OK,
        json!({
            "id": p.id, "username": p.username, "timezone": p.tz.name(), "scopes": p.scopes, "record_open": p.record_open,
        }),
    ))
}

pub async fn lookup(State(st): State<St>, h: HeaderMap, ext: Extensions, form: Result<Json<Value>, JsonRejection>) -> Response {
    answer(lookup_body(&st, &h, &ext, form).await)
}

async fn time_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, q: WindowQ) -> Res<(StatusCode, Value)> {
    let (key, p) = about(st, h, ext, id).await?;
    let a = of_query(&p, &q)?;
    let counted = time::counted(&**st.pool.get().await?, p.id, &a.projects, a.range).await?;
    let mut by_project: BTreeMap<&str, Vec<Stretch>> = a.projects.iter().map(|n| (n.as_str(), Vec::new())).collect();
    for s in &counted {
        by_project.entry(&s.project).or_default().push(s.clone());
    }
    let projects: Vec<Value> =
        by_project.iter().map(|(name, s)| json!({ "name": name, "total_seconds": time::secs(s) })).collect();
    let settled = settled(st, p.id, a.range.1).await?;
    read_by(st, &key, &p, "time").await?;
    Ok((
        StatusCode::OK,
        json!({
            "user_id": p.id, "start": a.start.to_string(), "end": a.end.to_string(), "timezone": p.tz.name(), "projects": projects,
            "total_seconds": time::secs(&counted), "final": settled,
        }),
    ))
}

pub async fn time_of(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<WindowQ>) -> Response {
    answer(time_body(&st, &h, &ext, &id, q).await)
}

/// Totals only, over the whole of what was asked: no times of day, days or sites.
async fn windows_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, q: WindowQ) -> Res<(StatusCode, Value)> {
    let (key, p) = about(st, h, ext, id).await?;
    let a = of_query(&p, &q)?;
    let found = window_kinds::load(&**st.pool.get().await?, p.id, Some(&a.projects), a.range).await?;
    let by = window_kinds::by_category(&found);
    let kinds: BTreeMap<Category, u64> = [Category::Video, Category::Social, Category::Game, Category::Chat]
        .map(|c| (c, by.get(&c).copied().unwrap_or(0.0) as u64))
        .into();
    read_by(st, &key, &p, "windows").await?;
    Ok((
        StatusCode::OK,
        json!({
            "user_id": p.id, "start": a.start.to_string(), "end": a.end.to_string(), "projects": a.projects,
            "total_seconds": found.counted as u64, "known_seconds": found.known as u64, "seconds": kinds,
        }),
    ))
}

pub async fn windows_of(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<WindowQ>) -> Response {
    answer(windows_body(&st, &h, &ext, &id, q).await)
}

/// Seconds of `of` that lie inside `within`.
fn inside(of: impl Iterator<Item = Interval>, (a, b): Interval) -> i64 {
    total_secs(&union(of.filter_map(|(s, e)| (s.max(a) < e.min(b)).then(|| (s.max(a), e.min(b)))).collect())).round() as i64
}

async fn timeline_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, q: WindowQ) -> Res<(StatusCode, Value)> {
    let (key, p) = about(st, h, ext, id).await?;
    let a = of_query(&p, &q)?;
    let (start, end) = a.range;
    let (number, counted, spans) = {
        let c = st.pool.get().await?;
        let number = computers(&c, p.id).await?;
        let counted = time::counted(&**c, p.id, &a.projects, a.range).await?;
        let mut spans = carved(&**c, p.id, start, end).await?;
        spans.retain(|s| s.project.as_ref().is_some_and(|p| a.projects.contains(p)));
        (number, counted, spans)
    };
    let devices: Vec<i64> = number.keys().copied().collect();
    let (pieces, facts, runs) = tokio::try_join!(
        load_pieces(st, p.id, start, end),
        signals::load(st, p.id, &devices, a.range),
        load_agent_runs(st, p.id, start, end)
    )?;
    let c = st.pool.get().await?;
    let late = receipts::late_runs(&**c, &devices, a.range).await?;
    let held = time::intervals(&counted);

    // A counted stretch for each computer that was credited with it and each rule that stored it.
    let mut rows: Vec<Value> = Vec::new();
    for s in &spans {
        let project = s.project.as_deref().unwrap_or_default();
        let mut parts: Vec<(f64, f64, &str)> = pieces
            .iter()
            .filter(|p| p.span.device_id == s.device_id && p.span.project.as_deref() == Some(project) && p.span.class == s.class)
            .filter_map(|p| {
                let (from, to) = (p.span.start.max(s.start), p.span.end.min(s.end));
                (from < to).then_some((from, to, p.rule.as_str()))
            })
            .collect();
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (from, to, rule) in parts {
            let agents = runs.iter().filter(|r| r.project.as_deref() == Some(project)).map(|r| (r.start, r.end));
            let late_here = |unsealed: bool| {
                let runs = late.iter().filter(|r| r.device_id == s.device_id && (!unsealed || (r.seals && !r.sealed)));
                inside(runs.map(|r| (r.start, r.end)), (from, to))
            };
            rows.push(json!({
                "start_ms": ms(from), "end_ms": ms(to), "project": project, "kind": s.class, "rule": rule,
                "computer": number.get(&s.device_id), "agent_secs": inside(agents, (from, to)),
                "input_secs": signals::input_seen(&facts, (from, to)).map(|secs| secs.round() as i64),
                "uploaded_late_secs": late_here(false), "late_without_receipt_secs": late_here(true),
            }));
        }
    }
    let written = receipts::written(&**c, &spans, &held).await?;
    // Only while an allowed project was counted: what the computer was at other times is not theirs to know.
    let used: Vec<environment::Used> = spans.iter().map(|s| (s.device_id, s.start, s.end)).collect();
    let environment = environment::seen(&**c, &used).await?;
    drop(c);
    let settled = settled(st, p.id, end).await?;
    read_by(st, &key, &p, "timeline").await?;
    Ok((
        StatusCode::OK,
        json!({
            "user_id": p.id, "username": p.username, "name": p.name, "timezone": p.tz.name(), "joined_ms": ms(p.joined),
            "computers": number.len(), "start": a.start.to_string(), "end": a.end.to_string(), "projects": a.projects,
            "total_seconds": time::secs(&counted), "final": settled, "stretches": rows, "written": written,
            "environment": environment,
        }),
    ))
}

pub async fn timeline(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<WindowQ>) -> Response {
    answer(timeline_body(&st, &h, &ext, &id, q).await)
}

async fn checks_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, q: WindowQ) -> Res<(StatusCode, Value)> {
    let (key, p) = about(st, h, ext, id).await?;
    let a = of_query(&p, &q)?;
    let (names, devices, stretches) = {
        let c = st.pool.get().await?;
        let map = aliases::map(&c, p.id).await?;
        let mut recorded = a.projects.clone();
        recorded.extend(map.keys().filter(|old| a.projects.iter().any(|now| now == aliases::canonical(&map, old))).cloned());
        let names = Names { canonical: a.projects.clone(), recorded, shown: HashMap::new() };
        let devices: HashMap<i64, String> =
            computers(&c, p.id).await?.into_iter().map(|(id, n)| (id, format!("computer {n}"))).collect();
        let stretches = time::counted(&**c, p.id, &a.projects, a.range).await?;
        (names, devices, stretches)
    };
    let record = Record {
        user_id: p.id,
        tz: p.tz,
        range: a.range,
        stretches: &stretches,
        shown: &a.projects,
        names: &names,
        devices: &devices,
    };
    let (mut found, _) = run::record_checks(st, &record).await?;
    let c = st.pool.get().await?;
    run::proof_checks(&c, p.id, p.tz, &stretches, a.range.1, &mut found).await?;
    let mut found = found.sorted();
    found.clear.sort_by_key(|id| checks::place(id));
    drop(c);
    read_by(st, &key, &p, "checks").await?;
    Ok((
        StatusCode::OK,
        json!({
            "user_id": p.id, "start": a.start.to_string(), "end": a.end.to_string(), "projects": a.projects,
            "checks": found.checks.iter().map(without_commits).collect::<Vec<_>>(),
            "clear": found.clear.iter().map(|id| json!({ "id": id, "title": checks::title(id) })).collect::<Vec<_>>(),
        }),
    ))
}

pub async fn checks_of(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<WindowQ>) -> Response {
    answer(checks_body(&st, &h, &ext, &id, q).await)
}

fn without_commits(check: &checks::Check) -> Value {
    let mut shown = check.shown();
    if FROM_COMMITS.contains(&check.id.as_str()) {
        shown["evidence"] = json!([]);
        shown["more"] = json!(check.evidence.len() + check.more);
    }
    shown
}

struct Picture {
    request: i64,
    device: i64,
    why: String,
    at_ms: i64,
    mime: String,
    bytes: i32,
}

/// Pictures of this person sent with the Send text that allows it, not deleted, taken in `range`. `only` narrows to one.
async fn sent_pictures(st: &St, user_id: i64, (start, end): Interval, only: Option<(i64, i64)>) -> Res<Vec<Picture>> {
    let (request, at_ms) = only.unzip();
    Ok(st
        .pool
        .get()
        .await?
        .query(
            "SELECT r.id, r.device_id, r.reason, x.at_ms, x.mime, x.bytes
             FROM proof_requests r JOIN proof_pictures x ON x.request_id = r.id
             WHERE r.user_id = $1 AND r.sent_at IS NOT NULL AND r.purged_at IS NULL AND r.send_terms >= $2
               AND x.at_ms >= $3 AND x.at_ms < $4 AND ($5::bigint IS NULL OR (r.id = $5 AND x.at_ms = $6))
             ORDER BY x.at_ms, r.id LIMIT $7",
            &[&user_id, &SEND_TERMS, &ms(start), &ms(end), &request, &at_ms, &PICTURES_LISTED],
        )
        .await?
        .iter()
        .map(|r| Picture {
            request: r.get(0),
            device: r.get(1),
            why: proof::explain(r.get(2)).to_string(),
            at_ms: r.get(3),
            mime: r.get(4),
            bytes: r.get(5),
        })
        .collect())
}

/// Those taken while the computer that took them was credited with one of these projects. A request covers minutes of a
/// screen, so the others in it can show other work.
async fn of_projects(st: &St, user_id: i64, range: Interval, projects: &[String], pictures: Vec<Picture>) -> Res<Vec<Picture>> {
    if pictures.is_empty() {
        return Ok(pictures);
    }
    let spans = carved(&**st.pool.get().await?, user_id, range.0, range.1).await?;
    Ok(pictures
        .into_iter()
        .filter(|x| {
            let at = x.at_ms as f64 / 1000.0;
            spans.iter().any(|s| {
                s.device_id == x.device && s.start <= at && at < s.end && s.project.as_ref().is_some_and(|p| projects.contains(p))
            })
        })
        .collect())
}

async fn pictures_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, q: WindowQ) -> Res<(StatusCode, Value)> {
    let (key, p) = about(st, h, ext, id).await?;
    let a = of_query(&p, &q)?;
    let sent = sent_pictures(st, p.id, a.range, None).await?;
    let pictures: Vec<Value> = of_projects(st, p.id, a.range, &a.projects, sent)
        .await?
        .iter()
        .map(|x| {
            json!({ "request": x.request, "at_ms": x.at_ms, "type": "picture", "content_type": x.mime, "bytes": x.bytes,
                    "why": x.why })
        })
        .collect();
    read_by(st, &key, &p, "pictures").await?;
    Ok((StatusCode::OK, json!({ "user_id": p.id, "start": a.start.to_string(), "end": a.end.to_string(), "pictures": pictures })))
}

pub async fn pictures(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<WindowQ>) -> Response {
    answer(pictures_body(&st, &h, &ext, &id, q).await)
}

async fn picture_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, request: i64, at_ms: i64) -> Res<Response> {
    let gone = || coded(StatusCode::NOT_FOUND, "not_found", "There is no such picture.");
    let (key, p) = about(st, h, ext, id).await?;
    if !p.record_open {
        return Err(closed());
    }
    let dir = st.config.proof_dir.as_deref().ok_or_else(gone)?;
    let found = sent_pictures(st, p.id, (0.0, FAR), Some((request, at_ms))).await?;
    // Only a stored picture gets this far, so its time is a real one.
    if found.is_empty() {
        return Err(gone());
    }
    let at = at_ms as f64 / 1000.0;
    let on = local_day(p.tz, at);
    // A moment of spans around the picture is enough to say whose time it was.
    let range = (day_start(p.tz, on), at + 1.0);
    let picture = of_projects(st, p.id, range, &p.projects, found).await?.pop().ok_or_else(gone)?;
    let bytes = tokio::fs::read(proof::file(dir, request, at_ms)).await.map_err(|_| gone())?;
    read_by(st, &key, &p, "pictures").await?;
    let headers = [
        (header::CONTENT_TYPE, picture.mime),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
    ];
    Ok((headers, bytes).into_response())
}

pub async fn picture(State(st): State<St>, h: HeaderMap, ext: Extensions, Path((id, request, at_ms)): Path<(String, i64, i64)>) -> Response {
    match picture_body(&st, &h, &ext, &id, request, at_ms).await {
        Ok(picture) => picture,
        Err(e) => answer(Err(e)),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimForm {
    user: Value,
    projects: Vec<String>,
    start: String,
    end: String,
    external_ref: String,
    hours_claimed: Option<f64>,
}

/// A program's claim with how it stands now. Its own only, and only while the person's record is open to it and none of its
/// projects is hidden.
async fn claim_answer(st: &St, key: &Key, id: i64) -> Res<(Person, Value)> {
    let missing = || coded(StatusCode::NOT_FOUND, "not_found", "There is no such claim.");
    let row = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT user_id, external_ref, body, hash, key_id, sig FROM claims WHERE id = $1 AND program_id = $2 AND submission_id IS NULL",
            &[&id, &key.program_id],
        )
        .await?
        .ok_or_else(missing)?;
    // A person who took the program off is as if the claim were not there.
    let p = person(st, key, row.get(0)).await.map_err(|_| missing())?;
    let body: String = row.get(2);
    let said: Value = serde_json::from_str(&body)?;
    let text = |name: &str| said[name].as_str().map(String::from);
    let frozen_names: Vec<String> = serde_json::from_value(said["projects"].clone())?;
    // Projects merged since are asked about under the name they have now.
    let map = aliases::map(&st.pool.get().await?, p.id).await?;
    let projects: Vec<String> = frozen_names.iter().map(|n| aliases::canonical(&map, n).to_string()).collect();
    let a = asked(&p, text("from").as_deref(), text("to").as_deref(), Some(projects))?;
    let current = time::counted(&**st.pool.get().await?, p.id, &a.projects, a.range).await?;
    let now_secs = time::secs(&current);
    let frozen: Vec<Interval> = said["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some((s["start_ms"].as_f64()? / 1000.0, s["end_ms"].as_f64()? / 1000.0)))
        .collect();
    let held = time::intervals(&current);
    let both: i64 = frozen.iter().map(|&span| inside(held.iter().copied(), span)).sum();
    let counted = said["counted_secs"].as_i64().unwrap_or(0);
    // Seconds only: the ids of the program's own claims on the same minutes. Another program's are never looked at.
    let overlaps: Vec<i64> = st
        .pool
        .get()
        .await?
        .query(
            "SELECT id, body FROM claims WHERE program_id = $1 AND user_id = $2 AND id <> $3 ORDER BY id",
            &[&key.program_id, &p.id, &id],
        )
        .await?
        .iter()
        .filter_map(|r| {
            let other: Value = serde_json::from_str(r.get(1)).ok()?;
            let shared = other["spans"].as_array()?.iter().any(|s| {
                let (Some(a), Some(b)) = (s["start_ms"].as_f64(), s["end_ms"].as_f64()) else { return false };
                inside(frozen.iter().copied(), (a / 1000.0, b / 1000.0)) > 0
            });
            shared.then(|| r.get(0))
        })
        .collect();
    let settled = settled(st, p.id, a.range.1).await?;
    let answer = json!({
        "id": id, "external_ref": row.get::<_, &str>(1), "user_id": p.id, "projects": a.projects, "start": a.start.to_string(), "end": a.end.to_string(),
        "claim": body, "hash": row.get::<_, &str>(3), "key_id": row.get::<_, Option<&str>>(4),
        "signature": row.get::<_, Option<&str>>(5),
        "counted_secs": counted, "counted_now_secs": now_secs, "final": settled,
        "still_matches": (now_secs - counted).abs() <= 1 && (both - counted).abs() <= 1 + frozen.len() as i64,
        "overlaps": overlaps,
    });
    Ok((p, answer))
}

async fn claim_new_body(st: &St, h: &HeaderMap, ext: &Extensions, form: Result<Json<Value>, JsonRejection>) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let f: ClaimForm = parsed(form)?;
    let external_ref = f.external_ref.trim();
    if external_ref.is_empty() || external_ref.chars().count() > REF_MAX || external_ref.chars().any(char::is_control) {
        return Err(invalid("The external_ref must be 1 to 200 characters."));
    }
    if f.hours_claimed.is_some_and(|h| !(0.0..=HOURS_MAX).contains(&h)) {
        return Err(invalid("hours_claimed must be 0 to 10000."));
    }
    let p = named(st, &key, &f.user).await?;
    let a = asked(&p, Some(&f.start), Some(&f.end), Some(f.projects))?;
    let request = hash(&serde_json::to_string(&json!([a.projects, a.start.to_string(), a.end.to_string(), f.hours_claimed]))?);
    let settled = settled(st, p.id, a.range.1).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Two requests with one ref wait for each other here and make one claim.
    let lock = format!("claim:{}:{}:{external_ref}", key.program_id, p.id);
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))", &[&lock]).await?;
    let held = tx
        .query_opt(
            "SELECT id, request_hash FROM claims WHERE program_id = $1 AND user_id = $2 AND external_ref = $3",
            &[&key.program_id, &p.id, &external_ref],
        )
        .await?;
    let (id, made) = match held {
        Some(r) if r.get::<_, &str>(1) == request => (r.get::<_, i64>(0), false),
        Some(_) => {
            return Err(coded(StatusCode::CONFLICT, "conflict", "This external_ref already has a claim with other content."));
        }
        None => {
            let stretches = time::counted(&*tx, p.id, &a.projects, a.range).await?;
            let asked = claims::Asked {
                program_id: key.program_id,
                program: &key.program,
                user_id: p.id,
                username: &p.username,
                tz: p.tz,
                range: a.range,
                from: a.start,
                to: a.end,
                projects: &a.projects,
                stretches: &stretches,
                external_ref,
                request_hash: &request,
                claimed_secs: f.hours_claimed.map(|h| (h * 3600.0).round() as i64),
                settled,
            };
            (claims::freeze_asked(st, &tx, &asked).await?, true)
        }
    };
    tx.commit().await?;
    drop(c);
    let (p, answer) = claim_answer(st, &key, id).await?;
    read_by(st, &key, &p, "claim").await?;
    Ok((if made { StatusCode::CREATED } else { StatusCode::OK }, answer))
}

pub async fn claim_new(State(st): State<St>, h: HeaderMap, ext: Extensions, form: Result<Json<Value>, JsonRejection>) -> Response {
    answer(claim_new_body(&st, &h, &ext, form).await)
}

async fn claim_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let id: i64 = id.parse().map_err(|_| err(StatusCode::NOT_FOUND, "There is no such claim."))?;
    let (p, answer) = claim_answer(st, &key, id).await?;
    read_by(st, &key, &p, "claim").await?;
    Ok((StatusCode::OK, answer))
}

pub async fn claim_get(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>) -> Response {
    answer(claim_body(&st, &h, &ext, &id).await)
}
