//! The frozen claim of each round of a submission (`docs/claims.md`). Made once, in the transaction that takes the
//! submission; later counting, cuts and appeals leave it alone.

use axum::extract::{Path, Query, State};
use axum::response::Response;
use chrono::NaiveDate;
use parallax_core::claim::{self, Signed};
use parallax_core::event::canonical_text;
use parallax_core::{total_secs, Interval};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio_postgres::{GenericClient, Transaction};

use super::{ms, not_found, reply, time, viewed, Stretch, Sub, Viewer};
use crate::api::app::signed;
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

pub(super) async fn freeze(st: &St, tx: &Transaction<'_>, id: i64) -> Res<()> {
    let sub = Sub::load(tx, id).await?.ok_or_else(not_found)?;
    let (record, chains) = stood_behind(tx, sub.user_id, sub.tz, (sub.start, sub.until_sent().1), &sub.stretches).await?;
    let Value::Object(said) = json!({
        "type": claim::TYPE, "server": st.config.public_url, "submission": sub.id, "external_id": sub.external_id,
        "program": sub.slug, "round": sub.round, "participant": { "id": sub.user_id, "username": sub.username },
        "made_at_ms": ms(now()), "timezone": sub.tz.name(), "from": sub.from.to_string(), "to": sub.to.to_string(),
        "claimed_secs": sub.claimed, "counted_secs": sub.counted,
    }) else {
        unreachable!("an object was written")
    };
    let frozen = signed_text(st, said, record);
    tx.execute(
        "INSERT INTO claims (submission_id, round, body, hash, key_id, sig, chains) VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT DO NOTHING",
        &[&sub.id, &sub.round, &frozen.claim, &frozen.hash, &frozen.key_id, &frozen.signature, &chains],
    )
    .await?;
    Ok(())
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

/// The claim of one round, the latest unless told. None for a submission sent before claims were kept.
pub(super) async fn load(c: &impl GenericClient, submission: i64, round: Option<i32>) -> Res<Option<(i32, Signed)>> {
    Ok(c.query_opt(
        "SELECT round, body, hash, key_id, sig, chains FROM claims WHERE submission_id = $1 AND round = COALESCE($2, round)
         ORDER BY round DESC LIMIT 1",
        &[&submission, &round],
    )
    .await?
    .map(|r| (r.get(0), Signed { claim: r.get(1), hash: r.get(2), key_id: r.get(3), signature: r.get(4), chains: r.get(5) })))
}

/// The frozen figures of the current round beside the record as it is now. `current` is what the chosen projects and
/// dates count today, and `counted_now` the figure the desk already shows.
pub(super) async fn compared(c: &impl GenericClient, sub: &Sub, current: &[Stretch], counted_now: i64) -> Res<Option<Value>> {
    let Some((round, frozen)) = load(c, sub.id, Some(sub.round)).await? else { return Ok(None) };
    let claim: Value = serde_json::from_str(&frozen.claim)?;
    let current = time::intervals(current);
    let still: Vec<Interval> = claim["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some((s["start_ms"].as_f64()? / 1000.0, s["end_ms"].as_f64()? / 1000.0)))
        .flat_map(|(a, b)| current.iter().filter_map(move |&(c, d)| (a.max(c) < b.min(d)).then(|| (a.max(c), b.min(d)))))
        .collect();
    let counted = claim["counted_secs"].as_i64().unwrap_or(0);
    let still = total_secs(&still).round() as i64;
    Ok(Some(json!({
        "round": round, "hash": frozen.hash, "signed": frozen.signature.is_some(), "made_ms": claim["made_at_ms"],
        "counted_secs": counted, "still_counted_secs": still.min(counted),
        "differs": still < counted - 1 || (counted_now - counted).abs() > 1,
    })))
}

fn file(round: i32, frozen: Signed) -> Value {
    let mut file = json!({ "round": round, "claim": frozen.claim, "hash": frozen.hash, "key_id": frozen.key_id, "signature": frozen.signature });
    if let Some(chains) = frozen.chains {
        file["chains"] = chains.into();
    }
    file
}

#[derive(Deserialize)]
pub struct Round {
    round: Option<i32>,
}

/// The participant's own.
pub async fn own(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<i64>, Query(q): Query<Round>) -> Response {
    reply(
        async {
            let user = signed(s)?.user;
            let c = st.pool.get().await?;
            c.query_opt("SELECT 1 FROM submissions WHERE id = $1 AND user_id = $2", &[&id, &user.id]).await?.ok_or_else(not_found)?;
            let (round, frozen) = load(&**c, id, q.round).await?.ok_or_else(not_found)?;
            Ok(file(round, frozen))
        }
        .await,
    )
}

/// A reviewer of the program it was sent to, while the participant lets the program look.
pub async fn desk(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    Query(q): Query<Round>,
) -> Response {
    reply(
        async {
            let viewer = Viewer::of(&st, s, &program).await?;
            let mut c = st.pool.get().await?;
            let tx = c.transaction().await?;
            let sub = Sub::load(&*tx, id).await?.filter(|s| viewer.sees(s) && s.connected).ok_or_else(not_found)?;
            viewed(&tx, viewer.id, &sub).await?;
            let (round, frozen) = load(&*tx, id, q.round).await?.ok_or_else(not_found)?;
            tx.commit().await?;
            Ok(file(round, frozen))
        }
        .await,
    )
}

/// The file for the program's server: without the chain records. A claim of the first format had them in its text,
/// so it is not given out.
pub(super) async fn for_program(c: &impl GenericClient, sub: &Sub, round: Option<i32>) -> Res<Option<Value>> {
    let Some((round, mut frozen)) = load(c, sub.id, round).await? else { return Ok(None) };
    if serde_json::from_str::<Value>(&frozen.claim)?["type"] != claim::TYPE {
        return Ok(None);
    }
    frozen.chains = None;
    Ok(Some(file(round, frozen)))
}
