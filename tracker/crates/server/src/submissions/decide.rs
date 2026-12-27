//! Decisions, second looks and reopening. Each is one transaction holding the submission's row, checks the version the
//! reviewer was looking at, and leaves an event and an audit line behind.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use parallax_core::union;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_postgres::{GenericClient, Transaction};

use super::{
    body, conflict, needed, not_found, outcome_text, record, refuse, reply, time, Cut, Decision, Event, Stretch, Sub, Viewer, CHANGES,
    FEWER, NOTE_MAX, REJECTED, SECOND_LOOK_ONE_IN, SECOND_LOOK_SECS, TEXT_MAX,
};
use crate::auth::{MaybeSignedIn, Session};
use crate::util::{err, human, random_bytes, short, AppError, Res};
use crate::{audit, St};

const CUTS_MAX: usize = 200;

/// The stretches a decision was made on.
pub(super) async fn based_on(tx: &Transaction<'_>, decision: i64) -> Res<Vec<Stretch>> {
    let row = tx.query_one("SELECT based_on->'stretches' FROM submission_decisions WHERE id = $1", &[&decision]).await?;
    Ok(serde_json::from_value(row.get(0))?)
}

/// The submission, locked, as long as this viewer may see it and nobody else is working on the version they read.
pub(super) async fn hold(tx: &Transaction<'_>, viewer: &Viewer, id: i64, version: Option<i32>) -> Res<Sub> {
    let sub = Sub::lock(tx, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    if version.is_some_and(|v| v != sub.version) {
        return Err(conflict("This submission changed since you opened it. Reload it and look again."));
    }
    if viewer.claimed_by_another(&sub) {
        return Err(taken(&sub));
    }
    Ok(sub)
}

pub(super) fn taken(sub: &Sub) -> AppError {
    AppError {
        status: StatusCode::CONFLICT,
        body: json!({ "error": "Someone else is looking at this.", "by": sub.claimed_name }),
        retry_after: None,
    }
}

/// Whether this viewer decided or confirmed anything in the current round, sent back and reopened decisions included.
pub(super) async fn had_part(c: &impl GenericClient, sub: &Sub, viewer: i64) -> Res<bool> {
    let r = c
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM submission_decisions WHERE submission_id = $1 AND round = $2 AND (decided_by = $3 OR confirmed_by = $3))",
            &[&sub.id, &sub.round, &viewer],
        )
        .await?;
    Ok(r.get(0))
}

fn took_part() -> AppError {
    err(StatusCode::FORBIDDEN, "Someone who took no part in the decision has to do this.")
}

fn roll(st: &St) -> u64 {
    // Without random numbers the approval is looked at twice, the careful way round.
    st.second_roll.get().map_or_else(|| random_bytes::<8>().map_or(0, u64::from_le_bytes), |roll| roll())
}

#[derive(Deserialize)]
struct Form {
    outcome: String,
    approved_secs: Option<i64>,
    #[serde(default)]
    cuts: Vec<Cut>,
    #[serde(default)]
    reasons: Vec<String>,
    #[serde(default)]
    checks: Vec<String>,
    #[serde(default)]
    message: String,
    #[serde(default)]
    note: String,
    version: i32,
}

struct Judged {
    approved: Option<i64>,
    reasons: Vec<String>,
    cuts: Vec<Cut>,
    message: String,
    note: String,
}

fn judge(sub: &Sub, f: &Form) -> Res<Judged> {
    let approved = match f.outcome.as_str() {
        "approved" => true,
        "changes" | "rejected" => false,
        _ => return Err(refuse("Choose approved, changes or rejected.")),
    };
    let cuts = if approved { f.cuts.clone() } else { Vec::new() };
    if cuts.len() > CUTS_MAX {
        return Err(refuse("Leave out at most 200 stretches."));
    }
    let (start, end) = (super::ms(sub.start), super::ms(sub.end));
    for cut in &cuts {
        if cut.start_ms < start || cut.end_ms > end || cut.start_ms >= cut.end_ms {
            return Err(refuse("A stretch to leave out must be inside the submission's dates."));
        }
        if !FEWER.contains(&cut.reason.as_str()) {
            return Err(refuse("Give every stretch left out a reason from the list."));
        }
    }
    let secs = if approved {
        let left_out = union(cuts.iter().map(|c| (c.start_ms as f64 / 1000.0, c.end_ms as f64 / 1000.0)).collect());
        let most = sub.claimed.min(time::secs(&time::without(&sub.stretches, &left_out)));
        let secs = f.approved_secs.unwrap_or(most);
        if secs < 1 || secs > most {
            return Err(refuse(&format!(
                "Approved time must be more than zero and at most {}, the claim and what is counted outside the stretches left out.",
                human(most.max(0) as f64)
            )));
        }
        Some(secs)
    } else {
        None
    };
    let full = secs.is_some_and(|s| s >= sub.claimed);
    let allowed: &[&str] = match f.outcome.as_str() {
        "changes" => CHANGES,
        "rejected" => REJECTED,
        _ if full => &[],
        _ => FEWER,
    };
    let mut reasons: Vec<String> = Vec::new();
    for reason in &f.reasons {
        if !allowed.contains(&reason.as_str()) {
            return Err(refuse("A reason does not fit this decision."));
        }
        if !reasons.contains(reason) {
            reasons.push(reason.clone());
        }
    }
    if !allowed.is_empty() && reasons.is_empty() {
        return Err(refuse("Choose at least one reason."));
    }
    let message = super::text(&f.message, TEXT_MAX, "message")?;
    let other = reasons.iter().chain(cuts.iter().map(|c| &c.reason)).any(|r| r == "other");
    if message.is_empty() && (!full || other) {
        return Err(refuse("Write a message to the participant."));
    }
    Ok(Judged { approved: secs, reasons, cuts, message, note: super::text(&f.note, NOTE_MAX, "note")? })
}

fn banned() -> AppError {
    conflict("This person's account is banned, so this cannot be approved.")
}

/// What a final decision changes and what the participant then reads. An approval lets go of the stretches it left
/// out as other work, so they can be sent again; the decision keeps its own copy of everything.
async fn settle(tx: &Transaction<'_>, sub: &Sub, outcome: &str, approved: Option<i64>, cuts: &[Cut]) -> Res<String> {
    let other = cuts.iter().filter(|c| outcome == "approved" && c.reason == "other_work");
    let other = union(other.map(|c| (c.start_ms as f64 / 1000.0, c.end_ms as f64 / 1000.0)).collect());
    let mut held = time::without(&sub.stretches, &other);
    // Cuts are whole milliseconds and stretches are not.
    held.retain(|s| s.end - s.start >= 0.001);
    tx.execute(
        "UPDATE submissions SET status = $2, approved_secs = $3, stretches = $4, version = version + 1, claimed_by = NULL,
             claim_until = NULL WHERE id = $1",
        &[&sub.id, &outcome, &approved, &serde_json::to_value(&held)?],
    )
    .await?;
    Ok(match (outcome, approved) {
        ("approved", Some(secs)) => format!("Approved with {}", short(secs as f64)),
        ("changes", _) => "Changes asked".into(),
        _ => "Not accepted".into(),
    })
}

async fn decision_body(st: &St, session: Option<Session>, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let viewer = Viewer::of(st, session).await?;
    let f: Form = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = hold(&tx, &viewer, id, Some(f.version)).await?;
    let appeal = sub.appeal.is_some();
    if appeal && had_part(&*tx, &sub, viewer.id).await? {
        return Err(took_part());
    }
    if !appeal && sub.status != "waiting" {
        return Err(conflict("This is not waiting for a decision."));
    }
    if f.outcome == "approved" && sub.trust == "banned" {
        return Err(banned());
    }
    let j = judge(&sub, &f)?;
    let mut cited = Vec::new();
    for check in &f.checks {
        let found = sub
            .checks
            .iter()
            .find(|c| &c.id == check)
            .and_then(|c| c.limited(viewer.limit()))
            .ok_or_else(|| refuse("A cited check was not found on this submission."))?;
        if !cited.iter().any(|c: &super::Check| c.id == found.id) {
            cited.push(found.without_names());
        }
    }
    let returned: bool = tx
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM submission_decisions WHERE submission_id = $1 AND round = $2 AND state = 'returned')",
            &[&id, &sub.round],
        )
        .await?
        .get(0);
    // An appeal's answer is already a second pair of eyes, so it is not held.
    let held = !appeal
        && sub.second_look
        && f.outcome != "changes"
        && (returned
            || f.outcome == "rejected"
            || j.approved.is_some_and(|secs| secs >= SECOND_LOOK_SECS)
            || sub.trust == "suspicious"
            || roll(st).is_multiple_of(SECOND_LOOK_ONE_IN));
    let based_on = json!({ "stretches": sub.stretches, "checks": sub.checks, "clear": sub.clear });
    let kind = if appeal { "appeal" } else { "decision" };
    let state = if held { "held" } else { "final" };
    tx.execute(
        "INSERT INTO submission_decisions (submission_id, round, kind, state, outcome, approved_secs, reasons, cuts, checks, based_on,
             message, note, decided_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        &[&id, &sub.round, &kind, &state, &f.outcome, &j.approved, &j.reasons, &serde_json::to_value(&j.cuts)?,
          &serde_json::to_value(&cited)?, &based_on, &j.message, &j.note, &viewer.id],
    )
    .await?;
    let mut what = outcome_text(&f.outcome).to_string();
    if let Some(secs) = j.approved {
        what = format!("{what}, {}", short(secs as f64));
    }
    let note = (!j.note.is_empty()).then(|| j.note.clone());
    let status = if held {
        tx.execute(
            "UPDATE submissions SET status = 'second_look', version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
            &[&id],
        )
        .await?;
        let text = format!("Held for a second look: {what}");
        record(&tx, id, Some(viewer.id), Event { by: "reviewer", text, mine: None, detail: note }).await?;
        audit::log(&tx, Some(viewer.id), "submission.hold", Some(sub.user_id), json!({ "submission": id, "outcome": f.outcome })).await?;
        "second_look"
    } else {
        let mut mine = settle(&tx, &sub, &f.outcome, j.approved, &j.cuts).await?;
        let text = if appeal {
            tx.execute("UPDATE submission_appeals SET answered_at = now() WHERE submission_id = $1 AND answered_at IS NULL", &[&id]).await?;
            mine = format!("Your appeal was answered: {mine}");
            format!("Answered the appeal: {what}")
        } else {
            format!("Decided: {what}")
        };
        record(&tx, id, Some(viewer.id), Event { by: "reviewer", text, mine: Some(mine), detail: note }).await?;
        audit::log(&tx, Some(viewer.id), "submission.decide", Some(sub.user_id), json!({ "submission": id, "outcome": f.outcome })).await?;
        f.outcome.as_str()
    };
    tx.commit().await?;
    Ok(json!({ "saved": true, "status": status }))
}

pub async fn decision(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(decision_body(&st, s, id, form).await)
}

#[derive(Deserialize)]
struct SecondForm {
    agree: bool,
    #[serde(default)]
    note: String,
    version: i32,
}

async fn second_body(st: &St, session: Option<Session>, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let viewer = Viewer::of(st, session).await?;
    let f: SecondForm = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = hold(&tx, &viewer, id, Some(f.version)).await?;
    if sub.status != "second_look" {
        return Err(conflict("This is not waiting for a second look."));
    }
    let held = Decision::latest(&tx as &tokio_postgres::Transaction<'_>, id, sub.round, &["held"])
        .await?
        .ok_or_else(|| conflict("This is not waiting for a second look."))?;
    if held.decided_by == Some(viewer.id) {
        return Err(took_part());
    }
    if f.agree && held.outcome == "approved" && sub.trust == "banned" {
        return Err(banned());
    }
    let note = if f.agree { super::text(&f.note, NOTE_MAX, "note")? } else { needed(&f.note, NOTE_MAX, "note saying why it goes back")? };
    let state = if f.agree { "final" } else { "returned" };
    tx.execute(
        "UPDATE submission_decisions SET state = $2, confirmed_by = $3, confirmed_at = now() WHERE id = $1",
        &[&held.id, &state, &viewer.id],
    )
    .await?;
    let detail = (!note.is_empty()).then_some(note);
    let (event, status) = if f.agree {
        let mine = settle(&tx, &sub, &held.outcome, held.approved, &held.cuts).await?;
        let text = format!("Confirmed: {}", outcome_text(&held.outcome));
        audit::log(&tx, Some(viewer.id), "submission.decide", Some(sub.user_id), json!({ "submission": id, "outcome": held.outcome })).await?;
        (Event { by: "reviewer", text, mine: Some(mine), detail }, held.outcome.clone())
    } else {
        tx.execute(
            "UPDATE submissions SET status = 'waiting', version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
            &[&id],
        )
        .await?;
        audit::log(&tx, Some(viewer.id), "submission.send_back", Some(sub.user_id), json!({ "submission": id })).await?;
        (Event { by: "reviewer", text: "Sent back after a second look".into(), mine: None, detail }, "waiting".to_string())
    };
    record(&tx, id, Some(viewer.id), event).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true, "status": status }))
}

pub async fn second(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(second_body(&st, s, id, form).await)
}

#[derive(Deserialize)]
struct ReopenForm {
    reason: String,
}

/// For a decision made by mistake.
async fn reopen_body(st: &St, session: Option<Session>, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let viewer = Viewer::of(st, session).await?;
    if !viewer.admin {
        return Err(not_found());
    }
    let f: ReopenForm = body(&viewer.session, form)?;
    let reason = needed(&f.reason, NOTE_MAX, "reason")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locks the owner's row as sending does: a reopened submission holds its time again.
    let sub = Sub::lock(&tx, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    if !matches!(sub.status.as_str(), "approved" | "rejected" | "changes") {
        return Err(conflict("Only a decided submission can be reopened."));
    }
    let stretches = match Decision::latest(&*tx, id, sub.round, &["final"]).await? {
        Some(decision) => based_on(&tx, decision.id).await?,
        None => sub.stretches.clone(),
    };
    let stretches = time::without(&stretches, &time::taken(&*tx, sub.user_id, id).await?);
    tx.execute(
        "UPDATE submissions SET status = 'waiting', approved_secs = NULL, stretches = $2, counted_secs = $3, version = version + 1,
             claimed_by = NULL, claim_until = NULL WHERE id = $1",
        &[&id, &serde_json::to_value(&stretches)?, &time::secs(&stretches)],
    )
    .await?;
    tx.execute("UPDATE submission_decisions SET state = 'reopened' WHERE submission_id = $1 AND round = $2 AND state = 'final'", &[&id, &sub.round])
        .await?;
    tx.execute("UPDATE submission_appeals SET answered_at = now() WHERE submission_id = $1 AND answered_at IS NULL", &[&id]).await?;
    let line = format!("Reopened: {reason}");
    record(&tx, id, Some(viewer.id), Event { by: "reviewer", text: line.clone(), mine: Some(line), detail: None }).await?;
    audit::log(&tx, Some(viewer.id), "submission.reopen", Some(sub.user_id), json!({ "submission": id, "reason": reason })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn reopen(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(reopen_body(&st, s, id, form).await)
}
