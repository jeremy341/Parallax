//! `GET /api/app/activity`: what happened to the signed-in user's own account, read from `audit_log`.
//!
//! Only rows whose `target_user_id` is the signed-in user are read, and only the actions in `SHOWN`. Each action
//! has its own `describe` arm, and each arm reads only the detail fields it lists. Everything else stays in the
//! table: staff identities and ids, review notes and views, trust changes and their reasons, IP addresses, key
//! prefixes and key names, internal `via` labels, and the username snapshots the deletion trigger writes.
//!
//! A staff review (`review.view`) is shown once per day, as the date only: not who looked, at what, or what time.
//! Trust level changes and their reasons (`trust.set`) are never shown.

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::util::{err, Res};
use crate::St;

const PAGE_DEFAULT: i64 = 20;
const PAGE_MAX: i64 = 50;

/// The only actions a user can see. Anything else in `audit_log` is never selected.
pub const SHOWN: &[&str] = &[
    "editor_key.create",
    "editor_key.rotate",
    "device.retire",
    "project.merge",
    "project.unmerge",
    "role.change",
    "program.read",
    "review.view",
    "api_token.create",
    "api_token.revoke",
    "webhook.create",
    "webhook.delete",
    "proof.on",
    "proof.off",
    "proof.send",
    "proof.view",
    "proof.decide",
    "submission.send",
    "submission.withdraw",
    "submission.appeal",
    "submission.view",
    "submission.decide",
    "app.connect",
    "app.deny",
    "app.token",
    "app.read",
    "app.disconnect",
    "app.disconnect_app",
    "app.disconnect_staff",
    "app.disconnect_program",
    "app.refused",
    "app.replay",
    "app.expire",
];

#[derive(Deserialize)]
pub struct ActivityQ {
    before: Option<String>,
    limit: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    pub at: f64,
    pub action: String,
    pub summary: String,
    pub detail: Value,
}

#[derive(Serialize)]
pub struct ActivityBody {
    pub items: Vec<Item>,
    /// Pass as `before` to get the next, older page. `null` when this is the last page.
    pub next_before: Option<i64>,
}

/// A raw `audit_log` row as the query returns it.
pub struct Row {
    pub id: i64,
    pub at: f64,
    pub action: String,
    pub detail: Value,
    /// The program's display name, when the row names a program that still exists.
    pub program_name: Option<String>,
}

fn text<'a>(detail: &'a Value, key: &str) -> Option<&'a str> {
    detail.get(key).and_then(Value::as_str)
}

fn count(detail: &Value, key: &str) -> Option<i64> {
    detail.get(key).and_then(Value::as_i64)
}

/// What a program read reports as the data it read, by the endpoint name the read API records.
fn data_label(endpoint: Option<&str>) -> &'static str {
    match endpoint {
        Some("stats") => "stats",
        Some("projects") => "project list",
        Some("project") => "project",
        Some("projects_details") => "project details",
        Some("heartbeats_spans") => "activity spans",
        Some("trust_factor") => "trust level",
        Some("submissions") => "submissions",
        Some("lookup") => "account",
        Some("time") => "time totals",
        Some("timeline") => "timeline",
        Some("checks") => "check results",
        Some("pictures") => "pictures",
        Some("claim") => "claim",
        Some("windows") => "window kind totals",
        _ => "data",
    }
}

fn app_name(row: &Row) -> Option<&str> {
    let slug = text(&row.detail, "program")?;
    Some(row.program_name.as_deref().unwrap_or(slug))
}

/// The text and the fields shown for one allowlisted row. `None` for an action outside `SHOWN`, or a row that is
/// missing a field its summary needs; both are left out of the response.
pub fn describe(row: &Row) -> Option<Item> {
    let d = &row.detail;
    let (summary, detail) = match row.action.as_str() {
        "editor_key.create" => ("Editor key created".to_string(), json!({})),
        "editor_key.rotate" => ("Editor key replaced".to_string(), json!({})),
        "device.retire" => {
            let (n, limit) = (count(d, "count")?, count(d, "limit")?);
            (
                format!("{n} computer{} signed out to stay within the limit of {limit}", if n == 1 { "" } else { "s" }),
                json!({ "count": n, "limit": limit }),
            )
        }
        "project.merge" => {
            let (from, into) = (text(d, "from")?, text(d, "into")?);
            (format!("Project {from} merged into {into}"), json!({ "from": from, "into": into }))
        }
        "project.unmerge" => {
            let (from, into) = (text(d, "from")?, text(d, "into")?);
            (format!("Project {from} split from {into}"), json!({ "from": from, "into": into }))
        }
        "role.change" => {
            let (from, to) = (text(d, "from")?, text(d, "to")?);
            (format!("Role changed from {from} to {to}"), json!({ "from": from, "to": to }))
        }
        "review.view" => ("A staff member reviewed your data".to_string(), json!({})),
        "program.read" => {
            let slug = text(d, "program")?;
            let program = row.program_name.as_deref().unwrap_or(slug);
            let data = data_label(text(d, "endpoint"));
            (format!("{program} read your {data}"), json!({ "program": program, "data": data }))
        }
        "api_token.create" => {
            let name = text(d, "name")?;
            (format!("API token {name} created"), json!({ "name": name }))
        }
        "api_token.revoke" => ("API token revoked".to_string(), json!({})),
        "webhook.create" => {
            let host = text(d, "host")?;
            (format!("Webhook to {host} added"), json!({ "host": host }))
        }
        "webhook.delete" => {
            let host = text(d, "host")?;
            (format!("Webhook to {host} deleted"), json!({ "host": host }))
        }
        "proof.on" => ("Proof checks turned on".to_string(), json!({})),
        "proof.off" => ("Proof checks turned off".to_string(), json!({})),
        "proof.send" => ("Pictures sent for a check".to_string(), json!({})),
        "proof.view" | "proof.decide" => {
            let did = if row.action == "proof.view" { "looked at pictures you sent" } else { "answered one of your checks" };
            match app_name(row) {
                Some(program) => (format!("A reviewer of {program} {did}"), json!({ "program": program })),
                None => (format!("A staff member {did}"), json!({})),
            }
        }
        action if action.starts_with("submission.") => {
            let program = app_name(row)?;
            let summary = match action {
                "submission.send" => format!("{program} sent one of your projects for review"),
                "submission.withdraw" => format!("{program} withdrew one of your submissions"),
                "submission.appeal" => format!("{program} sent your appeal"),
                "submission.view" => format!("A reviewer of {program} looked at one of your submissions"),
                "submission.decide" => format!("A reviewer of {program} answered one of your submissions"),
                _ => return None,
            };
            (summary, json!({ "program": program }))
        }
        "app.connect" => {
            let program = app_name(row)?;
            let summary = match d.get("without_page").and_then(Value::as_bool) {
                Some(true) => format!("You signed in to {program} again, with what you allowed before"),
                _ => format!("You authorized {program} to read your hours"),
            };
            (summary, json!({ "program": program }))
        }
        action if action.starts_with("app.") => {
            let program = app_name(row)?;
            let summary = match action {
                "app.deny" => format!("You denied {program}"),
                "app.token" => format!("{program} finished connecting"),
                "app.read" => format!("{program} read your hours"),
                "app.disconnect" => format!("You removed {program}"),
                "app.disconnect_app" => format!("{program} disconnected itself"),
                "app.disconnect_staff" => format!("Parallax staff disconnected {program}"),
                "app.disconnect_program" => format!("{program} changed its return addresses, so it was disconnected"),
                "app.refused" => format!("A sign-in from {program} failed a safety check and was stopped"),
                "app.replay" => format!("{program} was disconnected because its sign-in code was used twice"),
                "app.expire" => format!("{program}'s access ended"),
                _ => return None,
            };
            (summary, json!({ "program": program }))
        }
        _ => return None,
    };
    Some(Item { id: row.id, at: row.at, action: row.action.clone(), summary, detail })
}

fn page_size(raw: Option<&str>) -> Res<i64> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(PAGE_DEFAULT),
        Some(s) => s
            .parse::<i64>()
            .map(|n| n.clamp(1, PAGE_MAX))
            .map_err(|_| err(StatusCode::BAD_REQUEST, "limit must be a whole number")),
    }
}

fn cursor(raw: Option<&str>) -> Res<Option<i64>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => s
            .parse::<i64>()
            .map(Some)
            .map_err(|_| err(StatusCode::BAD_REQUEST, "before must be an id from next_before")),
    }
}

/// Turns one fetched page into the response: at most `limit` items, and a cursor only when older rows exist.
pub fn page(rows: Vec<Row>, limit: i64) -> ActivityBody {
    let more = rows.len() as i64 > limit;
    let kept: Vec<Row> = rows.into_iter().take(limit as usize).collect();
    let next_before = if more { kept.last().map(|r| r.id) } else { None };
    let items = kept.iter().filter_map(describe).collect();
    ActivityBody { items, next_before }
}

async fn activity_body(st: &St, s: Option<Session>, q: ActivityQ) -> Res<ActivityBody> {
    let s = signed(s)?;
    let before = cursor(q.before.as_deref())?;
    let limit = page_size(q.limit.as_deref())?;
    let c = st.pool.get().await?;
    // Reviews collapse to the newest one of each local day, and report when that day began rather than the moment.
    let zone = s.user.tz().name();
    let rows = c
        .query(
            "SELECT a.id,
                    extract(epoch FROM CASE WHEN a.action = 'review.view'
                        THEN date_trunc('day', a.at AT TIME ZONE $5::text) AT TIME ZONE $5::text ELSE a.at END)::float8,
                    a.action, a.detail, p.name
             FROM audit_log a LEFT JOIN programs p ON p.slug = a.detail->>'program'
             WHERE a.target_user_id = $1 AND a.action = ANY($2) AND ($3::bigint IS NULL OR a.id < $3)
               AND (a.action <> 'review.view' OR (a.actor_id IS DISTINCT FROM a.target_user_id AND NOT EXISTS (
                    SELECT 1 FROM audit_log b
                    WHERE b.target_user_id = a.target_user_id AND b.action = 'review.view' AND b.id > a.id
                      AND b.actor_id IS DISTINCT FROM b.target_user_id
                      AND b.at >= date_trunc('day', a.at AT TIME ZONE $5::text) AT TIME ZONE $5::text
                      AND b.at < (date_trunc('day', a.at AT TIME ZONE $5::text) + interval '1 day') AT TIME ZONE $5::text)))
             ORDER BY a.id DESC LIMIT $4",
            &[&s.user.id, &SHOWN, &before, &(limit + 1), &zone],
        )
        .await?;
    let rows = rows
        .iter()
        .map(|r| Row { id: r.get(0), at: r.get(1), action: r.get(2), detail: r.get(3), program_name: r.get(4) })
        .collect();
    Ok(page(rows, limit))
}

pub async fn activity(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<ActivityQ>) -> Response {
    reply(activity_body(&st, s, q).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, action: &str, detail: Value) -> Row {
        Row { id, at: 1_800_000_000.0 + id as f64, action: action.into(), detail, program_name: None }
    }

    #[test]
    fn every_shown_action_has_a_summary_and_hidden_fields_never_appear() {
        let hidden = json!({ "prefix": "kp_secret", "ip": "10.0.0.1", "via": "cli", "actor_username": "staffer", "reason": "private", "note_id": 9 });
        let cases = [
            row(1, "editor_key.create", hidden.clone()),
            row(2, "editor_key.rotate", hidden.clone()),
            row(3, "device.retire", json!({ "count": 2, "limit": 25, "prefix": "kp_x", "ip": "10.0.0.2" })),
            row(4, "project.merge", json!({ "from": "a/b", "into": "c/d", "ip": "10.0.0.3", "actor_username": "staffer" })),
            row(5, "project.unmerge", json!({ "from": "a/b", "into": "c/d", "reason": "x" })),
            row(6, "role.change", json!({ "from": "user", "to": "reviewer", "via": "admin", "actor_username": "boss" })),
            Row { program_name: Some("Stardance".into()), ..row(7, "program.read", json!({ "program": "stardance", "endpoint": "stats", "prefix": "kp_abcdef", "key_id": 3 })) },
        ];
        for r in &cases {
            let item = describe(r).unwrap_or_else(|| panic!("{} has no summary", r.action));
            let text = item.summary.clone() + &item.detail.to_string();
            for secret in ["kp_", "10.0.0", "staffer", "boss", "private", "cli", "\"via\"", "reason", "prefix", "note_id", "key_id", "\"ip\""] {
                assert!(!text.contains(secret), "{} leaks {secret}: {text}", r.action);
            }
        }
        for action in SHOWN {
            let probe = row(1, action, json!({ "from": "x", "into": "y", "to": "z", "count": 1, "limit": 2, "program": "p", "name": "n", "host": "h.example.com", "until": "2027-01-01T00:00:00Z" }));
            assert!(describe(&probe).is_some(), "SHOWN action {action} must be described");
        }
    }

    #[test]
    fn actions_outside_the_allowlist_are_never_described() {
        for action in ["review.note", "trust.set", "admin.view", "account.delete", "program.create", "program.key_create", "program.key_revoke", "editor_key.revoke", ""] {
            assert!(!SHOWN.contains(&action), "{action}");
            assert!(describe(&row(1, action, json!({ "from": "a", "to": "b", "reason": "x" }))).is_none(), "{action}");
        }
    }

    #[test]
    fn a_row_missing_a_field_its_summary_needs_is_dropped() {
        assert!(describe(&row(1, "project.merge", json!({ "from": "a/b" }))).is_none());
        assert!(describe(&row(2, "device.retire", json!({ "limit": 25 }))).is_none());
        assert!(describe(&row(3, "role.change", json!({ "from": "user", "to": 3 }))).is_none());
        assert!(describe(&row(4, "program.read", json!({ "endpoint": "stats" }))).is_none());
    }

    #[test]
    fn program_reads_use_the_program_name_and_a_plain_data_label() {
        let r = Row { program_name: Some("Stardance".into()), ..row(1, "program.read", json!({ "program": "stardance", "endpoint": "heartbeats_spans" })) };
        let item = describe(&r).unwrap();
        assert_eq!(item.summary, "Stardance read your activity spans");
        assert_eq!(item.detail, json!({ "program": "Stardance", "data": "activity spans" }));
        let unknown = describe(&row(2, "program.read", json!({ "program": "gone", "endpoint": "../../x" }))).unwrap();
        assert_eq!(unknown.summary, "gone read your data");
    }

    #[test]
    fn pages_keep_the_cursor_only_when_older_rows_exist() {
        let rows = |ids: &[i64]| ids.iter().map(|&id| row(id, "editor_key.create", json!({}))).collect::<Vec<_>>();
        let first = page(rows(&[9, 8, 7]), 2);
        assert_eq!(first.items.iter().map(|i| i.id).collect::<Vec<_>>(), [9, 8]);
        assert_eq!(first.next_before, Some(8));
        let last = page(rows(&[3, 2]), 2);
        assert_eq!(last.next_before, None);
        assert!(page(Vec::new(), 20).items.is_empty());
    }

    #[test]
    fn page_size_and_cursor_are_bounded_and_validated() {
        assert_eq!(page_size(None).unwrap(), PAGE_DEFAULT);
        assert_eq!(page_size(Some("")).unwrap(), PAGE_DEFAULT);
        assert_eq!(page_size(Some("0")).unwrap(), 1);
        assert_eq!(page_size(Some("100000")).unwrap(), PAGE_MAX);
        assert!(page_size(Some("many")).is_err());
        assert_eq!(cursor(None).unwrap(), None);
        assert_eq!(cursor(Some("42")).unwrap(), Some(42));
        assert!(cursor(Some("1; drop")).is_err());
    }
}
