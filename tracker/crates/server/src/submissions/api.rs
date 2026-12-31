//! What a program's server calls with its key: it sends submissions for people connected to it, reads what came of them,
//! takes one back and passes on an appeal. A program only ever finds its own.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::{header, Extensions, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_postgres::types::ToSql;

use super::{
    appeal_of, claims, coded, decide, link, ms, needed, record, repo_key, run, select, time, Decision, Sub, NOTE_MAX, TEXT_MAX, TITLE_MAX,
};
use crate::aliases::{self, canon_projects};
use crate::credit::local_day;
use crate::limits::{self, Bucket};
use crate::programs::{self, Key};
use crate::util::{bearer, clean, err, hash, human, now, short, AppError, Res};
use crate::{audit, connections, St};

const DAYS_MAX: i64 = 92;
const PROJECTS_MAX: usize = 20;
const OPEN_MAX: i64 = 100;
const CLAIM_MIN: i64 = 60;
const LISTED: i64 = 500;
const EXTERNAL_MAX: usize = 100;
/// External ids beginning so are the submit link's, which a program cannot make itself.
pub(super) const LINK_ID: &str = "link-";

fn invalid(message: &str) -> AppError {
    coded(StatusCode::BAD_REQUEST, "invalid", message)
}

fn missing() -> AppError {
    coded(StatusCode::NOT_FOUND, "not_found", "There is no such submission.")
}

/// The same for someone who did not allow it and someone who does not exist.
fn not_connected() -> AppError {
    coded(StatusCode::FORBIDDEN, "not_connected", "This participant has not allowed your program to review their work.")
}

fn decided(message: &str) -> AppError {
    coded(StatusCode::CONFLICT, "decided", message)
}

pub(super) fn answer(r: Res<(StatusCode, Value)>) -> Response {
    let mut wait = None;
    let (status, body) = r.unwrap_or_else(|mut e| {
        wait = e.retry_after;
        if e.body.get("code").is_none() {
            let code = match e.status {
                StatusCode::UNAUTHORIZED => "unauthorized",
                StatusCode::NOT_FOUND => "not_found",
                StatusCode::TOO_MANY_REQUESTS => "rate_limited",
                s if s.is_server_error() => "internal",
                _ => "invalid",
            };
            e.body["code"] = json!(code);
        }
        (e.status, e.body)
    });
    let mut res = crate::api::app::reply(Ok(body));
    *res.status_mut() = status;
    if status == StatusCode::UNAUTHORIZED {
        res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    if let Some(secs) = wait {
        res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
    }
    res.into_response()
}

/// The program of the key in the `Authorization` header.
pub(super) async fn program(st: &St, h: &HeaderMap, ext: &Extensions) -> Res<Key> {
    let ip_key = limits::check_ip(st, Bucket::ApiLookup, ext, h)?;
    let key = match bearer(h) {
        Some(k) => programs::key_by_token(st, &k).await?,
        None => None,
    };
    let Some(key) = key else {
        limits::check(st, Bucket::FailedAuth, &ip_key)?;
        return Err(err(StatusCode::UNAUTHORIZED, "Send your program key as a bearer token."));
    };
    limits::check(st, Bucket::Program, &key.id.to_string())?;
    Ok(key)
}

pub(super) fn parsed<T: serde::de::DeserializeOwned>(body: Result<Json<Value>, JsonRejection>) -> Res<T> {
    let Ok(Json(value)) = body else { return Err(invalid("The request must be JSON of at most 64 KB.")) };
    serde_json::from_value(value).map_err(|e| invalid(&format!("Something is missing or has the wrong type: {e}.")))
}

/// The `Out` shape.
pub(super) async fn out(st: &St, c: &impl tokio_postgres::GenericClient, sub: &Sub) -> Res<Value> {
    let decision = Decision::latest(c, sub.id, sub.round, &["final"]).await?;
    let appeal = appeal_of(c, sub).await?;
    let until = appealable(c, sub, decision.as_ref()).await?;
    Ok(json!({
        "id": sub.id, "external_id": sub.external_id, "participant": { "id": sub.user_id, "username": sub.username },
        "title": sub.title, "repo_url": sub.repo_url, "demo_url": sub.demo_url, "projects": sub.projects,
        "from": sub.from.to_string(), "to": sub.to.to_string(), "status": sub.outside_status(), "round": sub.round,
        "claimed_secs": sub.claimed, "counted_secs": sub.counted, "approved_secs": sub.approved,
        "submitted_ms": ms(sub.submitted_at), "updated_ms": ms(sub.updated_at),
        "decision": decision.as_ref().map(|d| d.view(false)),
        "appeal": appeal,
        "appeal_until_ms": until.map(ms),
        "review_url": format!("{}/review/{}/s/{}", st.config.public_url, sub.slug, sub.id),
    }))
}

/// One submission of this program, as it is answered.
async fn found(st: &St, key: &Key, id: i64) -> Res<(Sub, Value)> {
    let c = st.pool.get().await?;
    let sub = Sub::load(&**c, id).await?.filter(|s| s.program_id == key.program_id).ok_or_else(missing)?;
    let body = out(st, &**c, &sub).await?;
    Ok((sub, body))
}

#[derive(Deserialize)]
pub(super) struct In {
    pub external_id: String,
    pub participant: Value,
    pub title: String,
    pub description: String,
    pub repo_url: String,
    pub demo_url: String,
    pub projects: Vec<String>,
    pub from: String,
    pub to: String,
    pub claimed_secs: Option<i64>,
}

/// The request once everything that does not depend on the participant has been checked.
pub(super) struct Sending {
    pub external_id: String,
    title: String,
    description: String,
    repo_url: String,
    demo_url: String,
    projects: Vec<String>,
    from: NaiveDate,
    to: NaiveDate,
    claimed: Option<i64>,
}

pub(super) fn check(f: In) -> Res<(String, Sending)> {
    let participant = match &f.participant {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return Err(invalid("Give the participant as an account id, username or Slack ID.")),
    };
    let external_id = f.external_id.trim();
    if external_id.is_empty() || external_id.chars().count() > EXTERNAL_MAX || external_id.chars().any(char::is_control) {
        return Err(invalid("The external_id must be 1 to 100 characters."));
    }
    if f.projects.is_empty() || f.projects.len() > PROJECTS_MAX {
        return Err(invalid("Choose 1 to 20 projects."));
    }
    let mut projects: Vec<String> = f.projects.iter().map(|p| clean(p, 200)).collect();
    projects.sort();
    projects.dedup();
    let date = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| invalid("Give both dates like 2026-12-01."));
    let (from, to) = (date(&f.from)?, date(&f.to)?);
    if from > to {
        return Err(invalid("The first date is after the last one."));
    }
    if (to - from).num_days() >= DAYS_MAX {
        return Err(invalid("Choose 92 days or fewer."));
    }
    if f.claimed_secs.is_some_and(|s| s < CLAIM_MIN) {
        return Err(invalid("Claim at least one minute."));
    }
    let coded = |mut e: AppError| {
        e.body["code"] = json!("invalid");
        e
    };
    let sending = Sending {
        external_id: external_id.to_string(),
        title: needed(&clean(&f.title, TITLE_MAX + 1), TITLE_MAX, "title").map_err(coded)?,
        description: needed(&f.description, TEXT_MAX, "description").map_err(coded)?,
        repo_url: link(&f.repo_url, "repository link").map_err(coded)?,
        demo_url: link(&f.demo_url, "demo link").map_err(coded)?,
        projects,
        from,
        to,
        claimed: f.claimed_secs,
    };
    Ok((participant, sending))
}

/// The account id of a participant who allowed this program `review`, with the grant. A Slack ID only finds someone who
/// also allowed `profile`, and then goes before a username that reads the same.
async fn participant(st: &St, key: &Key, ident: &str) -> Res<(i64, i64)> {
    let numeric: Option<i64> = ident.parse().ok().filter(|_| ident.bytes().all(|b| b.is_ascii_digit()));
    let c = st.pool.get().await?;
    let rows = c
        .query(
            &format!(
                "SELECT u.id, g.id, 1 AS way FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND (u.id = $3 OR u.username = lower($2)) AND 'review' = ANY(g.scopes) AND {live}
                   AND g.redirect_uri <> '{link}'
                 UNION ALL
                 SELECT u.id, g.id, 0 FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND u.slack_id = $2 AND 'profile' = ANY(g.scopes) AND 'review' = ANY(g.scopes) AND {live}
                   AND g.redirect_uri <> '{link}'
                 ORDER BY 3, 1",
                live = connections::LIVE,
                link = connections::SUBMIT_LINK
            ),
            &[&key.program_id, &ident, &numeric],
        )
        .await?;
    let by_id = numeric.and_then(|n| rows.iter().find(|r| r.get::<_, i64>(0) == n));
    by_id.or_else(|| rows.first()).map(|r| (r.get(0), r.get(1))).ok_or_else(not_connected)
}

/// Makes a submission, or a new round of one that was not accepted as it was. Answers whether it was only a repeat.
/// `by_link` is the person sending it themselves on the program's submit link, which is also how they allow the review.
pub(super) async fn submit(st: &St, key: &Key, user_id: i64, f: &Sending, by_link: bool) -> Res<(i64, bool)> {
    let content = hash(&serde_json::to_string(&json!([
        user_id, f.title, f.description, f.repo_url, f.demo_url, f.projects, f.from.to_string(), f.to.to_string(), f.claimed
    ]))?);
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Two requests with one external_id wait for each other here and make one submission.
    let lock = format!("submission:{}:{}", key.program_id, f.external_id);
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))", &[&lock]).await?;
    // Holding the user's row means two submissions sent at once cannot take the same stretch.
    let user = tx
        .query_opt("SELECT timezone, trust FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id])
        .await?
        .ok_or_else(not_connected)?;
    if by_link {
        // Rolled back with everything else if the submission is refused.
        connections::link_review(&tx, key.program_id, &key.program, user_id).await?;
    }
    if !connections::allowed(&tx, key.program_id, user_id).await?.is_some_and(|a| a.has("review")) {
        return Err(not_connected());
    }
    let tz: chrono_tz::Tz = user.get::<_, &str>(0).parse().unwrap_or(chrono_tz::UTC);

    let existing = tx
        .query_opt("SELECT id, user_id FROM submissions WHERE program_id = $1 AND external_id = $2", &[&key.program_id, &f.external_id])
        .await?;
    let again = match existing {
        None => None,
        Some(r) => {
            if r.get::<_, i64>(1) != user_id {
                return Err(invalid("This external_id belongs to another participant."));
            }
            let id: i64 = r.get(0);
            let sub = Sub::lock(&tx, id).await?.ok_or_else(missing)?;
            if sub.live() {
                let same: bool = tx.query_one("SELECT content_hash = $2 FROM submissions WHERE id = $1", &[&id, &content]).await?.get(0);
                // Sending again is how a person gives back a look they took away, so that stays even if nothing is new.
                if by_link {
                    tx.commit().await?;
                }
                return match same {
                    true => Ok((id, true)),
                    false => Err(coded(StatusCode::CONFLICT, "busy", "This submission is being reviewed with other content.")),
                };
            }
            // A new round would leave the proposed ban behind.
            if sub.proposal.is_some() {
                return Err(coded(StatusCode::CONFLICT, "busy", "This submission is still being reviewed."));
            }
            if sub.status == "approved" {
                return Err(decided("This submission was approved. Use a new external_id."));
            }
            Some(id)
        }
    };

    let banned = tx
        .query_opt(
            "SELECT 1 FROM program_bans WHERE program_id = $1 AND user_id = $2 AND lifted_at IS NULL AND (until IS NULL OR until > now())",
            &[&key.program_id, &user_id],
        )
        .await?;
    if banned.is_some() {
        return Err(coded(StatusCode::FORBIDDEN, "banned", "banned"));
    }

    let open: i64 = tx
        .query_one(
            "SELECT count(*) FROM submissions WHERE program_id = $1 AND user_id = $2 AND status IN ('waiting', 'second_look', 'ban_proposed')",
            &[&key.program_id, &user_id],
        )
        .await?
        .get(0);
    if open >= OPEN_MAX {
        return Err(coded(StatusCode::CONFLICT, "busy", "This participant already has 100 submissions waiting."));
    }

    let projects = aliases::canonical_list(&tx, user_id, &f.projects).await?;
    // A hidden project reads as one that does not exist.
    let known: i64 = tx
        .query_one(concat!("SELECT count(*) FROM ", canon_projects!(), " p WHERE id = ANY($2) AND NOT hidden"), &[&user_id, &projects])
        .await?
        .get(0);
    if projects.is_empty() || known != projects.len() as i64 {
        return Err(invalid("Some of these projects are not on this participant's list."));
    }
    if f.from > local_day(tz, now()) {
        return Err(invalid("The dates are in the future."));
    }
    let (start, end) = time::range(tz, f.from, f.to);
    let counted = time::counted(&*tx, user_id, &projects, (start, end)).await?;
    let stretches = time::without(&counted, &time::taken(&*tx, key.program_id, user_id, again.unwrap_or(0)).await?);
    let available = time::secs(&stretches);
    let claimed = f.claimed.unwrap_or(available);
    if available < CLAIM_MIN || claimed > available {
        let message = format!("Only {} of counted time is free to claim in these dates.", human(available as f64));
        let mut e = coded(StatusCode::UNPROCESSABLE_ENTITY, "no_time", &message);
        e.body["available_secs"] = json!(available);
        return Err(e);
    }
    let agent = time::agent_secs(&*tx, user_id, &projects, (start, end)).await?;
    let stored = serde_json::to_value(&stretches)?;
    let repo = repo_key(&f.repo_url);
    let github = if st.config.github_token.is_some() { "waiting" } else { "off" };
    let values: [&(dyn ToSql + Sync); 17] = [
        &f.title, &f.description, &f.repo_url, &repo, &f.demo_url, &projects, &tz.name(), &f.from, &f.to, &start, &end,
        &claimed, &available, &agent, &stored, &github, &content,
    ];
    let mut params = values.to_vec();
    let id = match again {
        None => {
            params.extend([&user_id as &(dyn ToSql + Sync), &key.program_id, &f.external_id]);
            tx.query_one(
                "INSERT INTO submissions (title, description, repo_url, repo_key, demo_url, projects, tz, from_day, to_day,
                     start_ts, end_ts, claimed_secs, counted_secs, agent_secs, stretches, github_state, content_hash,
                     user_id, program_id, external_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20) RETURNING id",
                &params,
            )
            .await?
            .get::<_, i64>(0)
        }
        Some(id) => {
            params.push(&id);
            tx.execute(
                "UPDATE submissions SET title = $1, description = $2, repo_url = $3, repo_key = $4, demo_url = $5, projects = $6,
                     tz = $7, from_day = $8, to_day = $9, start_ts = $10, end_ts = $11, claimed_secs = $12, counted_secs = $13,
                     agent_secs = $14, stretches = $15, github_state = $16, content_hash = $17, status = 'waiting',
                     round = round + 1, version = version + 1, input_secs = 0, checks = '[]', clear = '[]', checked_at = NULL,
                     github = '{}', github_tries = 0, github_next = now(), approved_secs = NULL, claimed_by = NULL,
                     claim_until = NULL, held_by = NULL, held_at = NULL, held_reason = NULL, submitted_at = now(), updated_at = now()
                 WHERE id = $18",
                &params,
            )
            .await?;
            id
        }
    };
    claims::freeze(st, &tx, id).await?;
    let what = if again.is_some() { "Sent again" } else { "Sent" };
    let (actor, how) = if by_link { (Some(user_id), " through the submit link") } else { (None, "") };
    record(&tx, id, None, "program", &format!("{what}{how} with {} claimed", short(claimed as f64)), None).await?;
    audit::log(&tx, actor, "submission.send", Some(user_id), json!({ "submission": id, "program": key.program })).await?;
    tx.commit().await?;
    Ok((id, false))
}

async fn send_body(st: &St, h: &HeaderMap, ext: &Extensions, form: Result<Json<Value>, JsonRejection>) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let (ident, sending) = check(parsed(form)?)?;
    if sending.external_id.starts_with(LINK_ID) {
        return Err(invalid("An external_id beginning with link- belongs to your submit link."));
    }
    let (user_id, grant) = participant(st, &key, &ident).await?;
    let (id, repeat) = submit(st, &key, user_id, &sending, false).await?;
    // Sending renews the connection as a read does.
    connections::note_read(&st.pool, grant, user_id, &key.program).await?;
    if !repeat {
        // The submission is in; checks that fail here are run again by the background tick.
        if let Err(e) = run::run(st, id).await {
            tracing::warn!(id, error = %e.body, "submission checks failed");
        }
    }
    let (_, body) = found(st, &key, id).await?;
    Ok((if repeat { StatusCode::OK } else { StatusCode::CREATED }, body))
}

pub async fn send(State(st): State<St>, h: HeaderMap, ext: Extensions, form: Result<Json<Value>, JsonRejection>) -> Response {
    answer(send_body(&st, &h, &ext, form).await)
}

#[derive(Deserialize)]
pub struct ListQ {
    status: Option<String>,
    since_ms: Option<String>,
    after_id: Option<String>,
    external_id: Option<String>,
}

async fn list_body(st: &St, h: &HeaderMap, ext: &Extensions, q: ListQ) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let status = q.status.filter(|s| !s.is_empty());
    let statuses: Option<Vec<&str>> = match status.as_deref() {
        None => None,
        Some("waiting") => Some(vec!["waiting", "second_look", "ban_proposed"]),
        Some(s @ ("approved" | "rejected" | "changes" | "withdrawn")) => Some(vec![s]),
        Some(_) => return Err(invalid("The status is waiting, approved, rejected, changes or withdrawn.")),
    };
    let number = |v: Option<String>, what: &str| {
        v.filter(|v| !v.is_empty()).map(|v| v.parse::<i64>().map_err(|_| invalid(&format!("{what} must be a number.")))).transpose()
    };
    let since = number(q.since_ms, "since_ms")?.map(|ms| ms as f64 / 1000.0);
    let after = number(q.after_id, "after_id")?.unwrap_or(0);
    let c = st.pool.get().await?;
    let found: Vec<Sub> = c
        .query(
            &format!(
                "{} WHERE s.program_id = $1 AND s.id > $2 AND ($3::text[] IS NULL OR s.status = ANY($3))
                   AND ($4::float8 IS NULL OR s.updated_at >= to_timestamp($4)) AND ($5::text IS NULL OR s.external_id = $5)
                 ORDER BY s.id LIMIT $6",
                select(false)
            ),
            &[&key.program_id, &after, &statuses, &since, &q.external_id, &LISTED],
        )
        .await?
        .iter()
        .map(Sub::read)
        .collect();
    let mut rows = Vec::with_capacity(found.len());
    for sub in &found {
        rows.push(out(st, &**c, sub).await?);
    }
    drop(c);
    let mut people: Vec<i64> = found.iter().map(|s| s.user_id).collect();
    people.sort_unstable();
    people.dedup();
    for user_id in people {
        programs::audit_read(st, &key, user_id, "submissions").await?;
    }
    Ok((StatusCode::OK, json!({ "submissions": rows })))
}

pub async fn list(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<ListQ>) -> Response {
    answer(list_body(&st, &h, &ext, q).await)
}

async fn one_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let (sub, body) = found(st, &key, id.parse().map_err(|_| missing())?).await?;
    programs::audit_read(st, &key, sub.user_id, "submissions").await?;
    Ok((StatusCode::OK, body))
}

pub async fn one(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>) -> Response {
    answer(one_body(&st, &h, &ext, &id).await)
}

async fn claim_body(st: &St, h: &HeaderMap, ext: &Extensions, id: &str, round: Option<i32>) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let (sub, _) = found(st, &key, id.parse().map_err(|_| missing())?).await?;
    // It says what was counted when, so it closes with the connection, like the reviewers' evidence.
    if !sub.connected {
        return Err(not_connected());
    }
    let file = claims::for_program(&**st.pool.get().await?, &sub, round).await?.ok_or_else(missing)?;
    programs::audit_read(st, &key, sub.user_id, "claim").await?;
    Ok((StatusCode::OK, file))
}

#[derive(Deserialize)]
pub struct ClaimQ {
    round: Option<i32>,
}

/// What stood behind a submission when it was sent, signed (`docs/claims.md`).
pub async fn claim(State(st): State<St>, h: HeaderMap, ext: Extensions, Path(id): Path<String>, Query(q): Query<ClaimQ>) -> Response {
    answer(claim_body(&st, &h, &ext, &id, q.round).await)
}

#[derive(Deserialize)]
struct Nothing {}

/// This program's submission, locked.
async fn own(tx: &tokio_postgres::Transaction<'_>, key: &Key, id: &str) -> Res<Sub> {
    let id: i64 = id.parse().map_err(|_| missing())?;
    // Looked for first: locking would hold another program's participant.
    tx.query_opt("SELECT 1 FROM submissions WHERE id = $1 AND program_id = $2", &[&id, &key.program_id])
        .await?
        .ok_or_else(missing)?;
    Sub::lock(tx, id).await?.ok_or_else(missing)
}

async fn withdraw_body(
    st: &St,
    h: &HeaderMap,
    ext: &Extensions,
    id: &str,
    form: Result<Json<Value>, JsonRejection>,
) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let _: Nothing = parsed(form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = own(&tx, &key, id).await?;
    // Taking back twice is not an error: a program may repeat a request it got no answer to.
    if sub.status != "withdrawn" {
        if !matches!(sub.status.as_str(), "waiting" | "second_look" | "ban_proposed" | "changes") {
            return Err(decided("A decided submission cannot be withdrawn."));
        }
        tx.execute(
            "UPDATE submissions SET status = 'withdrawn', version = version + 1, updated_at = now(), claimed_by = NULL,
                 claim_until = NULL, held_by = NULL, held_at = NULL, held_reason = NULL WHERE id = $1",
            &[&sub.id],
        )
        .await?;
        // A proposed ban stays open for a lead: withdrawing must not be a way out of it.
        tx.execute("UPDATE submission_decisions SET state = 'dropped' WHERE submission_id = $1 AND state = 'held' AND outcome <> 'ban'", &[&sub.id])
            .await?;
        tx.execute("UPDATE submission_appeals SET answered_at = now() WHERE submission_id = $1 AND answered_at IS NULL", &[&sub.id])
            .await?;
        record(&tx, sub.id, None, "program", "Withdrawn", None).await?;
        let detail = json!({ "submission": sub.id, "program": key.program });
        audit::log(&tx, None, "submission.withdraw", Some(sub.user_id), detail).await?;
    }
    tx.commit().await?;
    drop(c);
    Ok((StatusCode::OK, found(st, &key, sub.id).await?.1))
}

pub async fn withdraw(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(id): Path<String>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    answer(withdraw_body(&st, &h, &ext, &id, form).await)
}

/// The decision that can still be appealed, with the time until which it can.
pub(super) async fn appealable(c: &impl tokio_postgres::GenericClient, sub: &Sub, decision: Option<&Decision>) -> Res<Option<f64>> {
    let Some(d) = decision.filter(|d| d.kind == "decision" && sub.appeal.is_none()) else { return Ok(None) };
    let worse = d.result() != "approved" || d.approved.is_some_and(|a| a < sub.claimed);
    let until = d.decided_at + f64::from(sub.appeal_days) * 86_400.0;
    if !worse || sub.status != d.result() || now() > until {
        return Ok(None);
    }
    let used = c.query_opt("SELECT 1 FROM submission_appeals WHERE decision_id = $1", &[&d.id]).await?.is_some();
    Ok((!used).then_some(until))
}

#[derive(Deserialize)]
struct AppealForm {
    text: String,
}

async fn appeal_body(
    st: &St,
    h: &HeaderMap,
    ext: &Extensions,
    id: &str,
    form: Result<Json<Value>, JsonRejection>,
) -> Res<(StatusCode, Value)> {
    let key = program(st, h, ext).await?;
    let f: AppealForm = parsed(form)?;
    let words = needed(&f.text, NOTE_MAX, "reason for the appeal").map_err(|e| invalid(e.body["error"].as_str().unwrap_or("")))?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locks the participant's row as sending does: an appeal holds the time again.
    let sub = own(&tx, &key, id).await?;
    let no = || decided("This decision cannot be appealed.");
    let decision = Decision::latest(&*tx, sub.id, sub.round, &["final"]).await?;
    appealable(&*tx, &sub, decision.as_ref()).await?.ok_or_else(no)?;
    let decision = decision.ok_or_else(no)?;
    // Nobody could look at the evidence again.
    if !sub.connected {
        return Err(not_connected());
    }
    // Time that another submission took while this one did not hold it stays with that one.
    let stretches = time::without(&decide::based_on(&tx, decision.id).await?, &time::taken(&*tx, key.program_id, sub.user_id, sub.id).await?);
    tx.execute(
        "INSERT INTO submission_appeals (submission_id, decision_id, body) VALUES ($1, $2, $3)",
        &[&sub.id, &decision.id, &words],
    )
    .await?;
    tx.execute(
        "UPDATE submissions SET stretches = $2, counted_secs = $3, version = version + 1, updated_at = now(), claimed_by = NULL,
             claim_until = NULL WHERE id = $1",
        &[&sub.id, &serde_json::to_value(&stretches)?, &time::secs(&stretches)],
    )
    .await?;
    record(&tx, sub.id, None, "program", "Appeal sent", Some(&words)).await?;
    let detail = json!({ "submission": sub.id, "program": key.program });
    audit::log(&tx, None, "submission.appeal", Some(sub.user_id), detail).await?;
    tx.commit().await?;
    drop(c);
    Ok((StatusCode::OK, found(st, &key, sub.id).await?.1))
}

pub async fn appeal(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(id): Path<String>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    answer(appeal_body(&st, &h, &ext, &id, form).await)
}
