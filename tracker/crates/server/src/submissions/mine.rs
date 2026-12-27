//! What a participant reads about the submissions programs sent of their work. No reviewer's name, note or opinion.

use axum::extract::State;
use axum::response::Response;
use serde_json::{json, Value};

use super::api::appealable;
use super::{appeal_of, ms, reply, select, Decision, Sub};
use crate::api::app::signed;
use crate::auth::{MaybeSignedIn, Session};
use crate::util::Res;
use crate::St;

const LISTED: i64 = 50;

/// The decision with what each cited check found in the person's own record, closed once they remove the program.
fn own_view(sub: &Sub, decision: &Decision) -> Value {
    let mut view = decision.view(false);
    for (shown, check) in view["checks"].as_array_mut().into_iter().flatten().zip(&decision.checks) {
        let mut evidence = match sub.connected {
            true => check.shown()["evidence"].take(),
            false => json!([]),
        };
        // Whose repository a fork was made from is not theirs to be named by.
        if check.id == "repo_fork" {
            for item in evidence.as_array_mut().into_iter().flatten() {
                let text = item["text"].as_str().unwrap_or_default();
                if let Some((own, _)) = text.split_once(" was forked from ") {
                    item["text"] = json!(format!("{own} is a fork"));
                }
            }
        }
        shown["evidence"] = evidence;
    }
    view
}

async fn reviews_body(st: &St, session: Option<Session>) -> Res<Value> {
    let user = signed(session)?.user;
    let c = st.pool.get().await?;
    let found: Vec<Sub> = c
        .query(&format!("{} WHERE s.user_id = $1 ORDER BY s.id DESC LIMIT $2", select(false)), &[&user.id, &LISTED])
        .await?
        .iter()
        .map(Sub::read)
        .collect();
    let mut rows = Vec::with_capacity(found.len());
    for sub in &found {
        let decision = Decision::latest(&**c, sub.id, sub.round, &["final"]).await?;
        rows.push(json!({
            "program": sub.program_name, "title": sub.title, "status": sub.outside_status(), "claimed_secs": sub.claimed,
            "approved_secs": sub.approved, "submitted_ms": ms(sub.submitted_at),
            "decision": decision.as_ref().map(|d| own_view(sub, d)),
            "appeal": appeal_of(&**c, sub).await?,
            "appeal_until_ms": appealable(&**c, sub, decision.as_ref()).await?.map(ms),
            "connected": sub.connected,
        }));
    }
    Ok(json!({ "reviews": rows }))
}

pub async fn reviews(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(reviews_body(&st, s).await)
}
