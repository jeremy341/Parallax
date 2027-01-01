//! Shaped like Hackatime's API so a program changes only its base URL. What a program may see of a person comes from
//! what that person allowed it (see `connections`); hidden projects are never named to a program.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use axum::extract::{Path, Query, Request, State};
use axum::http::{header, Extensions, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{from_fn, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Months, NaiveDate, NaiveDateTime, Utc};
use parallax_core::{total_secs, union, Interval};
use serde_json::{json, Value};

use crate::aliases;
use crate::api::api_tokens;
use crate::api::sharing::{self, Shows};
use crate::api::stats::{by, hidden_projects, languages, load_carved, Span};
use crate::api::{heartbeat_reads, project_time, site_counts};
use crate::auth::{User, USER_COLUMNS};
use crate::credit::MAX_SPAN;
use crate::leaderboard::{self, Period};
use crate::limits::{self, Bucket};
use crate::programs::{self, Key};
use crate::util::{bearer, err, now, AppError, Res};
use crate::{accounts, connections, streak, St};

const HEARTBEAT_TIMEOUT: f64 = 120.0;
const MAX_TIME: f64 = 253_402_300_799.0;
const DAY: f64 = 86_400.0;
const MAX_PROJECT_FILTER_VALUES: usize = 50;
/// The longest window one read covers, whatever is asked. Hackatime reaches 10 years or all time, but measured on a
/// heavy account (release build) stats took 1 s over 3 years of spans and 2.5 s over 5.
const MAX_READ: f64 = 731.0 * DAY;
const MAX_PROJECT_FILTER_LEN: usize = 200;
// The order credit uses when it carves overlapping devices, so per-class seconds add up to the total.
const CLASS_ORDER: &[&str] = &[
    "interaction",
    "editing",
    "terminal",
    "testing",
    "docs",
    "typing",
    "reading",
    "bridge",
    "trip",
];

pub fn router() -> Router<St> {
    Router::new()
        .route("/api/v1/users/lookup_slack_uid/{id}", get(lookup_slack_uid))
        .route("/api/v1/users/lookup_email/{email}", get(lookup_email))
        .route("/api/v1/users/{username}/stats", get(stats))
        .route("/api/v1/users/{username}/projects", get(projects))
        .route(
            "/api/v1/users/{username}/projects/details",
            get(projects_details),
        )
        .route("/api/v1/users/{username}/project/{*name}", get(project))
        .route(
            "/api/v1/users/{username}/heartbeats/spans",
            get(heartbeat_spans),
        )
        .route("/api/v1/users/{username}/trust_factor", get(trust_factor))
        .route("/api/v1/authenticated/me", get(my_profile))
        .route("/api/v1/authenticated/hours", get(my_hours))
        .route("/api/v1/authenticated/projects", get(my_projects))
        .route("/api/v1/authenticated/streak", get(my_streak))
        .route("/api/v1/leaderboard", get(daily_board))
        .route("/api/v1/leaderboard/daily", get(daily_board))
        .route("/api/v1/leaderboard/weekly", get(weekly_board))
        .route("/api/v1/authenticated/project_time", get(project_time::show))
        .route("/api/v1/authenticated/heartbeats/latest", get(heartbeat_reads::latest))
        .route("/api/v1/my/heartbeats", get(heartbeat_reads::index))
        .route("/api/v1/my/heartbeats/most_recent", get(heartbeat_reads::most_recent))
        .route("/api/v1/stats", get(site_counts::stats))
        .route("/api/v1/banned_users/counts", get(site_counts::banned_users))
        .route("/api/v1/currently_hacking", get(site_counts::currently_hacking))
        .layer(from_fn(cors))
}

const SPANS: &str = "heartbeats_spans";
const READ_CORS_ALLOW_HEADERS: &str = "Authorization, Content-Type";

pub(crate) async fn cors(req: Request, next: Next) -> Response {
    let preflight = req.method() == Method::OPTIONS;
    let authenticated = req.uri().path().starts_with("/api/v1/authenticated/");
    let mut res = if preflight {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(req).await
    };
    let challenge = authenticated && res.status() == StatusCode::UNAUTHORIZED;
    let h = res.headers_mut();
    if challenge {
        h.insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.append(header::VARY, HeaderValue::from_static("Origin"));
    if preflight {
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, OPTIONS"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static(READ_CORS_ALLOW_HEADERS),
        );
        h.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("86400"),
        );
        h.append(
            header::VARY,
            HeaderValue::from_static("Access-Control-Request-Method"),
        );
        h.append(
            header::VARY,
            HeaderValue::from_static("Access-Control-Request-Headers"),
        );
    }
    res
}

/// Query parameters the way Rails reads them: the last duplicate wins and blank means absent.
pub(crate) struct P(pub(crate) HashMap<String, String>);

impl P {
    fn raw(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }

    pub(crate) fn get(&self, k: &str) -> Option<&str> {
        self.raw(k).filter(|v| !v.trim().is_empty())
    }

    fn is_true(&self, k: &str) -> bool {
        self.raw(k) == Some("true")
    }
}

/// Ruby's `split(",")`: trailing empty pieces are dropped.
fn csv(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s.split(',').map(String::from).collect();
    while v.last().is_some_and(String::is_empty) {
        v.pop();
    }
    v
}

pub(crate) fn unprocessable(msg: String) -> crate::util::AppError {
    err(StatusCode::UNPROCESSABLE_ENTITY, &msg)
}

pub enum Caller {
    Anonymous,
    User(i64),
    Program(Key),
    /// A personal read-only token: its owner's own data and nothing else.
    Token(i64),
    /// An app's token: its own person's data, as far as they allowed. A banned person's is marked, and reads what
    /// anyone reads unless a route says otherwise.
    App(connections::Token),
}

pub(crate) async fn authenticate(st: &St, h: &HeaderMap, ext: &Extensions, p: &P) -> Res<Caller> {
    let ip_key = limits::check_ip(st, Bucket::ApiLookup, ext, h)?;
    let header_key = bearer(h).filter(|k| !k.is_empty());
    let key = header_key.clone().or_else(|| p.get("api_key").map(String::from)).filter(|k| !k.is_empty());
    let supplied_key = key.is_some();
    let caller = match key {
        None => Caller::Anonymous,
        Some(k) if k.starts_with(programs::KEY_PREFIX) => programs::key_by_token(st, &k)
            .await?
            .map_or(Caller::Anonymous, Caller::Program),
        Some(k) if k.starts_with(connections::TOKEN_PREFIX) => {
            let found = match header_key.as_deref() == Some(k.as_str()) {
                true => connections::by_token_any_trust(&st.pool.get().await?, &k).await?,
                false => None,
            };
            found.map_or(Caller::Anonymous, Caller::App)
        }
        // Tokens are accepted only in the Authorization header. A URL is logged and shared in ways a header is not.
        Some(k) if k.starts_with(api_tokens::PREFIX) => {
            if header_key.as_deref() != Some(k.as_str()) {
                Caller::Anonymous
            } else {
                api_tokens::user_for_token(st, &k).await?.map_or(Caller::Anonymous, Caller::Token)
            }
        }
        Some(k) => match accounts::editor_key_user(st, &k).await? {
            Some(uid) => Caller::User(uid),
            None => Caller::Anonymous,
        },
    };
    if supplied_key && matches!(&caller, Caller::Anonymous) {
        limits::check(st, Bucket::FailedAuth, &ip_key)?;
    }
    match &caller {
        Caller::Program(k) => limits::check(st, Bucket::Program, &k.id.to_string())?,
        // A personal token draws on its owner's ordinary API budget, the same one their editor key uses.
        Caller::User(user_id) | Caller::Token(user_id) => limits::check(st, Bucket::ApiKey, &user_id.to_string())?,
        Caller::App(a) => limits::check(st, Bucket::ConnectRead, &a.allowed.grant.to_string())?,
        Caller::Anonymous => limits::check(st, Bucket::Api, &ip_key)?,
    }
    Ok(caller)
}

struct Target {
    user: User,
    trust: String,
}

/// Public routes resolve only usernames and numeric account ids.
async fn find(st: &St, ident: &str) -> Res<Option<Target>> {
    if ident.is_empty() || ident.len() > 200 {
        return Ok(None);
    }
    let numeric: Option<i64> = if ident.bytes().all(|b| b.is_ascii_digit()) {
        ident.parse().ok()
    } else {
        None
    };
    let c = st.pool.get().await?;
    let rows = c
        .query(
            &format!(
                "SELECT {USER_COLUMNS}, u.trust FROM users u
                 WHERE u.id = $2 OR u.username = lower($1) ORDER BY u.id"
            ),
            &[&ident, &numeric],
        )
        .await?;
    let lower = ident.to_lowercase();
    let pick = numeric
        .and_then(|n| rows.iter().find(|r| r.get::<_, i64>("id") == n))
        .or_else(|| rows.iter().find(|r| r.get::<_, String>("username") == lower));
    Ok(pick.map(|r| Target { user: User::from_row(r), trust: r.get("trust") }))
}

struct Access {
    /// Sees the names of hidden projects. Only the person themselves.
    owner: bool,
    /// Sees times to the second, not only whole days.
    exact: bool,
    /// Sees when each stretch of time was.
    spans: bool,
}

impl Access {
    /// Reads only what anyone may, so the person's profile switches apply. A connected program was allowed more.
    fn anyone(&self) -> bool {
        !self.owner && !self.spans
    }
}

const OWNER: Access = Access { owner: true, exact: true, spans: true };
const CONNECTED: Access = Access { owner: false, exact: true, spans: true };
const PUBLIC: Access = Access { owner: false, exact: false, spans: false };

fn missing_user() -> AppError {
    err(StatusCode::NOT_FOUND, "User not found")
}

pub(crate) fn unauthorized() -> AppError {
    err(StatusCode::UNAUTHORIZED, "Unauthorized")
}

fn private_stats() -> AppError {
    err(StatusCode::FORBIDDEN, "user has disabled public stats")
}

/// An app's read of its own person: it needs the scope, and renews the connection.
pub(crate) async fn app_read(st: &St, a: &connections::Token, scope: &str) -> Res<()> {
    if !a.allowed.has(scope) {
        return Err(err(StatusCode::FORBIDDEN, "insufficient_scope"));
    }
    connections::note_read(&st.pool, a.allowed.grant, a.user_id, &a.slug).await?;
    Ok(())
}

/// A program may name a participant who allowed `profile` by their Slack ID too, which goes before a username that
/// reads the same.
async fn find_for(st: &St, caller: &Caller, ident: &str) -> Res<Option<Target>> {
    if let Caller::Program(k) = caller {
        if let Some((id, _)) = participant(st, k, "slack_id", ident).await? {
            return find(st, &id.to_string()).await;
        }
    }
    find(st, ident).await
}

/// The participant of this program with this email or Slack ID, if they allowed `profile`, and their grant.
async fn participant(st: &St, k: &Key, column: &str, value: &str) -> Res<Option<(i64, i64)>> {
    let matches = if column == "email" { "lower(u.email) = lower($2)" } else { "u.slack_id = $2" };
    Ok(st
        .pool
        .get()
        .await?
        .query_opt(
            &format!(
                "SELECT u.id, g.id FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND 'profile' = ANY(g.scopes) AND {matches} AND {}
                 ORDER BY u.id LIMIT 1",
                connections::LIVE
            ),
            &[&k.program_id, &value],
        )
        .await?
        .map(|r| (r.get(0), r.get(1))))
}

async fn open(st: &St, caller: &Caller, ident: &str, endpoint: &str) -> Res<(Target, Access)> {
    // An app reads its person's own data with `read`. Without it, or for anyone else, it reads what anyone reads.
    let app = match caller {
        Caller::App(a) if !a.banned && a.allowed.has("read") => Some(a),
        _ => None,
    };
    let found = match (ident, caller) {
        ("my", Caller::User(id) | Caller::Token(id)) => find(st, &id.to_string()).await?,
        ("my", _) => match app {
            Some(a) => find(st, &a.user_id.to_string()).await?,
            None => None,
        },
        _ => find_for(st, caller, ident).await?,
    };
    let t = found.ok_or_else(missing_user)?;
    let access = match caller {
        Caller::Program(k) => {
            let allowed = connections::allowed(&st.pool.get().await?, k.program_id, t.user.id).await?;
            let access = match allowed.filter(|a| a.has("read")) {
                Some(a) => {
                    connections::note_read(&st.pool, a.grant, t.user.id, &k.program).await?;
                    CONNECTED
                }
                None if !t.user.is_public => return Err(private_stats()),
                // Verified programs keep exact times on public profiles, which reviews work from. Anybody else
                // gets what a caller without a key gets.
                None => Access { owner: false, exact: k.verified, spans: false },
            };
            // The person's activity says what was read, so nothing is written for what is about to be refused.
            if access.spans || endpoint != SPANS {
                programs::audit_read(st, k, t.user.id, endpoint).await?;
            }
            access
        }
        Caller::User(id) | Caller::Token(id) if *id == t.user.id => OWNER,
        // A personal token is for its owner's data only. Anyone else's account looks the same as a missing one.
        Caller::Token(_) => return Err(missing_user()),
        _ => match app.filter(|a| a.user_id == t.user.id) {
            Some(a) => {
                app_read(st, a, "read").await?;
                CONNECTED
            }
            None if t.user.is_public => PUBLIC,
            None => return Err(private_stats()),
        },
    };
    Ok((t, access))
}

/// Anyone else sees whole days only: narrow windows and times to the second would give away when someone is at work.
fn to_the_day(access: &Access) -> bool {
    !access.exact
}

/// The window widened to UTC days. An end already on the last second of a day stays there.
fn whole_days((start, end): (f64, f64)) -> (f64, f64) {
    let end = if (end + 1.0) % DAY == 0.0 { end } else { (end / DAY).ceil() * DAY };
    ((start / DAY).floor() * DAY, end)
}

fn window_for(coarse: bool, window: (f64, f64)) -> (f64, f64) {
    if coarse { whole_days(window) } else { window }
}

async fn hidden_for(st: &St, t: &Target, a: &Access) -> Res<HashSet<String>> {
    if a.owner {
        Ok(HashSet::new())
    } else if a.anyone() {
        sharing::unnamed(st, t.user.id).await
    } else {
        hidden_projects(st, t.user.id).await
    }
}

/// What the profile shows to a caller with this access.
async fn shown_to(st: &St, t: &Target, a: &Access) -> Res<Shows> {
    if !a.anyone() {
        return Ok(sharing::ALL);
    }
    Ok(sharing::shows(&st.pool.get().await?, t.user.id).await?)
}

fn without_languages(rows: &mut [Value], shows: Shows) {
    if !shows.languages {
        for row in rows {
            row["languages"] = json!([]);
        }
    }
}

/// Suspicion is not told to others: Hackatime's yellow reads as blue.
fn trust_level(trust: &str) -> (&'static str, i64) {
    match trust {
        "trusted" => ("green", 2),
        "banned" => ("red", 1),
        _ => ("blue", 0),
    }
}

fn trust_json(trust: &str) -> Value {
    let (level, value) = trust_level(trust);
    json!({ "trust_level": level, "trust_value": value })
}

pub fn category(class: &str) -> &'static str {
    match class {
        // Bridging time and trips sit almost all between prompts and replies.
        "interaction" | "typing" | "reading" | "bridge" | "trip" => "ai coding",
        "docs" => "researching",
        "terminal" | "editing" => "coding",
        "testing" => "running tests",
        _ => "coding",
    }
}

// Documentation work maps to researching when it has supported, project-associated evidence.
const CATEGORIES: &[&str] = &["ai coding", "coding", "running tests", "researching"];

/// Ruby's `Time.zone.parse` for UTC, limited to ISO 8601 dates and times (offsets and `Z` honoured).
pub(crate) fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim();
    let at = |t: DateTime<Utc>| t.timestamp() as f64 + f64::from(t.timestamp_subsec_nanos()) / 1e9;
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some(at(d.with_timezone(&Utc)));
    }
    for f in [
        "%Y-%m-%d %H:%M:%S%.f %z",
        "%Y-%m-%d %H:%M:%S%.f%z",
        "%Y-%m-%dT%H:%M:%S%.f%z",
        "%Y-%m-%d %H:%M%z",
        "%Y-%m-%dT%H:%M%z",
    ] {
        if let Ok(d) = DateTime::parse_from_str(s, f) {
            return Some(at(d.with_timezone(&Utc)));
        }
    }
    for f in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(d) = NaiveDateTime::parse_from_str(s, f) {
            return Some(at(d.and_utc()));
        }
    }
    ["%Y-%m-%d", "%Y/%m/%d"]
        .iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|d| at(d.and_utc()))
}

/// Keeps the most recent `MAX_READ` of a window. What lies after today is empty, so it takes none of that.
pub(crate) fn bounded((start, end): (f64, f64)) -> (f64, f64) {
    (start.max(end.min(next_midnight()) - MAX_READ), end)
}

fn years_ago(n: u32) -> f64 {
    Utc::now()
        .checked_sub_months(Months::new(12 * n))
        .map_or(0.0, |t| t.timestamp() as f64)
}

fn next_midnight() -> f64 {
    (now() / DAY).floor() * DAY + DAY
}

/// 422 `Invalid <name>` if it doesn't parse; absent or blank gives None.
fn strict(p: &P, key: &str) -> Res<Option<f64>> {
    match p.get(key) {
        None => Ok(None),
        Some(s) => parse_time(s)
            .map(Some)
            .ok_or_else(|| unprocessable(format!("Invalid {key}"))),
    }
}

fn lenient(p: &P, keys: &[&str], default: f64) -> f64 {
    keys.iter()
        .filter_map(|k| p.get(k))
        .find_map(parse_time)
        .unwrap_or(default)
}

pub(crate) fn simple(s: i64) -> String {
    let (h, m) = (s / 3600, (s % 3600) / 60);
    match (h, m) {
        (0, 0) => "0m".into(),
        (h, 0) => format!("{h}h"),
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m}m"),
    }
}

pub(crate) fn detailed(s: i64) -> String {
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    [(h, 'h'), (m, 'm'), (sec, 's')]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, u)| format!("{n}{u}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn digital(s: i64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

pub(crate) fn iso(t: f64) -> String {
    DateTime::from_timestamp(t.floor() as i64, 0)
        .map_or_else(String::new, |d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn language_color(name: &str) -> &'static str {
    match name {
        "Rust" => "#dea584",
        "Python" => "#3572A5",
        "JavaScript" => "#f1e05a",
        "TypeScript" => "#3178c6",
        "Ruby" => "#701516",
        "Go" => "#00ADD8",
        "Java" => "#b07219",
        "Kotlin" => "#A97BFF",
        "Swift" => "#F05138",
        "C" => "#555555",
        "C++" => "#f34b7d",
        "C#" => "#178600",
        "HTML" => "#e34c26",
        "CSS" => "#563d7c",
        "SCSS" => "#c6538c",
        "Svelte" => "#ff3e00",
        "Vue" => "#41b883",
        "PHP" => "#4F5D95",
        "Shell" => "#89e051",
        "Bash" => "#89e051",
        "Lua" => "#000080",
        "Dart" => "#00B4AB",
        "Elixir" => "#6e4a7e",
        "Haskell" => "#5e5086",
        "Zig" => "#ec915c",
        "Markdown" => "#083fa1",
        "JSON" => "#292929",
        "YAML" => "#cb171e",
        "TOML" => "#9c4221",
        "SQL" => "#e38c00",
        "Dockerfile" => "#384d54",
        _ => "#888888",
    }
}

fn entry(name: &str, secs: i64, total: i64, color: bool) -> Value {
    let percent = if total > 0 {
        (100.0 * secs as f64 / total as f64 * 100.0).round() / 100.0
    } else {
        0.0
    };
    let name = if name.is_empty() { "Other" } else { name };
    let mut v = json!({
        "name": name,
        "total_seconds": secs,
        "text": simple(secs),
        "hours": secs / 3600,
        "minutes": (secs % 3600) / 60,
        "percent": percent,
        "digital": digital(secs),
    });
    if color {
        v["color"] = json!(language_color(name));
    }
    v
}

fn chunk(items: &[(String, f64)], total: i64, limit: usize, color: bool) -> Vec<Value> {
    let mut rows: Vec<(&str, i64)> = items
        .iter()
        .map(|(n, s)| (n.as_str(), s.round() as i64))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    if limit > 0 {
        rows.truncate(limit);
    }
    rows.into_iter()
        .map(|(n, s)| entry(n, s, total, color))
        .collect()
}

/// Ruby's `to_i` on a string: leading digits, anything else is 0.
fn to_i(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, s) = s
        .strip_prefix('-')
        .map_or((false, s.strip_prefix('+').unwrap_or(s)), |r| (true, r));
    let n: i64 = s
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    if neg {
        -n
    } else {
        n
    }
}

fn bounded_project_list(list: Option<Vec<String>>) -> Res<Option<Vec<String>>> {
    let Some(list) = list else { return Ok(None) };
    let mut seen = HashSet::with_capacity(list.len().min(MAX_PROJECT_FILTER_VALUES));
    let mut values = Vec::with_capacity(list.len().min(MAX_PROJECT_FILTER_VALUES));
    for value in list {
        if value.len() > MAX_PROJECT_FILTER_LEN {
            return Err(err(StatusCode::BAD_REQUEST, "project filter value is too long"));
        }
        if seen.insert(value.clone()) {
            if seen.len() > MAX_PROJECT_FILTER_VALUES {
                return Err(err(StatusCode::BAD_REQUEST, "too many project filter values"));
            }
            values.push(value);
        }
    }
    Ok(Some(values))
}

async fn canonical_filter(st: &St, user_id: i64, list: Option<Vec<String>>) -> Res<Option<HashSet<String>>> {
    match bounded_project_list(list)? {
        None => Ok(None),
        Some(l) => Ok(Some(aliases::canonical_list(&st.pool.get().await?, user_id, &l).await?.into_iter().collect())),
    }
}

pub(crate) fn counts(project: Option<&str>, projects: Option<&[String]>, hidden: &HashSet<String>) -> bool {
    project.is_some_and(|p| !hidden.contains(p) && projects.is_none_or(|l| l.iter().any(|name| name == p)))
}

fn counts_set(project: Option<&str>, projects: Option<&HashSet<String>>, hidden: &HashSet<String>) -> bool {
    project.is_some_and(|p| !hidden.contains(p) && projects.is_none_or(|names| names.contains(p)))
}

async fn credited(
    st: &St,
    user_id: i64,
    (start, end): (f64, f64),
    projects: Option<&HashSet<String>>,
    hidden: &HashSet<String>,
    keep: impl Fn(&str) -> bool,
) -> Res<Vec<Span>> {
    Ok(load_carved(st, user_id, start, end)
        .await?
        .into_iter()
        .filter(|s| s.end > s.start && keep(&s.class))
        .filter(|s| counts_set(s.project.as_deref(), projects, hidden))
        .collect())
}

fn intervals(spans: &[Span]) -> Vec<Interval> {
    union(spans.iter().map(|s| (s.start, s.end)).collect())
}

pub(crate) fn carve(spans: &[&Span]) -> Vec<(String, f64)> {
    let mut classes: Vec<&str> = CLASS_ORDER.to_vec();
    for s in spans {
        if !classes.contains(&s.class.as_str()) {
            classes.push(&s.class);
        }
    }
    let mut covered: Vec<Interval> = Vec::new();
    let mut out = Vec::new();
    for class in classes {
        let own: Vec<Interval> = spans
            .iter()
            .filter(|s| s.class == class)
            .map(|s| (s.start, s.end))
            .collect();
        if own.is_empty() {
            continue;
        }
        let before = total_secs(&covered);
        covered = union(covered.into_iter().chain(own).collect());
        out.push((class.to_string(), total_secs(&covered) - before));
    }
    out
}

async fn agent_seconds(st: &St, user_id: i64, (start, end): (f64, f64), projects: Option<&HashSet<String>>, hidden: &HashSet<String>) -> Res<f64> {
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT s.start_ts, s.end_ts, COALESCE(a.canonical, s.project) FROM agent_spans s
             LEFT JOIN project_aliases a ON a.user_id = s.user_id AND a.alias = s.project
             WHERE s.user_id = $1 AND s.start_ts >= $2 AND s.start_ts < $3 AND s.end_ts > $4",
            &[&user_id, &(start - MAX_SPAN), &end, &start],
        )
        .await?;
    let iv = rows
        .iter()
        .filter(|r| counts_set(r.get(2), projects, hidden))
        .map(|r| (r.get::<_, f64>(0).max(start), r.get::<_, f64>(1).min(end)))
        .filter(|(s, e)| e > s)
        .collect();
    Ok(total_secs(&union(iv)))
}

/// Only gaps of at most two minutes between coding heartbeats count; a longer one contributes nothing.
async fn unique_seconds(st: &St, user_id: i64, (start, end): (f64, f64), projects: &HashSet<String>, hidden: &HashSet<String>) -> Res<i64> {
    let names: Vec<String> = projects.iter().filter(|p| !hidden.contains(*p)).cloned().collect();
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT h.time FROM heartbeats h LEFT JOIN project_aliases a ON a.user_id = h.user_id AND a.alias = h.project
             WHERE h.user_id = $1 AND COALESCE(a.canonical, h.project) = ANY($2) AND COALESCE(h.category, 'coding') = 'coding'
             AND h.time >= $3 AND h.time <= $4 AND h.time >= 0 AND h.time <= $5 ORDER BY h.time",
            &[&user_id, &names, &start, &end, &MAX_TIME],
        )
        .await?;
    let times: Vec<f64> = rows.iter().map(|r| r.get(0)).collect();
    let secs: f64 = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|g| *g > 0.0 && *g <= HEARTBEAT_TIMEOUT)
        .sum();
    Ok(secs.floor() as i64)
}

/// Heartbeat categories as Hackatime normalizes what a caller asks for.
fn categories(s: &str) -> Vec<String> {
    csv(s)
        .iter()
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty())
        .map(|c| if c == "ai_coding" { "ai coding".to_string() } else { c })
        .collect()
}

async fn stats(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(ident): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let p = P(q);
    let caller = authenticate(&st, &h, &ext, &p).await?;
    let (t, access) = open(&st, &caller, &ident, "stats").await?;
    let u = &t.user;

    let start = strict(&p, "start_date")?;
    let end = strict(&p, "end_date")?;
    let projects = canonical_filter(&st, u.id, p.get("filter_by_project").map(csv)).await?;
    let features = p
        .raw("features")
        .map_or_else(|| vec!["languages".to_string()], csv);
    let limit = p.raw("limit").map_or(0, to_i).max(0) as usize;
    let no_ai = p.is_true("no_ai_coding");
    let test = p.is_true("test_param");
    let hidden = hidden_for(&st, &t, &access).await?;
    // Hidden project names are masked in public aggregates, but their time remains part of the total.
    // An explicit project filter still respects the hidden-name boundary.
    let hidden_for_count = if projects.is_none() { HashSet::new() } else { hidden.clone() };
    let not_ai = |class: &str| !no_ai || category(class) != "ai coding";
    let coarse = to_the_day(&access);
    let shows = shown_to(&st, &t, &access).await?;

    if p.is_true("total_seconds") {
        // Only this branch reads filter_by_category, and not in strict (test_param) mode. Parallax credit is
        // already clipped to the window, so boundary_aware has nothing left to change.
        let cats: Option<Vec<String>> = if test { None } else { p.get("filter_by_category").map(categories) };
        let win = window_for(coarse, bounded(if test {
            (start.unwrap_or_else(|| years_ago(10)).floor(), end.map_or(next_midnight() - 1.0, f64::floor))
        } else {
            (start.unwrap_or_else(|| years_ago(10)), end.unwrap_or_else(next_midnight))
        }));
        let keep = |class: &str| not_ai(class) && cats.as_ref().is_none_or(|c| c.iter().any(|x| x == category(class)));
        let spans = credited(&st, u.id, win, projects.as_ref(), &hidden_for_count, keep).await?;
        return Ok(Json(json!({ "total_seconds": total_secs(&intervals(&spans)).round() as i64 })));
    }

    let win = window_for(coarse, bounded((start.unwrap_or_else(|| years_ago(10)).floor(), end.map_or(next_midnight() - 1.0, f64::floor))));
    let spans = credited(&st, u.id, win, projects.as_ref(), &hidden_for_count, not_ai).await?;
    let credit = intervals(&spans);
    let total = total_secs(&credit).round() as i64;

    let (start_i, end_i) = (win.0 as i64, win.1 as i64);
    // Whole days only, and an integer average, as Hackatime computes them.
    let days = (end_i - start_i).div_euclid(86_400);
    let average = if days == 0 { 0 } else { total / days };
    let mut data = json!({
        "username": u.display_name.as_deref().unwrap_or(&u.username),
        "user_id": u.id.to_string(),
        "is_coding_activity_visible": true,
        "is_other_usage_visible": true,
        "status": "ok",
        "start": iso(win.0),
        "end": iso(win.1),
        "range": "all_time",
        "human_readable_range": "All Time",
        "total_seconds": total,
        "daily_average": average,
        "human_readable_total": detailed(total),
        "human_readable_daily_average": detailed(average),
    });
    if features.iter().any(|f| f == "languages") {
        let list = if shows.languages { languages(&st, u.id, &credit, win.0, win.1).await? } else { Vec::new() };
        data["languages"] = json!(chunk(&list, total, limit, true));
    }
    if features.iter().any(|f| f == "projects") {
        let by_project = by(&spans.iter().collect::<Vec<_>>(), |s| {
            let name = s.project.as_deref().unwrap_or_default();
            if hidden.contains(name) { "Private projects".to_string() } else { name.to_string() }
        });
        data["projects"] = json!(chunk(&by_project, total, limit, false));
    }
    if let Some(list) = projects.as_ref().filter(|_| p.raw("features").is_some_and(|f| f.contains("projects"))) {
        data["unique_total_seconds"] = json!(unique_seconds(&st, u.id, win, list, &hidden).await?);
    }
    let today = Utc::now().with_timezone(&u.tz()).date_naive();
    let streak = {
        let c = st.pool.get().await?;
        streak::current(&c, u.id, today).await?
    };
    // Hackatime's answer always has a number here, so a streak that isn't shown reads as none.
    data["streak"] = json!(if shows.streak { streak } else { 0 });

    let carved = carve(&spans.iter().collect::<Vec<_>>());
    let mut cats: BTreeMap<&str, f64> = CATEGORIES.iter().map(|c| (*c, 0.0)).collect();
    for (class, secs) in &carved {
        *cats.entry(category(class)).or_default() += secs;
    }
    let parallax = json!({
        "focus_seconds": carved.iter().map(|(c, s)| (c.clone(), s.round() as i64)).collect::<BTreeMap<_, _>>(),
        "categories": cats.into_iter().map(|(c, s)| (c, s.round() as i64)).collect::<BTreeMap<_, _>>(),
        "agent_seconds": agent_seconds(&st, u.id, win, projects.as_ref(), &hidden_for_count).await?.round() as i64,
    });
    data["parallax"] = parallax;
    Ok(Json(
        json!({ "data": data, "trust_factor": trust_json(&t.trust) }),
    ))
}

async fn heartbeat_projects(
    st: &St,
    user_id: i64,
    (start, end): (f64, f64),
) -> Res<BTreeSet<String>> {
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT DISTINCT COALESCE(a.canonical, h.project) FROM heartbeats h
             LEFT JOIN project_aliases a ON a.user_id = h.user_id AND a.alias = h.project
             WHERE h.user_id = $1 AND h.project IS NOT NULL AND h.project <> ''
             AND h.time >= $2 AND h.time <= $3 AND h.time >= 0 AND h.time <= $4",
            &[&user_id, &start, &end, &MAX_TIME],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

async fn projects(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(ident): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let p = P(q);
    let caller = authenticate(&st, &h, &ext, &p).await?;
    let (t, access) = open(&st, &caller, &ident, "projects").await?;
    let hidden = hidden_for(&st, &t, &access).await?;
    let (since, until) = window_for(to_the_day(&access), bounded((
        lenient(&p, &["since", "start", "start_date"], ((now() - 30.0 * DAY) / DAY).floor() * DAY),
        lenient(&p, &["until", "until_date", "end", "end_date"], now()),
    )));
    let mut names = heartbeat_projects(&st, t.user.id, (since, until)).await?;
    names.extend(
        credited(&st, t.user.id, (since, until), None, &hidden, |_| true)
            .await?
            .into_iter()
            .filter_map(|s| s.project),
    );
    names.retain(|n| !hidden.contains(n));
    Ok(Json(json!({ "projects": names })))
}

async fn project_rows(
    st: &St,
    t: &Target,
    hidden: &HashSet<String>,
    win: (f64, f64),
    only: Option<&[String]>,
    coarse: bool,
) -> Res<Vec<Value>> {
    let win = window_for(coarse, win);
    let stamp = |t: f64| iso(if coarse { (t / DAY).floor() * DAY } else { t });
    let only = canonical_filter(st, t.user.id, only.map(<[String]>::to_vec)).await?;
    let only = only.as_ref();
    let spans = credited(st, t.user.id, win, only, hidden, |_| true).await?;
    let seconds: HashMap<String, f64> = by(&spans.iter().collect::<Vec<_>>(), |s| {
        s.project.clone().unwrap_or_default()
    })
    .into_iter()
    .collect();
    let mut seen: HashMap<String, (f64, f64)> = HashMap::new();
    for s in &spans {
        let e = seen
            .entry(s.project.clone().unwrap_or_default())
            .or_insert((s.start, s.end));
        e.0 = e.0.min(s.start);
        e.1 = e.1.max(s.end);
    }

    let c = st.pool.get().await?;
    let only_names: Option<Vec<String>> = only.map(|names| names.iter().cloned().collect());
    let beats = c
        .query(
            "SELECT COALESCE(a.canonical, h.project), count(*), min(h.time), max(h.time),
                    array_agg(DISTINCT h.language ORDER BY h.language) FILTER (WHERE h.language IS NOT NULL AND h.language <> '')
             FROM heartbeats h LEFT JOIN project_aliases a ON a.user_id = h.user_id AND a.alias = h.project
             WHERE h.user_id = $1 AND h.project IS NOT NULL AND h.project <> ''
               AND h.time >= $2 AND h.time <= $3 AND h.time >= 0 AND h.time <= $4
               AND ($5::text[] IS NULL OR COALESCE(a.canonical, h.project) = ANY($5))
             GROUP BY 1",
            &[&t.user.id, &win.0, &win.1, &MAX_TIME, &only_names],
        )
        .await?;
    let repos: HashMap<String, (Option<String>, bool)> = c
        .query(
            "SELECT id, repo_url, archived FROM projects WHERE user_id = $1",
            &[&t.user.id],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), (r.get(1), r.get(2))))
        .collect();

    struct Beats {
        count: i64,
        first: f64,
        last: f64,
        languages: Vec<String>,
    }
    let beats: HashMap<String, Beats> = beats
        .iter()
        .map(|r| {
            (
                r.get(0),
                Beats {
                    count: r.get(1),
                    first: r.get(2),
                    last: r.get(3),
                    languages: r.get::<_, Option<Vec<String>>>(4).unwrap_or_default(),
                },
            )
        })
        .collect();

    let names: BTreeSet<&String> = seconds
        .keys()
        .chain(beats.keys())
        .filter(|n| !hidden.contains(*n))
        .collect();
    let mut rows: Vec<(i64, Value)> = names
        .into_iter()
        .map(|name| {
            let b = beats.get(name);
            let s = seen.get(name);
            let first = [b.map(|b| b.first), s.map(|s| s.0)]
                .into_iter()
                .flatten()
                .fold(f64::INFINITY, f64::min);
            let last = [b.map(|b| b.last), s.map(|s| s.1)]
                .into_iter()
                .flatten()
                .fold(f64::NEG_INFINITY, f64::max);
            let total = seconds.get(name).map_or(0, |s| s.round() as i64);
            let row = json!({
                "name": name,
                "total_seconds": total,
                "languages": b.map(|b| b.languages.clone()).unwrap_or_default(),
                "repo_url": repos.get(name).and_then(|r| r.0.clone()),
                "total_heartbeats": b.map_or(0, |b| b.count),
                "first_heartbeat": stamp(first),
                "last_heartbeat": stamp(last),
                "most_recent_heartbeat": stamp(last),
                "archived": repos.get(name).is_some_and(|r| r.1),
            });
            (total, row)
        })
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(rows.into_iter().map(|r| r.1).collect())
}

fn details_window(p: &P) -> (f64, f64) {
    bounded((lenient(p, &["start", "start_date"], years_ago(1)), lenient(p, &["end", "end_date"], now())))
}

async fn project(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path((ident, name)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let p = P(q);
    let caller = authenticate(&st, &h, &ext, &p).await?;
    let (t, access) = open(&st, &caller, &ident, "project").await?;
    if name.trim().is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "whats the name?"));
    }
    let hidden = hidden_for(&st, &t, &access).await?;
    let mut rows = project_rows(&st, &t, &hidden, details_window(&p), Some(&[name]), to_the_day(&access)).await?;
    without_languages(&mut rows, shown_to(&st, &t, &access).await?);
    rows.into_iter()
        .find(|r| r["archived"] == false)
        .map(Json)
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "found nuthin"))
}

async fn projects_details(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(ident): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let p = P(q);
    let caller = authenticate(&st, &h, &ext, &p).await?;
    let (t, access) = open(&st, &caller, &ident, "projects_details").await?;
    let hidden = hidden_for(&st, &t, &access).await?;
    let names = p
        .get("projects")
        .map(csv)
        .map(|values| values.into_iter().map(|value| value.trim().to_string()).filter(|value| !value.is_empty()).collect());
    let names = bounded_project_list(names)?.unwrap_or_default();
    let only = (!names.is_empty()).then_some(names.as_slice());
    let mut rows = project_rows(&st, &t, &hidden, details_window(&p), only, to_the_day(&access)).await?;
    rows.retain(|r| r["archived"] == false);
    without_languages(&mut rows, shown_to(&st, &t, &access).await?);
    Ok(Json(json!({ "projects": rows })))
}

async fn heartbeat_spans(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(ident): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let p = P(q);
    let caller = authenticate(&st, &h, &ext, &p).await?;
    let (t, access) = open(&st, &caller, &ident, SPANS).await?;
    // When someone was at work, to the second, is not for strangers, public profile or not.
    if !access.spans {
        return Err(err(
            StatusCode::FORBIDDEN,
            "spans are only shown to their owner",
        ));
    }
    let (start, end) = bounded((strict(&p, "start_date")?.unwrap_or_else(|| years_ago(10)), strict(&p, "end_date")?.unwrap_or_else(next_midnight)));
    let projects = p.get("project").map(|s| vec![s.to_string()]).or_else(|| p.get("filter_by_project").map(csv));
    let projects = canonical_filter(&st, t.user.id, projects).await?;
    let hidden = hidden_for(&st, &t, &access).await?;
    let spans = credited(&st, t.user.id, (start, end), projects.as_ref(), &hidden, |_| true).await?;
    let list: Vec<Value> = intervals(&spans)
        .into_iter()
        .map(|(s, e)| (s, e, (e - s).round() as i64))
        .filter(|(_, _, d)| *d > 0)
        .map(|(s, e, d)| json!({ "start_time": s, "end_time": e, "duration": d }))
        .collect();
    Ok(Json(json!({ "spans": list })))
}

/// Open to anyone for any account, private and banned ones too, as Hackatime has it.
async fn trust_factor(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(ident): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    let caller = authenticate(&st, &h, &ext, &P(q)).await?;
    let t = find_for(&st, &caller, &ident).await?.ok_or_else(missing_user)?;
    if let Caller::Program(k) = &caller {
        programs::audit_read(&st, k, t.user.id, "trust_factor").await?;
        if let Some(a) = connections::allowed(&st.pool.get().await?, k.program_id, t.user.id).await? {
            connections::note_read(&st.pool, a.grant, t.user.id, &k.program).await?;
        }
    }
    Ok(Json(trust_json(&t.trust)))
}

/// The app's token behind an `authenticated` route, once it has the scope. A banned person's answers only where
/// `banned_too`, as Hackatime's `me` does.
pub(crate) async fn app_caller(
    st: &St,
    h: &HeaderMap,
    ext: &Extensions,
    p: &P,
    scope: &str,
    banned_too: bool,
) -> Res<connections::Token> {
    let Caller::App(a) = authenticate(st, h, ext, p).await? else {
        return Err(err(StatusCode::UNAUTHORIZED, "invalid_token"));
    };
    if a.banned && !banned_too && a.allowed.has(scope) {
        return Err(unauthorized());
    }
    app_read(st, &a, scope).await?;
    Ok(a)
}

/// The person behind an app's token, for the `authenticated` routes.
async fn own(st: &St, h: &HeaderMap, ext: &Extensions, p: &P, scope: &str) -> Res<Target> {
    let a = app_caller(st, h, ext, p, scope, false).await?;
    find(st, &a.user_id.to_string()).await?.ok_or_else(missing_user)
}

async fn my_profile(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<HashMap<String, String>>) -> Res<Json<Value>> {
    let a = app_caller(&st, &h, &ext, &P(q), "profile", true).await?;
    let t = find(&st, &a.user_id.to_string()).await?.ok_or_else(missing_user)?;
    let c = st.pool.get().await?;
    let r = c.query_one("SELECT email, slack_id FROM users WHERE id = $1", &[&t.user.id]).await?;
    let email: Option<String> = r.get(0);
    // Only a verified program that holds a client secret is told of suspicion, as Hackatime tells its verified
    // confidential apps.
    let trusted_app: bool = c
        .query_one("SELECT verified AND client_secret_hash IS NOT NULL FROM programs WHERE slug = $1", &[&a.slug])
        .await?
        .get(0);
    let trust = match t.trust.as_str() {
        "suspicious" if trusted_app => json!({ "trust_level": "yellow", "trust_value": 3 }),
        other => trust_json(other),
    };
    Ok(Json(json!({
        "id": t.user.id,
        "username": t.user.username,
        "display_name": t.user.display_name,
        "emails": email.into_iter().collect::<Vec<_>>(),
        "slack_id": r.get::<_, Option<String>>(1),
        "github_username": null,
        "trust_factor": trust,
    })))
}

fn date_param(p: &P, key: &str, default: NaiveDate) -> Res<NaiveDate> {
    match p.get(key) {
        None => Ok(default),
        // A full time counts as its UTC day.
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .ok()
            .or_else(|| parse_time(s).and_then(|t| DateTime::from_timestamp(t.floor() as i64, 0)).map(|t| t.date_naive()))
            .ok_or_else(|| unprocessable(format!("Invalid {key}"))),
    }
}

/// Counted time over whole UTC days, both ends included.
async fn my_hours(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<HashMap<String, String>>) -> Res<Json<Value>> {
    let p = P(q);
    let t = own(&st, &h, &ext, &p, "read").await?;
    let today = Utc::now().date_naive();
    let week_ago = today.checked_sub_days(chrono::Days::new(7)).unwrap_or(today);
    let (from, to) = (date_param(&p, "start_date", week_ago)?, date_param(&p, "end_date", today)?);
    let midnight = |d: NaiveDate| d.and_hms_opt(0, 0, 0).map_or(0.0, |t| t.and_utc().timestamp() as f64);
    let (start, end) = bounded((midnight(from), midnight(to) + DAY));
    let spans = load_carved(&st, t.user.id, start, end).await?;
    let total = total_secs(&union(spans.iter().filter(|s| s.end > s.start).map(|s| (s.start, s.end)).collect()));
    let from = DateTime::from_timestamp(start as i64, 0).map_or(from, |d| d.date_naive());
    Ok(Json(json!({ "start_date": from.to_string(), "end_date": to.to_string(), "total_seconds": total.round() as i64 })))
}

/// All time, as far as `MAX_READ` goes, unless the app asks for less.
async fn my_projects(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<HashMap<String, String>>) -> Res<Json<Value>> {
    let p = P(q);
    let t = own(&st, &h, &ext, &p, "read").await?;
    let hidden = hidden_projects(&st, t.user.id).await?;
    let window = bounded((lenient(&p, &["start", "start_date"], 0.0), lenient(&p, &["end", "end_date"], now())));
    let names: Option<Vec<String>> = p.get("projects").map(|s| csv(s).iter().map(|n| n.trim().to_string()).collect());
    let all = p.is_true("include_archived");
    let projects: Vec<Value> = project_rows(&st, &t, &hidden, window, names.as_deref(), false)
        .await?
        .into_iter()
        .filter(|r| all || r["archived"] == false)
        .map(|r| {
            json!({ "name": r["name"], "total_seconds": r["total_seconds"], "most_recent_heartbeat": r["most_recent_heartbeat"],
                    "languages": r["languages"], "archived": r["archived"] })
        })
        .collect();
    Ok(Json(json!({ "projects": projects })))
}

async fn my_streak(State(st): State<St>, h: HeaderMap, ext: Extensions, Query(q): Query<HashMap<String, String>>) -> Res<Json<Value>> {
    let t = own(&st, &h, &ext, &P(q), "read").await?;
    let today = Utc::now().with_timezone(&t.user.tz()).date_naive();
    let days = streak::current(&st.pool.get().await?, t.user.id, today).await?;
    Ok(Json(json!({ "streak_days": days })))
}

async fn board(
    st: St,
    h: HeaderMap,
    ext: Extensions,
    q: HashMap<String, String>,
    period: Period,
) -> Res<Json<Value>> {
    let p = P(q);
    // The leaderboard is everyone's data, which a personal token never reads. An app reads it as anyone does.
    if matches!(authenticate(&st, &h, &ext, &p).await?, Caller::Token(_)) {
        return Err(err(StatusCode::FORBIDDEN, "API tokens read only their owner's data"));
    }
    let limit = p.get("limit").map_or(1000, to_i).clamp(1, 200);
    let c = st.pool.get().await?;
    let entries = leaderboard::top(&c, period, limit).await?;
    let today = Utc::now().date_naive();
    let (name, start, range) = match period {
        Period::Today => ("daily", today, "Today".to_string()),
        _ => {
            let from = today.checked_sub_days(chrono::Days::new(6)).unwrap_or(today);
            // Hackatime dates this board by its last day.
            ("last_7_days", today, format!("{} - {}", from.format("%b %d"), today.format("%b %d, %Y")))
        }
    };
    let rows: Vec<Value> = entries
        .iter()
        .map(|e| {
            json!({
                "rank": e.rank,
                "user": {
                    "id": e.user_id,
                    "username": e.display_name.as_deref().unwrap_or(&e.username),
                    "handle": e.username,
                    "avatar_url": e.avatar_url,
                },
                "total_seconds": e.seconds.round() as i64,
            })
        })
        .collect();
    Ok(Json(json!({
        "period": name,
        "start_date": start.format("%Y-%m-%d").to_string(),
        "date_range": range,
        "generated_at": iso(now()),
        "entries": rows,
    })))
}

async fn daily_board(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    board(st, h, ext, q, Period::Today).await
}

async fn weekly_board(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    board(st, h, ext, q, Period::Week).await
}

/// Only a participant who allowed this program `profile` is found. Anyone else answers like nobody at all.
async fn lookup(
    st: &St,
    h: &HeaderMap,
    ext: &Extensions,
    q: HashMap<String, String>,
    (column, key, value): (&str, &str, String),
) -> Res<Json<Value>> {
    let caller = authenticate(st, h, ext, &P(q)).await?;
    let Caller::Program(k) = caller else {
        return Err(err(StatusCode::UNAUTHORIZED, "Unauthorized"));
    };
    let Some((user_id, grant)) = participant(st, &k, column, &value).await? else {
        let mut missing = missing_user();
        missing.body[key] = json!(value);
        return Err(missing);
    };
    programs::audit_read(st, &k, user_id, "lookup").await?;
    connections::note_read(&st.pool, grant, user_id, &k.program).await?;
    let mut found = json!({ "user_id": user_id });
    found[key] = json!(value);
    Ok(Json(found))
}

async fn lookup_slack_uid(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(uid): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    lookup(&st, &h, &ext, q, ("slack_id", "slack_uid", uid)).await
}

async fn lookup_email(
    State(st): State<St>,
    h: HeaderMap,
    ext: Extensions,
    Path(email): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Res<Json<Value>> {
    lookup(&st, &h, &ext, q, ("email", "email", email)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_like_rails_in_utc() {
        assert_eq!(parse_time("2026-06-01"), Some(1_780_272_000.0));
        assert_eq!(parse_time("2026-06-01T00:00:00Z"), Some(1_780_272_000.0));
        assert_eq!(parse_time("2026-06-01 00:00:00"), Some(1_780_272_000.0));
        assert_eq!(
            parse_time("2026-06-01T02:00:00+02:00"),
            Some(1_780_272_000.0)
        );
        assert_eq!(parse_time("2026-06-01T00:00:00.5Z"), Some(1_780_272_000.5));
        assert_eq!(parse_time("2026-06-01T00:00"), Some(1_780_272_000.0));
        assert_eq!(parse_time("2026/06/01"), Some(1_780_272_000.0));
        assert_eq!(parse_time("yesterday"), None);
        assert_eq!(parse_time("2026-13-01"), None);
    }

    #[test]
    fn a_window_is_two_years_and_days_to_come_take_none_of_them() {
        let end = next_midnight();
        assert_eq!(bounded((0.0, end)), (end - MAX_READ, end));
        assert_eq!(bounded((0.0, end + 1e9)), (end - MAX_READ, end + 1e9));
        assert_eq!(bounded((end - DAY, end)), (end - DAY, end));
    }

    #[test]
    fn durations_read_like_hackatime() {
        assert_eq!(detailed(0), "");
        assert_eq!(detailed(3600), "1h");
        assert_eq!(detailed(18_610), "5h 10m 10s");
        assert_eq!(simple(0), "0m");
        assert_eq!(simple(14_820), "4h 7m");
        assert_eq!(digital(9000), "02:30:00");
    }

    #[test]
    fn ruby_style_parsing() {
        assert_eq!(to_i("5x"), 5);
        assert_eq!(to_i("abc"), 0);
        assert_eq!(to_i("-3"), -3);
        assert_eq!(csv("a,b,,"), vec!["a", "b"]);
        assert!(csv(",").is_empty());
    }

    #[test]
    fn project_filters_deduplicate_and_reject_large_inputs() {
        let duplicates = vec!["same/project".to_string(); 80];
        assert_eq!(bounded_project_list(Some(duplicates)).unwrap().unwrap(), vec!["same/project".to_string()]);

        let too_many = (0..=MAX_PROJECT_FILTER_VALUES).map(|i| format!("org/project-{i}")).collect();
        assert_eq!(bounded_project_list(Some(too_many)).unwrap_err().status, StatusCode::BAD_REQUEST);

        let too_long = vec!["x".repeat(MAX_PROJECT_FILTER_LEN + 1)];
        assert_eq!(bounded_project_list(Some(too_long)).unwrap_err().status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn project_filter_match_uses_set_membership() {
        let projects = HashSet::from(["org/a".to_string(), "org/b".to_string()]);
        let hidden = HashSet::new();
        assert!(counts_set(Some("org/b"), Some(&projects), &hidden));
        assert!(!counts_set(Some("org/c"), Some(&projects), &hidden));
    }

    #[test]
    fn strangers_get_whole_days() {
        let day = 20_000.0 * DAY;
        assert_eq!(whole_days((day + 3600.0, day + 7200.0)), (day, day + DAY));
        assert_eq!(whole_days((day, day + DAY)), (day, day + DAY));
        assert_eq!(whole_days((day, day + DAY - 1.0)), (day, day + DAY - 1.0), "a default window stays as it was");
        assert_eq!(whole_days((day + 1.0, day + 1.0)), (day, day + DAY));
    }

    #[test]
    fn classes_map_to_categories() {
        for (c, cat) in [
            ("interaction", "ai coding"),
            ("docs", "researching"),
            ("typing", "ai coding"),
            ("reading", "ai coding"),
            ("editing", "coding"),
            ("terminal", "coding"),
            ("testing", "running tests"),
            ("bridge", "ai coding"),
            ("trip", "ai coding"),
        ] {
            assert_eq!(category(c), cat);
        }
    }
}
