use std::collections::HashMap;
use std::sync::OnceLock;

use askama::Template;
use axum::extract::{FromRequestParts, Query, State};
use axum::http::{header, request::Parts, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Form, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::pages::{ago, os_name};
use super::{Base, Ctx};
use crate::accounts::{self, check_username};
use crate::aliases::{self, canon_projects};
use crate::auth::{clear_session, MaybeSignedIn, Session, SignedIn};
use crate::{audit, credit, live, tokens, webhooks};
use crate::util::{clean, err, now, Res};
use crate::St;

pub fn timezones() -> &'static [&'static str] {
    static TZ: OnceLock<Vec<&'static str>> = OnceLock::new();
    TZ.get_or_init(|| {
        let mut v: Vec<&'static str> = chrono_tz::TZ_VARIANTS.iter().map(|t| t.name()).collect();
        v.sort_unstable();
        v
    })
}

#[derive(Serialize)]
pub struct Profile {
    pub username: String,
    pub display_name: String,
    pub is_public: bool,
    pub show_ai_tools: bool,
    pub hide_projects: bool,
    pub timezone: String,
    pub email: Option<String>,
    pub slack_id: Option<String>,
    pub verification_status: Option<String>,
}

#[derive(Serialize)]
pub struct ProjectRow {
    pub id: String,
    pub hidden: bool,
    pub repo_url: Option<String>,
    pub merged: Vec<String>,
}

#[derive(Serialize)]
pub struct DeviceRow {
    pub id: i64,
    pub name: String,
    pub os: String,
    pub version: Option<String>,
    pub last_seen: String,
    pub revoked: bool,
}

#[derive(Serialize)]
pub struct KeyInfo {
    pub prefix: String,
    pub created: String,
    pub last_used: String,
}

#[derive(Template, Serialize)]
#[template(path = "settings.html")]
struct SettingsPage {
    #[serde(skip)]
    base: Base,
    profile: Profile,
    timezones: &'static [&'static str],
    projects: Vec<ProjectRow>,
    merge_targets: Vec<String>,
    devices: Vec<DeviceRow>,
    key: Option<KeyInfo>,
    #[serde(skip)]
    new_key: Option<String>,
    #[serde(skip)]
    notice: Option<String>,
    #[serde(skip)]
    error: Option<String>,
    self_delete: bool,
    tokens: tokens::Settings,
    token_data: bool,
    markdown_reading: bool,
}

const NOTICES: &[(&str, &str)] = &[
    ("profile", "Profile saved."),
    ("project", "Project visibility saved."),
    ("device", "Device updated."),
    ("revoked", "Device disconnected. It can't upload anymore."),
    ("reading_saved", "Markdown reading preference saved."),
    ("tokens_on", "Token stats are on. Your devices start sending them within a few minutes."),
    ("tokens_saved", "Token stats saved."),
    ("tokens_off", "Token stats are off."),
    ("tokens_deleted", "Token stats are off, and the ones Parallax had are deleted."),
];

#[derive(Deserialize)]
pub struct NoticeQ {
    done: Option<String>,
}

async fn settings_page(st: &St, ctx: &Ctx, s: &Session, notice: Option<String>, error: Option<String>, new_key: Option<String>) -> Res<SettingsPage> {
    let c = st.pool.get().await?;
    let u = c
        .query_one(
            "SELECT username, display_name, is_public, show_ai_tools, timezone, email, slack_id, verification_status, hide_projects FROM users WHERE id = $1",
            &[&s.user.id],
        )
        .await?;
    let profile = Profile {
        username: u.get(0),
        display_name: u.get::<_, Option<String>>(1).unwrap_or_default(),
        is_public: u.get(2),
        show_ai_tools: u.get(3),
        timezone: u.get(4),
        email: u.get(5),
        slack_id: u.get(6),
        verification_status: u.get(7),
        hide_projects: u.get(8),
    };
    let mut merged: HashMap<String, Vec<String>> = HashMap::new();
    for (alias, canonical) in aliases::map(&c, s.user.id).await? {
        merged.entry(canonical).or_default().push(alias);
    }
    let projects: Vec<ProjectRow> = c
        .query(&format!("SELECT id, hidden, repo_url FROM {} p ORDER BY last_seen DESC LIMIT 200", canon_projects!()), &[&s.user.id])
        .await?
        .iter()
        .map(|r| {
            let id: String = r.get(0);
            let mut merged = merged.remove(&id).unwrap_or_default();
            merged.sort();
            ProjectRow { id, hidden: r.get(1), repo_url: r.get(2), merged }
        })
        .collect();
    let merge_targets = projects.iter().map(|p| p.id.clone()).collect();
    let devices = c
        .query(
            "SELECT id, name, os, client_version, extract(epoch FROM now() - last_seen_at)::float8, revoked_at IS NOT NULL
             FROM devices WHERE user_id = $1 ORDER BY revoked_at IS NOT NULL, id",
            &[&s.user.id],
        )
        .await?
        .iter()
        .map(|r| DeviceRow {
            id: r.get(0),
            name: r.get(1),
            os: os_name(&r.get::<_, String>(2)),
            version: r.get(3),
            last_seen: r.get::<_, Option<f64>>(4).map_or_else(|| "not seen yet".to_string(), |a| format!("seen {}", ago(a))),
            revoked: r.get(5),
        })
        .collect();
    let key = c
        .query_opt(
            "SELECT prefix, to_char(created_at, 'YYYY-MM-DD'), COALESCE(to_char(last_used_at, 'YYYY-MM-DD HH24:MI'), 'never')
             FROM api_keys WHERE user_id = $1 AND kind = 'editor' AND revoked_at IS NULL",
            &[&s.user.id],
        )
        .await?
        .map(|r| KeyInfo { prefix: r.get(0), created: r.get(1), last_used: r.get(2) });
    let token_settings = tokens::settings(&c, s.user.id).await?;
    let token_data = tokens::any(&c, s.user.id, None).await?;
    Ok(SettingsPage {
        base: Base::new(st, ctx, "Settings · Parallax"),
        profile,
        timezones: timezones(),
        projects,
        merge_targets,
        devices,
        key,
        new_key,
        notice,
        error,
        self_delete: st.config.self_delete,
        tokens: token_settings,
        token_data,
        markdown_reading: c.query_one("SELECT markdown_reading FROM users WHERE id = $1", &[&s.user.id]).await?.get(0),
    })
}

async fn show(st: &St, ctx: &Ctx, s: &Session, status: StatusCode, notice: Option<String>, error: Option<String>, new_key: Option<String>) -> Res<Response> {
    let page = settings_page(st, ctx, s, notice, error, new_key).await?;
    let mut response = super::render_workspace(&page)?;
    *response.status_mut() = status;
    Ok(response)
}

pub async fn page(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, Query(q): Query<NoticeQ>) -> Res<Response> {
    let notice = q.done.and_then(|d| NOTICES.iter().find(|n| n.0 == d).map(|n| n.1.to_string()));
    show(&st, &ctx, &s, StatusCode::OK, notice, None, None).await
}

fn private_json<T: Serialize>(status: StatusCode, data: T) -> Response {
    let mut res = (status, Json(data)).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().append(header::VARY, HeaderValue::from_static("Accept"));
    res
}

/// The same settings snapshot as the signed-in legacy page, without the HTML base,
/// notices or any one-time editor key. Only the current session can read it.
pub async fn data(State(st): State<St>, ctx: Ctx, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    let Some(s) = s else {
        return private_json(StatusCode::UNAUTHORIZED, json!({ "error": "Sign in first." }));
    };
    match settings_page(&st, &ctx, &s, None, None, None).await {
        Ok(page) => private_json(StatusCode::OK, page),
        Err(e) => private_json(e.status, e.body),
    }
}

pub struct SettingsOutput(bool);

impl FromRequestParts<St> for SettingsOutput {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &St) -> Result<Self, Self::Rejection> {
        Ok(Self(parts.headers.get(header::ACCEPT).and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.split(',').any(|mime| mime.trim() == "application/json"))))
    }
}

fn notice_text(what: &str) -> &str {
    NOTICES.iter().find(|n| n.0 == what).map_or("Saved.", |n| n.1)
}

impl SettingsOutput {
    fn done(&self, what: &str, anchor: &str) -> Response {
        if self.0 {
            private_json(StatusCode::OK, json!({ "message": notice_text(what) }))
        } else {
            Redirect::to(&format!("/settings?done={what}{anchor}")).into_response()
        }
    }

    async fn detail(&self, st: &St, ctx: &Ctx, s: &Session, status: StatusCode, text: String) -> Res<Response> {
        if self.0 {
            let field = if status.is_success() { "message" } else { "error" };
            return Ok(private_json(status, json!({ (field): text })));
        }
        let (notice, error) = if status.is_success() { (Some(text), None) } else { (None, Some(text)) };
        show(st, ctx, s, status, notice, error, None).await
    }

    fn missing(&self) -> Response {
        private_json(StatusCode::NOT_FOUND, json!({ "error": "This item no longer belongs to your settings." }))
    }
}

#[derive(Deserialize)]
pub struct ProfileForm {
    csrf: String,
    username: String,
    #[serde(default)]
    display_name: String,
    is_public: Option<String>,
    show_ai_tools: Option<String>,
    hide_projects: Option<String>,
    timezone: String,
}

pub async fn profile(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<ProfileForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let bad = |msg: String| output.detail(&st, &ctx, &s, StatusCode::BAD_REQUEST, msg);
    let username = f.username.trim().to_lowercase();
    if let Err(msg) = check_username(&username) {
        return bad(msg.into()).await;
    }
    let Ok(tz) = f.timezone.parse::<chrono_tz::Tz>() else {
        return bad("Pick a timezone from the list.".into()).await;
    };
    let display = Some(clean(&f.display_name, 64)).filter(|d| !d.is_empty());
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let old_tz = credit::lock_user(&tx, s.user.id).await?;
    let taken = tx.query_opt("SELECT 1 FROM users WHERE username = $1 AND id <> $2", &[&username, &s.user.id]).await?.is_some();
    if taken {
        drop(tx);
        drop(c);
        return bad("That username is taken.".into()).await;
    }
    let was_hiding: bool = tx.query_one("SELECT hide_projects FROM users WHERE id = $1", &[&s.user.id]).await?.get(0);
    tx.execute(
        "UPDATE users SET username = $2, display_name = $3, is_public = $4, show_ai_tools = $5, timezone = $6, timezone_set = TRUE,
            hide_projects = $7
         WHERE id = $1",
        &[&s.user.id, &username, &display, &f.is_public.is_some(), &f.show_ai_tools.is_some(), &tz.name(), &f.hide_projects.is_some()],
    )
    .await?;
    // Enabling this preference hides all existing projects once. Per-project choices remain independent afterward.
    if f.hide_projects.is_some() && !was_hiding {
        let editor_only: Vec<(String, f64, f64)> = tx
            .query("SELECT project, min(time), max(time) FROM heartbeats WHERE user_id = $1 AND project <> '' GROUP BY project", &[&s.user.id])
            .await?
            .iter()
            .map(|r| (r.get(0), r.get(1), r.get(2)))
            .collect();
        aliases::list_unlisted(&tx, s.user.id, &editor_only, true).await?;
        tx.execute("UPDATE projects SET hidden = TRUE WHERE user_id = $1", &[&s.user.id]).await?;
    }
    if old_tz != tz {
        credit::rebuild_all(&tx, s.user.id, tz).await?;
    }
    tx.commit().await?;
    drop(c);
    st.boards.invalidate().await;
    live::publish(&st, s.user.id);
    Ok(output.done("profile", ""))
}

#[derive(Deserialize)]
pub struct MarkdownReadingForm {
    csrf: String,
    enabled: Option<String>,
}

pub async fn markdown_reading(
    State(st): State<St>, SignedIn(s): SignedIn, output: SettingsOutput, Form(form): Form<MarkdownReadingForm>,
) -> Res<Response> {
    s.check_csrf(&form.csrf)?;
    let enabled = form.enabled.as_deref() == Some("1");
    st.pool.get().await?.execute("UPDATE users SET markdown_reading = $2 WHERE id = $1", &[&s.user.id, &enabled]).await?;
    Ok(output.done("reading_saved", "#tracking"))
}

#[derive(Deserialize)]
pub struct TokensForm {
    csrf: String,
    on: String,
    public: Option<String>,
    delete: Option<String>,
}

/// Turning token stats off also takes them off public pages, so turning them on again starts private.
pub async fn tokens(State(st): State<St>, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<TokensForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let what = if f.on == "1" {
        let was = tokens::settings(&tx, s.user.id).await?.on;
        tx.execute("UPDATE users SET tokens_on = TRUE, tokens_public = $2 WHERE id = $1", &[&s.user.id, &f.public.is_some()]).await?;
        if was { "tokens_saved" } else { "tokens_on" }
    } else {
        tx.execute("UPDATE users SET tokens_on = FALSE, tokens_public = FALSE WHERE id = $1", &[&s.user.id]).await?;
        if f.delete.is_some() {
            tx.execute("DELETE FROM token_hours WHERE user_id = $1", &[&s.user.id]).await?;
            "tokens_deleted"
        } else {
            "tokens_off"
        }
    };
    tx.commit().await?;
    Ok(output.done(what, "#tokens"))
}

#[derive(Deserialize)]
pub struct BrowserTimezone {
    csrf: String,
    timezone: String,
}

/// Taken once, for an account that never picked one. `changed` means its days moved: reload.
pub async fn browser_timezone(State(st): State<St>, SignedIn(s): SignedIn, Form(f): Form<BrowserTimezone>) -> Res<Json<serde_json::Value>> {
    s.check_csrf(&f.csrf)?;
    let tz = f.timezone.parse::<chrono_tz::Tz>().map_err(|_| err(StatusCode::BAD_REQUEST, "unknown timezone"))?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let old_tz = credit::lock_user(&tx, s.user.id).await?;
    let taken = tx
        .execute("UPDATE users SET timezone = $2, timezone_set = TRUE WHERE id = $1 AND NOT timezone_set", &[&s.user.id, &tz.name()])
        .await?
        == 1;
    let changed = taken && old_tz != tz;
    if changed {
        credit::rebuild_all(&tx, s.user.id, tz).await?;
    }
    tx.commit().await?;
    if changed {
        live::publish(&st, s.user.id);
    }
    Ok(Json(serde_json::json!({ "changed": changed })))
}

#[derive(Deserialize)]
pub struct ProjectForm {
    csrf: String,
    project: String,
    hidden: String,
    #[serde(default)]
    next: String,
}

pub async fn project(State(st): State<St>, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<ProjectForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let c = st.pool.get().await?;
    let affected = c.execute(
        "UPDATE projects SET hidden = $3 WHERE user_id = $1
            AND (id = $2 OR id IN (SELECT alias FROM project_aliases WHERE user_id = $1 AND canonical = $2))",
        &[&s.user.id, &f.project, &(f.hidden == "1")],
    )
    .await?;
    if output.0 && affected == 0 { return Ok(output.missing()); }
    if output.0 || f.next.is_empty() {
        return Ok(output.done("project", ""));
    }
    Ok(Redirect::to(&crate::auth::safe_next(Some(&f.next))).into_response())
}

#[derive(Deserialize)]
pub struct MergeForm {
    csrf: String,
    from: String,
    into: String,
}

pub async fn merge(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<MergeForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let bad = |msg: &str| output.detail(&st, &ctx, &s, StatusCode::BAD_REQUEST, msg.into());
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let tz = credit::lock_user(&tx, s.user.id).await?;
    let map = aliases::map(&tx, s.user.id).await?;
    let known: Vec<String> = tx
        .query("SELECT id FROM projects WHERE user_id = $1 AND id = ANY($2)", &[&s.user.id, &vec![f.from.clone(), f.into.clone()]])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mine = |id: &String| known.contains(id) && !map.contains_key(id);
    let problem = if f.from == f.into {
        Some("Pick a different project to merge into.")
    } else if !mine(&f.from) {
        Some("That project can't be merged.")
    } else if !mine(&f.into) {
        Some("Pick one of your other projects to merge into.")
    } else {
        None
    };
    if let Some(msg) = problem {
        drop(tx);
        drop(c);
        return bad(msg).await;
    }
    aliases::link(&tx, s.user.id, &[(f.from.clone(), f.into.clone(), now())], "merge").await?;
    aliases::refresh(&tx, s.user.id).await?;
    credit::rebuild_all(&tx, s.user.id, tz).await?;
    audit::log(&tx, Some(s.user.id), "project.merge", Some(s.user.id), json!({ "from": f.from, "into": f.into })).await?;
    tx.commit().await?;
    drop(c);
    live::publish(&st, s.user.id);
    let notice = format!("Merged. Time from {} now counts toward {}.", f.from, f.into);
    output.detail(&st, &ctx, &s, StatusCode::OK, notice).await
}

#[derive(Deserialize)]
pub struct UnmergeForm {
    csrf: String,
    alias: String,
}

pub async fn unmerge(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<UnmergeForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let tz = credit::lock_user(&tx, s.user.id).await?;
    let map = aliases::map(&tx, s.user.id).await?;
    let Some(into) = map.get(&f.alias).cloned() else {
        drop(tx);
        drop(c);
        return output.detail(&st, &ctx, &s, StatusCode::BAD_REQUEST, "That project isn't merged into another one.".into()).await;
    };
    aliases::link(&tx, s.user.id, &[(f.alias.clone(), into.clone(), now())], "split").await?;
    aliases::refresh(&tx, s.user.id).await?;
    credit::rebuild_all(&tx, s.user.id, tz).await?;
    audit::log(&tx, Some(s.user.id), "project.unmerge", Some(s.user.id), json!({ "from": f.alias, "into": into })).await?;
    tx.commit().await?;
    drop(c);
    live::publish(&st, s.user.id);
    output.detail(&st, &ctx, &s, StatusCode::OK, format!("Unmerged. {} is its own project again.", f.alias)).await
}

#[derive(Deserialize)]
pub struct CsrfOnly {
    csrf: String,
}

pub async fn key(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<CsrfOnly>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let key = accounts::new_editor_key(&st, s.user.id).await?;
    if output.0 { return Ok(private_json(StatusCode::OK, json!({ "editor_key": key }))); }
    show(&st, &ctx, &s, StatusCode::OK, None, None, Some(key)).await
}

#[derive(Deserialize)]
pub struct DeviceForm {
    csrf: String,
    device_id: i64,
    #[serde(default)]
    name: String,
}

pub async fn rename_device(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<DeviceForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let name = clean(&f.name, 64);
    if name.is_empty() {
        return output.detail(&st, &ctx, &s, StatusCode::BAD_REQUEST, "Give the device a name.".into()).await;
    }
    let c = st.pool.get().await?;
    let affected = c.execute("UPDATE devices SET name = $3 WHERE id = $1 AND user_id = $2", &[&f.device_id, &s.user.id, &name]).await?;
    if output.0 && affected == 0 { return Ok(output.missing()); }
    Ok(output.done("device", ""))
}

/// Signs a computer out, and with `forget` also unlinks it. The first sign-out queues `device.retired`. Returns false
/// when the computer isn't this person's.
async fn retire(st: &St, user_id: i64, device_id: i64, forget: bool) -> Res<bool> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let found = tx
        .query_opt("SELECT name, os, revoked_at IS NULL FROM devices WHERE id = $1 AND user_id = $2 FOR NO KEY UPDATE", &[&device_id, &user_id])
        .await?;
    let Some(row) = found else { return Ok(false) };
    tx.execute(
        "UPDATE devices SET revoked_at = COALESCE(revoked_at, now()),
                unlinked_at = CASE WHEN $2 THEN COALESCE(unlinked_at, now()) ELSE unlinked_at END
         WHERE id = $1",
        &[&device_id, &forget],
    )
    .await?;
    if row.get::<_, bool>(2) {
        let (name, os): (String, String) = (row.get(0), row.get(1));
        webhooks::queue_for_user(&tx, user_id, "device.retired", json!({ "device": { "name": name, "os": os } })).await?;
    }
    tx.commit().await?;
    Ok(true)
}

pub async fn revoke_device(State(st): State<St>, SignedIn(s): SignedIn, output: SettingsOutput, Form(f): Form<DeviceForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let matched = retire(&st, s.user.id, f.device_id, false).await?;
    if output.0 && !matched { return Ok(output.missing()); }
    Ok(output.done("revoked", ""))
}

pub async fn unlink_device(State(st): State<St>, SignedIn(s): SignedIn, Form(f): Form<DeviceForm>) -> Res<StatusCode> {
    s.check_csrf(&f.csrf)?;
    Ok(if retire(&st, s.user.id, f.device_id, true).await? { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND })
}

#[derive(Deserialize)]
pub struct DeleteForm {
    csrf: String,
    confirm: String,
}

pub async fn delete(State(st): State<St>, ctx: Ctx, SignedIn(s): SignedIn, Form(f): Form<DeleteForm>) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    if !st.config.self_delete {
        return Err(err(StatusCode::NOT_FOUND, "not found"));
    }
    if f.confirm.trim() != s.user.username {
        let msg = "Type your username exactly to delete your account.".to_string();
        return show(&st, &ctx, &s, StatusCode::BAD_REQUEST, None, Some(msg), None).await;
    }
    accounts::delete(&st.pool, s.user.id).await?;
    st.boards.invalidate().await;
    st.live.revoke_user(s.user.id);
    let page = super::Message {
        base: Base::new(&st, &Ctx { nonce: ctx.nonce.clone(), session: None, workspace_frame: false }, "Account deleted · Parallax"),
        heading: "Account deleted".into(),
        text: "Your account and everything Parallax stored about it are gone. Uninstall the app with parallax uninstall.".into(),
    };
    let mut res = super::render(&page)?;
    clear_session(&st, &mut res)?;
    Ok(res)
}
