//! The participant's side: what can be submitted, sending it, and reading what came of it. Nothing returned here
//! names a reviewer or shows what reviewers keep to themselves.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::Json;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_postgres::Transaction;

use super::{
    body, conflict, decide, link, ms, needed, not_found, record, refuse, repo_key, reply, run, select, signed, time, Decision, Event, Sub, APPEAL_DAYS,
    NOTE_MAX, TEXT_MAX, TITLE_MAX,
};
use crate::aliases::{self, canon_projects};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::local_day;
use crate::util::{clean, human, now, short, Res};
use crate::{audit, St};

const DAYS_MAX: i64 = 92;
const PROJECTS_MAX: usize = 20;
const OPEN_MAX: i64 = 20;
const CLAIM_MIN: i64 = 60;
const LISTED: i64 = 100;

#[derive(Deserialize)]
struct Form {
    #[serde(default)]
    program: String,
    title: String,
    description: String,
    repo_url: String,
    demo_url: String,
    projects: Vec<String>,
    from: String,
    to: String,
    claimed_secs: i64,
    #[serde(default)]
    agree: bool,
}

async fn home_body(st: &St, session: Option<Session>) -> Res<Value> {
    let user = signed(session)?.user;
    let c = st.pool.get().await?;
    let programs: Vec<Value> = c
        .query("SELECT slug, name, about FROM programs WHERE open ORDER BY name, slug", &[])
        .await?
        .iter()
        .map(|r| json!({ "slug": r.get::<_, &str>(0), "name": r.get::<_, &str>(1), "about": r.get::<_, &str>(2) }))
        .collect();
    let projects: Vec<Value> = c
        .query(concat!("SELECT id, last_seen, repo_url FROM ", canon_projects!(), " p ORDER BY last_seen DESC, id LIMIT 200"), &[&user.id])
        .await?
        .iter()
        .map(|r| json!({ "id": r.get::<_, &str>(0), "last_ms": ms(r.get(1)), "repo_url": r.get::<_, Option<&str>>(2) }))
        .collect();
    let submissions: Vec<Value> = c
        .query(&format!("{} WHERE s.user_id = $1 ORDER BY s.id DESC LIMIT $2", select(false)), &[&user.id, &LISTED])
        .await?
        .iter()
        .map(|r| Sub::read(r).row(false))
        .collect();
    let enabled = !programs.is_empty() || !submissions.is_empty();
    Ok(json!({ "enabled": enabled, "programs": programs, "projects": projects, "submissions": submissions }))
}

pub async fn home(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(home_body(&st, s).await)
}

struct Chosen {
    projects: Vec<String>,
    from: NaiveDate,
    to: NaiveDate,
}

/// The projects and days, checked against what the person has.
async fn chosen(tx: &deadpool_postgres::Transaction<'_>, user_id: i64, tz: chrono_tz::Tz, projects: &[String], from: &str, to: &str) -> Res<Chosen> {
    if projects.is_empty() || projects.len() > PROJECTS_MAX {
        return Err(refuse("Choose 1 to 20 projects."));
    }
    let projects: Vec<String> = projects.iter().map(|p| clean(p, 200)).collect();
    let projects = aliases::canonical_list(tx, user_id, &projects).await?;
    let known: i64 = tx
        .query_one(concat!("SELECT count(*) FROM ", canon_projects!(), " p WHERE id = ANY($2)"), &[&user_id, &projects])
        .await?
        .get(0);
    if known != projects.len() as i64 {
        return Err(refuse("Choose projects from your own list."));
    }
    let date = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| refuse("Give both dates like 2026-12-01."));
    let (from, to) = (date(from)?, date(to)?);
    if from > to {
        return Err(refuse("The first date is after the last one."));
    }
    if (to - from).num_days() >= DAYS_MAX {
        return Err(refuse("Choose 92 days or fewer."));
    }
    if from > local_day(tz, now()) {
        return Err(refuse("The dates are in the future."));
    }
    Ok(Chosen { projects, from, to })
}

async fn preview_body(st: &St, session: Option<Session>, query: Vec<(String, String)>) -> Res<Value> {
    let user = signed(session)?.user;
    let all = |key: &str| query.iter().filter(|q| q.0 == key).map(|q| q.1.clone()).collect::<Vec<_>>();
    let one = |key: &str| all(key).pop().unwrap_or_default();
    let except = one("id").parse().unwrap_or(0);
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let mut tz = user.tz();
    if except != 0 {
        let r = tx.query_opt("SELECT tz FROM submissions WHERE id = $1 AND user_id = $2", &[&except, &user.id]).await?.ok_or_else(not_found)?;
        tz = r.get::<_, String>(0).parse().unwrap_or(tz);
    }
    let chosen = chosen(&tx, user.id, tz, &all("projects"), &one("from"), &one("to")).await?;
    let gross = time::counted(&*tx, user.id, &chosen.projects, time::range(tz, chosen.from, chosen.to)).await?;
    let left = time::without(&gross, &time::taken(&*tx, user.id, except).await?);
    let (counted, available) = (time::secs(&gross), time::secs(&left));
    let days: Vec<Value> =
        time::by_day(tz, &left).into_iter().map(|(day, (secs, _))| json!({ "day": day.to_string(), "secs": secs.floor() as i64 })).collect();
    Ok(json!({ "counted_secs": counted, "used_secs": counted - available, "available_secs": available, "days": days }))
}

pub async fn preview(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<Vec<(String, String)>>) -> Response {
    reply(preview_body(&st, s, q).await)
}

/// Creates a submission, or with `again` sends one back in after changes were asked for.
async fn send(st: &St, user_id: i64, again: Option<i64>, f: Form) -> Res<i64> {
    let title = needed(&clean(&f.title, TITLE_MAX + 1), TITLE_MAX, "title")?;
    let description = needed(&f.description, TEXT_MAX, "description")?;
    let repo_url = link(&f.repo_url, "repository link")?;
    let demo_url = link(&f.demo_url, "demo link")?;
    if again.is_none() && !f.agree {
        return Err(refuse("Agree to what reviewers will see before sending."));
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Holding the user's row means two submissions sent at once cannot take the same stretch.
    let user = tx.query_opt("SELECT timezone, trust FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&user_id]).await?.ok_or_else(not_found)?;
    if user.get::<_, &str>(1) == "banned" {
        return Err(not_found());
    }
    let tz: chrono_tz::Tz = user.get::<_, &str>(0).parse().unwrap_or(chrono_tz::UTC);

    let (program_id, slug) = match again {
        Some(id) => {
            let sub = Sub::lock(&tx, id).await?.filter(|s| s.user_id == user_id).ok_or_else(not_found)?;
            if sub.status != "changes" {
                return Err(conflict("This can be sent again only after changes were asked for."));
            }
            (sub.program_id, sub.slug)
        }
        None => {
            let program = tx
                .query_opt("SELECT id, slug FROM programs WHERE slug = $1 AND open FOR SHARE", &[&f.program])
                .await?
                .ok_or_else(|| refuse("This program is not open for submissions."))?;
            let open: i64 = tx
                .query_one(
                    "SELECT count(*) FROM submissions s WHERE s.user_id = $1 AND (s.status IN ('waiting', 'second_look', 'changes')
                     OR EXISTS (SELECT 1 FROM submission_appeals a WHERE a.submission_id = s.id AND a.answered_at IS NULL))",
                    &[&user_id],
                )
                .await?
                .get(0);
            if open >= OPEN_MAX {
                return Err(conflict("You already have 20 open submissions."));
            }
            (program.get(0), program.get::<_, String>(1))
        }
    };

    let chosen = chosen(&tx, user_id, tz, &f.projects, &f.from, &f.to).await?;
    let (start, end) = time::range(tz, chosen.from, chosen.to);
    let counted = time::counted(&*tx, user_id, &chosen.projects, (start, end)).await?;
    let stretches = time::without(&counted, &time::taken(&*tx, user_id, again.unwrap_or(0)).await?);
    let available = time::secs(&stretches);
    if f.claimed_secs < CLAIM_MIN {
        return Err(refuse("Claim at least one minute."));
    }
    if f.claimed_secs > available {
        return Err(refuse(&format!("Only {} of counted time is free to claim in these dates.", human(available as f64))));
    }
    let agent = time::agent_secs(&*tx, user_id, &chosen.projects, (start, end)).await?;
    let stored = serde_json::to_value(&stretches)?;
    let key = repo_key(&repo_url);
    let github = if st.config.github_token.is_some() { "waiting" } else { "off" };
    let values: [&(dyn tokio_postgres::types::ToSql + Sync); 16] = [
        &title, &description, &repo_url, &key, &demo_url, &chosen.projects, &tz.name(), &chosen.from, &chosen.to, &start, &end,
        &f.claimed_secs, &available, &agent, &stored, &github,
    ];
    let id = match again {
        None => {
            let mut params = values.to_vec();
            params.extend([&user_id as &(dyn tokio_postgres::types::ToSql + Sync), &program_id]);
            tx.query_one(
                "INSERT INTO submissions (title, description, repo_url, repo_key, demo_url, projects, tz, from_day, to_day,
                     start_ts, end_ts, claimed_secs, counted_secs, agent_secs, stretches, github_state, user_id, program_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18) RETURNING id",
                &params,
            )
            .await?
            .get::<_, i64>(0)
        }
        Some(id) => {
            let mut params = values.to_vec();
            params.push(&id);
            tx.execute(
                "UPDATE submissions SET title = $1, description = $2, repo_url = $3, repo_key = $4, demo_url = $5, projects = $6,
                     tz = $7, from_day = $8, to_day = $9, start_ts = $10, end_ts = $11, claimed_secs = $12, counted_secs = $13,
                     agent_secs = $14, stretches = $15, github_state = $16, status = 'waiting', round = round + 1,
                     version = version + 1, input_secs = 0, checks = '[]', clear = '[]', checked_at = NULL, github = '{}',
                     github_tries = 0, github_next = now(), approved_secs = NULL, claimed_by = NULL, claim_until = NULL,
                     submitted_at = now()
                 WHERE id = $17",
                &params,
            )
            .await?;
            id
        }
    };
    let what = if again.is_some() { "Sent again" } else { "Sent" };
    let line = format!("{what} with {} claimed", short(f.claimed_secs as f64));
    record(&tx, id, Some(user_id), Event { by: "participant", text: line.clone(), mine: Some(line), detail: None }).await?;
    audit::log(&tx, Some(user_id), "submission.send", Some(user_id), json!({ "submission": id, "program": slug })).await?;
    tx.commit().await?;
    drop(c);
    // The submission is in; checks that fail here are run again by the background tick.
    if let Err(e) = run::run(st, id).await {
        tracing::warn!(id, error = %e.body, "submission checks failed");
    }
    Ok(id)
}

async fn create_body(st: &St, session: Option<Session>, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let s = signed(session)?;
    let form: Form = body(&s, form)?;
    Ok(json!({ "id": send(st, s.user.id, None, form).await? }))
}

pub async fn create(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, form: Result<Json<Value>, JsonRejection>) -> Response {
    reply(create_body(&st, s, form).await)
}

async fn resubmit_body(st: &St, session: Option<Session>, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let s = signed(session)?;
    let form: Form = body(&s, form)?;
    Ok(json!({ "id": send(st, s.user.id, Some(id), form).await? }))
}

pub async fn resubmit(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(resubmit_body(&st, s, id, form).await)
}

#[derive(Deserialize)]
struct Nothing {}

async fn own(tx: &Transaction<'_>, id: i64, user_id: i64) -> Res<Sub> {
    Sub::lock(tx, id).await?.filter(|s| s.user_id == user_id).ok_or_else(not_found)
}

async fn withdraw_body(st: &St, session: Option<Session>, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let s = signed(session)?;
    let _: Nothing = body(&s, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = own(&tx, id, s.user.id).await?;
    if !matches!(sub.status.as_str(), "waiting" | "second_look" | "changes") {
        return Err(conflict("A decided submission cannot be withdrawn."));
    }
    tx.execute(
        "UPDATE submissions SET status = 'withdrawn', version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
        &[&id],
    )
    .await?;
    tx.execute("UPDATE submission_decisions SET state = 'dropped' WHERE submission_id = $1 AND state = 'held'", &[&id]).await?;
    record(&tx, id, Some(s.user.id), Event { by: "participant", text: "Withdrawn".into(), mine: Some("Withdrawn".into()), detail: None }).await?;
    audit::log(&tx, Some(s.user.id), "submission.withdraw", Some(s.user.id), json!({ "submission": id })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn withdraw(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(withdraw_body(&st, s, id, form).await)
}

/// The decision that can still be appealed, with the time until which it can.
async fn appealable(c: &impl tokio_postgres::GenericClient, sub: &Sub, decision: Option<&Decision>) -> Res<Option<f64>> {
    let Some(d) = decision.filter(|d| d.kind == "decision" && sub.appeal.is_none()) else { return Ok(None) };
    let worse = d.outcome == "rejected" || (d.outcome == "approved" && d.approved.is_some_and(|a| a < sub.claimed));
    let until = d.decided_at + f64::from(APPEAL_DAYS) * 86_400.0;
    if !worse || sub.status != d.outcome || now() > until {
        return Ok(None);
    }
    let used = c.query_opt("SELECT 1 FROM submission_appeals WHERE decision_id = $1", &[&d.id]).await?.is_some();
    Ok((!used).then_some(until))
}

#[derive(Deserialize)]
struct AppealForm {
    text: String,
}

async fn appeal_body(st: &St, session: Option<Session>, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let s = signed(session)?;
    let f: AppealForm = body(&s, form)?;
    let words = needed(&f.text, NOTE_MAX, "reason for the appeal")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locks the owner's row as sending does: an appeal holds the time again.
    let sub = own(&tx, id, s.user.id).await?;
    let decision = Decision::latest(&*tx, id, sub.round, &["final"]).await?;
    appealable(&*tx, &sub, decision.as_ref()).await?.ok_or_else(|| conflict("This decision cannot be appealed."))?;
    let Some(decision) = decision else { return Err(conflict("This decision cannot be appealed.")) };
    // Time that another submission took while this one did not hold it stays with that one.
    let stretches = time::without(&decide::based_on(&tx, decision.id).await?, &time::taken(&*tx, s.user.id, id).await?);
    tx.execute(
        "INSERT INTO submission_appeals (submission_id, decision_id, body) VALUES ($1, $2, $3)",
        &[&id, &decision.id, &words],
    )
    .await?;
    tx.execute(
        "UPDATE submissions SET stretches = $2, counted_secs = $3, version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
        &[&id, &serde_json::to_value(&stretches)?, &time::secs(&stretches)],
    )
    .await?;
    let line = "Appeal sent";
    record(&tx, id, Some(s.user.id), Event { by: "participant", text: line.into(), mine: Some(line.into()), detail: Some(words.clone()) }).await?;
    audit::log(&tx, Some(s.user.id), "submission.appeal", Some(s.user.id), json!({ "submission": id })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn appeal(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(appeal_body(&st, s, id, form).await)
}

/// The `Mine` shape.
async fn one_body(st: &St, session: Option<Session>, id: i64) -> Res<Value> {
    let user = signed(session)?.user;
    let c = st.pool.get().await?;
    let sub = Sub::load(&**c, id).await?.filter(|s| s.user_id == user.id).ok_or_else(not_found)?;
    let sub = sub.merged(&aliases::map(&c, user.id).await?);
    let decision = Decision::latest(&**c, id, sub.round, &["final"]).await?;
    let appeal = c
        .query_opt(
            "SELECT extract(epoch FROM a.at)::float8, a.body, extract(epoch FROM a.answered_at)::float8
             FROM submission_appeals a JOIN submission_decisions d ON d.id = a.decision_id
             WHERE a.submission_id = $1 AND d.round = $2 ORDER BY a.id DESC LIMIT 1",
            &[&id, &sub.round],
        )
        .await?
        .map(|r| json!({ "at_ms": ms(r.get(0)), "text": r.get::<_, &str>(1), "answered_ms": r.get::<_, Option<f64>>(2).map(ms) }));
    let until = appealable(&**c, &sub, decision.as_ref()).await?;
    let timeline: Vec<Value> = c
        .query(
            "SELECT extract(epoch FROM at)::float8, by_role, mine FROM submission_events WHERE submission_id = $1 AND mine IS NOT NULL ORDER BY id",
            &[&id],
        )
        .await?
        .iter()
        .map(|r| {
            let by: &str = r.get(1);
            json!({ "at_ms": ms(r.get(0)), "by": if by == "participant" { "you" } else { by }, "text": r.get::<_, &str>(2) })
        })
        .collect();
    let mut out = sub.row(false);
    let Value::Object(more) = json!({
        "description": sub.description, "repo_url": sub.repo_url, "demo_url": sub.demo_url, "projects": sub.projects,
        "from": sub.from.to_string(), "to": sub.to.to_string(), "counted_secs": sub.counted, "round": sub.round,
        "decision": decision.as_ref().map(|d| d.view(None)),
        "appeal": appeal,
        "can": {
            "edit": sub.status == "changes",
            "withdraw": matches!(sub.status.as_str(), "waiting" | "second_look" | "changes"),
            "appeal": until.is_some(),
        },
        "appeal_until_ms": until.map(ms),
        "timeline": timeline,
    }) else {
        return Ok(out);
    };
    if let Value::Object(row) = &mut out {
        row.extend(more);
    }
    Ok(out)
}

pub async fn one(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<i64>) -> Response {
    reply(one_body(&st, s, id).await)
}
