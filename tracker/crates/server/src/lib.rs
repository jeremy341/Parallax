pub mod accounts;
pub mod agent_version;
pub mod agent_work;
pub mod aliases;
pub mod api;
pub mod assets;
pub mod audit;
pub mod auth;
pub mod cli;
pub mod config;
pub mod connections;
pub mod credit;
pub mod db;
pub mod environment;
pub mod desk;
pub mod downloads;
pub mod github;
pub mod hackatime;
pub mod history;
pub mod intake;
pub mod jobs;
pub mod leaderboard;
pub mod limits;
pub mod live;
pub mod outbound;
pub mod prices;
pub mod programs;
pub mod proof;
pub mod receipts;
pub mod security;
pub mod slack;
pub mod serve;
pub mod signals;
pub mod streak;
pub mod submissions;
pub mod tokens;
pub mod totals;
pub mod util;
pub mod wakatime;
pub mod web;
pub mod webhooks;
pub mod window_kinds;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{delete, get, post, put};
use axum::Router;
use deadpool_postgres::Pool;

use crate::config::{AuthMode, Config};
use crate::limits::Bucket;

pub struct App {
    pub config: Config,
    pub pool: Pool,
    pub http: reqwest::Client,
    pub oidc: auth::oidc::Cache,
    pub mock: Option<auth::mock::Provider>,
    pub limits: limits::Limiter,
    pub receiving: limits::Gate,
    pub storing: tokio::sync::Semaphore,
    pub exports: limits::Gate,
    pub proof_uploads: limits::Gate,
    pub live: live::Hub,
    pub boards: web::leaderboards::Cache,
    /// Tests set this to decide which approvals get a second look. Unset, the server draws random numbers.
    pub second_roll: std::sync::OnceLock<fn() -> u64>,
}

pub type St = Arc<App>;

impl App {
    pub fn new(config: Config, pool: Pool) -> Result<St> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("parallax-server/", env!("CARGO_PKG_VERSION")))
            .build()?;
        let mock = match config.auth {
            AuthMode::Mock => Some(auth::mock::Provider::new()?),
            AuthMode::Hca => None,
        };
        Ok(Arc::new(App { config, pool, http, oidc: auth::oidc::Cache::default(), mock, limits: limits::Limiter::default(),
            receiving: limits::Gate::new(intake::RECEIVING, intake::RECEIVING_PER_USER),
            storing: tokio::sync::Semaphore::new(intake::STORING),
            exports: limits::Gate::new(web::export::EXPORTS, 1),
            proof_uploads: limits::Gate::new(16, 2),
            live: live::Hub::default(), boards: web::leaderboards::Cache::default(),
            second_roll: Default::default() }))
    }
}

const KB: usize = 1024;

async fn health(State(st): State<St>) -> StatusCode {
    let ready = tokio::time::timeout(Duration::from_secs(2), async {
        let Ok(conn) = st.pool.get().await else { return false };
        conn.simple_query("SELECT 1").await.is_ok()
    })
    .await
    .unwrap_or(false);
    if ready { StatusCode::NO_CONTENT } else { StatusCode::SERVICE_UNAVAILABLE }
}

pub fn router(st: St) -> Router {
    let by_ip = |bucket| from_fn_with_state((st.clone(), bucket), limits::by_ip);

    let auth_routes = Router::new()
        .route("/auth/login", get(auth::login))
        .route("/auth/callback", get(auth::callback))
        .route_layer(by_ip(Bucket::Auth));

    // Pin static files to the running release even if its launcher symlink changes.
    let site = std::env::current_exe()
        .ok()
        .and_then(|binary| binary.canonicalize().ok())
        .and_then(|binary| binary.parent().map(|dir| dir.join("site")))
        .filter(|dist| {
            ["index.html", "docs/index.html", "app/index.html"]
                .iter().all(|path| dist.join(path).is_file())
        });
    let dashboard = if site.is_some() { get(web::pages::hosted_dashboard) } else { get(web::pages::me) };

    let mut web = Router::new()
        .route("/install", get(web::pages::install_redirect))
        .route("/install/", get(web::pages::install_redirect))
        .route("/api/install-status", get(downloads::install_status))
        .route("/me", dashboard)
        .route("/me/live", get(live::stream))
        .route("/me/timezone", post(web::settings::browser_timezone))
        .route("/api/app/me", get(api::app::me))
        .route("/api/app/activity", get(api::activity::activity))
        .route("/api/app/settings", get(web::settings::data))
        .route("/api/app/settings/tracking-comparison", get(api::app::tracking_comparison))
        .route("/api/app/dashboard", get(api::app::dashboard))
        .route("/api/app/windows", get(window_kinds::days))
        .route("/api/app/project", get(api::app::project))
        .route("/api/app/project/commits", get(api::project_work::commits))
        .route("/api/app/project/branches", get(api::project_work::branches))
        .route("/api/app/projects", get(api::project_management::list))
        .route("/api/app/projects/archive", post(api::project_management::archive))
        .route("/api/app/projects/repository", post(api::project_management::repository))
        .route("/api/app/projects/labels", post(api::labels::set))
        .route("/api/app/projects/tags", get(api::labels::totals))
        .route("/api/app/sharing", get(api::sharing::get).post(api::sharing::set))
        .route("/api/app/shares", get(api::shares::list).post(api::shares::make))
        .route("/api/app/shares/delete", post(api::shares::remove))
        .route("/api/app/goals", get(api::goals::list).post(api::goals::set))
        .route("/api/app/goals/delete", post(api::goals::delete))
        .route("/api/app/goals/history", get(api::goals::history))
        .route("/api/app/badges", get(api::badges::list).post(api::badges::make))
        .route("/api/app/badges/delete", post(api::badges::remove))
        .route("/api/app/replay", get(api::replay::replay))
        .route("/api/app/computers/time", get(api::computers::time))
        .route("/api/app/computers/status", get(api::computers::status))
        .merge(api::boards::routes())
        .merge(api::history::routes())
        .route("/api/app/ai-usage", get(api::ai_usage::get))
        .route("/api/app/ai-usage/plan", post(api::ai_usage::plan))
        .route("/api/app/week", get(api::week::get))
        .route("/api/app/recap", get(api::recap::get))
        .route("/api/app/levels", get(api::levels::get))
        .route("/api/app/focus", get(api::focus::get))
        .route("/api/app/tokens", get(api::api_tokens::list).post(api::api_tokens::create))
        .route("/api/app/tokens/revoke", post(api::api_tokens::revoke))
        .route("/api/app/webhooks", get(api::webhooks::list).post(api::webhooks::create))
        .route("/api/app/webhooks/delete", post(api::webhooks::delete))
        .route("/api/app/webhooks/test", post(api::webhooks::test))
        .route("/api/app/apps", get(api::connect::list))
        .route("/api/app/apps/disconnect", post(api::connect::disconnect))
        .route("/oauth/authorize", get(web::connect::page).post(web::connect::decide))
        .route("/api/app/prompts", get(api::app::prompts))
        .route("/api/app/devices/unlink", post(web::settings::unlink_device))
        .route("/api/app/review", get(web::review::home))
        .route("/api/app/review/@{username}", get(web::review::person_page))
        .route("/api/app/review/@{username}/github", get(web::review::github_page))
        .route("/api/app/review/@{username}/proof", get(web::proof::requests))
        .route("/api/app/review/proof/{id}/pictures/{at_ms}", get(web::proof::picture))
        .route("/api/app/review/proof/{id}/decision", post(web::proof::decide).layer(DefaultBodyLimit::max(32 * KB)))
        .route("/api/app/review/@{username}/trust", post(web::review::set_trust))
        .route("/api/app/review/@{username}/notes", post(web::review::add_note).layer(DefaultBodyLimit::max(32 * KB)))
        .route("/leaderboards", get(web::leaderboards::redirect))
        .route("/leaderboards/", get(web::leaderboards::redirect))
        .route("/api/app/leaderboard", get(web::leaderboards::data))
        .route("/api/app/leaderboard/languages", get(web::leaderboards::languages))
        .route("/extension", get(|| async { StatusCode::GONE }))
        .route("/extension/", get(|| async { StatusCode::GONE }))
        .route("/device", get(web::device::page).post(web::device::lookup))
        .route("/device/approve", post(web::device::approve))
        .route("/device/connect", get(web::device::connect).post(web::device::confirm_connect))
        .route("/settings", get(web::settings::page))
        .route("/settings/profile", post(web::settings::profile))
        .route("/settings/projects", post(web::settings::project))
        .route("/settings/projects/merge", post(web::settings::merge))
        .route("/settings/projects/unmerge", post(web::settings::unmerge))
        .route("/settings/key", post(web::settings::key))
        .route("/settings/devices/rename", post(web::settings::rename_device))
        .route("/settings/devices/revoke", post(web::settings::revoke_device))
        .route("/settings/export", get(web::export::export))
        .route("/settings/delete", post(web::settings::delete))
        .route("/settings/tokens", post(web::settings::tokens))
        .route("/settings/markdown-reading", post(web::settings::markdown_reading))
        .route("/admin", get(web::admin::page))
        .route("/admin/role", post(web::admin::role))
        .route("/admin/programs", post(web::admin::create_program))
        .route("/admin/programs/key", post(web::admin::create_key))
        .route("/admin/programs/revoke", post(web::admin::revoke_key))
        .route("/admin/programs/connect", post(web::admin::set_addresses))
        .route("/admin/programs/verify", post(web::admin::set_verified))
        .route("/admin/programs/lead", post(web::admin::add_lead))
        .route("/staff/review", get(web::review::home))
        .route("/staff/review/@{username}", get(web::review::person_page))
        .route("/staff/review/@{username}/github", get(web::review::github_page))
        .route("/staff/review/@{username}/trust", post(web::review::set_trust))
        // A 2000 character note can be four times that in UTF-8, and three times that again
        // percent-encoded.
        .route("/staff/review/@{username}/notes", post(web::review::add_note).layer(DefaultBodyLimit::max(32 * KB)))
        .merge(api::hackatime::routes())
        .merge(api::slack::routes())
        .merge(submissions::routes())
        .merge(web::programs::routes())
        // The public profile JSON read by the site's profile page. Visitors see only public profiles.
        .route("/api/app/profile", get(api::public_profile::profile))
        .route("/api/app/profile/project", get(api::public_profile::project))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/logout-all", post(auth::logout_all))
        .merge(auth_routes);
    if st.mock.is_some() {
        web = web.merge(
            Router::new()
                .route("/mock-auth/oauth/authorize", get(auth::mock::authorize).post(auth::mock::approve))
                .route_layer(by_ip(Bucket::Auth)),
        );
    }
    let web = web
        .layer(DefaultBodyLimit::max(16 * KB))
        .layer(from_fn_with_state(st.clone(), web::layer))
        .layer(from_fn_with_state(st.clone(), security::same_origin))
        .layer(by_ip(Bucket::Web));

    let mut api = Router::new()
        .route("/api/v1/device/start", post(api::device::start).layer(DefaultBodyLimit::max(4 * KB)))
        .route("/api/v1/device/poll", post(api::device::poll).layer(DefaultBodyLimit::max(4 * KB)))
        .route("/api/v1/device/exchange", post(api::device::exchange).layer(DefaultBodyLimit::max(4 * KB)))
        .route("/api/v1/device/me", get(api::device::me))
        .route("/api/slack/command", post(api::slack::command).layer(DefaultBodyLimit::max(8 * KB)))
        .route("/api/v1/device/logout", post(api::device::logout))
        .route("/oauth/token", post(api::connect::token).layer(DefaultBodyLimit::max(4 * KB)))
        .route("/oauth/revoke", post(api::connect::revoke).layer(DefaultBodyLimit::max(4 * KB)))
        .route("/oauth/token/info", get(api::connect::token_info))
        .route("/oauth/introspect", post(api::connect::introspect).layer(DefaultBodyLimit::max(4 * KB)))
        .route("/api/v1/events", post(api::events::upload).layer(DefaultBodyLimit::max(8 * KB * KB)))
        .route("/api/v1/keys", get(api::events::keys))
        .route("/api/v1/proof", get(api::proof::list).put(api::proof::set).layer(DefaultBodyLimit::max(KB)))
        .route("/api/v1/proof/{id}/pictures/{at_ms}", put(api::proof::picture))
        .route("/api/v1/proof/{id}/pictures", delete(api::proof::withdraw))
        .route("/api/v1/proof/{id}/send", post(api::proof::send))
        .route("/api/v1/device/tracking-preferences", get(api::device::tracking_preferences))
        .route("/api/v1/tokens", get(tokens::state).post(tokens::upload).layer(DefaultBodyLimit::max(KB * KB)))
        .route("/api/v1/users/{username}/spans", get(api::stats::spans))
        .route("/api/hackatime/v1/users/{id}/heartbeats", post(wakatime::one))
        .route("/api/hackatime/v1/users/{id}/heartbeats.bulk", post(wakatime::bulk))
        .route("/api/v1/users/current/heartbeats", post(wakatime::one))
        .route("/api/v1/users/current/heartbeats.bulk", post(wakatime::bulk))
        .merge(submissions::api_routes())
        .layer(DefaultBodyLimit::max(2 * KB * KB))
        .merge(api::read::router())
        .merge(api::wakatime_reads::routes())
        .merge(api::summary::routes());
    if st.mock.is_some() {
        api = api.merge(
            Router::new()
                .route("/mock-auth/.well-known/openid-configuration", get(auth::mock::discovery))
                .route("/mock-auth/oauth/token", post(auth::mock::token))
                .route("/mock-auth/oauth/userinfo", get(auth::mock::userinfo))
                .route("/mock-auth/oauth/discovery/keys", get(auth::mock::jwks))
                .layer(DefaultBodyLimit::max(16 * KB)),
        );
    }
    let api = api.layer(from_fn(security::no_store)).layer(by_ip(Bucket::ApiRouter));

    let public = Router::new()
        .route("/healthz", get(health))
        .route("/badge/{file}", get(api::badges::serve))
        .route("/card/{username}/{card}", get(api::cards::serve))
        .route("/api/app/share", get(api::shares::shown))
        .route("/api/v1/badge/{user_id}/{*project}", get(api::badges::public))
        .route("/static/{*path}", get(assets::serve))
        .route("/og.png", get(web::pages::og))
        .route("/parallax-og.png", get(web::pages::og))
        .route("/favicon.svg", get(web::pages::favicon))
        .route("/parallax-icon.svg", get(web::pages::favicon))
        .route("/install.ps1", get(downloads::install_ps1))
        .route("/install.sh", get(downloads::install_sh))
        .route("/download/latest/{file}", get(downloads::latest))
        .route("/download/{version}/{target}/{file}", get(downloads::file))
        .layer(by_ip(Bucket::Public));

    let mut router = Router::new()
        .merge(web)
        .merge(api)
        .merge(public)
        .merge(desk::routes().layer(by_ip(Bucket::Public)));
    if let Some(site) = site {
        use tower_http::services::{ServeDir, ServeFile};
        // Registered Axum routes take precedence over Astro files.
        router = router.merge(
            Router::new()
                .route_service("/", ServeFile::new(site.join("index.html")))
                .route_service("/@{username}", ServeFile::new(site.join("profile/index.html")))
                .route_service("/@{username}/p/{*project}", ServeFile::new(site.join("profile/project/index.html")))
                .fallback_service(ServeDir::new(site))
                .layer(from_fn(security::astro_page)),
        );
    } else {
        router = router.merge(
            Router::new()
                .route("/", get(web::pages::landing))
                .layer(DefaultBodyLimit::max(16 * KB))
                .layer(from_fn_with_state(st.clone(), web::layer))
                .layer(from_fn_with_state(st.clone(), security::same_origin))
                .layer(by_ip(Bucket::Web)),
        );
    }

    router
        .layer(from_fn_with_state(st.clone(), security::headers))
        .layer(from_fn(security::log))
        .with_state(st)
}
