//! Badges: an SVG with one project's counted hours, at an address nobody can guess. Off until the owner makes one for
//! that project; turning it off ends the address, and making one again gives a new one. A hidden project has none.

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::aliases::{self, canon_projects};
use crate::auth::{MaybeSignedIn, Session};
use crate::util::{err, hash, random_token, Res};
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

fn escape(text: &str) -> String {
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
    let width = |t: &str| t.chars().count() as u32 * 7 + 12;
    let (l, v) = (width(label), width(value));
    let (label, value, all) = (escape(label), escape(value), l + v);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{all}\" height=\"20\" role=\"img\" aria-label=\"{label}: {value}\">\
<title>{label}: {value}</title><rect width=\"{l}\" height=\"20\" fill=\"#3a3733\"/><rect x=\"{l}\" width=\"{v}\" height=\"20\" fill=\"#ff8c37\"/>\
<g font-family=\"Verdana,DejaVu Sans,sans-serif\" font-size=\"11\" text-anchor=\"middle\">\
<text x=\"{}\" y=\"14\" fill=\"#fff\" textLength=\"{}\">{label}</text>\
<text x=\"{}\" y=\"14\" fill=\"#1a1714\" textLength=\"{}\">{value}</text></g></svg>",
        l / 2,
        l - 12,
        l + v / 2,
        v - 12,
    )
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
