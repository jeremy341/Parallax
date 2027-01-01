//! Cards for a README: totals, top languages and the last year, as SVG at `/card/{username}/...`. Only for a public
//! profile, and they obey its switches. They are drawn here with the reader's own fonts; nothing is fetched.

use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{Datelike, Days, NaiveDate};
use parallax_core::union;
use serde::Deserialize;

use super::badges::{escape, MAX_AGE_SECS};
use crate::api::read::simple;
use crate::api::sharing::{self, Shows};
use crate::api::stats::{languages, load_spans, user_by_name};
use crate::auth::User;
use crate::credit::{day_start, local_day};
use crate::security::OwnPolicy;
use crate::totals::monday_of;
use crate::util::{hash, now, Res};
use crate::web::pages::{total_since, user_days};
use crate::{streak, St};

const WEEKS: u64 = 53;
const CELL: u64 = 10;
const STEP: u64 = 13;
const TOP: usize = 5;
/// What a card may do if someone opens it on its own: style itself, and nothing else.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'";

/// `brand/parallax-mark.svg`'s shapes, as they are there.
const MARK: &str = "<rect x=\"6\" y=\"6\" width=\"38\" height=\"38\" rx=\"10\" fill=\"#17191d\"/>\
<rect x=\"20\" y=\"20\" width=\"38\" height=\"38\" rx=\"10\" fill=\"#d9702f\"/>\
<path d=\"M30 20h14v14a10 10 0 0 1-10 10H20V30a10 10 0 0 1 10-10z\" fill=\"#8a4a23\"/>";

// The dashboard's colours (site/src/styles/tokens.css). The tile keeps the mark's dark square visible on a dark card.
const LIGHT: &str = ".bg{fill:#fff;stroke:#e9e5e2}.ink{fill:#17191d}.dim{fill:#66625f}.bar{fill:#d9702f}.empty{fill:#f2efed}.tile{fill:none}";
const DARK: &str = ".bg{fill:#191718;stroke:#2e2a2b}.ink{fill:#f1f1f2}.dim{fill:#a3a3a9}.bar{fill:#e8854a}.empty{fill:#2b2728}.tile{fill:#f5f3f1}";

#[derive(Deserialize)]
pub struct CardQ {
    theme: Option<String>,
}

fn styles(theme: Option<&str>) -> String {
    let colours = match theme {
        Some("light") => LIGHT.to_string(),
        Some("dark") => DARK.to_string(),
        _ => format!("{LIGHT}@media (prefers-color-scheme:dark){{{DARK}}}"),
    };
    format!(
        "<style>text{{font-family:Segoe UI,system-ui,-apple-system,Helvetica,Arial,sans-serif;font-size:12px}}\
.title{{font-size:14px;font-weight:600}}.big{{font-size:22px;font-weight:600}}{colours}</style>"
    )
}

/// `x`, `y` and `class` are the card's own; `text` may be anything.
fn text(x: u64, y: u64, class: &str, end: bool, text: &str) -> String {
    let anchor = if end { " text-anchor=\"end\"" } else { "" };
    format!("<text x=\"{x}\" y=\"{y}\" class=\"{class}\"{anchor}>{}</text>", escape(text))
}

/// A card of a fixed size with the mark, its title, and `alt` read out in its place.
fn frame(theme: Option<&str>, (width, height): (u64, u64), title: &str, alt: &str, body: &str) -> String {
    let alt = escape(alt);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"{alt}\">\
<title>{alt}</title>{}<rect class=\"bg\" x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"12\"/>\
<rect class=\"tile\" x=\"14\" y=\"12\" width=\"24\" height=\"24\" rx=\"6\"/><g transform=\"translate(14 12) scale(0.375)\">{MARK}</g>{}{body}</svg>",
        styles(theme),
        width - 1,
        height - 1,
        text(46, 29, "ink title", false, title),
    )
}

async fn totals_card(st: &St, u: &User, shows: Shows, theme: Option<&str>) -> Res<String> {
    let today = local_day(u.tz(), now());
    let first = today.checked_sub_days(Days::new(29)).unwrap_or(today);
    let week_from = today.checked_sub_days(Days::new(6)).unwrap_or(today);
    let (mut week, mut month) = (0.0, 0.0);
    for r in user_days(st, u.id, first).await?.iter().filter(|r| r.class != "agent" && r.day <= today) {
        month += r.seconds;
        if r.day >= week_from {
            week += r.seconds;
        }
    }
    // From 100 hours up the minutes are left off, so four figures still fit side by side.
    let spoken = |secs: f64| if secs >= 360_000.0 { format!("{}h", (secs / 3600.0) as u64) } else { simple(secs.round() as i64) };
    let mut figures = vec![
        (spoken(total_since(st, u.id, None).await?), "All time"),
        (spoken(month), "Last 30 days"),
        (spoken(week), "Last 7 days"),
    ];
    if shows.streak {
        let days = streak::current(&st.pool.get().await?, u.id, today).await?;
        figures.push((format!("{days} {}", if days == 1 { "day" } else { "days" }), "Streak"));
    }
    let body: String = figures
        .iter()
        .zip(0u64..)
        .map(|((value, label), i)| text(16 + i * 103, 76, "ink big", false, value) + &text(16 + i * 103, 96, "dim", false, label))
        .collect();
    let title = format!("@{} · coding time", u.username);
    let alt = format!(
        "{}'s coding time on Parallax. {}.",
        u.username,
        figures.iter().map(|(value, label)| format!("{label}: {value}")).collect::<Vec<_>>().join(", ")
    );
    Ok(frame(theme, (440, 116), &title, &alt, &body))
}

async fn languages_card(st: &St, u: &User, theme: Option<&str>) -> Res<String> {
    let tz = u.tz();
    let today = local_day(tz, now());
    let (lo, hi) = (day_start(tz, today.checked_sub_days(Days::new(29)).unwrap_or(today)), now() + 60.0);
    let spans = load_spans(st, u.id, lo, hi).await?;
    let credited = union(spans.iter().map(|s| (s.start, s.end)).collect());
    let mut list = languages(st, u.id, &credited, lo, hi).await?;
    list.truncate(TOP);
    let most = list.first().map_or(0.0, |l| l.1);
    let mut body = String::new();
    if list.is_empty() {
        body = text(16, 70, "dim", false, "No languages reported in the last 30 days.");
    }
    for ((name, secs), i) in list.iter().zip(0u64..) {
        let y = 62 + i * 24;
        let name: String = name.chars().take(16).collect();
        let width = (secs / most * 200.0).round().max(2.0);
        body += &text(16, y, "ink", false, &name);
        body += &format!("<rect class=\"empty\" x=\"134\" y=\"{}\" width=\"200\" height=\"8\" rx=\"4\"/>", y - 8);
        body += &format!("<rect class=\"bar\" x=\"134\" y=\"{}\" width=\"{width}\" height=\"8\" rx=\"4\"/>", y - 8);
        body += &text(424, y, "dim", true, &simple(secs.round() as i64));
    }
    let title = format!("@{} · top languages, last 30 days", u.username);
    let said: Vec<String> = list.iter().map(|(name, secs)| format!("{name} {}", simple(secs.round() as i64))).collect();
    let alt = format!(
        "{}'s top languages in the last 30 days on Parallax: {}.",
        u.username,
        if said.is_empty() { "none reported".to_string() } else { said.join(", ") }
    );
    Ok(frame(theme, (440, 176), &title, &alt, &body))
}

/// How strongly a day is filled, from its counted seconds.
fn shade(secs: f64) -> Option<&'static str> {
    match secs {
        s if s < 60.0 => None,
        s if s < 3600.0 => Some("0.3"),
        s if s < 2.0 * 3600.0 => Some("0.5"),
        s if s < 4.0 * 3600.0 => Some("0.75"),
        _ => Some("1"),
    }
}

async fn year_card(st: &St, u: &User, theme: Option<&str>) -> Res<String> {
    let today = local_day(u.tz(), now());
    let first = monday_of(today).checked_sub_days(Days::new(7 * (WEEKS - 1))).unwrap_or(today);
    let mut days: BTreeMap<NaiveDate, f64> = BTreeMap::new();
    for r in user_days(st, u.id, first).await?.iter().filter(|r| r.class != "agent" && r.day <= today) {
        *days.entry(r.day).or_default() += r.seconds;
    }
    let total: f64 = days.values().sum();
    let active = days.values().filter(|s| **s >= 60.0).count();
    let left = (720 - (WEEKS * STEP - (STEP - CELL))) / 2;
    let mut body = String::new();
    for date in first.iter_days().take_while(|d| *d <= today) {
        let week = (date - first).num_days() as u64 / 7;
        let (x, y) = (left + week * STEP, 46 + u64::from(date.weekday().num_days_from_monday()) * STEP);
        let cell = |class: &str, extra: &str| format!("<rect class=\"{class}\" x=\"{x}\" y=\"{y}\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\"{extra}/>");
        body += &match shade(days.get(&date).copied().unwrap_or(0.0)) {
            None => cell("empty", ""),
            Some(opacity) => cell("bar", &format!(" fill-opacity=\"{opacity}\"")),
        };
    }
    let counted = format!("{} counted on {active} {}", simple(total.round() as i64), if active == 1 { "day" } else { "days" });
    body += &text(left, 154, "dim", false, &counted);
    body += &text(602, 154, "dim", true, "Less");
    for (opacity, i) in ["", "0.3", "0.5", "0.75", "1"].iter().zip(0u64..) {
        let (class, extra) = if opacity.is_empty() { ("empty", String::new()) } else { ("bar", format!(" fill-opacity=\"{opacity}\"")) };
        body += &format!("<rect class=\"{class}\" x=\"{}\" y=\"145\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\"{extra}/>", 610 + i * STEP);
    }
    body += &text(left + WEEKS * STEP - (STEP - CELL), 154, "dim", true, "More");
    let title = format!("@{} · the last year", u.username);
    let alt = format!("{}'s last year on Parallax: {counted}.", u.username);
    Ok(frame(theme, (720, 170), &title, &alt, &body))
}

/// None for every reason there is nothing to show, so an answer never tells them apart.
async fn draw(st: &St, username: &str, card: &str, theme: Option<&str>) -> Res<Option<String>> {
    let Some(u) = user_by_name(st, username).await?.filter(|u| u.is_public) else { return Ok(None) };
    let shows = sharing::shows(&st.pool.get().await?, u.id).await?;
    Ok(match card {
        "totals.svg" => Some(totals_card(st, &u, shows, theme).await?),
        "languages.svg" if shows.languages => Some(languages_card(st, &u, theme).await?),
        "year.svg" if shows.activity => Some(year_card(st, &u, theme).await?),
        _ => None,
    })
}

pub async fn serve(State(st): State<St>, Path((username, card)): Path<(String, String)>, Query(q): Query<CardQ>, asked: HeaderMap) -> Response {
    let body = match draw(&st, &username, &card, q.theme.as_deref()).await {
        Ok(Some(body)) => body,
        Ok(None) => return (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")], "not found").into_response(),
        Err(e) => return e.status.into_response(),
    };
    // Kept and asked again as a badge is, so one can be seen for that long after it is turned off.
    let etag = format!("\"{}\"", &hash(&body)[..32]);
    let cache = format!("public, max-age={MAX_AGE_SECS}");
    if asked.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return (StatusCode::NOT_MODIFIED, [(header::CACHE_CONTROL, cache), (header::ETAG, etag)]).into_response();
    }
    let headers = [
        (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8".to_string()),
        (header::CACHE_CONTROL, cache),
        (header::ETAG, etag),
        (header::CONTENT_SECURITY_POLICY, POLICY.to_string()),
    ];
    let mut res = (headers, body).into_response();
    res.extensions_mut().insert(OwnPolicy);
    res
}
