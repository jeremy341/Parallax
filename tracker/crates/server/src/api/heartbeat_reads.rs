//! Hackatime's heartbeat reads: `my/heartbeats` and `authenticated/heartbeats/latest`. These are times of day, so only
//! the person and an app they gave `read` get them, and an app is never given a hidden project's.

use std::collections::{HashMap, HashSet};

use axum::extract::{Query, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, SecondsFormat};
use parallax_core::{total_secs, union};
use serde_json::{json, Value};

use crate::api::read::{app_caller, app_read, authenticate, bounded, category, parse_time, unauthorized, unprocessable, Caller, P};
use crate::api::stats::{hidden_projects, load_carved};
use crate::util::{bearer, err, now, Res};
use crate::St;

const MAX_TIME: f64 = 253_402_300_799.0;
/// The most heartbeats one answer holds, so that a wide range can't take the server down.
const MAX_LISTED: usize = 100_000;

struct Beat {
    time: f64,
    project: Option<String>,
    language: Option<String>,
    editor: Option<String>,
    branch: Option<String>,
    category: Option<String>,
    is_write: bool,
}

impl Beat {
    /// Nothing is stored for a heartbeat's id, so its time in microseconds stands in.
    fn id(&self) -> i64 {
        (self.time * 1e6) as i64
    }

    fn category(&self) -> &str {
        self.category.as_deref().unwrap_or("coding")
    }

    /// Every field of Hackatime's heartbeat. Parallax keeps no file names, machines or line counts.
    /// An app is not given the branch: its approval page doesn't say so.
    fn full(&self, user_id: i64, app: bool) -> Value {
        let mut v = json!({
            "id": self.id(), "user_id": user_id, "time": self.time, "project": self.project, "language": self.language,
            "editor": self.editor, "branch": self.branch.as_ref().filter(|_| !app), "category": self.category(), "is_write": self.is_write,
            "source_type": "direct_entry", "dependencies": [],
        });
        for empty in [
            "ai_input_tokens", "ai_line_changes", "ai_model", "ai_output_tokens", "ai_prompt_length", "ai_session",
            "ai_subscription_plan", "created_at", "cursorpos", "deleted_at", "entity", "fields_hash",
            "human_line_changes", "ip_address", "ja4_id", "line_additions", "line_deletions", "lineno", "lines",
            "machine", "operating_system", "project_root_count", "type", "updated_at", "user_agent",
        ] {
            v[empty] = Value::Null;
        }
        v
    }
}

/// The newest `limit` heartbeats in the window, newest first, without those of `hidden` projects.
async fn beats(
    st: &St,
    user_id: i64,
    (start, end): (f64, f64),
    hidden: &HashSet<String>,
    editor: Option<&str>,
    limit: usize,
) -> Res<Vec<Beat>> {
    let hidden: Vec<&String> = hidden.iter().collect();
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT h.time, COALESCE(a.canonical, h.project), h.language, h.editor, h.branch, h.category, h.is_write
             FROM heartbeats h LEFT JOIN project_aliases a ON a.user_id = h.user_id AND a.alias = h.project
             WHERE h.user_id = $1 AND h.time >= $2 AND h.time <= $3
               AND (h.project IS NULL OR NOT (h.project = ANY($4) OR COALESCE(a.canonical, h.project) = ANY($4)))
               AND ($5::text IS NULL OR lower(h.editor) = lower($5))
             ORDER BY h.time DESC LIMIT $6",
            &[&user_id, &start.max(0.0), &end.min(MAX_TIME), &hidden, &editor, &(limit as i64)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Beat {
            time: r.get(0),
            project: r.get(1),
            language: r.get(2),
            editor: r.get(3),
            branch: r.get(4),
            category: r.get(5),
            is_write: r.get(6),
        })
        .collect())
}

/// The end of the newest counted time, for a person whose work the Parallax app sees and no editor plugin reports.
async fn last_counted(st: &St, user_id: i64, hidden: &HashSet<String>) -> Res<Option<Beat>> {
    let hidden: Vec<&String> = hidden.iter().collect();
    let c = st.pool.get().await?;
    let row = c
        .query_opt(
            "SELECT s.end_ts, COALESCE(a.canonical, s.project), s.class
             FROM spans s LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
             WHERE s.user_id = $1 AND s.class <> 'agent'
               AND (s.project IS NULL OR NOT (s.project = ANY($2) OR COALESCE(a.canonical, s.project) = ANY($2)))
             ORDER BY s.start_ts DESC LIMIT 1",
            &[&user_id, &hidden],
        )
        .await?;
    Ok(row.map(|r| Beat {
        time: r.get(0),
        project: r.get(1),
        language: None,
        editor: None,
        branch: None,
        category: Some(category(r.get(2)).to_string()),
        is_write: false,
    }))
}

/// The newest heartbeat an editor sent, or the end of the newest counted time if that is later.
pub(crate) async fn latest(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let a = app_caller(&st, &h, &ext, &P(q), "read", false).await?;
    let hidden = hidden_projects(&st, a.user_id).await?;
    let sent = beats(&st, a.user_id, (0.0, MAX_TIME), &hidden, None, 1).await?.pop();
    let newest = sent.into_iter().chain(last_counted(&st, a.user_id, &hidden).await?).max_by(|x, y| x.time.total_cmp(&y.time));
    Ok(Json(match newest {
        Some(b) => json!({
            "id": b.id(), "created_at": null, "time": b.time, "category": b.category(), "project": b.project,
            "language": b.language, "editor": b.editor, "operating_system": null, "machine": null, "entity": null,
        }),
        None => json!({ "heartbeat": null }),
    }))
}

/// Who `my/*` answers: the person's own key (or personal token) in the header, who sees everything, or their app with
/// `read` (true), which is not shown hidden projects.
async fn my(st: &St, h: &HeaderMap, ext: &Extensions, q: &HashMap<String, String>) -> Res<(i64, HashSet<String>, bool)> {
    if bearer(h).is_none() {
        return Err(unauthorized());
    }
    match authenticate(st, h, ext, &P(q.clone())).await? {
        Caller::User(id) | Caller::Token(id) => Ok((id, HashSet::new(), false)),
        Caller::App(a) if !a.banned && a.allowed.has("read") => {
            app_read(st, &a, "read").await?;
            Ok((a.user_id, hidden_projects(st, a.user_id).await?, true))
        }
        _ => Err(unauthorized()),
    }
}

/// Rails' `time_ago_in_words`, without its leap-day correction for spans of years.
fn in_words(seconds: f64) -> String {
    let minutes = (seconds.abs() / 60.0).round() as i64;
    let of = |n: i64, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    let rounded = |per: f64| (minutes as f64 / per).round() as i64;
    match minutes {
        0 => "less than a minute".into(),
        1..=44 => of(minutes, "minute"),
        45..=89 => "about 1 hour".into(),
        90..=1439 => format!("about {}", of(rounded(60.0), "hour")),
        1440..=2519 => "1 day".into(),
        2520..=43_199 => of(rounded(1440.0), "day"),
        43_200..=86_399 => format!("about {}", of(rounded(43_200.0), "month")),
        86_400..=525_599 => of(rounded(43_200.0), "month"),
        _ => {
            let (years, over) = (minutes / 525_600, minutes % 525_600);
            match over {
                0..=131_399 => format!("about {}", of(years, "year")),
                131_400..=394_199 => format!("over {}", of(years, "year")),
                _ => format!("almost {}", of(years + 1, "year")),
            }
        }
    }
}

pub(crate) async fn most_recent(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let (user_id, hidden, app) = my(&st, &h, &ext, &q).await?;
    let p = P(q);
    // Everything here was sent by an editor: there is no other source to ask for.
    let newest = match p.get("source_type") {
        Some(source) if source != "direct_entry" => None,
        _ => beats(&st, user_id, (0.0, MAX_TIME), &hidden, p.get("editor"), 1).await?.pop(),
    };
    Ok(Json(json!({
        "has_heartbeat": newest.is_some(),
        "heartbeat": newest.as_ref().map(|b| b.full(user_id, app)),
        "editor": newest.as_ref().and_then(|b| b.editor.clone()),
        "time_ago": newest.as_ref().map(|b| format!("{} ago", in_words(now() - b.time))),
    })))
}

fn rails_time(t: f64) -> String {
    DateTime::from_timestamp_millis((t * 1000.0).floor() as i64)
        .map_or_else(String::new, |d| d.to_rfc3339_opts(SecondsFormat::Millis, true))
}

/// The day's heartbeats unless a range is given, oldest first, with the counted time over it.
pub(crate) async fn index(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let (user_id, hidden, app) = my(&st, &h, &ext, &q).await?;
    let p = P(q);
    let today = (now() / 86_400.0).floor() * 86_400.0;
    let time = |key: &str, default: f64| match p.get(key) {
        None => Ok(default),
        Some(s) => parse_time(s).ok_or_else(|| unprocessable(format!("Invalid {key}"))),
    };
    let (start, end) = bounded((time("start_time", today)?, time("end_time", today + 86_399.999_999)?));
    let mut list = beats(&st, user_id, (start, end), &hidden, None, MAX_LISTED + 1).await?;
    if list.len() > MAX_LISTED {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "too many heartbeats, ask for a shorter range"));
    }
    list.reverse();
    let spans = load_carved(&st, user_id, start, end).await?;
    let counted = spans
        .iter()
        .filter(|s| s.end > s.start && s.project.as_ref().is_none_or(|p| !hidden.contains(p)))
        .map(|s| (s.start, s.end))
        .collect();
    Ok(Json(json!({
        "start_time": rails_time(start),
        "end_time": rails_time(end),
        "total_seconds": total_secs(&union(counted)).round() as i64,
        "heartbeats": list.iter().map(|b| b.full(user_id, app)).collect::<Vec<_>>(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_read_like_rails() {
        for (secs, words) in [
            (10.0, "less than a minute"),
            (60.0, "1 minute"),
            (600.0, "10 minutes"),
            (3600.0, "about 1 hour"),
            (7200.0, "about 2 hours"),
            (86_400.0, "1 day"),
            (3.0 * 86_400.0, "3 days"),
            (40.0 * 86_400.0, "about 1 month"),
            (100.0 * 86_400.0, "3 months"),
            (400.0 * 86_400.0, "about 1 year"),
        ] {
            assert_eq!(in_words(secs), words);
        }
    }
}
