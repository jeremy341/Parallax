//! Hackatime's site-wide reads. Hackatime takes an admin key for the totals; Parallax has none, so only a signed-in
//! reviewer or admin gets them, never a program key or a token.

use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::Json;
use chrono::{Months, NaiveDate, Utc};
use serde_json::{json, Value};

use crate::api::read::{unauthorized, unprocessable, P};
use crate::limits::{self, Bucket};
use crate::util::{err, Res};
use crate::{auth, St};

async fn staff(st: &St, h: &HeaderMap, ext: &Extensions) -> Res<()> {
    limits::check_ip(st, Bucket::Api, ext, h)?;
    match auth::load(st, h).await? {
        Some((session, ..)) if session.user.is_staff() => Ok(()),
        _ => Err(unauthorized()),
    }
}

/// Counted seconds over whole days, of one person or of everyone, as plain text.
pub(crate) async fn stats(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<HashMap<String, String>>,
) -> Res<String> {
    staff(&st, &h, &ext).await?;
    let p = P(q);
    let day = |key: &str, default: NaiveDate| match p.get(key) {
        None => Ok(default),
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| unprocessable(format!("Invalid {key}"))),
    };
    let today = Utc::now().date_naive();
    let start = day("start_date", today.checked_sub_months(Months::new(120)).unwrap_or(today))?;
    let end = day("end_date", today)?;
    let c = st.pool.get().await?;
    let missing = || err(StatusCode::NOT_FOUND, "User not found");
    let mut user = None;
    if let Some(name) = p.get("username") {
        let number: Option<i64> = name.parse().ok();
        let row = c
            .query_opt(
                "SELECT id FROM users WHERE id = $2 OR slack_id = $1 OR hca_sub = $1 OR username = lower($1)
                 ORDER BY (id = $2) DESC NULLS LAST, (slack_id = $1) DESC NULLS LAST, (hca_sub = $1) DESC LIMIT 1",
                &[&name, &number],
            )
            .await?
            .ok_or_else(missing)?;
        user = Some(row.get::<_, i64>(0));
    }
    let mut by_email = None;
    if let Some(email) = p.get("user_email") {
        let row = c
            .query_opt("SELECT id FROM users WHERE lower(email) = lower($1) ORDER BY id LIMIT 1", &[&email])
            .await?
            .ok_or_else(missing)?;
        by_email = Some(row.get::<_, i64>(0));
    }
    let total: f64 = c
        .query_one(
            "SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE day >= $1 AND day <= $2 AND class <> 'agent'
             AND ($3::bigint IS NULL OR user_id = $3) AND ($4::bigint IS NULL OR user_id = $4)",
            &[&start, &end, &user, &by_email],
        )
        .await?
        .get(0);
    Ok((total.round() as i64).to_string())
}

pub(crate) async fn banned_users(State(st): State<St>, h: HeaderMap, ext: Extensions) -> Res<Json<Value>> {
    staff(&st, &h, &ext).await?;
    let r = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT count(DISTINCT target_user_id) FILTER (WHERE at >= now() - interval '1 day'),
                    count(DISTINCT target_user_id) FILTER (WHERE at >= now() - interval '7 days'),
                    count(DISTINCT target_user_id)
             FROM audit_log WHERE action = 'trust.set' AND detail->>'to' = 'banned' AND at >= now() - interval '1 month'",
            &[],
        )
        .await?;
    Ok(Json(json!({ "day": r.get::<_, i64>(0), "week": r.get::<_, i64>(1), "month": r.get::<_, i64>(2) })))
}

pub(crate) async fn currently_hacking(State(st): State<St>, h: HeaderMap, ext: Extensions) -> Res<Json<Value>> {
    limits::check_ip(&st, Bucket::Api, &ext, &h)?;
    // Showing who is coding live waits for the owner's decision.
    Ok(Json(json!({ "count": 0, "users": [] })))
}
