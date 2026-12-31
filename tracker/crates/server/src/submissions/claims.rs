//! Signed claims (`docs/claims.md`): the record behind some projects and dates, frozen once. Later counting and cuts
//! leave it alone. Claims made for the submissions of the old review desk are kept, and their owner can still fetch them.

use axum::extract::{Path, Query, State};
use axum::response::Response;
use chrono::NaiveDate;
use parallax_core::claim::{self, Signed};
use parallax_core::event::canonical_text;
use parallax_core::Interval;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio_postgres::Transaction;

use super::{ms, not_found, time, Stretch};
use crate::api::app::{reply, signed};
use crate::api::stats::carved;
use crate::auth::MaybeSignedIn;
use crate::receipts;
use crate::util::{now, Res};
use crate::St;

/// What a claim says about the record behind some stretches, and the chain records its `chains_hash` commits to.
async fn stood_behind(
    tx: &Transaction<'_>,
    user_id: i64,
    tz: chrono_tz::Tz,
    (start, end): Interval,
    stretches: &[Stretch],
) -> Res<(Map<String, Value>, String)> {
    let held = time::intervals(stretches);
    let spans = carved(tx, user_id, start, end).await?;
    let rules: Vec<String> = tx
        .query(
            "SELECT DISTINCT rule FROM spans WHERE user_id = $1 AND start_ts < $3 AND end_ts > $2 ORDER BY 1",
            &[&user_id, &start, &end],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut devices: Vec<i64> = spans
        .iter()
        .filter(|s| held.iter().any(|&(a, b)| s.start < b && s.end > a))
        .map(|s| s.device_id)
        .collect();
    devices.sort_unstable();
    devices.dedup();
    let chains: Vec<Value> = tx
        .query(
            "SELECT d.id, d.head, d.event_count, r.at_ms, r.nonce, r.events, r.head, r.key_id, r.sig
             FROM devices d LEFT JOIN LATERAL (SELECT * FROM receipts r WHERE r.device_id = d.id ORDER BY r.events DESC LIMIT 1) r ON TRUE
             WHERE d.id = ANY($1) ORDER BY d.id",
            &[&devices],
        )
        .await?
        .iter()
        .map(|r| {
            let receipt = r.get::<_, Option<i64>>(3).map(|at_ms| {
                json!({
                    "key_id": r.get::<_, &str>(7), "device": r.get::<_, i64>(0), "head": r.get::<_, &str>(6), "at_ms": at_ms,
                    "events": r.get::<_, i64>(5), "nonce": r.get::<_, &str>(4), "sig": r.get::<_, &str>(8),
                })
            });
            json!({ "device": r.get::<_, i64>(0), "head": r.get::<_, Option<String>>(1), "events": r.get::<_, i64>(2), "receipt": receipt })
        })
        .collect();
    let chains = canonical_text(&Value::Array(chains));
    let spans_said: Vec<Value> = stretches
        .iter()
        .map(|s| json!({ "start_ms": ms(s.start), "end_ms": ms(s.end), "kind": s.kind, "project": s.project }))
        .collect();
    let days: Vec<Value> = time::by_day(tz, stretches)
        .iter()
        .map(|(day, (secs, _))| json!({ "day": day.to_string(), "secs": secs.floor() as i64 }))
        .collect();
    let written = receipts::written(tx, &spans, &held).await?;
    let mut out = Map::new();
    out.insert("rules".into(), json!(rules));
    out.insert("spans".into(), json!(spans_said));
    out.insert("days".into(), json!(days));
    out.insert("chains_hash".into(), json!(claim::hash(&chains)));
    out.insert("written".into(), json!(written));
    Ok((out, chains))
}

fn signed_text(st: &St, mut said: Map<String, Value>, record: Map<String, Value>) -> Signed {
    said.extend(record);
    claim::freeze(&Value::Object(said), st.config.server_key.as_ref())
}

/// A claim a program asks for about a person's projects and dates, with no submission behind it.
pub(super) struct Asked<'a> {
    pub program_id: i64,
    pub program: &'a str,
    pub user_id: i64,
    pub username: &'a str,
    pub tz: chrono_tz::Tz,
    pub range: Interval,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub projects: &'a [String],
    pub stretches: &'a [Stretch],
    pub external_ref: &'a str,
    pub request_hash: &'a str,
    pub claimed_secs: Option<i64>,
    pub settled: bool,
}

/// Freezes it and gives the new claim's id.
pub(super) async fn freeze_asked(st: &St, tx: &Transaction<'_>, a: &Asked<'_>) -> Res<i64> {
    let (record, chains) = stood_behind(tx, a.user_id, a.tz, a.range, a.stretches).await?;
    let Value::Object(said) = json!({
        "type": claim::TYPE, "server": st.config.public_url, "program": a.program, "external_ref": a.external_ref,
        "participant": { "id": a.user_id, "username": a.username }, "made_at_ms": ms(now()), "timezone": a.tz.name(),
        "from": a.from.to_string(), "to": a.to.to_string(), "projects": a.projects, "claimed_secs": a.claimed_secs,
        "counted_secs": time::secs(a.stretches), "final": a.settled,
    }) else {
        unreachable!("an object was written")
    };
    let frozen = signed_text(st, said, record);
    let row = tx
        .query_one(
            "INSERT INTO claims (program_id, user_id, external_ref, request_hash, body, hash, key_id, sig, chains)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
            &[&a.program_id, &a.user_id, &a.external_ref, &a.request_hash, &frozen.claim, &frozen.hash, &frozen.key_id,
              &frozen.signature, &chains],
        )
        .await?;
    Ok(row.get(0))
}

#[derive(Deserialize)]
pub struct Round {
    round: Option<i32>,
}

/// The participant's own claim for a submission they sent to the old review desk, the latest round unless told.
pub async fn own(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<i64>, Query(q): Query<Round>) -> Response {
    reply(
        async {
            let user = signed(s)?.user;
            let r = st
                .pool
                .get()
                .await?
                .query_opt(
                    "SELECT c.round, c.body, c.hash, c.key_id, c.sig, c.chains FROM claims c JOIN submissions s ON s.id = c.submission_id
                     WHERE s.id = $1 AND s.user_id = $2 AND c.round = COALESCE($3, c.round) ORDER BY c.round DESC LIMIT 1",
                    &[&id, &user.id, &q.round],
                )
                .await?
                .ok_or_else(not_found)?;
            let mut file = json!({
                "round": r.get::<_, i32>(0), "claim": r.get::<_, String>(1), "hash": r.get::<_, String>(2),
                "key_id": r.get::<_, Option<String>>(3), "signature": r.get::<_, Option<String>>(4),
            });
            if let Some(chains) = r.get::<_, Option<String>>(5) {
                file["chains"] = chains.into();
            }
            Ok(file)
        }
        .await,
    )
}
