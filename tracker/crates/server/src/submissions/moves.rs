//! Holds, fraud reviews, proposed bans and the program's bans. Nothing here decides a submission by itself, and a ban
//! reaches one program only: never the account, the connection or another program.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_postgres::Transaction;

use super::decide::{locked, settle, DROPPED_BAN};
use super::rules::{may, Act};
use super::{announce, body, conflict, ms, needed, not_found, record, refuse, reply, Decision, Sub, Viewer, NOTE_MAX};
use crate::auth::MaybeSignedIn;
use crate::util::{err, Res};
use crate::{audit, programs, St};

type Form = Result<Json<Value>, JsonRejection>;

#[derive(Deserialize)]
struct HoldForm {
    reason: String,
}

async fn hold_body(st: &St, viewer: Viewer, id: i64, form: Form) -> Res<Value> {
    let f: HoldForm = body(&viewer.session, form)?;
    let reason = needed(&f.reason, NOTE_MAX, "reason")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, None).await?;
    may(&*tx, &viewer, &sub, Act::Hold).await?;
    tx.execute(
        "UPDATE submissions SET held_by = $2, held_at = now(), held_reason = $3, version = version + 1, claimed_by = NULL,
             claim_until = NULL WHERE id = $1",
        &[&id, &viewer.id, &reason],
    )
    .await?;
    record(&tx, id, Some(viewer.id), "reviewer", "Put on hold", Some(&reason)).await?;
    noted(&tx, &viewer, &sub, "submission.pause", "Put a submission on hold").await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn hold(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path((program, id)): Path<(String, i64)>, form: Form) -> Response {
    reply(async { hold_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct Nothing {}

async fn unhold_body(st: &St, viewer: Viewer, id: i64, form: Form) -> Res<Value> {
    let _: Nothing = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, None).await?;
    may(&*tx, &viewer, &sub, Act::Unhold).await?;
    tx.execute("UPDATE submissions SET held_by = NULL, held_at = NULL, held_reason = NULL, version = version + 1 WHERE id = $1", &[&id])
        .await?;
    record(&tx, id, Some(viewer.id), "reviewer", "Released the hold", None).await?;
    noted(&tx, &viewer, &sub, "submission.resume", "Released a hold").await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn unhold(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path((program, id)): Path<(String, i64)>, form: Form) -> Response {
    reply(async { unhold_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

/// A line in the program's audit log and in the participant's account activity, without the words written.
async fn noted(tx: &Transaction<'_>, viewer: &Viewer, sub: &Sub, action: &str, text: &str) -> Res<()> {
    programs::event_about(tx, viewer.program, Some(viewer.id), Some(sub.user_id), text, Some(&format!("Submission {}", sub.id))).await?;
    let detail = json!({ "submission": sub.id, "program": viewer.slug });
    audit::log(tx, Some(viewer.id), action, Some(sub.user_id), detail).await?;
    Ok(())
}

#[derive(Deserialize)]
struct FraudForm {
    #[serde(default)]
    ask: bool,
    score: Option<i32>,
    note: String,
}

async fn fraud_body(st: &St, viewer: Viewer, id: i64, form: Form) -> Res<Value> {
    let f: FraudForm = body(&viewer.session, form)?;
    let note = needed(&f.note, NOTE_MAX, "note")?;
    let (kind, act, score, text) = match (f.ask, f.score) {
        (true, None) => ("ask", Act::FraudAsk, None, "Asked for a fraud review"),
        (false, Some(score)) if (0..=100).contains(&score) => ("score", Act::FraudScore, Some(score), "Wrote a fraud score"),
        _ => return Err(refuse("Ask for a review, or give a score from 0 to 100.")),
    };
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, None).await?;
    may(&*tx, &viewer, &sub, act).await?;
    tx.execute(
        "INSERT INTO submission_fraud (submission_id, round, kind, score, note, by_id) VALUES ($1, $2, $3, $4, $5, $6)",
        &[&id, &sub.round, &kind, &score, &note, &viewer.id],
    )
    .await?;
    // The history is for the whole team, so it has neither the score nor the note.
    record(&tx, id, Some(viewer.id), "reviewer", text, None).await?;
    let detail = json!({ "submission": id, "program": viewer.slug });
    audit::log(&tx, Some(viewer.id), "submission.fraud", Some(sub.user_id), detail).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn fraud(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path((program, id)): Path<(String, i64)>, form: Form) -> Response {
    reply(async { fraud_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct BanForm {
    confirm: bool,
    note: String,
    version: i32,
}

/// A second lead confirms a proposed ban, which ends the submission as not accepted and bans the person from this
/// program, or overturns it, which puts the submission back.
async fn ban_body(st: &St, viewer: Viewer, id: i64, form: Form) -> Res<Value> {
    let f: BanForm = body(&viewer.session, form)?;
    let note = needed(&f.note, NOTE_MAX, "note")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, Some(f.version)).await?;
    may(&*tx, &viewer, &sub, Act::BanDecide).await?;
    let proposal = Decision::latest(&*tx, id, sub.round, &["held"]).await?.ok_or_else(not_found)?;
    let state = if f.confirm { "final" } else { "dropped" };
    tx.execute(
        "UPDATE submission_decisions SET state = $2, confirmed_by = $3, confirmed_at = now() WHERE id = $1",
        &[&proposal.id, &state, &viewer.id],
    )
    .await?;
    let logged = json!({ "submission": id, "program": sub.slug, "outcome": "ban" });
    let status = if f.confirm {
        if sub.banned {
            return Err(conflict("This person is already banned from this program."));
        }
        // A ban that ran out keeps its place in the list, ended when it did.
        tx.execute(
            "UPDATE program_bans SET lifted_at = until, lifted_reason = 'Ran out'
             WHERE program_id = $1 AND user_id = $2 AND lifted_at IS NULL AND until <= now()",
            &[&viewer.program, &sub.user_id],
        )
        .await?;
        tx.execute(
            "INSERT INTO program_bans (program_id, user_id, submission_id, message, note, proposed_by, confirmed_by, until)
             VALUES ($1, $2, $3, $4, $5, $6, $7, now() + make_interval(days => $8))",
            &[&viewer.program, &sub.user_id, &id, &proposal.message, &proposal.note, &proposal.decided_by, &viewer.id, &proposal.ban_days],
        )
        .await?;
        settle(&tx, &sub, proposal.result(), None, &[]).await?;
        record(&tx, id, Some(viewer.id), "reviewer", "Confirmed the ban", Some(&note)).await?;
        let detail = format!("{}, submission {id}", sub.username);
        programs::event_about(&tx, viewer.program, Some(viewer.id), Some(sub.user_id), "Banned a participant", Some(&detail)).await?;
        audit::log(&tx, Some(viewer.id), "submission.decide", Some(sub.user_id), logged).await?;
        announce(st, &tx, id, "submission.decided", json!({ "kind": "decision" })).await?;
        proposal.result()
    } else {
        let status = back(&tx, &sub).await?;
        record(&tx, id, Some(viewer.id), "reviewer", "Overturned the ban proposal", Some(&note)).await?;
        audit::log(&tx, Some(viewer.id), "submission.send_back", Some(sub.user_id), logged).await?;
        status
    };
    tx.commit().await?;
    Ok(json!({ "saved": true, "status": status }))
}

pub async fn ban(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path((program, id)): Path<(String, i64)>, form: Form) -> Response {
    reply(async { ban_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct DropForm {
    version: i32,
}

/// Puts the submission back as it was before its proposer proposed the ban, or leaves it withdrawn.
async fn ban_drop_body(st: &St, viewer: Viewer, id: i64, form: Form) -> Res<Value> {
    let f: DropForm = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, Some(f.version)).await?;
    may(&*tx, &viewer, &sub, Act::BanDrop).await?;
    tx.execute("UPDATE submission_decisions SET state = 'dropped' WHERE submission_id = $1 AND state = 'held' AND outcome = 'ban'", &[&id])
        .await?;
    let status = back(&tx, &sub).await?;
    record(&tx, id, Some(viewer.id), "reviewer", DROPPED_BAN, None).await?;
    let detail = json!({ "submission": id, "program": sub.slug, "outcome": "ban" });
    audit::log(&tx, Some(viewer.id), "submission.send_back", Some(sub.user_id), detail).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true, "status": status }))
}

pub async fn ban_drop(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path((program, id)): Path<(String, i64)>, form: Form) -> Response {
    reply(async { ban_drop_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

/// A submission whose proposal is gone waits again, unless the program withdrew it meanwhile.
async fn back(tx: &Transaction<'_>, sub: &Sub) -> Res<&'static str> {
    tx.execute(
        "UPDATE submissions SET status = CASE WHEN status = 'withdrawn' THEN status ELSE 'waiting' END, version = version + 1,
             claimed_by = NULL, claim_until = NULL WHERE id = $1",
        &[&sub.id],
    )
    .await?;
    Ok(if sub.status == "withdrawn" { "withdrawn" } else { "waiting" })
}

fn lead(viewer: &Viewer) -> Res<()> {
    if viewer.can.lead {
        Ok(())
    } else {
        Err(err(StatusCode::FORBIDDEN, "Only a lead can do that."))
    }
}

async fn bans_body(st: &St, viewer: Viewer) -> Res<Value> {
    lead(&viewer)?;
    let rows: Vec<Value> = st
        .pool
        .get()
        .await?
        .query(
            "SELECT b.id, u.username, b.message, b.note, p.username, c.username, extract(epoch FROM b.at)::float8,
                    extract(epoch FROM b.until)::float8, extract(epoch FROM b.lifted_at)::float8, l.username, b.lifted_reason,
                    b.submission_id
             FROM program_bans b JOIN users u ON u.id = b.user_id
             LEFT JOIN users p ON p.id = b.proposed_by LEFT JOIN users c ON c.id = b.confirmed_by LEFT JOIN users l ON l.id = b.lifted_by
             WHERE b.program_id = $1 AND b.user_id <> $2 ORDER BY b.id DESC LIMIT 500",
            &[&viewer.program, &viewer.id],
        )
        .await?
        .iter()
        .map(|r| {
            let lifted = r.get::<_, Option<f64>>(8).map(|at| {
                json!({ "at_ms": ms(at), "by": r.get::<_, Option<&str>>(9), "reason": r.get::<_, Option<&str>>(10) })
            });
            json!({
                "id": r.get::<_, i64>(0), "username": r.get::<_, &str>(1), "message": r.get::<_, &str>(2), "note": r.get::<_, &str>(3),
                "proposed_by": r.get::<_, Option<&str>>(4), "confirmed_by": r.get::<_, Option<&str>>(5), "at_ms": ms(r.get(6)),
                "until_ms": r.get::<_, Option<f64>>(7).map(ms), "lifted": lifted, "submission_id": r.get::<_, Option<i64>>(11),
            })
        })
        .collect();
    Ok(json!({ "rows": rows }))
}

pub async fn bans(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(program): Path<String>) -> Response {
    reply(async { bans_body(&st, Viewer::of(&st, s, &program).await?).await }.await)
}

#[derive(Deserialize)]
struct LiftForm {
    id: i64,
    reason: String,
}

async fn lift_body(st: &St, viewer: Viewer, form: Form) -> Res<Value> {
    lead(&viewer)?;
    let f: LiftForm = body(&viewer.session, form)?;
    let reason = needed(&f.reason, NOTE_MAX, "reason")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let user: i64 = tx
        .query_opt(
            "UPDATE program_bans SET lifted_at = now(), lifted_by = $3, lifted_reason = $4
             WHERE id = $1 AND program_id = $2 AND user_id <> $3 AND lifted_at IS NULL AND (until IS NULL OR until > now())
             RETURNING user_id",
            &[&f.id, &viewer.program, &viewer.id, &reason],
        )
        .await?
        .ok_or_else(not_found)?
        .get(0);
    let name: String = tx.query_one("SELECT username FROM users WHERE id = $1", &[&user]).await?.get(0);
    programs::event_about(&tx, viewer.program, Some(viewer.id), Some(user), "Lifted a ban", Some(&name)).await?;
    audit::log(&tx, Some(viewer.id), "program.ban_lift", Some(user), json!({ "program": viewer.slug })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn lift(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(program): Path<String>, form: Form) -> Response {
    reply(async { lift_body(&st, Viewer::of(&st, s, &program).await?, form).await }.await)
}
