//! Uploads from paired devices. What lands here becomes the credited hours Hack Club programs read.

use std::collections::{HashMap, HashSet};

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use deadpool_postgres::GenericClient;
use parallax_core::health::CLOCK_SECS;
use parallax_core::credit::{PAUSE_MAX_SECS, TRACKING_OFF_UNTIL};
use parallax_core::event::{
    verify_chain, MAX_CHANGES, MAX_PATH_LEN, TEXT_BLOCKS_MAX, TEXT_BLOCK_WORDS_MAX, TEXT_KEY_LEN,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::aliases;
use crate::api::device;
use crate::credit;
use crate::intake::{self, Capped};
use crate::limits::{self, Bucket};
use crate::live;
use crate::receipts;
use crate::util::{err, hash, now, Res};
use crate::St;

const MAX_BATCH: usize = 5000;
pub const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_PROJECTS_PER_BATCH: usize = 1000;
const MAX_REPLY_WORDS: u64 = 100_000;
pub(crate) const FUTURE_SECS: f64 = 300.0;
const MAX_EVENT_BYTES: usize = 256 * 1024;
const GIT_DATE_SLACK: f64 = 86_400.0;
const VIA: [&str; 7] = ["commit", "amend", "cherry_pick", "revert", "rebase", "arrived", "unknown"];

#[derive(Deserialize)]
pub struct Upload {
    events: Capped<Value, MAX_BATCH>,
}

struct Row {
    ts: f64,
    kind: String,
    project: Option<String>,
}

struct CommitRow {
    project: String,
    sha: String,
    ts: f64,
    files: i32,
    added: i32,
    removed: i32,
    authored_at: Option<i64>,
    committed_at: Option<i64>,
    via: Option<String>,
    changes: Option<Value>,
    not_before: Option<f64>,
}

fn bad(error: &str, index: usize) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": error, "index": index }))).into_response()
}

pub(crate) fn heartbeat_entity_hash(project: Option<&str>, path: Option<&str>) -> String {
    hash(&format!("{}\0{}", project.unwrap_or_default(), path.unwrap_or_default()))
}

fn client_fields_error(v: &Value, ts: f64, limit: f64) -> Option<&'static str> {
    let kind = v.get("kind").and_then(Value::as_str)?;
    match kind {
        "heartbeat" => {
            let at = v.get("at").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0 && *t <= limit);
            at.is_none().then_some("bad_heartbeat_ts")
        }
        "pause" => {
            let until = v.get("until").and_then(Value::as_f64).filter(|t| t.is_finite());
            // Tracking off is written as a pause with no deadline. A refused batch would stop the device from syncing for good.
            let fits = |t: &f64| *t > ts && (*t <= ts + PAUSE_MAX_SECS || *t == TRACKING_OFF_UNTIL);
            until.filter(fits).is_none().then_some("bad_pause_until")
        }
        "answered" => {
            let asked = v.get("asked").and_then(Value::as_f64).filter(|t| t.is_finite());
            asked.filter(|t| *t > 0.0 && *t < ts).is_none().then_some("bad_asked")
        }
        "reply_done" => v
            .get("reply_words")
            .and_then(Value::as_u64)
            .filter(|words| *words <= MAX_REPLY_WORDS)
            .is_none()
            .then_some("bad_count"),
        "back" => {
            let since = v.get("since").and_then(Value::as_f64).filter(|t| t.is_finite());
            since.filter(|t| *t > 0.0 && *t < ts).is_none().then_some("bad_since")
        }
        "screen_text" => (!text_blocks_fit(v)).then_some("bad_blocks"),
        _ => None,
    }
}

/// No blocks, or at most as many as a tracker writes, each with a key and a count the rule reads.
fn text_blocks_fit(v: &Value) -> bool {
    let fits = |b: &Value| {
        let key = b.get("key").and_then(Value::as_str);
        key.is_some_and(|k| k.len() == TEXT_KEY_LEN && k.bytes().all(|c| c.is_ascii_hexdigit()))
            && b.get("words").and_then(Value::as_u64).is_some_and(|w| w <= u64::from(TEXT_BLOCK_WORDS_MAX))
    };
    match v.get("blocks") {
        None => true,
        Some(blocks) => blocks.as_array().is_some_and(|l| l.len() <= TEXT_BLOCKS_MAX && l.iter().all(fits)),
    }
}

fn project_id(s: &str) -> Option<String> {
    Some(s.chars().filter(|c| !c.is_control()).take(200).collect::<String>()).filter(|p| !p.is_empty())
}

fn git_date(v: &Value, key: &str, limit: f64) -> Option<i64> {
    v.get(key).and_then(Value::as_i64).filter(|t| *t > 0 && *t as f64 <= limit)
}

fn clean_changes(v: &Value) -> Option<Value> {
    let list = v.get("changes")?.as_array()?;
    let kept: Vec<Value> = list
        .iter()
        .filter_map(|c| {
            let path: String = c.get("path")?.as_str()?.chars().filter(|ch| !ch.is_control()).collect();
            if path.is_empty() || path.len() > MAX_PATH_LEN {
                return None;
            }
            let lines = |k: &str| c.get(k)?.as_u64().map(|x| x.min(i32::MAX as u64));
            Some(json!({ "path": path, "added": lines("added")?, "removed": lines("removed")? }))
        })
        .take(MAX_CHANGES)
        .collect();
    (!kept.is_empty()).then_some(Value::Array(kept))
}

/// Postgres can't keep a NUL inside JSON text.
fn has_nul(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains('\0'),
        Value::Array(a) => a.iter().any(has_nul),
        Value::Object(m) => m.iter().any(|(k, v)| k.contains('\0') || has_nul(v)),
        _ => false,
    }
}

pub fn repo_url(project: &str) -> Option<String> {
    let parts: Vec<&str> = project.split('/').collect();
    let plain = |s: &&str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if !parts.iter().all(plain) {
        return None;
    }
    match parts.len() {
        2 => Some(format!("https://github.com/{project}")),
        3 if parts[0].contains('.') => Some(format!("https://{project}")),
        _ => None,
    }
}

/// The oldest turn a client sends is 14 days back. An upload dated further behind what its device already sent makes
/// the server work through that much history again, so a device gets to do it only a few times (`Bucket::Rewind`).
const REWIND_SECS: f64 = 16.0 * 86_400.0;

pub async fn upload(State(st): State<St>, request: Request) -> Res<Response> {
    let h = request.headers().clone();
    // This guard is before every event, project, heartbeat, and credit write. It leaves already-accepted rows
    // and their materialized totals unchanged; W1 keeps historical dashboard totals on their original terms.
    let update = |dev: &device::Device| {
        crate::agent_version::needs_update(dev.client_version.as_deref(), st.config.min_agent_version.as_deref()).then(|| {
            (StatusCode::UPGRADE_REQUIRED, Json(json!({
                "error": "update_required",
                "min_version": st.config.min_agent_version,
                "latest_version": st.config.latest_agent_version,
                "update_command": "parallax update",
            }))).into_response()
        })
    };
    let accepted = match intake::receive::<Upload>(&st, request, MAX_BODY, "", update).await {
        Ok(accepted) => accepted,
        Err(refusal) => return Ok(refusal),
    };
    let (dev, up, size) = (&accepted.device, &accepted.data, accepted.bytes);
    let version = device::client_version(&h).or(dev.client_version.as_deref().map(str::to_string));
    if up.events.over {
        return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "at most 5000 events per request"));
    }
    let events = &up.events.items;
    let lines: Vec<String> = events.iter().map(Value::to_string).collect();
    if let Some(i) = lines.iter().position(|l| l.len() > MAX_EVENT_BYTES) {
        return Ok(bad("too_big", i));
    }
    if let Some(i) = events.iter().position(has_nul) {
        return Ok(bad("bad_text", i));
    }
    if let Err(b) = verify_chain(lines.iter().map(String::as_str), None) {
        return Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": "bad_hash", "index": b.line - 1, "reason": b.reason })))
            .into_response());
    }
    let limit = now() + FUTURE_SECS;
    let mut rows = Vec::with_capacity(events.len());
    let mut distinct_projects = HashSet::new();
    for (i, v) in events.iter().enumerate() {
        let Some(ts) = v.get("ts").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0 && *t <= limit) else {
            // A clock this far ahead has every upload refused. Keep by how much, so the person can be told.
            if let Some(ts) = v.get("ts").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > limit) {
                st.pool.get().await?.execute("UPDATE devices SET clock_ahead_s = $2 WHERE id = $1", &[&dev.id, &(ts - now())]).await?;
            }
            return Ok(bad("bad_ts", i));
        };
        if let Some(error) = client_fields_error(v, ts, limit) {
            return Ok(bad(error, i));
        }
        let kind: String = v.get("kind").and_then(Value::as_str).unwrap_or("").chars().take(32).collect();
        let project = v.get("project").and_then(Value::as_str).and_then(project_id);
        if let Some(project) = project.as_ref() {
            distinct_projects.insert(project.clone());
            if distinct_projects.len() > MAX_PROJECTS_PER_BATCH {
                return Ok(bad("too_many_projects", i));
            }
        }
        rows.push(Row { ts, kind, project });
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The user row before the device row, as everywhere: storing credit writes rows of the user's other devices, which
    // locks each of those rows a little, so one upload must not hold its device while it waits for another's user lock.
    credit::lock_user(&tx, dev.user_id).await?;
    let erased = crate::history::load(&*tx, dev.user_id).await?;
    let r = tx
        .query_opt("SELECT head, event_count, last_event_ts FROM devices WHERE id = $1 AND revoked_at IS NULL FOR UPDATE", &[&dev.id])
        .await?
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "unknown or revoked device token"))?;
    let (head, count, last_ts): (Option<String>, i64, Option<f64>) = (r.get(0), r.get(1), r.get(2));
    if events.is_empty() {
        return Ok(Json(json!({ "accepted": 0, "last_hash": head })).into_response());
    }
    let first_prev = events[0].get("prev").and_then(Value::as_str).unwrap_or("").to_string();
    if count > 0 && head.as_deref() != Some(first_prev.as_str()) {
        return Ok((StatusCode::CONFLICT, Json(json!({ "error": "chain_mismatch", "last_hash": head }))).into_response());
    }
    let (lo, hi) = rows.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), r| (lo.min(r.ts), hi.max(r.ts)));
    if lo < last_ts.unwrap_or(hi) - REWIND_SECS {
        limits::check(&st, Bucket::Rewind, &dev.id.to_string())?;
    }

    let Ok(n) = i64::try_from(rows.len()) else {
        return Ok(bad("seq_overflow", 0));
    };
    let Some(first_seq) = count.checked_add(1) else {
        return Ok(bad("seq_overflow", 0));
    };
    let Some(last_seq) = count.checked_add(n) else {
        return Ok(bad("seq_overflow", 0));
    };
    if count < 0 || first_seq <= 0 {
        return Ok(bad("seq_overflow", 0));
    }
    let seqs: Vec<i64> = (first_seq..=last_seq).collect();
    let ts: Vec<f64> = rows.iter().map(|r| r.ts).collect();
    let kinds: Vec<&str> = rows.iter().map(|r| r.kind.as_str()).collect();
    let projects: Vec<Option<&str>> = rows.iter().map(|r| r.project.as_deref()).collect();
    tx.execute(
        "INSERT INTO events (device_id, seq, ts, kind, project, body)
         SELECT $1, * FROM UNNEST($2::bigint[], $3::float8[], $4::text[], $5::text[], $6::jsonb[])",
        &[&dev.id, &seqs, &ts, &kinds, &projects, events],
    )
    .await?;

    let new_head = events.last().and_then(|v| v.get("hash")).and_then(Value::as_str).map(str::to_string);
    let backends = events.iter().rev().find(|v| v.get("kind").and_then(Value::as_str) == Some("backends")).map(|v| {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(|x| x.chars().take(32).collect::<String>());
        json!({ "focus": s("focus"), "idle": s("idle") })
    });
    tx.execute(
        "UPDATE devices SET head = $2, event_count = event_count + $3, anchor = COALESCE(anchor, $4), last_seen_at = now(),
            client_version = COALESCE($5, client_version), backends = COALESCE($6, backends),
            first_event_ts = LEAST(first_event_ts, $7), last_event_ts = GREATEST(last_event_ts, $8), clock_ahead_s = $9
         WHERE id = $1",
        &[&dev.id, &new_head, &n, &first_prev, &version, &backends, &lo, &hi, &Some(hi - now()).filter(|s| *s >= CLOCK_SECS)],
    )
    .await?;

    let mut seen: HashMap<&str, (f64, f64)> = HashMap::new();
    for r in rows.iter().filter(|r| !erased.gone(r.ts, r.project.as_deref())) {
        if let Some(p) = r.project.as_deref() {
            let e = seen.entry(p).or_insert((r.ts, r.ts));
            e.0 = e.0.min(r.ts);
            e.1 = e.1.max(r.ts);
        }
    }
    if !seen.is_empty() {
        // Serialize this default with profile saves so a racing upload sees the preference before or after the save.
        let hide_new_projects: bool = tx
            .query_one("SELECT hide_projects FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&dev.user_id])
            .await?
            .get(0);
        let project_ids: Vec<&str> = seen.keys().copied().collect();
        let project_urls: Vec<Option<String>> = project_ids.iter().map(|p| repo_url(p)).collect();
        let first_seen: Vec<f64> = project_ids.iter().map(|p| seen.get(*p).unwrap().0).collect();
        let last_seen: Vec<f64> = project_ids.iter().map(|p| seen.get(*p).unwrap().1).collect();
        tx.execute(
            "INSERT INTO projects (user_id, id, repo_url, hidden, first_seen, last_seen)
             SELECT $1, id, repo_url, $6, first_seen, last_seen
             FROM UNNEST($2::text[], $3::text[], $4::float8[], $5::float8[]) AS x(id, repo_url, first_seen, last_seen)
             ON CONFLICT (user_id, id) DO UPDATE SET first_seen = LEAST(projects.first_seen, EXCLUDED.first_seen),
                last_seen = GREATEST(projects.last_seen, EXCLUDED.last_seen)",
            &[&dev.user_id, &project_ids, &project_urls, &first_seen, &last_seen, &hide_new_projects],
        )
        .await?;
    }
    // First seen wins, except the device that made a commit replaces a sighting pulled onto another device that uploaded first.
    let date_limit = now() + GIT_DATE_SLACK;
    let mut commits = Vec::<CommitRow>::new();
    let mut commit_indices = HashMap::<(String, String), usize>::new();
    for (v, r) in events.iter().zip(&rows) {
        if r.kind != "commit" || erased.gone(r.ts, r.project.as_deref()) {
            continue;
        }
        let (Some(project), Some(sha)) = (r.project.as_deref(), v.get("sha").and_then(Value::as_str)) else { continue };
        let sha = sha.to_ascii_lowercase();
        if !(7..=64).contains(&sha.len()) || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let num = |k: &str| v.get(k).and_then(Value::as_u64).map_or(0, |x| x.min(i32::MAX as u64) as i32);
        let via = v.get("via").and_then(Value::as_str).filter(|x| VIA.contains(x));
        let row = CommitRow {
            project: project.to_string(),
            sha,
            ts: r.ts,
            files: num("files"),
            added: num("added"),
            removed: num("removed"),
            authored_at: git_date(v, "authored", date_limit),
            committed_at: git_date(v, "committed", date_limit),
            via: via.map(str::to_string),
            changes: clean_changes(v),
            not_before: v.get("not_before").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0 && *t <= r.ts),
        };
        let key = (row.project.clone(), row.sha.clone());
        if let Some(index) = commit_indices.get(&key).copied() {
            if commits[index].via.as_deref() == Some("arrived") && row.via.as_deref().is_some_and(|v| v != "arrived") {
                commits[index] = row;
            }
        } else {
            commit_indices.insert(key, commits.len());
            commits.push(row);
        }
    }
    if !commits.is_empty() {
        let projects: Vec<&str> = commits.iter().map(|r| r.project.as_str()).collect();
        let shas: Vec<&str> = commits.iter().map(|r| r.sha.as_str()).collect();
        let times: Vec<f64> = commits.iter().map(|r| r.ts).collect();
        let files: Vec<i32> = commits.iter().map(|r| r.files).collect();
        let added: Vec<i32> = commits.iter().map(|r| r.added).collect();
        let removed: Vec<i32> = commits.iter().map(|r| r.removed).collect();
        let authored_at: Vec<Option<i64>> = commits.iter().map(|r| r.authored_at).collect();
        let committed_at: Vec<Option<i64>> = commits.iter().map(|r| r.committed_at).collect();
        let via: Vec<Option<&str>> = commits.iter().map(|r| r.via.as_deref()).collect();
        let changes: Vec<Option<Value>> = commits.iter().map(|r| r.changes.clone()).collect();
        let not_before: Vec<Option<f64>> = commits.iter().map(|r| r.not_before).collect();
        tx.execute(
            "INSERT INTO commits (user_id, project, sha, ts, files, added, removed, device_id, authored_at, committed_at, via, changes, not_before)
             SELECT $1, project, sha, ts, files, added, removed, $2, authored_at, committed_at, via, changes, not_before
             FROM UNNEST($3::text[], $4::text[], $5::float8[], $6::int4[], $7::int4[], $8::int4[], $9::bigint[], $10::bigint[], $11::text[], $12::jsonb[], $13::float8[])
             AS x(project, sha, ts, files, added, removed, authored_at, committed_at, via, changes, not_before)
             ON CONFLICT (user_id, project, sha) DO UPDATE SET ts = EXCLUDED.ts, files = EXCLUDED.files, added = EXCLUDED.added,
                removed = EXCLUDED.removed, device_id = EXCLUDED.device_id, authored_at = EXCLUDED.authored_at,
                committed_at = EXCLUDED.committed_at, via = EXCLUDED.via, changes = EXCLUDED.changes, not_before = EXCLUDED.not_before,
                received_at = now()
             WHERE commits.via = 'arrived' AND EXCLUDED.via IS NOT NULL AND EXCLUDED.via <> 'arrived'",
            &[&dev.user_id, &dev.id, &projects, &shas, &times, &files, &added, &removed, &authored_at, &committed_at, &via, &changes, &not_before],
        )
        .await?;
    }
    store_heartbeats(&tx, dev.user_id, events, &rows, limit, &erased).await?;

    credit::recompute_device(&tx, dev.id, dev.user_id, lo, hi).await?;
    let moves: Vec<(String, String, f64)> = events
        .iter()
        .zip(&rows)
        .filter(|(_, r)| r.kind == "project_alias" && !erased.gone(r.ts, r.project.as_deref()))
        .filter_map(|(v, r)| Some((v.get("from")?.as_str().and_then(project_id)?, r.project.clone()?, r.ts)))
        .filter(|(from, to, _)| from != to)
        .collect();
    let have: i64 = if moves.is_empty() {
        0
    } else {
        tx.query_one("SELECT count(*) FROM project_links WHERE user_id = $1", &[&dev.user_id]).await?.get(0)
    };
    // A device sending thousands of moves is broken or hostile, and every refresh reads all of a user's links.
    let moves = &moves[..moves.len().min((aliases::MAX_LINKS - have).max(0) as usize)];
    if !moves.is_empty() {
        aliases::link(&tx, dev.user_id, moves, "device").await?;
        if aliases::refresh(&tx, dev.user_id).await? {
            let tz = credit::lock_user(&tx, dev.user_id).await?;
            credit::rebuild_all(&tx, dev.user_id, tz).await?;
        }
    }
    // Deleted events are read with the rest, so that what surrounds them counts as it did, and then not kept.
    if !erased.is_empty() {
        let gone: Vec<i64> = seqs.iter().zip(&rows).filter(|(_, r)| erased.gone(r.ts, r.project.as_deref())).map(|(s, _)| *s).collect();
        tx.execute("DELETE FROM events WHERE device_id = $1 AND seq = ANY($2)", &[&dev.id, &gone]).await?;
    }
    let receipt = receipts::record(&tx, &st.config, dev.id, first_seq, events, new_head.as_deref().unwrap_or_default()).await?;
    intake::charge(&tx, &st, dev.user_id, events.len(), size).await?;
    tx.commit().await?;
    live::publish(&st, dev.user_id);
    let mut answer = json!({ "accepted": n, "last_hash": new_head });
    if let Some(receipt) = receipt {
        answer["receipt"] = json!(receipt);
    }
    Ok(Json(answer).into_response())
}

/// The public keys receipts and claims are signed with, the current one first.
pub async fn keys(State(st): State<St>) -> Response {
    Json(json!({ "keys": st.config.published_keys(), "signing": st.config.server_key.is_some() })).into_response()
}

async fn store_heartbeats(tx: &impl GenericClient, user_id: i64, events: &[Value], rows: &[Row], limit: f64, erased: &crate::history::Erased) -> Res<()> {
    let text = |v: &Value, k: &str| {
        let s: String = v.get(k)?.as_str()?.chars().filter(|c| !c.is_control()).take(200).collect();
        (!s.is_empty()).then_some(s)
    };
    let (mut time, mut entity, mut project, mut language, mut editor, mut category, mut write) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (v, r) in events.iter().zip(rows).filter(|(_, r)| r.kind == "heartbeat") {
        let Some(at) = v.get("at").and_then(Value::as_f64).filter(|t| t.is_finite() && *t > 0.0 && *t <= limit) else {
            continue;
        };
        if erased.gone(at, r.project.as_deref()) {
            continue;
        }
        time.push(at);
        entity.push(heartbeat_entity_hash(r.project.as_deref(), text(v, "path").as_deref()));
        project.push(r.project.clone());
        language.push(text(v, "language"));
        editor.push(text(v, "editor"));
        category.push(text(v, "category"));
        write.push(v.get("write").and_then(Value::as_bool).unwrap_or(false));
    }
    if !time.is_empty() {
        tx.execute(
            "INSERT INTO heartbeats (user_id, time, entity_hash, project, language, editor, category, is_write)
             SELECT $1, * FROM UNNEST($2::float8[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::bool[])
             ON CONFLICT DO NOTHING",
            &[&user_id, &time, &entity, &project, &language, &editor, &category, &write],
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{client_fields_error, repo_url};

    /// A server that predates a kind takes it the same way: it checks only the kinds it knows.
    #[test]
    fn evidence_kinds_pass_the_upload_checks() {
        for event in [
            serde_json::json!({ "kind": "diff_review", "seconds": 8, "lines": 4 }),
            serde_json::json!({ "kind": "tool_run", "tool": "test", "exit": "ok", "seconds": 1 }),
            serde_json::json!({ "kind": "note" }),
        ] {
            assert_eq!(client_fields_error(&event, 1_700_000_000.0, 1_700_000_300.0), None, "{event}");
        }
    }

    /// A newer tracker's category must not hold up its uploads.
    #[test]
    fn window_kind_passes_the_upload_checks_whatever_its_category() {
        use parallax_core::event::{Category, Event, Kind};
        for (category, read) in [("video", Some(Category::Video)), ("a_later_one", Some(Category::Unknown))] {
            let event = serde_json::json!({ "v": 1, "ts": 1_700_000_000.0, "kind": "window_kind", "category": category });
            assert_eq!(client_fields_error(&event, 1_700_000_000.0, 1_700_000_300.0), None, "{event}");
            let parsed: Event = serde_json::from_value(event).unwrap();
            assert_eq!(parsed.kind, Kind::WindowKind { category: read });
        }
        let ended = serde_json::json!({ "kind": "window_kind" });
        assert_eq!(client_fields_error(&ended, 1_700_000_000.0, 1_700_000_300.0), None);
    }

    #[test]
    fn repo_urls() {
        assert_eq!(repo_url("example/parallax").as_deref(), Some("https://github.com/example/parallax"));
        assert_eq!(repo_url("gitlab.com/a/b").as_deref(), Some("https://gitlab.com/a/b"));
        assert_eq!(repo_url("my-folder"), None);
        assert_eq!(repo_url("a/b c"), None);
    }
}
