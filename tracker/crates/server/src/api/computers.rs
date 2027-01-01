//! The signed-in person's computers: how much time each one counted, and whether their time is reaching the server.
//! Only the owner reads it.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::response::Response;
use chrono::NaiveDate;
use parallax_core::health::CLOCK_SECS;
use parallax_core::{total_secs, union, Interval};
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{date_range, reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day, MAX_SPAN};
use crate::totals::each_day;
use crate::util::{now, Res};
use crate::web::pages::tool_name;
use crate::St;

#[derive(Deserialize)]
pub struct RangeQ {
    from: Option<String>,
    to: Option<String>,
}

/// Counted time per computer. Each computer's own time is what it saw itself, so two working at once both have it; the
/// total counts such time once, as every other figure does.
async fn time_body(st: &St, s: Option<Session>, q: RangeQ) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let (from, to) = date_range(&q.from, &q.to, today)?;
    let lo = day_start(tz, from);
    let hi = (t + 60.0).min(to.succ_opt().map_or(t + 60.0, |next| day_start(tz, next)));
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT device_id, start_ts, end_ts FROM spans
             WHERE user_id = $1 AND start_ts >= $4 AND start_ts < $3 AND end_ts > $2 AND class <> 'agent'",
            &[&u.id, &lo, &hi, &(lo - MAX_SPAN)],
        )
        .await?;
    let mut by: BTreeMap<i64, Vec<Interval>> = BTreeMap::new();
    for r in &rows {
        let (a, b): (f64, f64) = (r.get::<_, f64>(1).max(lo), r.get::<_, f64>(2).min(hi));
        if b > a {
            by.entry(r.get(0)).or_default().push((a, b));
        }
    }
    let names: BTreeMap<i64, (String, String)> = c
        .query("SELECT id, name, os FROM devices WHERE user_id = $1", &[&u.id])
        .await?
        .iter()
        .map(|r| (r.get(0), (r.get(1), r.get(2))))
        .collect();
    drop(c);

    let all = union(by.values().flatten().copied().collect());
    let by: Vec<(i64, Vec<Interval>)> = by.into_iter().map(|(id, list)| (id, union(list))).collect();
    // By day: the total, then each computer in the order of `by`.
    let mut days: BTreeMap<NaiveDate, (f64, Vec<f64>)> = BTreeMap::new();
    for (i, list) in std::iter::once(&all).chain(by.iter().map(|d| &d.1)).enumerate() {
        for &(a, b) in list {
            each_day(tz, a, b, |date, a, b| {
                let day = days.entry(date).or_insert_with(|| (0.0, vec![0.0; by.len()]));
                match i.checked_sub(1) {
                    None => day.0 += b - a,
                    Some(at) => day.1[at] += b - a,
                }
            });
        }
    }
    let total = total_secs(&all);
    let mut order: Vec<(usize, f64)> = by.iter().enumerate().map(|(i, (_, list))| (i, total_secs(list))).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let shown: Vec<NaiveDate> = from.iter_days().take_while(|d| *d <= to.min(today)).collect();
    Ok(json!({
        "from": from.to_string(), "to": to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "total_s": total,
        // How much of the computers' own time was time another computer counted too.
        "overlap_s": (order.iter().map(|o| o.1).sum::<f64>() - total).max(0.0),
        "computers": order.iter().map(|&(i, secs)| {
            let (name, os) = names.get(&by[i].0).cloned().unwrap_or_default();
            json!({ "id": by[i].0, "name": name, "os": os, "counted_s": secs })
        }).collect::<Vec<_>>(),
        "days": shown.iter().map(|date| {
            let day = days.get(date);
            json!({ "date": date.to_string(), "total_s": day.map_or(0.0, |d| d.0),
                "computers_s": order.iter().map(|&(i, _)| day.map_or(0.0, |d| d.1[i])).collect::<Vec<_>>() })
        }).collect::<Vec<_>>(),
    }))
}

pub async fn time(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<RangeQ>) -> Response {
    reply(time_body(&st, s, q).await)
}

/// How far back editors and agents are looked for.
const HEARD_DAYS: f64 = 30.0;
const DAY: f64 = 86_400.0;

/// A project name that is a whole drive or home folder and not one project. The server sees names only; `parallax doctor`
/// on the computer knows which folder each one is.
fn too_wide(project: &str) -> bool {
    let name = project.trim_end_matches(['/', '\\']).to_ascii_lowercase();
    let drive = name.len() == 2 && name.ends_with(':') && name.starts_with(|c: char| c.is_ascii_alphabetic());
    drive || matches!(name.as_str(), "" | "~" | "home" | "users" | "root" | "desktop" | "documents" | "downloads")
}

fn finding(kind: &str, computer: Option<i64>, what: String, fix: &str) -> Value {
    json!({ "kind": kind, "computer_id": computer, "what": what, "fix": fix })
}

async fn status_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let t = now();
    let since = t - HEARD_DAYS * DAY;
    let c = st.pool.get().await?;
    let devices = c
        .query(
            "SELECT id, name, os, client_version, extract(epoch FROM last_seen_at)::float8, extract(epoch FROM created_at)::float8,
                    event_count, last_event_ts, clock_ahead_s
             FROM devices WHERE user_id = $1 AND revoked_at IS NULL ORDER BY id",
            &[&u.id],
        )
        .await?;
    let ids: Vec<i64> = devices.iter().map(|r| r.get(0)).collect();
    // A heartbeat or a tool run names its editor; anything read from an agent's log names the agent.
    let heard = c
        .query(
            "SELECT device_id, kind, name, max(ts) FROM (
                 SELECT device_id, ts,
                        CASE WHEN kind IN ('heartbeat', 'tool_run') AND body->>'editor' IS NOT NULL THEN 'editor' ELSE 'agent' END AS kind,
                        COALESCE(CASE WHEN kind IN ('heartbeat', 'tool_run') THEN body->>'editor' END, body->>'harness') AS name
                 FROM events WHERE device_id = ANY($1) AND ts >= $2 AND ts <= $3
             ) e WHERE name IS NOT NULL GROUP BY device_id, kind, name ORDER BY max(ts) DESC, name",
            &[&ids, &since, &(t + DAY)],
        )
        .await?;
    let editors: Vec<(String, f64)> = c
        .query(
            "SELECT editor, max(time) FROM heartbeats WHERE user_id = $1 AND time >= $2 AND time <= $3 AND editor IS NOT NULL
             GROUP BY editor ORDER BY 2 DESC, 1",
            &[&u.id, &since, &(t + DAY)],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let projects: Vec<String> = c
        .query("SELECT id FROM projects WHERE user_id = $1 AND last_seen >= $2 ORDER BY id", &[&u.id, &since])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    drop(c);

    let mut findings = Vec::new();
    let mut computers = Vec::new();
    let mut newest_upload: Option<f64> = None;
    for d in &devices {
        let id: i64 = d.get(0);
        let name: String = d.get(1);
        let (seen, created, events): (Option<f64>, f64, i64) = (d.get(4), d.get(5), d.get(6));
        let (last_event, ahead): (Option<f64>, Option<f64>) = (d.get(7), d.get(8));
        if let Some(at) = seen.filter(|_| events > 0) {
            newest_upload = Some(newest_upload.map_or(at, |n: f64| n.max(at)));
        }
        if let Some(ahead) = ahead.filter(|a| *a >= CLOCK_SECS) {
            let refused = if ahead > crate::api::events::FUTURE_SECS { " Its uploads are refused until it is right." } else { "" };
            findings.push(finding(
                "clock",
                Some(id),
                format!("{name}'s clock is about {} minutes ahead.{refused}", (ahead / 60.0).round()),
                "Turn on automatic date and time in that computer's system settings.",
            ));
        } else if events == 0 && t - created > 3600.0 {
            findings.push(finding(
                "nothing_sent",
                Some(id),
                format!("{name} is signed in but has sent nothing yet."),
                "Check that the tracker is running there. Running parallax doctor on it says what is wrong.",
            ));
        }
        if let (Some(seen), Some(last_event)) = (seen, last_event) {
            if t - seen < 900.0 && seen - last_event > 3600.0 {
                let hours = ((seen - last_event) / 3600.0).round();
                findings.push(finding(
                    "catching_up",
                    Some(id),
                    format!("{name} is still sending older time. It is about {hours} {} behind.", if hours == 1.0 { "hour" } else { "hours" }),
                    "Leave it on and connected until it has caught up.",
                ));
            }
        }
        let from = |kind: &str| -> Vec<Value> {
            heard
                .iter()
                .filter(|r| r.get::<_, i64>(0) == id && r.get::<_, &str>(1) == kind)
                .map(|r| {
                    let named: String = r.get(2);
                    let shown = if kind == "agent" { tool_name(&named) } else { named.clone() };
                    json!({ "id": named, "name": shown, "last_heard": r.get::<_, f64>(3) })
                })
                .collect()
        };
        computers.push(json!({
            "id": id, "name": name, "os": d.get::<_, String>(2), "version": d.get::<_, Option<String>>(3),
            "last_heard": seen, "last_event": last_event, "agents": from("agent"), "editors": from("editor"),
        }));
    }

    let editor_now = editors.first().is_some_and(|(_, last)| t - last < DAY);
    if editor_now && devices.is_empty() {
        findings.push(finding(
            "no_computer",
            None,
            "Editor plugins are reporting, but no computer is signed in, so no time is counted.".to_string(),
            "Install the Parallax tracker on the computer you work on, then run parallax login.",
        ));
    } else if editor_now && newest_upload.is_some_and(|at| t - at > DAY) {
        let days = newest_upload.map_or(1.0, |at| ((t - at) / DAY).floor());
        findings.push(finding(
            "uploads_stuck",
            None,
            format!("Editor plugins reported in the last day, but no computer has uploaded for {days} {}.", if days == 1.0 { "day" } else { "days" }),
            "On the computer you are working on, run parallax doctor. If it was signed out, run parallax login.",
        ));
    }
    for project in projects.iter().filter(|p| too_wide(p)) {
        let mut wide = finding(
            "wide_folder",
            None,
            format!("\"{project}\" looks like a whole home folder or drive, which cannot tell your projects apart."),
            "Keep each project in its own folder with its own git repository.",
        );
        wide["project"] = json!(project);
        findings.push(wide);
    }
    Ok(json!({
        "now": t,
        "computers": computers,
        "editor_plugins": editors.iter().map(|(name, last)| json!({ "name": name, "last_heard": last })).collect::<Vec<_>>(),
        "findings": findings,
    }))
}

pub async fn status(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(status_body(&st, s).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_roots_and_home_folders_are_too_wide() {
        for wide in ["C:", "d:\\", "/", "~", "Users", "home/", "Documents"] {
            assert!(too_wide(wide), "{wide}");
        }
        for fine in ["ada/game", "homework", "C:game", "desktop-app", "1:"] {
            assert!(!too_wide(fine), "{fine}");
        }
    }
}
