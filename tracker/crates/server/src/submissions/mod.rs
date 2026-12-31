//! Submissions and review, as `docs/review.md` has them. A program sends a submission with its key, its members decide,
//! and nothing here changes counted time or trust. What a program or a participant is sent never names a reviewer, shows
//! a note or a held decision, or lists a check that a decision did not cite. One program never sees another's.

mod api;
pub(crate) mod checks;
mod claims;
mod data;
mod decide;
mod link;
mod mine;
mod moves;
mod records;
mod reviewer;
mod rules;
pub mod run;
mod time;

use std::collections::{HashMap, HashSet};

use axum::extract::rejection::JsonRejection;
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_postgres::{GenericClient, Transaction};

pub use checks::Check;
pub(crate) use link::set_form;

use crate::auth::Session;
use crate::util::{err, Res};
use crate::web::programs::{member, Can};
use crate::{aliases, github, webhooks, St};

const CLAIM_MINUTES: i32 = 30;
const TITLE_MAX: usize = 120;
const TEXT_MAX: usize = 4000;
const NOTE_MAX: usize = 2000;
const URL_MAX: usize = 500;

const FEWER: &[&str] = &["time_not_shown", "already_counted", "other_work", "other"];
const CHANGES: &[&str] = &["demo_missing", "repo_unreadable", "readme_missing", "unfinished", "wrong_dates", "other"];
const REJECTED: &[&str] = &["time_not_shown", "not_own_work", "already_counted", "outside_rules", "other"];

fn reason_text(code: &str) -> &'static str {
    match code {
        "banned" => "Banned from this program only",
        "time_not_shown" => "Some time is not shown by the record",
        "already_counted" => "Some time was counted elsewhere",
        "other_work" => "Some time was on other work",
        "not_own_work" => "Not the person's own work",
        "outside_rules" => "Outside the program's rules",
        "demo_missing" => "The demo is missing or does not work",
        "repo_unreadable" => "The repository cannot be read",
        "readme_missing" => "The README is missing",
        "unfinished" => "The project is not finished yet",
        "wrong_dates" => "The dates are not right",
        _ => "Something else",
    }
}

fn outcome_text(outcome: &str) -> &'static str {
    match outcome {
        "approved" => "approved",
        "changes" => "changes asked",
        _ => "not accepted",
    }
}

/// The dashboard's endpoints for one program's submissions, what a participant reads about their own, and the submit link.
pub fn routes() -> Router<St> {
    let body = || DefaultBodyLimit::max(128 * 1024);
    Router::new()
        .route("/api/app/apps/reviews", get(mine::reviews))
        .route("/api/app/claims/{id}", get(claims::own))
        .route("/api/programs/{p}/submissions/{id}/claim-file", get(claims::desk))
        .route("/submit/{program}", get(link::page).post(link::send).layer(body()))
        .route("/api/programs/{p}", get(reviewer::desk))
        .route("/api/programs/{p}/queue", get(reviewer::queue))
        .route("/api/programs/{p}/next", post(reviewer::next))
        .route("/api/programs/{p}/log", get(records::log))
        .route("/api/programs/{p}/stats", get(records::stats))
        .route("/api/programs/{p}/audit", get(records::audit))
        .route("/api/programs/{p}/submissions/{id}", get(reviewer::workspace))
        .route("/api/programs/{p}/submissions/{id}/claim", post(reviewer::claim))
        .route("/api/programs/{p}/submissions/{id}/release", post(reviewer::release))
        .route("/api/programs/{p}/submissions/{id}/decision", post(decide::decision).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/second", post(decide::second).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/hold", post(moves::hold).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/unhold", post(moves::unhold))
        .route("/api/programs/{p}/submissions/{id}/fraud", post(moves::fraud).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/ban", post(moves::ban).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/ban/drop", post(moves::ban_drop).layer(body()))
        .route("/api/programs/{p}/bans", get(moves::bans))
        .route("/api/programs/{p}/bans/lift", post(moves::lift).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/notes", post(reviewer::note).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/recheck", post(reviewer::recheck))
        .route("/api/programs/{p}/submissions/{id}/reopen", post(decide::reopen).layer(body()))
        .route("/api/programs/{p}/submissions/{id}/pictures/{request}/{at_ms}", get(reviewer::picture))
        .route("/api/programs/{p}/submissions/{id}/proof/{request}", post(reviewer::answer_proof).layer(body()))
}

/// The endpoints a program's server calls with its key.
pub fn api_routes() -> Router<St> {
    let body = || DefaultBodyLimit::max(64 * 1024);
    Router::new()
        .route("/api/v1/program/key", get(data::key))
        .route("/api/v1/program/people/lookup", post(data::lookup).layer(body()))
        .route("/api/v1/program/people/{id}/time", get(data::time_of))
        .route("/api/v1/program/people/{id}/timeline", get(data::timeline))
        .route("/api/v1/program/people/{id}/checks", get(data::checks_of))
        .route("/api/v1/program/people/{id}/pictures", get(data::pictures))
        .route("/api/v1/program/people/{id}/pictures/{request}/{at_ms}", get(data::picture))
        .route("/api/v1/program/claims", post(data::claim_new).layer(body()))
        .route("/api/v1/program/claims/{id}", get(data::claim_get))
        .route("/api/v1/program/submissions", get(api::list).post(api::send).layer(body()))
        .route("/api/v1/program/submissions/{id}", get(api::one))
        .route("/api/v1/program/submissions/{id}/claim", get(api::claim))
        .route("/api/v1/program/submissions/{id}/withdraw", post(api::withdraw).layer(body()))
        .route("/api/v1/program/submissions/{id}/appeal", post(api::appeal).layer(body()))
}

pub(crate) fn not_found() -> crate::util::AppError {
    err(StatusCode::NOT_FOUND, "Not found.")
}

pub(crate) fn refuse(message: &str) -> crate::util::AppError {
    err(StatusCode::BAD_REQUEST, message)
}

/// Answers as JSON with `no-store`, errors included, instead of the HTML page the web layer draws for them.
fn reply(result: Res<Value>) -> Response {
    crate::api::app::reply(result)
}

fn conflict(message: &str) -> crate::util::AppError {
    err(StatusCode::CONFLICT, message)
}

/// An error with the word the caller can act on.
fn coded(status: StatusCode, code: &str, message: &str) -> crate::util::AppError {
    let mut e = err(status, message);
    e.body["code"] = json!(code);
    e
}

/// The body of a write, after its session token has been checked.
pub(crate) fn body<T: serde::de::DeserializeOwned>(session: &Session, body: Result<Json<Value>, JsonRejection>) -> Res<T> {
    let Ok(Json(value)) = body else { return Err(refuse("The request must be JSON.")) };
    session.check_csrf(value.get("csrf").and_then(Value::as_str).unwrap_or(""))?;
    serde_json::from_value(value).map_err(|_| refuse("Something in the form is missing or has the wrong type."))
}

/// Text with its line breaks kept and other control characters dropped.
pub(crate) fn text(value: &str, max: usize, what: &str) -> Res<String> {
    let value: String = value.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    let value = value.trim();
    if value.chars().count() > max {
        return Err(refuse(&format!("The {what} can be at most {max} characters.")));
    }
    Ok(value.to_string())
}

pub(crate) fn needed(value: &str, max: usize, what: &str) -> Res<String> {
    let value = text(value, max, what)?;
    if value.is_empty() {
        return Err(refuse(&format!("Add the {what}.")));
    }
    Ok(value)
}

/// A link a person typed. It is shown to reviewers and never fetched.
fn link(value: &str, what: &str) -> Res<String> {
    let bad = || refuse(&format!("The {what} must be an http or https address of at most {URL_MAX} characters."));
    let value = value.trim();
    if value.len() > URL_MAX || value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(bad());
    }
    let url = reqwest::Url::parse(value).map_err(|_| bad())?;
    let ok = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && value.to_ascii_lowercase().starts_with(&format!("{}://", url.scheme()));
    if !ok {
        return Err(bad());
    }
    Ok(value.to_string())
}

/// What a repository link points at, as far as the GitHub questions go.
enum RepoLink {
    Repo(github::Repo),
    /// On GitHub, but not to a repository.
    NotARepo,
    Elsewhere,
}

/// Reads the ways people copy a GitHub address: with `www.`, `.git`, a trailing slash or `/tree/...`.
fn repo_link(url: &str) -> RepoLink {
    let Ok(url) = reqwest::Url::parse(url) else { return RepoLink::Elsewhere };
    if !matches!(url.host_str(), Some("github.com" | "www.github.com")) {
        return RepoLink::Elsewhere;
    }
    let mut parts = url.path_segments().into_iter().flatten();
    let (owner, name, rest) = (parts.next(), parts.next(), parts.next());
    if !matches!(rest, None | Some("" | "tree")) {
        return RepoLink::NotARepo;
    }
    owner
        .zip(name)
        .and_then(|(owner, name)| github::parse_repo(&format!("https://github.com/{owner}/{name}")))
        .map_or(RepoLink::NotARepo, RepoLink::Repo)
}

/// What makes two repository links the same one.
fn repo_key(url: &str) -> String {
    if let RepoLink::Repo(repo) = repo_link(url) {
        return format!("github.com/{}/{}", repo.owner, repo.name).to_ascii_lowercase();
    }
    let url = url.to_ascii_lowercase();
    let url = url.split(['?', '#']).next().unwrap_or("");
    let url = url.split_once("://").map_or(url, |u| u.1).trim_start_matches("www.").trim_end_matches('/');
    url.trim_end_matches(".git").to_string()
}

/// Adds a line to the submission's history. `by` is `program`, `reviewer` or `server`.
async fn record(tx: &Transaction<'_>, id: i64, actor: Option<i64>, by: &str, text: &str, detail: Option<&str>) -> Res<()> {
    tx.execute(
        "INSERT INTO submission_events (submission_id, actor_id, by_role, text, detail) VALUES ($1, $2, $3, $4, $5)",
        &[&id, &actor, &by, &text, &detail],
    )
    .await?;
    Ok(())
}

/// Whether the participant of `s` still lets its program look: a live connection that allows `review`. Without one the
/// evidence is closed to the reviewers, and the submission cannot be approved.
const CONNECTED: &str = "EXISTS (SELECT 1 FROM app_grants g JOIN programs gp ON gp.id = g.program_id
    WHERE g.program_id = s.program_id AND g.user_id = s.user_id AND g.revoked_at IS NULL AND g.expires_at > now()
      AND g.token_hash IS NOT NULL AND (g.redirect_uri = ANY(gp.redirect_uris) OR g.redirect_uri = 'submit-link')
      AND 'review' = ANY(g.scopes))";

/// Proof requests of a submission: about minutes it counted, begun before it was sent. `$1` the person, `$2` when it was
/// sent, `$3` and `$4` the starts and ends of its counted stretches.
const OVERLAPS: &str = "r.user_id = $1 AND r.start_ts < $2
    AND EXISTS (SELECT 1 FROM unnest($3::float8[], $4::float8[]) AS t(a, b) WHERE r.start_ts < t.b AND r.end_ts > t.a)";

/// The starts and ends of a submission's counted stretches.
fn spans(sub: &Sub) -> (Vec<f64>, Vec<f64>) {
    sub.stretches.iter().map(|s| (s.start, s.end)).unzip()
}

/// How the chosen projects are read after merges made since sending. A hidden project's name is never given, and nor
/// are its commits.
struct Names {
    /// The ids the chosen projects are stored under now, to ask the record with.
    canonical: Vec<String>,
    /// The recorded ids whose commits may be read.
    recorded: Vec<String>,
    /// From a stored id to the name it is shown under.
    shown: HashMap<String, String>,
}

impl Names {
    fn show(&self, id: &str) -> String {
        self.shown.get(id).map_or(id, String::as_str).to_string()
    }
}

/// `canon_commits!` of the recorded ids in `$2` only.
macro_rules! visible_commits {
    () => {
        "(SELECT DISTINCT ON (COALESCE(a.canonical, c.project), c.sha) COALESCE(a.canonical, c.project) AS project,
                 c.sha, c.ts, c.files, c.added, c.removed, c.via
          FROM commits c LEFT JOIN project_aliases a ON a.user_id = c.user_id AND a.alias = c.project
          WHERE c.user_id = $1 AND c.project = ANY($2)
          ORDER BY COALESCE(a.canonical, c.project), c.sha, (c.via IS NOT DISTINCT FROM 'arrived'), c.ts)"
    };
}
use visible_commits;

/// Whether the participant of `s` is banned from its program now.
const BANNED: &str = "EXISTS (SELECT 1 FROM program_bans b WHERE b.program_id = s.program_id AND b.user_id = s.user_id
    AND b.lifted_at IS NULL AND (b.until IS NULL OR b.until > now()))";

/// Submissions with what is read alongside. Lists pass `whole: false`, which leaves out the two large columns.
fn select(whole: bool) -> String {
    let (stretches, github) = if whole { ("s.stretches", "s.github") } else { ("'[]'::jsonb AS stretches", "'{}'::jsonb AS github") };
    format!(
        "
    SELECT s.id, s.user_id, s.program_id, s.external_id, p.slug, p.name AS program_name, p.second_look, p.second_look_hours,
           p.second_look_one_in, p.appeal_days, p.checks_off, {CONNECTED} AS connected, s.status, s.title, s.description,
           s.repo_url, s.repo_key, s.demo_url, s.projects, s.tz, s.from_day, s.to_day, s.start_ts, s.end_ts, s.claimed_secs,
           s.counted_secs, s.agent_secs, s.input_secs, {stretches}, s.checks, s.clear,
           extract(epoch FROM s.checked_at)::float8 AS checked_at, {github}, s.github_state, s.round, s.version, s.approved_secs,
           extract(epoch FROM s.submitted_at)::float8 AS submitted_at, extract(epoch FROM s.updated_at)::float8 AS updated_at,
           (SELECT extract(epoch FROM max(e.at))::float8 FROM submission_events e WHERE e.submission_id = s.id) AS touched,
           a.body AS appeal_body, extract(epoch FROM a.at)::float8 AS appeal_at,
           CASE WHEN s.claim_until > now() THEN s.claimed_by END AS claimed_by,
           extract(epoch FROM s.claim_until)::float8 AS claim_until,
           (SELECT username FROM users WHERE id = s.claimed_by) AS claimed_name,
           u.username, u.display_name, u.trust,
           s.held_by, extract(epoch FROM s.held_at)::float8 AS held_at, s.held_reason,
           (SELECT username FROM users WHERE id = s.held_by) AS held_name, {BANNED} AS banned,
           CASE WHEN s.status = 'second_look' THEN (SELECT n.username FROM submission_decisions d JOIN users n ON n.id = d.decided_by
               WHERE d.submission_id = s.id AND d.state = 'held' ORDER BY d.id DESC LIMIT 1) END AS first_by,
           (SELECT CASE WHEN f.kind = 'ask' AND NOT f.closed THEN jsonb_build_object('by', n.username, 'by_id', f.by_id,
                   'note', f.note, 'at_ms', (extract(epoch FROM f.at) * 1000)::bigint) END
               FROM submission_fraud f LEFT JOIN users n ON n.id = f.by_id
               WHERE f.submission_id = s.id AND f.round = s.round ORDER BY f.id DESC LIMIT 1) AS ask,
           (SELECT jsonb_build_object('score', f.score, 'note', f.note) FROM submission_fraud f
               WHERE f.submission_id = s.id AND f.kind = 'score' ORDER BY f.id DESC LIMIT 1) AS score,
           (SELECT jsonb_build_object('by', n.username, 'by_id', d.decided_by, 'outcome', d.outcome, 'approved_secs', d.approved_secs,
                   'at_ms', (extract(epoch FROM d.decided_at) * 1000)::bigint)
               FROM submission_decisions d LEFT JOIN users n ON n.id = d.decided_by
               WHERE d.submission_id = s.id AND d.round = s.round
                 AND (d.state = 'final' OR (d.state = 'held' AND d.outcome <> 'ban'))
               ORDER BY d.id DESC LIMIT 1) AS decided,
           (SELECT jsonb_build_object('by', n.username, 'by_id', d.decided_by, 'message', d.message, 'note', d.note,
                   'days', d.ban_days, 'at_ms', (extract(epoch FROM d.decided_at) * 1000)::bigint)
               FROM submission_decisions d LEFT JOIN users n ON n.id = d.decided_by
               WHERE d.submission_id = s.id AND d.round = s.round AND d.state = 'held' AND d.outcome = 'ban'
               ORDER BY d.id DESC LIMIT 1) AS proposal
    FROM submissions s JOIN programs p ON p.id = s.program_id JOIN users u ON u.id = s.user_id
    LEFT JOIN submission_appeals a ON a.submission_id = s.id AND a.answered_at IS NULL"
    )
}

/// The appeal of the current round, as the program and the participant read it.
async fn appeal_of(c: &impl GenericClient, sub: &Sub) -> Res<Option<Value>> {
    Ok(c.query_opt(
        "SELECT extract(epoch FROM a.at)::float8, a.body, extract(epoch FROM a.answered_at)::float8
         FROM submission_appeals a JOIN submission_decisions d ON d.id = a.decision_id
         WHERE a.submission_id = $1 AND d.round = $2 ORDER BY a.id DESC LIMIT 1",
        &[&sub.id, &sub.round],
    )
    .await?
    .map(|r| json!({ "at_ms": ms(r.get(0)), "text": r.get::<_, &str>(1), "answered_ms": r.get::<_, Option<f64>>(2).map(ms) })))
}

/// Tells the program's webhooks what happened to a submission, in the transaction that made it happen. What they are
/// sent is written now, so a later retry says the same.
async fn announce(st: &St, tx: &Transaction<'_>, id: i64, event: &str, extra: Value) -> Res<()> {
    let listening = tx
        .query_opt(
            "SELECT 1 FROM submissions s JOIN webhook_endpoints e ON e.program_id = s.program_id
             WHERE s.id = $1 AND e.disabled_at IS NULL LIMIT 1",
            &[&id],
        )
        .await?;
    if listening.is_none() {
        return Ok(());
    }
    let sub = Sub::load(tx, id).await?.ok_or_else(not_found)?;
    let mut data = api::out(st, tx, &sub).await?;
    if let (Value::Object(data), Value::Object(extra)) = (&mut data, extra) {
        data.extend(extra);
    }
    webhooks::queue_for_program(tx, sub.program_id, id, event, data).await?;
    Ok(())
}

/// Closes the appeals nobody can answer any more, and says once, for each submission that was still waiting, that its
/// participant removed the program.
pub(crate) async fn announce_closed(st: &St) -> anyhow::Result<()> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // First, so that rows are locked in the order every other writer locks them.
    let appealed = tx
        .query(
            &format!(
                "SELECT s.id FROM submission_appeals h JOIN submissions s ON s.id = h.submission_id
                 WHERE h.answered_at IS NULL AND NOT {CONNECTED} ORDER BY s.id"
            ),
            &[],
        )
        .await?;
    let mut closed_appeals = Vec::new();
    for row in appealed {
        let id: i64 = row.get(0);
        if decide::close_appeal(&tx, id).await.map_err(|e| anyhow::anyhow!("closing an appeal: {}", e.body))? {
            closed_appeals.push(id);
        }
    }
    // Connecting again means the next removal is told as well.
    tx.execute(&format!("UPDATE submissions s SET told_closed = FALSE WHERE s.told_closed AND {CONNECTED}"), &[]).await?;
    let closed = tx
        .query(
            &format!(
                "UPDATE submissions s SET told_closed = TRUE WHERE NOT s.told_closed AND NOT {CONNECTED}
                   AND s.id IN (SELECT id FROM submissions WHERE NOT told_closed AND status IN ('waiting', 'second_look', 'ban_proposed')
                                UNION ALL SELECT unnest($1::bigint[]))
                 RETURNING s.id"
            ),
            &[&closed_appeals],
        )
        .await?;
    for row in closed {
        announce(st, &tx, row.get(0), "submission.closed", json!({}))
            .await
            .map_err(|e| anyhow::anyhow!("submission.closed: {}", e.body))?;
    }
    tx.commit().await?;
    Ok(())
}

/// Held by a submission: what it holds cannot be claimed again. `s` is the submission.
const HOLDS: &str = "(s.status IN ('waiting', 'second_look', 'ban_proposed', 'approved')
    OR EXISTS (SELECT 1 FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL))";

/// Still waiting for an answer, so its checks may still change. A decided submission keeps those it was decided on.
const LIVE: &str = "(s.status IN ('waiting', 'second_look', 'ban_proposed')
    OR EXISTS (SELECT 1 FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL))";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stretch {
    pub start: f64,
    pub end: f64,
    pub kind: String,
    pub project: String,
}

struct Sub {
    id: i64,
    user_id: i64,
    program_id: i64,
    external_id: String,
    slug: String,
    program_name: String,
    second_look: bool,
    second_look_hours: i32,
    second_look_one_in: i32,
    appeal_days: i32,
    checks_off: Vec<String>,
    connected: bool,
    status: String,
    title: String,
    description: String,
    repo_url: String,
    repo_key: String,
    demo_url: String,
    projects: Vec<String>,
    tz: chrono_tz::Tz,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
    start: f64,
    end: f64,
    claimed: i64,
    counted: i64,
    agent: i64,
    input: i64,
    stretches: Vec<Stretch>,
    checks: Vec<Check>,
    clear: Value,
    checked_at: Option<f64>,
    github: Value,
    github_state: String,
    round: i32,
    version: i32,
    approved: Option<i64>,
    submitted_at: f64,
    /// The last change the program can see.
    updated_at: f64,
    /// The last change of any kind, which reviewers see.
    touched: f64,
    appeal: Option<Appeal>,
    claimed_by: Option<i64>,
    claim_until: Option<f64>,
    claimed_name: Option<String>,
    username: String,
    name: Option<String>,
    trust: String,
    hold: Option<Hold>,
    /// Banned from this program now.
    banned: bool,
    /// Who gave the first opinion that waits for a second look.
    first_by: Option<String>,
    /// The request for a fraud review of this round that no score has answered.
    ask: Option<Value>,
    /// The newest fraud score and note, the newest standing decision of this round, and the open ban proposal.
    score: Option<Value>,
    decided: Option<Value>,
    proposal: Option<Value>,
}

struct Hold {
    by: Option<i64>,
    name: Option<String>,
    at: f64,
    reason: String,
}

struct Appeal {
    text: String,
    at: f64,
}

fn ms(secs: f64) -> i64 {
    (secs * 1000.0).round() as i64
}

impl Sub {
    fn read(r: &tokio_postgres::Row) -> Sub {
        let touched: Option<f64> = r.get("touched");
        let submitted_at: f64 = r.get("submitted_at");
        Sub {
            id: r.get("id"),
            user_id: r.get("user_id"),
            program_id: r.get("program_id"),
            external_id: r.get("external_id"),
            slug: r.get("slug"),
            program_name: r.get("program_name"),
            second_look: r.get("second_look"),
            second_look_hours: r.get("second_look_hours"),
            second_look_one_in: r.get("second_look_one_in"),
            appeal_days: r.get("appeal_days"),
            checks_off: r.get("checks_off"),
            connected: r.get("connected"),
            status: r.get("status"),
            title: r.get("title"),
            description: r.get("description"),
            repo_url: r.get("repo_url"),
            repo_key: r.get("repo_key"),
            demo_url: r.get("demo_url"),
            projects: r.get("projects"),
            tz: r.get::<_, String>("tz").parse().unwrap_or(chrono_tz::UTC),
            from: r.get("from_day"),
            to: r.get("to_day"),
            start: r.get("start_ts"),
            end: r.get("end_ts"),
            claimed: r.get("claimed_secs"),
            counted: r.get("counted_secs"),
            agent: r.get("agent_secs"),
            input: r.get("input_secs"),
            stretches: serde_json::from_value(r.get("stretches")).unwrap_or_default(),
            checks: serde_json::from_value(r.get("checks")).unwrap_or_default(),
            clear: r.get("clear"),
            checked_at: r.get("checked_at"),
            github: r.get("github"),
            github_state: r.get("github_state"),
            round: r.get("round"),
            version: r.get("version"),
            approved: r.get("approved_secs"),
            submitted_at,
            updated_at: r.get("updated_at"),
            touched: touched.unwrap_or(submitted_at),
            appeal: r.get::<_, Option<String>>("appeal_body").map(|text| Appeal { text, at: r.get("appeal_at") }),
            claimed_by: r.get("claimed_by"),
            claim_until: r.get("claim_until"),
            claimed_name: r.get("claimed_name"),
            username: r.get("username"),
            name: r.get("display_name"),
            trust: r.get("trust"),
            hold: r.get::<_, Option<f64>>("held_at").map(|at| Hold {
                by: r.get("held_by"),
                name: r.get("held_name"),
                at,
                reason: r.get::<_, Option<String>>("held_reason").unwrap_or_default(),
            }),
            banned: r.get("banned"),
            first_by: r.get("first_by"),
            ask: r.get("ask"),
            score: r.get("score"),
            decided: r.get("decided"),
            proposal: r.get("proposal"),
        }
    }

    async fn load(c: &impl GenericClient, id: i64) -> Res<Option<Sub>> {
        Ok(c.query_opt(&format!("{} WHERE s.id = $1", select(true)), &[&id]).await?.as_ref().map(Sub::read))
    }

    /// Locks the owner's row and the submission's, always in that order, and then reads. The weaker lock on the owner
    /// lets other writes still refer to that account.
    async fn lock(tx: &Transaction<'_>, id: i64) -> Res<Option<Sub>> {
        tx.query_opt("SELECT 1 FROM users WHERE id = (SELECT user_id FROM submissions WHERE id = $1) FOR NO KEY UPDATE", &[&id])
            .await?;
        if tx.query_opt("SELECT 1 FROM submissions WHERE id = $1 FOR UPDATE", &[&id]).await?.is_none() {
            return Ok(None);
        }
        Sub::load(tx, id).await
    }

    /// Projects merged since sending, under the names they have now, or as sent where the project they were merged into
    /// is hidden. Only for reading: what is stored stays as sent.
    async fn merged(mut self, c: &impl deadpool_postgres::GenericClient) -> Res<(Sub, Names)> {
        let map = aliases::map(c, self.user_id).await?;
        let hidden: HashSet<String> = c
            .query("SELECT id FROM projects WHERE user_id = $1 AND hidden", &[&self.user_id])
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect();
        let name = |p: &str| {
            let now = aliases::canonical(&map, p);
            if hidden.contains(now) { p.to_string() } else { now.to_string() }
        };
        let mut names = Names { canonical: Vec::new(), recorded: Vec::new(), shown: HashMap::new() };
        let mut projects: Vec<String> = Vec::new();
        for p in &self.projects {
            let shown = name(p);
            let now = aliases::canonical(&map, p).to_string();
            if !names.canonical.contains(&now) {
                names.canonical.push(now.clone());
                names.shown.insert(now, shown.clone());
            }
            if !projects.contains(&shown) {
                projects.push(shown);
            }
        }
        let others = map.keys().chain(&names.canonical).filter(|id| {
            !hidden.contains(*id) && names.canonical.iter().any(|now| now == aliases::canonical(&map, id))
        });
        names.recorded = projects.iter().chain(others).cloned().collect();
        self.projects = projects;
        for s in &mut self.stretches {
            s.project = name(&s.project);
        }
        Ok((self, names))
    }

    /// The dates, up to the moment of sending: later work is not a change to what was sent.
    fn until_sent(&self) -> (f64, f64) {
        (self.start, self.end.min(self.submitted_at))
    }

    /// Still waiting for an answer, as `LIVE` has it.
    fn live(&self) -> bool {
        matches!(self.status.as_str(), "waiting" | "second_look" | "ban_proposed") || self.appeal.is_some()
    }

    /// The checks of this submission that its program has not switched off.
    fn shown_checks(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|c| !self.checks_off.contains(&c.id))
    }

    /// A first opinion and a proposed ban are not decisions: outside the team they read as waiting.
    fn outside_status(&self) -> &str {
        if matches!(self.status.as_str(), "second_look" | "ban_proposed") { "waiting" } else { &self.status }
    }

    /// An open ban proposal is for leads and the person who made it. A withdrawal does not close it.
    fn proposal_for(&self, viewer: &Viewer) -> bool {
        self.proposal.as_ref().is_some_and(|p| viewer.can.lead || p["by_id"] == viewer.id)
    }

    /// The open request, for those who may see scores and for who made it.
    fn ask_for(&self, viewer: &Viewer) -> Option<&Value> {
        self.ask.as_ref().filter(|a| viewer.can.fraud || a["by_id"] == viewer.id)
    }

    /// The `QueueRow` shape.
    fn row(&self, viewer: &Viewer) -> Value {
        let fraud = match (self.ask.is_some(), self.score.is_some() && viewer.can.fraud) {
            (true, _) => Some("asked"),
            (false, true) => Some("scored"),
            _ => None,
        };
        let score = self.score.as_ref().filter(|_| viewer.can.fraud);
        let ban = self.proposal.as_ref().filter(|_| self.proposal_for(viewer));
        let decided = self.decided.clone().map(|mut d| {
            let hidden = d["outcome"] == "ban" && !viewer.may_know_proposer(d["by_id"].as_i64());
            if let Some(d) = d.as_object_mut() {
                d.remove("by_id");
                if hidden {
                    d.insert("by".into(), Value::Null);
                }
            }
            d
        });
        let count = |level: &str| if self.connected { self.shown_checks().filter(|c| c.level == level).count() } else { 0 };
        json!({
            "id": self.id, "external_id": self.external_id, "title": self.title, "username": self.username, "name": self.name,
            "status": self.status, "claimed_secs": self.claimed, "counted_secs": self.counted, "approved_secs": self.approved,
            "submitted_ms": ms(self.submitted_at), "updated_ms": ms(self.touched), "round": self.round,
            "notices": count("notice"), "infos": count("info"), "claim": claim_view(self, viewer.id),
            "appeal": self.appeal.is_some(), "appealed_ms": self.appeal.as_ref().map(|a| ms(a.at)), "connected": self.connected, "held": self.hold.is_some(), "fraud": fraud,
            "banned": self.banned, "first_by": self.first_by, "decided": decided,
            "ban": ban.map(|p| json!({ "by": p["by"], "message": p["message"], "note": p["note"], "days": p["days"], "at_ms": p["at_ms"] })),
            "fraud_ask": self.ask_for(viewer).map(|a| json!({ "by": a["by"], "note": a["note"] })),
            "fraud_score": score.map(|s| &s["score"]), "fraud_note": score.map(|s| &s["note"]),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Cut {
    start_ms: i64,
    end_ms: i64,
    reason: String,
}

struct Decision {
    id: i64,
    kind: String,
    outcome: String,
    approved: Option<i64>,
    reasons: Vec<String>,
    cuts: Vec<Cut>,
    checks: Vec<Check>,
    message: String,
    note: String,
    decided_by: Option<i64>,
    decided_name: Option<String>,
    decided_at: f64,
    ban_days: Option<i32>,
    answers: Value,
}

impl Decision {
    /// The newest decision of this round in one of `states`.
    async fn latest(c: &impl GenericClient, id: i64, round: i32, states: &[&str]) -> Res<Option<Decision>> {
        let row = c
            .query_opt(
                "SELECT d.id, d.kind, d.outcome, d.approved_secs, d.reasons, d.cuts, d.checks, d.message, d.note, d.decided_by,
                        u.username, extract(epoch FROM d.decided_at)::float8, d.ban_days, d.answers
                 FROM submission_decisions d LEFT JOIN users u ON u.id = d.decided_by
                 WHERE d.submission_id = $1 AND d.round = $2 AND d.state = ANY($3) ORDER BY d.id DESC LIMIT 1",
                &[&id, &round, &states],
            )
            .await?;
        Ok(row.map(|r| Decision {
            id: r.get(0),
            kind: r.get(1),
            outcome: r.get(2),
            approved: r.get(3),
            reasons: r.get(4),
            cuts: serde_json::from_value(r.get(5)).unwrap_or_default(),
            checks: serde_json::from_value(r.get(6)).unwrap_or_default(),
            message: r.get(7),
            note: r.get(8),
            decided_by: r.get(9),
            decided_name: r.get(10),
            decided_at: r.get(11),
            ban_days: r.get(12),
            answers: r.get(13),
        }))
    }

    /// What the decision does to the submission: a confirmed ban is a submission not accepted.
    fn result(&self) -> &str {
        if self.outcome == "ban" { "rejected" } else { &self.outcome }
    }

    /// The `decision` shape, which carries no name and no note. `team` is for the program's members: each check with
    /// its evidence, and a ban called a ban. Without it a check is only what it says.
    fn view(&self, team: bool) -> Value {
        let mut view = json!({
            "at_ms": ms(self.decided_at),
            "outcome": if team { &self.outcome } else { self.result() },
            "approved_secs": self.approved,
            "reasons": self.reasons.iter().map(|r| json!({ "code": r, "text": reason_text(r) })).collect::<Vec<_>>(),
            "message": self.message,
            "cuts": self.cuts.iter()
                .map(|c| json!({ "start_ms": c.start_ms, "end_ms": c.end_ms, "reason": c.reason, "text": reason_text(&c.reason) }))
                .collect::<Vec<_>>(),
            "checks": self.checks.iter().map(|c| if team { c.shown() } else { c.cited() }).collect::<Vec<_>>(),
        });
        // Answers to the program's own questions are for its team.
        if team {
            view["answers"] = self.answers.clone();
        }
        view
    }
}

/// A member of one program asking about its submissions, read fresh from the database on every request.
struct Viewer {
    id: i64,
    session: Session,
    program: i64,
    slug: String,
    name: String,
    role: String,
    markers: Vec<String>,
    can: Can,
    unread: bool,
}

impl Viewer {
    async fn of(st: &St, session: Option<Session>, slug: &str) -> Res<Viewer> {
        let mut m = member(st, session, slug).await?;
        // A second look no lead or `final` reviewer is left for falls to the others, who then need the list to find it.
        if m.can.review && !m.can.fin {
            let left = st.pool.get().await?
                .query_one(
                    "SELECT EXISTS (SELECT 1 FROM submissions s WHERE s.program_id = $1 AND s.status = 'second_look' AND NOT EXISTS (
                        SELECT 1 FROM program_members m JOIN users u ON u.id = m.user_id
                        WHERE m.program_id = $1 AND m.user_id <> s.user_id AND u.trust <> 'banned' AND NOT 'no_review' = ANY (m.markers)
                          AND (m.role = 'lead' OR (m.role = 'reviewer' AND 'final' = ANY (m.markers)))))",
                    &[&m.program],
                )
                .await?;
            m.can.fin = left.get(0);
        }
        Ok(Viewer { id: m.id(), session: m.session, program: m.program, slug: m.slug, name: m.name, role: m.role,
            markers: m.markers, can: m.can, unread: m.unread })
    }

    /// Another program's submission is not there, and nobody reviews their own.
    fn sees(&self, sub: &Sub) -> bool {
        sub.program_id == self.program && sub.user_id != self.id
    }

    /// Who proposed a ban is for the leads and that person.
    fn may_know_proposer(&self, proposer: Option<i64>) -> bool {
        self.can.lead || proposer == Some(self.id)
    }

    fn claimed_by_another(&self, sub: &Sub) -> bool {
        sub.claimed_by.is_some_and(|by| by != self.id)
    }
}

fn claim_view(sub: &Sub, viewer: i64) -> Value {
    match (sub.claimed_by, sub.claim_until) {
        (Some(by), Some(until)) => json!({ "by": sub.claimed_name, "mine": by == viewer, "until_ms": ms(until) }),
        _ => Value::Null,
    }
}

/// Written when a reviewer opens a submission or a picture, at most once an hour for each reviewer and submission.
async fn viewed(tx: &Transaction<'_>, viewer: i64, sub: &Sub) -> Res<()> {
    let lock = format!("submission.view:{viewer}:{}", sub.id);
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))", &[&lock]).await?;
    tx.execute(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail)
         SELECT $1::bigint, 'submission.view', $2::bigint, $3::jsonb
         WHERE NOT EXISTS (SELECT 1 FROM audit_log WHERE action = 'submission.view' AND target_user_id = $2::bigint
                           AND actor_id = $1::bigint AND detail->>'submission' = $4 AND at > now() - interval '1 hour')",
        &[&viewer, &sub.user_id, &json!({ "submission": sub.id, "program": sub.slug }), &sub.id.to_string()],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_web_addresses_are_kept() {
        for ok in ["https://github.com/a/b", "http://example.com/demo?x=1#y", "https://xn--bcher-kva.example/"] {
            assert!(link(ok, "demo").is_ok(), "{ok}");
        }
        let long = format!("https://example.com/{}", "a".repeat(URL_MAX));
        for bad in ["", "ftp://example.com", "javascript:alert(1)", "data:text/html,x", "https://u:p@example.com", "https://u@example.com",
                    "https:example.com", "https://exa mple.com", "/relative", long.as_str()] {
            assert!(link(bad, "demo").is_err(), "{bad}");
        }
    }

    #[test]
    fn the_same_repository_has_one_key() {
        for url in ["https://github.com/Ada/Site", "https://github.com/ada/site.git", "http://www.github.com/ada/site/", "https://github.com/ada/site?tab=1"] {
            assert_eq!(repo_key(url), "github.com/ada/site", "{url}");
        }
    }

    #[test]
    fn copied_github_addresses_are_read() {
        for url in ["https://www.github.com/a/b.git", "https://github.com/a/b/", "https://github.com/a/b/tree/main/src",
                    "http://github.com/a/b?tab=1#readme"] {
            assert!(matches!(repo_link(url), RepoLink::Repo(r) if r.url() == "https://github.com/a/b"), "{url}");
        }
        for url in ["https://github.com/a", "https://github.com/a/b/issues", "https://github.com/a_b/c"] {
            assert!(matches!(repo_link(url), RepoLink::NotARepo), "{url}");
        }
        for url in ["https://gitlab.com/a/b", "https://github.com.example.test/a/b"] {
            assert!(matches!(repo_link(url), RepoLink::Elsewhere), "{url}");
        }
    }
}
