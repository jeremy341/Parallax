//! What a participant reads about the submissions programs sent of their work. No reviewer's name, note or opinion.

use axum::extract::State;
use axum::response::Response;
use serde_json::{json, Value};

use super::{appeal_of, ms, reply, select, Decision, Sub};
use crate::api::app::signed;
use crate::auth::{MaybeSignedIn, Session};
use crate::util::Res;
use crate::St;

const LISTED: i64 = 50;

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
        rows.push(json!({
            "program": sub.program_name, "title": sub.title, "status": sub.outside_status(), "claimed_secs": sub.claimed,
            "approved_secs": sub.approved, "submitted_ms": ms(sub.submitted_at),
            "decision": Decision::latest(&**c, sub.id, sub.round, &["final"]).await?.map(|d| d.view(false)),
            "appeal": appeal_of(&**c, sub).await?,
        }));
    }
    Ok(json!({ "reviews": rows }))
}

pub async fn reviews(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(reviews_body(&st, s).await)
}
