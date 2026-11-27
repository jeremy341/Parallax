//! Bounded history with an explicit two-day replay-context allowance.
use crate::auth::MaybeSignedIn;
use crate::util::{err, now, Res};
use crate::{audit, credit, evidence, St};
use axum::extract::State;
use axum::response::Response;
use axum::Json;
use chrono::Days;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_postgres::Transaction;

pub const CONTEXT_SECONDS: f64 = 2.0 * 86400.0;
pub const CHOICES: [i32; 4] = [30, 90, 180, 365];

/// Caller holds the device locks before the user lock, matching ingestion lock ordering.
/// Device count/head/anchor remain untouched; deleting expired rows does not reset a chain.
pub async fn prune(tx: &Transaction<'_>, uid: i64) -> anyhow::Result<()> {
    let row = tx.query_one("SELECT retention_days,retained_from,timezone FROM users WHERE id=$1 FOR NO KEY UPDATE", &[&uid]).await?;
    let days: i32 = row.get(0);
    let previous: f64 = row.get(1);
    let tz: chrono_tz::Tz = row.get::<_, String>(2).parse().unwrap_or(chrono_tz::UTC);
    let requested_day = credit::local_day(tz, now()).checked_sub_days(Days::new((days - 1) as u64)).unwrap_or(chrono::NaiveDate::MIN);
    let cutoff = previous.max(credit::day_start(tz, requested_day));
    let day = credit::local_day(tz, cutoff);
    let raw_cutoff = cutoff - CONTEXT_SECONDS;
    // Keep only the focus state at the boundary. Its original event, timestamp and hash
    // expire normally. Repeated pruning carries this state forward unless a newer focus won.
    tx.execute(
        "INSERT INTO retention_focus(device_id,checkpoint_ts,class,project)
        SELECT d.id,$2,e.body->>'class',e.project FROM devices d
        LEFT JOIN retention_focus saved ON saved.device_id=d.id
        CROSS JOIN LATERAL (SELECT body,project FROM events WHERE device_id=d.id AND kind='focus' AND ts<$2
            AND (saved.device_id IS NULL OR ts>=saved.checkpoint_ts) ORDER BY ts DESC,seq DESC LIMIT 1) e
        WHERE d.user_id=$1
        ON CONFLICT(device_id) DO UPDATE SET checkpoint_ts=EXCLUDED.checkpoint_ts,class=EXCLUDED.class,project=EXCLUDED.project",
        &[&uid, &raw_cutoff],
    )
    .await?;
    tx.execute(
        "UPDATE retention_focus f SET checkpoint_ts=$2 FROM devices d WHERE f.device_id=d.id AND d.user_id=$1 AND f.checkpoint_ts<$2",
        &[&uid, &raw_cutoff],
    )
    .await?;
    tx.execute("DELETE FROM events e USING devices d WHERE e.device_id=d.id AND d.user_id=$1 AND e.ts<$2", &[&uid, &raw_cutoff]).await?;
    for table in ["spans", "agent_spans"] {
        tx.execute(&format!("DELETE FROM {table} WHERE user_id=$1 AND end_ts<=$2"), &[&uid, &cutoff]).await?;
        tx.execute(&format!("UPDATE {table} SET start_ts=$2 WHERE user_id=$1 AND start_ts<$2 AND end_ts>$2"), &[&uid, &cutoff]).await?;
    }
    tx.execute("DELETE FROM heartbeats WHERE user_id=$1 AND time<$2", &[&uid, &cutoff]).await?;
    tx.execute("DELETE FROM commits WHERE user_id=$1 AND ts<$2", &[&uid, &cutoff]).await?;
    tx.execute("DELETE FROM user_days WHERE user_id=$1 AND day<$2", &[&uid, &day]).await?;
    tx.execute("DELETE FROM user_tool_days WHERE user_id=$1 AND day<$2", &[&uid, &day]).await?;
    // Reconcile the boundary day after trimming; preserve later summaries without replaying all history.
    credit::rebuild_days(tx, uid, tz, credit::local_day(tz, cutoff), credit::local_day(tz, cutoff)).await?;
    tx.execute("UPDATE users SET retained_from=$2,retention_checked_at=now() WHERE id=$1", &[&uid, &cutoff]).await?;
    if cutoff > previous {
        audit::log(tx, Some(uid), "privacy.retention_prune", Some(uid), json!({"retention_days":days,"retained_from":cutoff})).await?;
    }
    Ok(())
}

async fn settings(st: &St, uid: i64) -> Res<Value> {
    let db = st.pool.get().await?;
    let r = db.query_one("SELECT retention_days,retained_from FROM users WHERE id=$1", &[&uid]).await?;
    Ok(json!({"retention_days":r.get::<_,i32>(0),"choices":CHOICES,"retained_from":r.get::<_,f64>(1),"replay_context_days":2,
        "description":"Visible history expires after the selected number of calendar days. Up to two additional days of private event metadata and one derived focus checkpoint per device are retained solely to replay the boundary correctly. The checkpoint keeps a focus class and opaque project ID, not the expired event or its original time. Increasing retention cannot restore deleted history. Device chain cursors remain so uploads continue. Submitted packets have a separate 30-day access grant; packet content is removed 60 days after that grant expires. Acceptance revisions remain until account deletion; audit detail is scrubbed on deletion. Restricted moderation decisions and notes may be retained for previously reviewed or banned accounts to prevent abuse. Backups expire under the operator's documented backup policy."}))
}
pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    evidence::response(
        async {
            let s = evidence::signed(s)?;
            settings(&st, s.user.id).await
        }
        .await,
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    csrf: String,
    retention_days: i32,
}
pub async fn set(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(f): Json<Set>) -> Response {
    evidence::response(
        async {
            let s = evidence::signed(s)?;
            s.check_csrf(&f.csrf)?;
            if !CHOICES.contains(&f.retention_days) {
                return Err(err(axum::http::StatusCode::BAD_REQUEST, "choose 30, 90, 180 or 365 days"));
            }
            let mut db = st.pool.get().await?;
            let tx = db.transaction().await?;
            tx.query("SELECT id FROM devices WHERE user_id=$1 ORDER BY id FOR UPDATE", &[&s.user.id]).await?;
            tx.execute("UPDATE users SET retention_days=$2 WHERE id=$1", &[&s.user.id, &f.retention_days]).await?;
            prune(&tx, s.user.id).await?;
            audit::log(&tx, Some(s.user.id), "privacy.retention_change", Some(s.user.id), json!({"retention_days":f.retention_days})).await?;
            tx.commit().await?;
            drop(db);
            st.boards.invalidate().await;
            settings(&st, s.user.id).await
        }
        .await,
    )
}

pub async fn cleanup(st: &St) -> anyhow::Result<()> {
    let rows=st.pool.get().await?.query("SELECT id FROM users WHERE retention_checked_at IS NULL OR retention_checked_at<now()-interval '24 hours' ORDER BY retention_checked_at NULLS FIRST,id LIMIT 1000",&[]).await?;
    for r in rows {
        let uid: i64 = r.get(0);
        let mut db = st.pool.get().await?;
        let tx = db.transaction().await?;
        tx.query("SELECT id FROM devices WHERE user_id=$1 ORDER BY id FOR UPDATE", &[&uid]).await?;
        prune(&tx, uid).await?;
        tx.commit().await?;
    }
    let db = st.pool.get().await?;
    db.execute("UPDATE evidence_packets SET status='expired' WHERE status IN ('draft','submitted') AND expires_at<=now()", &[]).await?;
    db.execute("UPDATE evidence_packets SET snapshot='{}'::jsonb WHERE expires_at<now()-interval '60 days' AND snapshot<>'{}'::jsonb", &[]).await?;
    st.boards.invalidate().await;
    Ok(())
}
