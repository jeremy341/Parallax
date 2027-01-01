//! The owner's own colour, description and tags for a project. Others see them only where they already see the
//! project, and the description and tags only if the owner turns that on (`/api/app/sharing`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use deadpool_postgres::GenericClient;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{date_range, reply, signed};
use crate::aliases::{self, canon_projects};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::local_day;
use crate::util::{err, now, Res};
use crate::St;

/// Names only: each page picks the shade that reads well in its light and dark theme.
pub const COLORS: [&str; 8] = ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"];
const MAX_TAGS: usize = 5;
const TAG_MAX: usize = 24;
const DESCRIPTION_MAX: usize = 160;

#[derive(Clone, Default)]
pub struct Label {
    pub color: String,
    pub description: String,
    pub tags: Vec<String>,
}

/// By the project's current id. Its own label wins over one saved under an older or merged id.
pub async fn load(c: &impl GenericClient, user_id: i64) -> Result<HashMap<String, Label>> {
    let map = aliases::map(c, user_id).await?;
    let rows = c
        .query("SELECT project, color, description, tags FROM project_labels WHERE user_id = $1 ORDER BY updated_at, project", &[&user_id])
        .await?;
    let mut out: HashMap<String, (bool, Label)> = HashMap::new();
    for r in &rows {
        let id: String = r.get(0);
        let canonical = aliases::canonical(&map, &id);
        let own = canonical == id;
        let label = Label { color: r.get(1), description: r.get(2), tags: r.get(3) };
        if own || !out.get(canonical).is_some_and(|kept| kept.0) {
            out.insert(canonical.to_string(), (own, label));
        }
    }
    Ok(out.into_iter().map(|(id, (_, label))| (id, label)).collect())
}

/// One line of plain text: no control or text-direction characters, single spaces.
pub fn plain(text: &str) -> String {
    let shown: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
        .collect();
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tags(given: &[String]) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for tag in given {
        let tag = plain(tag).to_lowercase();
        if tag.chars().count() > TAG_MAX {
            return Err(err(StatusCode::BAD_REQUEST, "Keep each tag to 24 characters."));
        }
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    if out.len() > MAX_TAGS {
        return Err(err(StatusCode::BAD_REQUEST, "Choose up to 5 tags."));
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelRequest {
    name: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tags: Vec<String>,
    csrf: String,
}

async fn set_body(st: &St, s: Option<Session>, req: LabelRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    if !req.color.is_empty() && !COLORS.contains(&req.color.as_str()) {
        return Err(err(StatusCode::BAD_REQUEST, "Choose one of the listed colours."));
    }
    let description = plain(&req.description);
    if description.chars().count() > DESCRIPTION_MAX {
        return Err(err(StatusCode::BAD_REQUEST, "Keep the description to 160 characters."));
    }
    let tags = tags(&req.tags)?;
    let missing = || err(StatusCode::NOT_FOUND, "no such project");
    if req.name.is_empty() || req.name.len() > 2048 {
        return Err(missing());
    }
    let c = st.pool.get().await?;
    let map = aliases::map(&c, user_id).await?;
    let project = aliases::canonical(&map, &req.name).to_string();
    c.query_opt(&format!("SELECT 1 FROM {} p WHERE p.id = $2", canon_projects!()), &[&user_id, &project])
        .await?
        .ok_or_else(missing)?;
    // An empty label is kept: it must win over one saved under an older id.
    c.execute(
        "INSERT INTO project_labels (user_id, project, color, description, tags) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (user_id, project) DO UPDATE SET color = EXCLUDED.color, description = EXCLUDED.description,
            tags = EXCLUDED.tags, updated_at = now()",
        &[&user_id, &project, &req.color, &description, &tags],
    )
    .await?;
    Ok(json!({ "name": project, "color": req.color, "description": description, "tags": tags }))
}

pub async fn set(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<LabelRequest>) -> Response {
    reply(set_body(&st, s, req).await)
}

#[derive(Deserialize)]
pub struct RangeQ {
    from: Option<String>,
    to: Option<String>,
}

async fn totals_body(st: &St, s: Option<Session>, q: RangeQ) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let (from, to) = date_range(&q.from, &q.to, today)?;
    let days = crate::totals::days_by(st, u.id, tz, from, to, t).await?;
    let labels = load(&st.pool.get().await?, u.id).await?;
    let mut projects: BTreeMap<&str, f64> = BTreeMap::new();
    for by in days.values() {
        for ((project, _), secs) in by {
            *projects.entry(project).or_default() += secs;
        }
    }
    let mut by_tag: BTreeMap<&str, (f64, Vec<&str>)> = BTreeMap::new();
    let mut untagged = 0.0;
    for (project, secs) in &projects {
        match labels.get(*project).filter(|l| !l.tags.is_empty()) {
            None => untagged += secs,
            Some(label) => {
                for tag in &label.tags {
                    let entry = by_tag.entry(tag).or_default();
                    entry.0 += secs;
                    entry.1.push(project);
                }
            }
        }
    }
    let mut list: Vec<_> = by_tag.into_iter().collect();
    list.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0).then(a.0.cmp(b.0)));
    let used: BTreeSet<&String> = labels.values().flat_map(|l| &l.tags).collect();
    Ok(json!({
        "from": from.to_string(), "to": to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "total_s": projects.values().sum::<f64>(),
        "untagged_s": untagged,
        "tags": list.iter().map(|(tag, (secs, projects))| json!({ "tag": tag, "counted_s": secs, "projects": projects })).collect::<Vec<_>>(),
        "used": used,
        "colors": COLORS,
    }))
}

pub async fn totals(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<RangeQ>) -> Response {
    reply(totals_body(&st, s, q).await)
}
