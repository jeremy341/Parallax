//! Decisions, second looks and reopening. Each is one transaction holding the submission's row, checks the version the
//! reviewer was looking at, and leaves an event and an audit line behind.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use parallax_core::{union, Interval};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tokio_postgres::{GenericClient, Transaction};

use super::rules::{self, may, Act};
use super::{
    announce, body, coded, conflict, needed, not_found, outcome_text, record, refuse, reply, time, Cut, Decision, Stretch, Sub, Viewer, CHANGES,
    FEWER, NOTE_MAX, REJECTED, TEXT_MAX,
};
use crate::auth::MaybeSignedIn;
use crate::util::{err, human, random_bytes, short, AppError, Res};
use crate::web::forms;
use crate::{audit, St};

const CUTS_MAX: usize = 200;
const BAN_DAYS_MAX: i32 = 9999;
pub(super) const SENT_BACK: &str = "Sent back after a second look";
pub(super) const PROPOSED_BAN: &str = "Proposed a ban";
pub(super) const DROPPED_BAN: &str = "Took back the ban proposal";
const ALONE: &str = "No second reviewer in this program, so nobody confirmed this.";
const INVOLVED: &str = "Nobody uninvolved could answer this appeal, so someone who took part did.";

/// The stretches a decision was made on.
pub(super) async fn based_on(tx: &Transaction<'_>, decision: i64) -> Res<Vec<Stretch>> {
    let row = tx.query_one("SELECT based_on->'stretches' FROM submission_decisions WHERE id = $1", &[&decision]).await?;
    Ok(serde_json::from_value(row.get(0))?)
}

/// The submission, locked, as long as this viewer may see it and it is still the version they read.
pub(super) async fn locked(tx: &Transaction<'_>, viewer: &Viewer, id: i64, version: Option<i32>) -> Res<Sub> {
    let sub = Sub::lock(tx, id).await?.filter(|s| viewer.sees(s)).ok_or_else(not_found)?;
    if version.is_some_and(|v| v != sub.version) {
        let message = "This submission changed since you opened it. Reload it and look again.";
        return Err(coded(StatusCode::CONFLICT, "changed", message));
    }
    Ok(sub)
}

pub(super) fn taken(sub: &Sub) -> AppError {
    AppError {
        status: StatusCode::CONFLICT,
        body: json!({ "error": "Someone else is looking at this.", "code": "claimed", "by": sub.claimed_name }),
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

pub(super) fn took_part() -> AppError {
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
    /// How long a proposed ban is to last; left out or null for no end.
    days: Option<i32>,
    /// To the program's review questions, by their id.
    #[serde(default)]
    answers: Map<String, Value>,
    opened: Option<Opened>,
}

/// What the reviewer opened from the desk, and for how long the submission was in front of them.
#[derive(Deserialize, Serialize)]
struct Opened {
    repo: bool,
    demo: bool,
    secs: u32,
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
        _ => return Err(refuse("Choose approved, changes, rejected or ban.")),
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
        // A page that rounds each part of the time on its own can arrive at one second more than there is.
        let secs = f.approved_secs.map_or(most, |secs| if secs == most + 1 { most } else { secs });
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

/// Why this submission cannot be approved, if it cannot.
fn approvable(sub: &Sub) -> Res<()> {
    // An appeal is answered as usual: approving it does not lift the ban.
    if sub.banned && sub.appeal.is_none() {
        return Err(conflict("This person is banned from this program, so this cannot be approved."));
    }
    if sub.trust == "banned" {
        return Err(conflict("This person's account is banned, so this cannot be approved."));
    }
    if !sub.connected {
        return Err(conflict("The participant removed this program, so this cannot be approved."));
    }
    Ok(())
}

/// What a final decision changes. An approval lets go of the stretches it left
/// out as other work, so they can be sent again; the decision keeps its own copy of everything.
pub(super) async fn settle(tx: &Transaction<'_>, sub: &Sub, outcome: &str, approved: Option<i64>, cuts: &[Cut]) -> Res<()> {
    let mut held = time::without(&sub.stretches, &let_go(outcome, cuts));
    // Cuts are whole milliseconds and stretches are not.
    held.retain(|s| s.end - s.start >= 0.001);
    tx.execute(
        "UPDATE submissions SET status = $2, approved_secs = $3, stretches = $4, version = version + 1, updated_at = now(),
             claimed_by = NULL, claim_until = NULL, held_by = NULL, held_at = NULL, held_reason = NULL WHERE id = $1",
        &[&sub.id, &outcome, &approved, &serde_json::to_value(&held)?],
    )
    .await?;
    Ok(())
}

/// The time an approval left out as other work.
fn let_go(outcome: &str, cuts: &[Cut]) -> Vec<Interval> {
    let other = cuts.iter().filter(|c| outcome == "approved" && c.reason == "other_work");
    union(other.map(|c| (c.start_ms as f64 / 1000.0, c.end_ms as f64 / 1000.0)).collect())
}

/// Ends the appeal of a participant who removed the program, so the decision before it stands.
pub(super) async fn close_appeal(tx: &Transaction<'_>, id: i64) -> Res<bool> {
    let Some(sub) = Sub::lock(tx, id).await?.filter(|s| s.appeal.is_some() && !s.connected) else { return Ok(false) };
    if let Some(d) = Decision::latest(tx, id, sub.round, &["final"]).await? {
        settle(tx, &sub, d.result(), d.approved, &d.cuts).await?;
    }
    tx.execute("UPDATE submission_appeals SET answered_at = now() WHERE submission_id = $1 AND answered_at IS NULL", &[&id]).await?;
    record(tx, id, None, "server", "Appeal closed: the participant removed the program", None).await?;
    Ok(true)
}

async fn decision_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: Form = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, Some(f.version)).await?;
    if f.outcome == "ban" {
        may(&*tx, &viewer, &sub, Act::BanPropose).await?;
        let answers = forms::answers(&forms::fields(&*tx, viewer.program).await?, &f.answers, false)?;
        propose(&tx, &viewer, &sub, &f, answers).await?;
        tx.commit().await?;
        return Ok(json!({ "saved": true, "status": "ban_proposed" }));
    }
    may(&*tx, &viewer, &sub, Act::Decide).await?;
    let appeal = sub.appeal.is_some();
    if f.outcome == "approved" {
        approvable(&sub)?;
    }
    let j = judge(&sub, &f)?;
    let cited = cited(&sub, &f)?;
    let answers = forms::answers(&forms::fields(&*tx, viewer.program).await?, &f.answers, f.outcome == "approved")?;
    let returned: bool = tx
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM submission_decisions WHERE submission_id = $1 AND round = $2 AND state = 'returned')",
            &[&id, &sub.round],
        )
        .await?
        .get(0);
    // An appeal's answer is already a second pair of eyes, so it is not held.
    // While a fraud review is asked for and not answered, an approval is looked at again whatever the settings say.
    let held = !appeal
        && ((sub.ask.is_some() && f.outcome == "approved")
            || (sub.second_look
                && f.outcome != "changes"
                && (returned
                    || f.outcome == "rejected"
                    || j.approved.is_some_and(|secs| secs >= i64::from(sub.second_look_hours) * 3600)
                    || sub.trust == "suspicious"
                    || (sub.second_look_one_in > 0 && roll(st).is_multiple_of(sub.second_look_one_in as u64)))));
    // Waiting for a second look nobody could give would be waiting for ever.
    let alone = held && !rules::reviewers(&*tx, &sub).await?.iter().any(|&(who, fin)| fin && who != viewer.id);
    let held = held && !alone;
    let involved = appeal && had_part(&*tx, &sub, viewer.id).await?;
    let based_on = based(&sub);
    let kind = if appeal { "appeal" } else { "decision" };
    let state = if held { "held" } else { "final" };
    tx.execute(
        "INSERT INTO submission_decisions (submission_id, round, kind, state, outcome, approved_secs, reasons, cuts, checks, based_on,
             message, note, decided_by, answers, opened)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        &[&id, &sub.round, &kind, &state, &f.outcome, &j.approved, &j.reasons, &serde_json::to_value(&j.cuts)?,
          &serde_json::to_value(&cited)?, &based_on, &j.message, &j.note, &viewer.id, &answers, &opened(&f)?],
    )
    .await?;
    let mut what = outcome_text(&f.outcome).to_string();
    if let Some(secs) = j.approved {
        what = format!("{what}, {}", short(secs as f64));
    }
    let note = (!j.note.is_empty()).then_some(j.note.as_str());
    let status = if held {
        tx.execute(
            "UPDATE submissions SET status = 'second_look', version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
            &[&id],
        )
        .await?;
        let text = format!("Held for a second look: {what}");
        record(&tx, id, Some(viewer.id), "reviewer", &text, note).await?;
        let detail = json!({ "submission": id, "program": sub.slug, "outcome": f.outcome });
        audit::log(&tx, Some(viewer.id), "submission.hold", Some(sub.user_id), detail).await?;
        "second_look"
    } else {
        settle(&tx, &sub, &f.outcome, j.approved, &j.cuts).await?;
        let text = if appeal {
            tx.execute("UPDATE submission_appeals SET answered_at = now() WHERE submission_id = $1 AND answered_at IS NULL", &[&id]).await?;
            format!("Answered the appeal: {what}")
        } else {
            format!("Decided: {what}")
        };
        record(&tx, id, Some(viewer.id), "reviewer", &text, note).await?;
        for (_, line) in [(alone, ALONE), (involved, INVOLVED)].into_iter().filter(|l| l.0) {
            record(&tx, id, None, "server", line, None).await?;
        }
        let detail = json!({ "submission": id, "program": sub.slug, "outcome": f.outcome });
        audit::log(&tx, Some(viewer.id), "submission.decide", Some(sub.user_id), detail).await?;
        announce(st, &tx, id, "submission.decided", json!({ "kind": if appeal { "appeal" } else { "decision" } })).await?;
        f.outcome.as_str()
    };
    tx.commit().await?;
    Ok(json!({ "saved": true, "status": status }))
}

/// The checks the reviewer cited, as they read now.
fn cited(sub: &Sub, f: &Form) -> Res<Vec<super::Check>> {
    let mut cited: Vec<super::Check> = Vec::new();
    for check in &f.checks {
        let found = sub
            .shown_checks()
            .find(|c| sub.connected && &c.id == check)
            .ok_or_else(|| refuse("A cited check was not found on this submission."))?;
        if !cited.iter().any(|c| c.id == found.id) {
            cited.push(found.clone());
        }
    }
    Ok(cited)
}

fn opened(f: &Form) -> Res<Option<Value>> {
    Ok(f.opened.as_ref().map(serde_json::to_value).transpose()?)
}

/// What a decision is made on, kept with it.
fn based(sub: &Sub) -> Value {
    json!({ "stretches": sub.stretches, "checks": sub.checks, "clear": sub.clear })
}

/// Keeps the proposal and sets the submission aside for a lead. Nobody outside the team is told.
async fn propose(tx: &Transaction<'_>, viewer: &Viewer, sub: &Sub, f: &Form, answers: Value) -> Res<()> {
    let message = needed(&f.message, TEXT_MAX, "message to the participant")?;
    let note = needed(&f.note, NOTE_MAX, "note")?;
    if f.days.is_some_and(|days| !(1..=BAN_DAYS_MAX).contains(&days)) {
        return Err(refuse("A ban lasts 1 to 9999 days, or has no end."));
    }
    let checks = serde_json::to_value(cited(sub, f)?)?;
    tx.execute(
        "INSERT INTO submission_decisions (submission_id, round, kind, state, outcome, reasons, cuts, checks, based_on, message,
             note, decided_by, ban_days, answers, opened)
         VALUES ($1, $2, 'decision', 'held', 'ban', ARRAY['banned'], '[]', $3, $4, $5, $6, $7, $8, $9, $10)",
        &[&sub.id, &sub.round, &checks, &based(sub), &message, &note, &viewer.id, &f.days, &answers, &opened(f)?],
    )
    .await?;
    tx.execute(
        "UPDATE submissions SET status = 'ban_proposed', version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
        &[&sub.id],
    )
    .await?;
    record(tx, sub.id, Some(viewer.id), "reviewer", PROPOSED_BAN, Some(&note)).await?;
    let detail = json!({ "submission": sub.id, "program": sub.slug });
    audit::log(tx, Some(viewer.id), "submission.ban_propose", Some(sub.user_id), detail).await?;
    Ok(())
}

pub async fn decision(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { decision_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct SecondForm {
    agree: bool,
    #[serde(default)]
    note: String,
    version: i32,
}

async fn second_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: SecondForm = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, Some(f.version)).await?;
    may(&*tx, &viewer, &sub, Act::Second).await?;
    let held = Decision::latest(&tx as &tokio_postgres::Transaction<'_>, id, sub.round, &["held"])
        .await?
        .ok_or_else(|| conflict("This is not waiting for a second look."))?;
    if f.agree && held.outcome == "approved" {
        approvable(&sub)?;
    }
    let note = if f.agree { super::text(&f.note, NOTE_MAX, "note")? } else { needed(&f.note, NOTE_MAX, "note saying why it goes back")? };
    let state = if f.agree { "final" } else { "returned" };
    // Confirming one's own decision is finishing it alone, not a second pair of eyes.
    let alone = f.agree && held.decided_by == Some(viewer.id);
    tx.execute(
        "UPDATE submission_decisions SET state = $2, confirmed_by = $3, confirmed_at = now() WHERE id = $1",
        &[&held.id, &state, &(!alone).then_some(viewer.id)],
    )
    .await?;
    let detail = (!note.is_empty()).then_some(note.as_str());
    let (action, text, status) = if f.agree {
        settle(&tx, &sub, &held.outcome, held.approved, &held.cuts).await?;
        ("submission.decide", format!("Confirmed: {}", outcome_text(&held.outcome)), held.outcome.clone())
    } else {
        tx.execute(
            "UPDATE submissions SET status = 'waiting', version = version + 1, claimed_by = NULL, claim_until = NULL WHERE id = $1",
            &[&id],
        )
        .await?;
        ("submission.send_back", SENT_BACK.to_string(), "waiting".to_string())
    };
    let logged = json!({ "submission": id, "program": sub.slug, "outcome": held.outcome });
    audit::log(&tx, Some(viewer.id), action, Some(sub.user_id), logged).await?;
    record(&tx, id, Some(viewer.id), "reviewer", &text, detail).await?;
    if alone {
        record(&tx, id, None, "server", ALONE, None).await?;
    }
    if f.agree {
        announce(st, &tx, id, "submission.decided", json!({ "kind": "decision" })).await?;
    }
    tx.commit().await?;
    Ok(json!({ "saved": true, "status": status }))
}

pub async fn second(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { second_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct ReopenForm {
    reason: String,
}

/// For a decision made by mistake.
async fn reopen_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    rules::role(&viewer, Act::Reopen)?;
    let f: ReopenForm = body(&viewer.session, form)?;
    let reason = needed(&f.reason, NOTE_MAX, "reason")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locks the owner's row as sending does: a reopened submission holds its time again.
    let sub = locked(&tx, &viewer, id, None).await?;
    may(&*tx, &viewer, &sub, Act::Reopen).await?;
    let stretches = match Decision::latest(&*tx, id, sub.round, &["final"]).await? {
        Some(decision) => based_on(&tx, decision.id).await?,
        None => sub.stretches.clone(),
    };
    let stretches = time::without(&stretches, &time::taken(&*tx, sub.program_id, sub.user_id, id).await?);
    tx.execute(
        "UPDATE submissions SET status = 'waiting', approved_secs = NULL, stretches = $2, counted_secs = $3, version = version + 1,
             updated_at = now(), claimed_by = NULL, claim_until = NULL WHERE id = $1",
        &[&id, &serde_json::to_value(&stretches)?, &time::secs(&stretches)],
    )
    .await?;
    tx.execute("UPDATE submission_decisions SET state = 'reopened' WHERE submission_id = $1 AND round = $2 AND state = 'final'", &[&id, &sub.round])
        .await?;
    tx.execute("UPDATE submission_appeals SET answered_at = now() WHERE submission_id = $1 AND answered_at IS NULL", &[&id]).await?;
    tx.execute("UPDATE submission_fraud SET closed = TRUE WHERE submission_id = $1 AND kind = 'ask'", &[&id]).await?;
    record(&tx, id, Some(viewer.id), "reviewer", &format!("Reopened: {reason}"), None).await?;
    let detail = json!({ "submission": id, "program": sub.slug, "reason": reason });
    audit::log(&tx, Some(viewer.id), "submission.reopen", Some(sub.user_id), detail).await?;
    announce(st, &tx, id, "submission.reopened", json!({ "reason": reason })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn reopen(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { reopen_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}
