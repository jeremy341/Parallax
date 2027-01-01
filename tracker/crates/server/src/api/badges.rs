//! Badges: an SVG with one project's counted hours, at an address nobody can guess. Off until the owner makes one for
//! that project; turning it off ends the address, and making one again gives a new one. A hidden project has none.
//!
//! Also Hackatime's badge paths, by account and project name, for public profiles. Hackatime sends those on to
//! shields.io; they are drawn here, so nothing about anybody leaves the server.

use std::collections::{BTreeSet, HashMap};

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::aliases::{self, canon_projects};
use crate::api::sharing;
use crate::auth::{MaybeSignedIn, Session};
use crate::util::{err, form_decode, hash, random_token, Res};
use crate::St;

const DEFAULT_LABEL: &str = "coding time";
const LABEL_MAX: usize = 40;
/// How long a browser or an image proxy may keep a badge, so also how long one can still be seen after it is turned off.
pub const MAX_AGE_SECS: u32 = 300;

fn address(st: &St, token: &str) -> String {
    format!("{}/badge/{token}.svg", st.config.public_url)
}

async fn list_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let c = st.pool.get().await?;
    let badges: Vec<Value> = c
        .query("SELECT project, label, token FROM badges WHERE user_id = $1 ORDER BY project", &[&u.id])
        .await?
        .iter()
        .map(|r| json!({ "project": r.get::<_, String>(0), "label": r.get::<_, String>(1), "url": address(st, r.get(2)) }))
        .collect();
    Ok(json!({ "badges": badges }))
}

pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_body(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BadgeRequest {
    project: String,
    #[serde(default)]
    label: Option<String>,
    csrf: String,
}

async fn make_body(st: &St, s: Option<Session>, req: BadgeRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    let label = req.label.as_deref().map(str::trim).filter(|l| !l.is_empty()).unwrap_or(DEFAULT_LABEL);
    if label.chars().count() > LABEL_MAX || label.chars().any(char::is_control) {
        return Err(err(StatusCode::BAD_REQUEST, "Keep the label to 40 characters on one line."));
    }
    let c = st.pool.get().await?;
    let map = aliases::map(&c, user_id).await?;
    let project = aliases::canonical(&map, &req.project).to_string();
    let hidden: bool = c
        .query_opt(&format!("SELECT hidden FROM {} p WHERE p.id = $2", canon_projects!()), &[&user_id, &project])
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "no such project"))?
        .get(0);
    if hidden {
        return Err(err(StatusCode::CONFLICT, "This project is hidden. Show it before making a badge for it."));
    }
    let token: String = c
        .query_one(
            "INSERT INTO badges (token, user_id, project, label) VALUES ($1, $2, $3, $4)
             ON CONFLICT (user_id, project) DO UPDATE SET label = EXCLUDED.label RETURNING token",
            &[&random_token("b")?, &user_id, &project, &label],
        )
        .await?
        .get(0);
    Ok(json!({ "project": project, "label": label, "url": address(st, &token) }))
}

pub async fn make(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<BadgeRequest>) -> Response {
    reply(make_body(&st, s, req).await)
}

async fn remove_body(st: &St, s: Option<Session>, req: BadgeRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let gone = st
        .pool
        .get()
        .await?
        .execute("DELETE FROM badges WHERE user_id = $1 AND project = $2", &[&s.user.id, &req.project])
        .await?;
    if gone == 0 {
        return Err(err(StatusCode::NOT_FOUND, "no such badge"));
    }
    Ok(json!({ "ok": true }))
}

pub async fn remove(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<BadgeRequest>) -> Response {
    reply(remove_body(&st, s, req).await)
}

/// The label and the counted seconds behind a token. None for every reason there is nothing to show, so an answer
/// never tells them apart.
async fn shown(st: &St, token: &str) -> Res<Option<(String, f64)>> {
    let c = st.pool.get().await?;
    let Some(row) = c
        .query_opt(
            "SELECT b.user_id, b.project, b.label FROM badges b JOIN users u ON u.id = b.user_id
             WHERE b.token = $1 AND u.trust <> 'banned'",
            &[&token],
        )
        .await?
    else {
        return Ok(None);
    };
    let (user_id, project, label): (i64, String, String) = (row.get(0), row.get(1), row.get(2));
    let map = aliases::map(&c, user_id).await?;
    let project = aliases::canonical(&map, &project);
    let visible = c
        .query_opt(&format!("SELECT 1 FROM {} p WHERE p.id = $2 AND NOT p.hidden", canon_projects!()), &[&user_id, &project])
        .await?;
    if visible.is_none() {
        return Ok(None);
    }
    // The figure on the project's page.
    let secs: f64 = c
        .query_one(
            "SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND project = $2 AND class <> 'agent'",
            &[&user_id, &project],
        )
        .await?
        .get(0);
    Ok(Some((label, secs)))
}

pub(crate) fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&#39;".to_string(),
            // XML allows no other control characters.
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => String::new(),
            c => c.to_string(),
        })
        .collect()
}

fn hours(secs: f64) -> String {
    let h = secs / 3600.0;
    if h < 10.0 {
        format!("{h:.1} h")
    } else {
        format!("{} h", h.floor())
    }
}

/// Two boxes side by side, drawn with the reader's own fonts: nothing is fetched.
fn svg(label: &str, value: &str) -> String {
    draw(label, value, ("#3a3733", "#fff"), ("#ff8c37", "#1a1714"))
}

/// Each side is its background and text colors, which must already be safe to put in an attribute.
fn draw(label: &str, value: &str, left: (&str, &str), right: (&str, &str)) -> String {
    let width = |t: &str| t.chars().count() as u32 * 7 + 12;
    let (l, v) = (width(label), width(value));
    let (label, value, all) = (escape(label), escape(value), l + v);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{all}\" height=\"20\" role=\"img\" aria-label=\"{label}: {value}\">\
<title>{label}: {value}</title><rect width=\"{l}\" height=\"20\" fill=\"{}\"/><rect x=\"{l}\" width=\"{v}\" height=\"20\" fill=\"{}\"/>\
<g font-family=\"Verdana,DejaVu Sans,sans-serif\" font-size=\"11\" text-anchor=\"middle\">\
<text x=\"{}\" y=\"14\" fill=\"{}\" textLength=\"{}\">{label}</text>\
<text x=\"{}\" y=\"14\" fill=\"{}\" textLength=\"{}\">{value}</text></g></svg>",
        left.0,
        right.0,
        l / 2,
        left.1,
        l - 12,
        l + v / 2,
        right.1,
        v - 12,
    )
}

/// A shields.io color name or a hex color, as `#...`. None for anything else.
fn color(given: &str) -> Option<String> {
    let named = match given {
        "brightgreen" | "success" => "4c1",
        "green" => "97ca00",
        "yellowgreen" => "a4a61d",
        "yellow" => "dfb317",
        "orange" | "important" => "fe7d37",
        "red" | "critical" => "e05d44",
        "blue" | "informational" => "007ec6",
        "blueviolet" => "8a2be2",
        "grey" | "gray" => "555",
        "lightgrey" | "lightgray" | "inactive" => "9f9f9f",
        hex => hex.strip_prefix('#').unwrap_or(hex),
    };
    (matches!(named.len(), 3 | 6) && named.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{named}"))
}

/// White text, or dark on a light background.
fn text_on(background: &str) -> &'static str {
    let hex = background.trim_start_matches('#');
    let width = hex.len() / 3;
    let part = |i: usize| u8::from_str_radix(&hex[i * width..(i + 1) * width], 16).map_or(0.0, |n| f64::from(if width == 1 { n * 17 } else { n }));
    if (part(0) * 299.0 + part(1) * 587.0 + part(2) * 114.0) / 255_000.0 > 0.69 { "#333" } else { "#fff" }
}

/// The account a public path names, by username or numeric id, if its profile is public. Hackatime's errors.
pub(crate) async fn public_user(st: &St, ident: &str) -> Res<i64> {
    let numeric: Option<i64> = ident.parse().ok().filter(|_| ident.bytes().all(|b| b.is_ascii_digit()));
    let row = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT id, is_public FROM users WHERE trust <> 'banned' AND (id = $2 OR username = lower($1))
             ORDER BY id = $2 DESC LIMIT 1",
            &[&ident, &numeric],
        )
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "User not found"))?;
    if !row.get::<_, bool>(1) {
        return Err(err(StatusCode::FORBIDDEN, "User has disabled public stats"));
    }
    Ok(row.get(0))
}

const MAX_LISTED: usize = 20;

/// A person's projects that may be named: the visible ones, and the names merged into them.
struct Shown {
    repos: HashMap<String, Option<String>>,
    merged: HashMap<String, String>,
}

impl Shown {
    async fn load(st: &St, user_id: i64) -> Res<Shown> {
        let c = st.pool.get().await?;
        let shows = sharing::shows(&c, user_id).await?;
        // A profile that shows no projects has none to name here either.
        let repos = c
            .query(&format!("SELECT p.id, p.repo_url FROM {} p WHERE NOT p.hidden AND $2", canon_projects!()), &[&user_id, &shows.projects])
            .await?
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect();
        Ok(Shown { repos, merged: aliases::map(&c, user_id).await? })
    }

    fn named(&self, name: &str) -> Option<String> {
        let canon = aliases::canonical(&self.merged, name);
        self.repos.contains_key(canon).then(|| canon.to_string())
    }

    fn of_repo(&self, owner_name: &str) -> BTreeSet<String> {
        let path = |url: &str| {
            let (_, path) = url.split_once("://")?.1.split_once('/')?;
            Some(path.trim_end_matches('/').trim_end_matches(".git").to_string())
        };
        self.repos.iter().filter(|(_, url)| url.as_deref().and_then(path).as_deref() == Some(owner_name)).map(|(id, _)| id.clone()).collect()
    }

    /// An exact project name wins over `owner/repo`.
    fn legacy(&self, path: &str) -> BTreeSet<String> {
        match self.named(path) {
            Some(name) => BTreeSet::from([name]),
            None if path.contains('/') => self.of_repo(path),
            None => BTreeSet::new(),
        }
    }

    /// The projects for what follows the account in the address, in Hackatime's order of routes. `raw` is still
    /// percent-encoded, so a comma inside a name can be sent as %2C.
    fn matching(&self, raw: &str) -> BTreeSet<String> {
        let decode = |s: &str| form_decode(&s.replace('+', "%2B"));
        let whole = decode(raw);
        let mut found = self.legacy(&whole);
        if !found.is_empty() {
            return found;
        }
        match raw.split('/').collect::<Vec<_>>()[..] {
            ["repo", owner, name] if !owner.is_empty() && !name.is_empty() => self.of_repo(&format!("{}/{}", decode(owner), decode(name))),
            ["project", _, ..] => {
                let list = &raw["project/".len()..];
                found.extend(self.named(&decode(list)));
                if found.is_empty() {
                    let mut names: Vec<String> = Vec::new();
                    for name in list.split(',').map(|n| decode(n).trim().to_string()).filter(|n| !n.is_empty()) {
                        if !names.contains(&name) && names.len() < MAX_LISTED {
                            names.push(name);
                        }
                    }
                    found.extend(names.iter().filter_map(|n| self.named(n)));
                }
                found
            }
            _ => found,
        }
    }
}

async fn public_badge(st: &St, uri: &Uri, ident: &str, q: &HashMap<String, String>) -> Res<Option<String>> {
    let user_id = public_user(st, ident).await?;
    // "", "api", "v1", "badge", the account, and the rest.
    let raw = uri.path().splitn(6, '/').nth(5).unwrap_or_default();
    let shown = Shown::load(st, user_id).await?;
    let mut projects = shown.matching(raw);
    if projects.is_empty() {
        return Err(err(StatusCode::NOT_FOUND, "Project not found"));
    }
    let c = st.pool.get().await?;
    let seconds = |projects: Vec<String>| {
        let c = &c;
        async move {
            let row = c
                .query_one(
                    "SELECT COALESCE(sum(seconds), 0)::float8 FROM user_days WHERE user_id = $1 AND project = ANY($2) AND class <> 'agent'",
                    &[&user_id, &projects],
                )
                .await?;
            Res::Ok(row.get::<_, f64>(0).round() as i64)
        }
    };
    if seconds(projects.iter().cloned().collect()).await? <= 0 {
        return Ok(None);
    }
    if let Some(more) = q.get("aliases") {
        projects.extend(more.split(',').take(MAX_LISTED).filter_map(|n| shown.named(n.trim())));
    }
    let total = seconds(projects.into_iter().collect()).await?;
    let (h, m) = (total / 3600, (total % 3600) / 60);
    let value = if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") };
    let label: String = q.get("label").map_or(DEFAULT_LABEL, String::as_str).chars().take(100).collect();
    let picked = |key: &str, default: &str| q.get(key).and_then(|c| color(c)).unwrap_or_else(|| default.to_string());
    let (left, right) = (picked("labelColor", "#555"), picked("color", "#007ec6"));
    Ok(Some(draw(&label, &value, (&left, text_on(&left)), (&right, text_on(&right)))))
}

/// `/api/v1/badge/{user_id}/project/{project}`, `.../repo/{owner}/{name}` and `.../{project}`.
pub async fn public(
    State(st): State<St>,
    uri: Uri,
    Path((ident, _)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let any = (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_string());
    match public_badge(&st, &uri, &ident, &q).await {
        Ok(Some(body)) => {
            let cache = (header::CACHE_CONTROL, format!("public, max-age={MAX_AGE_SECS}"));
            ([(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8".to_string()), cache, any], body).into_response()
        }
        // Hackatime's answer for a project with no time: a bare 400.
        Ok(None) => (StatusCode::BAD_REQUEST, [any]).into_response(),
        Err(e) => ([any], e).into_response(),
    }
}

pub async fn serve(State(st): State<St>, Path(file): Path<String>, asked: HeaderMap) -> Response {
    let gone = || (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")], "not found").into_response();
    let Some(token) = file.strip_suffix(".svg").filter(|t| !t.is_empty() && t.len() <= 80) else { return gone() };
    let (label, secs) = match shown(&st, token).await {
        Ok(Some(found)) => found,
        Ok(None) => return gone(),
        Err(e) => return e.status.into_response(),
    };
    let body = svg(&label, &hours(secs));
    let etag = format!("\"{}\"", &hash(&body)[..32]);
    let cache = format!("public, max-age={MAX_AGE_SECS}");
    if asked.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return (StatusCode::NOT_MODIFIED, [(header::CACHE_CONTROL, cache), (header::ETAG, etag)]).into_response();
    }
    let headers = [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8".to_string()), (header::CACHE_CONTROL, cache), (header::ETAG, etag)];
    (headers, body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_in_a_badge_is_escaped() {
        let drawn = svg("</text><script>\"'&\u{1}", "1.0 h");
        assert!(!drawn.contains("<script") && !drawn.contains('\u{1}'));
        assert!(drawn.contains("&lt;/text&gt;&lt;script&gt;&quot;&#39;&amp;"));
        assert!(!drawn.contains("http://fonts") && !drawn.contains("@import") && !drawn.contains("href"));
        assert_eq!((hours(0.0), hours(5400.0), hours(40_000.0)), ("0.0 h".into(), "1.5 h".into(), "11 h".into()));
    }
}
