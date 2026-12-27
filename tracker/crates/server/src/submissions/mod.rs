//! Submissions and review, as `docs/review.md` has them. People decide; nothing here changes counted time or trust.
//! What a participant is sent never names a reviewer, shows a note or a held decision, or lists a check that a
//! decision did not cite.

mod checks;
mod decide;
mod participant;
pub mod program;
mod reviewer;
pub mod run;
mod time;

use std::collections::HashMap;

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

use crate::auth::Session;
use crate::util::{err, Res};
use crate::{aliases, github, St};

/// Approvals this long or longer are always looked at twice.
const SECOND_LOOK_SECS: i64 = 40 * 3600;
/// And one in this many of the other approvals.
const SECOND_LOOK_ONE_IN: u64 = 10;
const CLAIM_MINUTES: i32 = 30;
const APPEAL_DAYS: i32 = 30;
const TITLE_MAX: usize = 120;
const TEXT_MAX: usize = 4000;
const NOTE_MAX: usize = 2000;
const URL_MAX: usize = 500;

const FEWER: &[&str] = &["time_not_shown", "already_counted", "other_work", "other"];
const CHANGES: &[&str] = &["demo_missing", "repo_unreadable", "readme_missing", "unfinished", "wrong_dates", "other"];
const REJECTED: &[&str] = &["time_not_shown", "not_own_work", "already_counted", "outside_rules", "other"];

fn reason_text(code: &str) -> &'static str {
    match code {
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

pub fn routes() -> Router<St> {
    let body = || DefaultBodyLimit::max(128 * 1024);
    Router::new()
        .route("/api/app/submissions", get(participant::home).post(participant::create).layer(body()))
        .route("/api/app/submissions/preview", get(participant::preview))
        .route("/api/app/submissions/{id}", get(participant::one))
        .route("/api/app/submissions/{id}/resubmit", post(participant::resubmit).layer(body()))
        .route("/api/app/submissions/{id}/withdraw", post(participant::withdraw))
        .route("/api/app/submissions/{id}/appeal", post(participant::appeal).layer(body()))
        .route("/api/app/review/queue", get(reviewer::queue))
        .route("/api/app/review/next", post(reviewer::next))
        .route("/api/app/review/submissions/{id}", get(reviewer::workspace))
        .route("/api/app/review/submissions/{id}/claim", post(reviewer::claim))
        .route("/api/app/review/submissions/{id}/release", post(reviewer::release))
        .route("/api/app/review/submissions/{id}/decision", post(decide::decision).layer(body()))
        .route("/api/app/review/submissions/{id}/second", post(decide::second).layer(body()))
        .route("/api/app/review/submissions/{id}/notes", post(reviewer::note).layer(body()))
        .route("/api/app/review/submissions/{id}/recheck", post(reviewer::recheck))
        .route("/api/app/review/submissions/{id}/reopen", post(decide::reopen).layer(body()))
        .route("/api/app/review/submissions/{id}/pictures/{request}/{at_ms}", get(reviewer::picture))
        .route("/api/app/review/submissions/{id}/proof/{request}", post(reviewer::answer_proof).layer(body()))
        .route("/api/app/review/programs", get(program::settings))
        .route("/api/app/review/programs/{slug}", post(program::save).layer(body()))
        .route("/api/app/review/programs/{slug}/reviewers", post(program::reviewers))
}

/// Whether the site shows Submissions, and Review.
pub async fn menu(st: &St, user_id: i64) -> Res<(bool, bool)> {
    let c = st.pool.get().await?;
    let r = c
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM programs WHERE open) OR EXISTS (SELECT 1 FROM submissions WHERE user_id = $1),
                    EXISTS (SELECT 1 FROM users u WHERE u.id = $1 AND u.trust <> 'banned' AND (u.role IN ('reviewer', 'admin')
                            OR EXISTS (SELECT 1 FROM program_reviewers p WHERE p.user_id = u.id)))",
            &[&user_id],
        )
        .await?;
    Ok((r.get(0), r.get(1)))
}

fn signed(session: Option<Session>) -> Res<Session> {
    crate::api::app::signed(session)
}

fn not_found() -> crate::util::AppError {
    err(StatusCode::NOT_FOUND, "Not found.")
}

fn refuse(message: &str) -> crate::util::AppError {
    err(StatusCode::BAD_REQUEST, message)
}

fn conflict(message: &str) -> crate::util::AppError {
    err(StatusCode::CONFLICT, message)
}

/// Answers as JSON with `no-store`, errors included, instead of the HTML page the web layer draws for them.
fn reply(result: Res<Value>) -> Response {
    crate::api::app::reply(result)
}

/// The body of a write, after its session token has been checked.
fn body<T: serde::de::DeserializeOwned>(session: &Session, body: Result<Json<Value>, JsonRejection>) -> Res<T> {
    let Ok(Json(value)) = body else { return Err(refuse("The request must be JSON.")) };
    session.check_csrf(value.get("csrf").and_then(Value::as_str).unwrap_or(""))?;
    serde_json::from_value(value).map_err(|_| refuse("Something in the form is missing or has the wrong type."))
}

/// Text with its line breaks kept and other control characters dropped.
fn text(value: &str, max: usize, what: &str) -> Res<String> {
    let value: String = value.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    let value = value.trim();
    if value.chars().count() > max {
        return Err(refuse(&format!("The {what} can be at most {max} characters.")));
    }
    Ok(value.to_string())
}

fn needed(value: &str, max: usize, what: &str) -> Res<String> {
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

struct Event<'a> {
    by: &'a str,
    text: String,
    /// What the participant reads; `None` keeps the event to reviewers.
    mine: Option<String>,
    detail: Option<String>,
}

async fn record(tx: &Transaction<'_>, id: i64, actor: Option<i64>, event: Event<'_>) -> Res<()> {
    tx.execute(
        "INSERT INTO submission_events (submission_id, actor_id, by_role, text, mine, detail) VALUES ($1, $2, $3, $4, $5, $6)",
        &[&id, &actor, &event.by, &event.text, &event.mine, &event.detail],
    )
    .await?;
    Ok(())
}

/// Submissions with what is read alongside. Lists pass `whole: false`, which leaves out the two large columns.
fn select(whole: bool) -> String {
    let (stretches, github) = if whole { ("s.stretches", "s.github") } else { ("'[]'::jsonb AS stretches", "'{}'::jsonb AS github") };
    format!(
        "
    SELECT s.id, s.user_id, s.program_id, p.slug, p.name AS program_name, p.second_look, s.status, s.title, s.description,
           s.repo_url, s.repo_key, s.demo_url, s.projects, s.tz, s.from_day, s.to_day, s.start_ts, s.end_ts, s.claimed_secs,
           s.counted_secs, s.agent_secs, s.input_secs, {stretches}, s.checks, s.clear,
           extract(epoch FROM s.checked_at)::float8 AS checked_at, {github}, s.github_state, s.round, s.version, s.approved_secs,
           extract(epoch FROM s.submitted_at)::float8 AS submitted_at,
           (SELECT extract(epoch FROM max(e.at))::float8 FROM submission_events e WHERE e.submission_id = s.id AND e.mine IS NOT NULL) AS updated_mine,
           (SELECT extract(epoch FROM max(e.at))::float8 FROM submission_events e WHERE e.submission_id = s.id) AS updated,
           a.body AS appeal_body, extract(epoch FROM a.at)::float8 AS appeal_at, a.decision_id AS appeal_of,
           CASE WHEN s.claim_until > now() THEN s.claimed_by END AS claimed_by,
           extract(epoch FROM s.claim_until)::float8 AS claim_until,
           (SELECT username FROM users WHERE id = s.claimed_by) AS claimed_name,
           u.username, u.display_name, u.trust
    FROM submissions s JOIN programs p ON p.id = s.program_id JOIN users u ON u.id = s.user_id
    LEFT JOIN submission_appeals a ON a.submission_id = s.id AND a.answered_at IS NULL"
    )
}

/// Held by a submission: what it holds cannot be claimed again. `s` is the submission.
const HOLDS: &str = "(s.status IN ('waiting', 'second_look', 'approved')
    OR EXISTS (SELECT 1 FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL))";

/// Still waiting for an answer, so its checks may still change. A decided submission keeps those it was decided on.
const LIVE: &str = "(s.status IN ('waiting', 'second_look')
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
    slug: String,
    program_name: String,
    second_look: bool,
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
    updated_mine: f64,
    updated: f64,
    appeal: Option<Appeal>,
    claimed_by: Option<i64>,
    claim_until: Option<f64>,
    claimed_name: Option<String>,
    username: String,
    name: Option<String>,
    trust: String,
}

struct Appeal {
    text: String,
    at: f64,
    of: i64,
}

fn ms(secs: f64) -> i64 {
    (secs * 1000.0).round() as i64
}

impl Sub {
    fn read(r: &tokio_postgres::Row) -> Sub {
        let updated_mine: Option<f64> = r.get("updated_mine");
        let updated: Option<f64> = r.get("updated");
        let submitted_at: f64 = r.get("submitted_at");
        Sub {
            id: r.get("id"),
            user_id: r.get("user_id"),
            program_id: r.get("program_id"),
            slug: r.get("slug"),
            program_name: r.get("program_name"),
            second_look: r.get("second_look"),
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
            updated_mine: updated_mine.unwrap_or(submitted_at),
            updated: updated.unwrap_or(submitted_at),
            appeal: r.get::<_, Option<String>>("appeal_body").map(|text| Appeal { text, at: r.get("appeal_at"), of: r.get("appeal_of") }),
            claimed_by: r.get("claimed_by"),
            claim_until: r.get("claim_until"),
            claimed_name: r.get("claimed_name"),
            username: r.get("username"),
            name: r.get("display_name"),
            trust: r.get("trust"),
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

    /// Projects merged since sending, under the ids they have now. Only for reading: what is stored stays as sent.
    fn merged(mut self, aliases: &HashMap<String, String>) -> Sub {
        let mut projects: Vec<String> = Vec::new();
        for p in &self.projects {
            let p = aliases::canonical(aliases, p);
            if !projects.iter().any(|seen| seen == p) {
                projects.push(p.to_string());
            }
        }
        self.projects = projects;
        for s in &mut self.stretches {
            s.project = aliases::canonical(aliases, &s.project).to_string();
        }
        self
    }

    /// The dates, up to the moment of sending: later work is not a change to what was sent.
    fn until_sent(&self) -> (f64, f64) {
        (self.start, self.end.min(self.submitted_at))
    }

    /// Still waiting for an answer, as `LIVE` has it.
    fn live(&self) -> bool {
        matches!(self.status.as_str(), "waiting" | "second_look") || self.appeal.is_some()
    }

    /// The row as its owner or, with `reviewer`, a reviewer sees it. A first opinion is not a decision, so the owner
    /// reads a held one as waiting.
    fn row(&self, reviewer: bool) -> Value {
        let status = if !reviewer && self.status == "second_look" { "waiting" } else { &self.status };
        json!({
            "id": self.id,
            "program": { "slug": self.slug, "name": self.program_name },
            "title": self.title,
            "status": status,
            "claimed_secs": self.claimed,
            "approved_secs": self.approved,
            "submitted_ms": ms(self.submitted_at),
            "updated_ms": ms(if reviewer { self.updated } else { self.updated_mine }),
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
}

impl Decision {
    /// The newest decision of this round in one of `states`.
    async fn latest(c: &impl GenericClient, id: i64, round: i32, states: &[&str]) -> Res<Option<Decision>> {
        let row = c
            .query_opt(
                "SELECT d.id, d.kind, d.outcome, d.approved_secs, d.reasons, d.cuts, d.checks, d.message, d.note, d.decided_by,
                        u.username, extract(epoch FROM d.decided_at)::float8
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
        }))
    }

    /// The `decision` shape, which carries no name and no note. `programs` limits a program reviewer to their own.
    fn view(&self, programs: Option<&[i64]>) -> Value {
        json!({
            "at_ms": ms(self.decided_at),
            "outcome": self.outcome,
            "approved_secs": self.approved,
            "reasons": self.reasons.iter().map(|r| json!({ "code": r, "text": reason_text(r) })).collect::<Vec<_>>(),
            "message": self.message,
            "cuts": self.cuts.iter()
                .map(|c| json!({ "start_ms": c.start_ms, "end_ms": c.end_ms, "reason": c.reason, "text": reason_text(&c.reason) }))
                .collect::<Vec<_>>(),
            "checks": self.checks.iter().filter_map(|c| c.limited(programs)).map(|c| c.shown(None)).collect::<Vec<_>>(),
        })
    }
}

/// Who is asking on a reviewer's page, read fresh from the database on every request.
struct Viewer {
    id: i64,
    session: Session,
    staff: bool,
    admin: bool,
    programs: Vec<i64>,
}

impl Viewer {
    async fn of(st: &St, session: Option<Session>) -> Res<Viewer> {
        let session = signed(session)?;
        let id = session.user.id;
        let c = st.pool.get().await?;
        let r = c.query_opt("SELECT role, trust FROM users WHERE id = $1", &[&id]).await?.ok_or_else(not_found)?;
        let (role, trust): (String, String) = (r.get(0), r.get(1));
        let programs: Vec<i64> =
            c.query("SELECT program_id FROM program_reviewers WHERE user_id = $1", &[&id]).await?.iter().map(|r| r.get(0)).collect();
        let admin = role == "admin";
        let staff = admin || role == "reviewer";
        if trust == "banned" || (!staff && programs.is_empty()) {
            return Err(not_found());
        }
        Ok(Viewer { id, session, staff, admin, programs })
    }

    /// Nobody reviews their own, so it reads as not there.
    fn may(&self, sub: &Sub) -> bool {
        sub.user_id != self.id && (self.staff || self.programs.contains(&sub.program_id))
    }

    /// The programs other submissions may be shown from; `None` for all of them.
    fn limit(&self) -> Option<&[i64]> {
        (!self.staff).then_some(&self.programs)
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
        &[&viewer, &sub.user_id, &json!({ "submission": sub.id }), &sub.id.to_string()],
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
