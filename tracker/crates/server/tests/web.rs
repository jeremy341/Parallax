mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use chrono::{Days, Utc};
use common::{form, upload, user_id, Browser, Chain, Resp, TestApp};
use parallax_core::event::Kind;
use parallax_server::util::now;

async fn busy_user(app: &TestApp, b: &mut Browser<'_>, name: &str, email: &str) -> i64 {
    b.sign_in(name, email).await;
    let token = b.pair("ada-laptop").await;
    let t = now();
    let mut chain = Chain::default();
    chain.push(
        t - 4000.0,
        None,
        Kind::Backends {
            focus: "x11".into(),
            idle: "xprintidle".into(),
        },
    );
    chain.prompt(t - 3900.0, Some("ada/site"), "claude-code");
    chain.prompt(t - 3800.0, Some("ada/site"), "claude-code");
    chain.prompt(t - 3700.0, Some("ada/secret"), "codex");
    chain.reply(t - 3650.0, Some("ada/secret"), "codex");
    chain.editing("ada/site", t - 3600.0, t - 2400.0);
    chain.editing("ada/secret", t - 2300.0, t - 1800.0);
    assert_eq!(
        upload(app, &token, chain.take()).await.status,
        StatusCode::OK
    );
    let uid = user_id(app, &name.split(' ').next().unwrap().to_lowercase()).await;
    uid
}

fn csp(r: &Resp) -> String {
    r.headers[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_string()
}

fn strict(r: &Resp) {
    let c = csp(r);
    assert!(
        c.contains("default-src 'self'")
            && c.contains("connect-src 'self'")
            && c.contains("object-src 'none'"),
        "{c}"
    );
    let script = c
        .split(';')
        .find(|d| d.trim().starts_with("script-src"))
        .unwrap();
    assert!(
        script.contains("'nonce-") && !script.contains("unsafe-inline") && !script.contains("http"),
        "{c}"
    );
    let nonce = c
        .split("'nonce-")
        .nth(1)
        .unwrap()
        .split('\'')
        .next()
        .unwrap();
    for tag in r.body.split("<script").skip(1) {
        let open = tag.split('>').next().unwrap();
        assert!(
            open.contains(&format!("nonce=\"{nonce}\"")),
            "script without the nonce: <script{open}>"
        );
    }
    for bad in [
        " onclick=",
        " onload=",
        " onerror=",
        "<style",
        "javascript:",
    ] {
        assert!(!r.body.contains(bad), "{bad}");
    }
}

#[tokio::test]
async fn retired_pages_do_not_serve_legacy_html_or_break_setup_scripts() {
    let app = TestApp::new().await;
    let mut browser = app.browser();
    assert_eq!(browser.get("/healthz").await.status, StatusCode::NO_CONTENT);
    for route in ["/install", "/install/"] {
        let response = browser.get(route).await;
        assert_eq!(response.status, StatusCode::PERMANENT_REDIRECT);
        assert_eq!(response.location(), "/docs/install/");
    }
    for route in ["/extension", "/extension/"] {
        assert_eq!(browser.get(route).await.status, StatusCode::GONE);
    }
    let old_board = browser.get("/leaderboards?period=week").await;
    assert_eq!(old_board.status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(old_board.location(), "/app/leaderboard/?period=week");
    assert_eq!(
        browser.get("/api/app/leaderboard").await.status,
        StatusCode::UNAUTHORIZED
    );

    let status = browser.get("/api/install-status").await;
    assert_eq!(status.status, StatusCode::OK);
    assert_eq!(status.headers[header::CACHE_CONTROL], "no-store");
    assert!(status.json().is_null());
    for route in ["/install.ps1", "/install.sh"] {
        let script = browser.get(route).await;
        assert_eq!(script.status, StatusCode::OK);
        assert!(script.headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/plain"));
    }
    app.finish().await;
}

#[tokio::test]
async fn hsts_is_present_for_https_public_origins_only() {
    let https = TestApp::with(&[
        ("PUBLIC_URL", "https://parallax.example"),
        ("PARALLAX_ALLOW_MOCK_AUTH", "1"),
    ])
    .await;
    let health = https.browser().get("/healthz").await;
    assert_eq!(
        health.headers["strict-transport-security"],
        "max-age=31536000"
    );
    https.finish().await;

    let local = TestApp::new().await;
    let health = local.browser().get("/healthz").await;
    assert!(!health.headers.contains_key("strict-transport-security"));
    local.finish().await;
}

#[tokio::test]
async fn public_pages_use_the_new_parallax_brand_assets() {
    let app = TestApp::new().await;
    let mut browser = app.browser();
    let page = browser.get("/").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page
        .body
        .contains(r#"<link rel="icon" type="image/svg+xml" href="/parallax-icon.svg">"#));
    assert!(page
        .body
        .contains(r#"<img src="/parallax-icon.svg" alt="" width="28" height="28">"#));

    assert!(page.body.contains(r#"<body class="parallax-public">"#));
    assert!(page.body.contains(r#"href="/docs/install/""#));
    assert!(!page.body.contains(r#"href="/app/leaderboard/""#));
    assert!(!page.body.contains(r#"class="drip""#));
    let css_path = parallax_server::assets::url("public.css");
    assert!(page.body.contains(css_path));
    let css = browser.get(css_path).await;
    assert_eq!(css.status, StatusCode::OK);
    for font in [
        "fonts/plus-jakarta-sans-latin.woff2",
        "fonts/bricolage-grotesque-latin.woff2",
        "fonts/geist-mono-latin.woff2",
    ] {
        let path = parallax_server::assets::url(font);
        assert_ne!(path, "/static/missing");
        assert!(css.body.contains(path));
        assert_eq!(browser.get(path).await.status, StatusCode::OK);
    }

    let icon = browser.get("/parallax-icon.svg").await;
    assert_eq!(icon.status, StatusCode::OK);
    assert_eq!(icon.headers[header::CONTENT_TYPE], "image/svg+xml");
    assert!(icon.body.contains(r#"<title id="t">Parallax</title>"#));
    assert_eq!(icon.body, browser.get("/favicon.svg").await.body);

    let share = browser.get("/parallax-og.png").await;
    assert_eq!(share.status, StatusCode::OK);
    assert_eq!(share.headers[header::CONTENT_TYPE], "image/png");
    app.finish().await;
}

#[tokio::test]
async fn the_dashboard_walks_a_new_user_through_setup() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let page = b.get("/me").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.headers[header::CACHE_CONTROL], "no-store");
    for text in [
        "Set up your first computer",
        "irm ",
        "/install.ps1 | iex",
        "curl -fsSL ",
        "/install.sh | sh",
        "parallax login",
        "Your agents ran",
        "Streak",
        "0 days",
        "This week",
        "AI tools",
        "Nothing here yet.",
    ] {
        assert!(page.body.contains(text), "missing {text:?}");
    }
    assert!(!page.body.contains("Disconnect"));
    strict(&page);
    app.finish().await;
}

#[tokio::test]
async fn the_dashboard_shows_devices_tools_and_time() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    busy_user(&app, &mut b, "Ada Lovelace", "ada@example.com").await;
    let page = b.get("/me").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(!page.body.contains("Set up your first computer"));
    for text in [
        "ada-laptop",
        "Linux",
        "v9.9.9",
        "Disconnect",
        "Online",
        "Claude Code",
        "Codex",
        "2 prompts",
        "ada/site",
        "ada/secret",
    ] {
        assert!(page.body.contains(text), "missing {text:?}");
    }
    assert!(
        !page.body.contains("xprintidle") && !page.body.contains("can't tell"),
        "working backends show nothing"
    );
    assert!(page
        .body
        .contains("<script type=\"application/json\" id=\"snap\""));
    assert!(
        !page.body.contains(">0m</div>"),
        "week total should not be empty"
    );

    let revoke = b
        .post(
            "/settings/devices/revoke",
            &[("csrf", &page.csrf()), ("device_id", "1")],
        )
        .await;
    assert_eq!(revoke.status, StatusCode::SEE_OTHER);
    assert!(b
        .get("/me")
        .await
        .body
        .contains("Set up your first computer"));
    app.finish().await;
}

#[tokio::test]
async fn settings_can_only_embed_authorized_same_origin_documents() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Ada Lovelace", "ada@example.com").await;
    let cookie = format!("parallax_session={}", owner.jar["parallax_session"]);
    let request = |site: &str, signed_in: bool| {
        let mut req = Request::get("/settings")
            .header("sec-fetch-dest", "iframe")
            .header("sec-fetch-site", site);
        if signed_in {
            req = req.header(header::COOKIE, &cookie);
        }
        req.body(Body::empty()).unwrap()
    };
    let embedded = app.send(request("same-origin", true)).await;
    assert_eq!(embedded.status, StatusCode::OK);
    assert_eq!(embedded.headers[header::X_FRAME_OPTIONS], "SAMEORIGIN");
    assert_eq!(embedded.headers[header::CACHE_CONTROL], "no-store");
    assert!(csp(&embedded).contains("frame-ancestors 'self'"));
    assert!(embedded.body.contains("data-workspace-content"));
    assert!(!embedded.body.contains("Open in dashboard"));
    strict(&embedded);

    let cross_site = app.send(request("cross-site", true)).await;
    assert_eq!(cross_site.headers[header::X_FRAME_OPTIONS], "DENY");
    let signed_out = app.send(request("same-origin", false)).await;
    assert_eq!(signed_out.status, StatusCode::SEE_OTHER);
    assert_eq!(signed_out.headers[header::X_FRAME_OPTIONS], "DENY");
    app.finish().await;
}

async fn unlink_from_computers(browser: &Browser<'_>, csrf: &str, id: &str) -> StatusCode {
    let req = Request::post("/api/app/devices/unlink")
        .header(header::ORIGIN, &browser.app.url)
        .header(
            header::COOKIE,
            format!("parallax_session={}", browser.jar["parallax_session"]),
        )
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(form(&[("csrf", csrf), ("device_id", id)])))
        .unwrap();
    browser.app.send(req).await.status
}

#[tokio::test]
async fn computers_can_unlink_only_owned_devices_and_keep_past_activity() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    busy_user(&app, &mut owner, "Ada Lovelace", "ada@example.com").await;
    let devices = owner.get("/api/app/dashboard").await.json();
    let id = devices["devices"][0]["id"].as_i64().unwrap().to_string();
    let before = owner.get("/settings/export").await.json();
    assert!(!before["events"].as_array().unwrap().is_empty());
    let mut other = app.browser();
    other.sign_in("Bea Lo", "bea@example.com").await;
    let other_csrf = other.csrf().await;
    assert_eq!(
        unlink_from_computers(&other, &other_csrf, &id).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        unlink_from_computers(&owner, "invalid", &id).await,
        StatusCode::FORBIDDEN
    );

    let csrf = owner.csrf().await;
    for _ in 0..2 {
        assert_eq!(
            unlink_from_computers(&owner, &csrf, &id).await,
            StatusCode::NO_CONTENT
        );
    }
    assert!(owner.get("/api/app/dashboard").await.json()["devices"]
        .as_array()
        .unwrap()
        .is_empty());
    let after = owner.get("/settings/export").await.json();
    assert_eq!(after["events"], before["events"]);
    app.finish().await;
}

#[tokio::test]
async fn profiles_show_only_what_the_owner_allows() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    busy_user(&app, &mut ada, "Ada Lovelace", "ada@example.com").await;
    app.exec("UPDATE projects SET hidden = true WHERE id = 'ada/secret'")
        .await;
    let mut visitor = app.browser();

    let page = visitor.get("/@ada").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    for text in [
        "Member since",
        "Streak",
        "This week",
        "ada/site",
        "Private projects",
        "AI tools",
        "Claude Code",
        "Codex",
    ] {
        assert!(page.body.contains(text), "missing {text:?}");
    }
    assert!(!page.body.contains("ada/secret"));
    assert!(page.body.contains("<div class=\"big\">28m</div>"), "public profile total includes hidden project time");
    assert!(!page.body.contains("Your agents ran") && !page.body.contains("Agents ran"));
    assert!(page
        .body
        .contains("<meta name=\"description\" content=\"Ada has tracked"));
    assert!(page
        .body
        .contains("<meta property=\"og:title\" content=\"Ada (@ada) · Parallax\">"));
    assert!(page
        .body
        .contains("<meta property=\"og:type\" content=\"profile\">"));
    assert!(page.body.contains(&format!(
        "<meta property=\"og:image\" content=\"{}/parallax-og.png\">",
        app.url
    )));
    assert!(page.body.contains(&format!(
        "<link rel=\"canonical\" href=\"{}/@ada\">",
        app.url
    )));
    strict(&page);

    let own = ada.get("/@ada").await;
    assert!(own.body.contains("ada/secret"));

    app.exec("UPDATE users SET trust = 'banned' WHERE username = 'ada'").await;
    assert_eq!(visitor.get("/@ada").await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.get("/@ada").await.status, StatusCode::NOT_FOUND, "banned account data is hidden even from its public route when signed in");
    app.exec("UPDATE users SET trust = 'unscored' WHERE username = 'ada'").await;

    app.exec("UPDATE users SET show_ai_tools = false").await;
    let page = visitor.get("/@ada").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("AI tools") && !page.body.contains("Claude Code"));

    app.exec("UPDATE users SET is_public = false").await;
    assert_eq!(visitor.get("/@ada").await.status, StatusCode::NOT_FOUND);
    assert_eq!(ada.get("/@ada").await.status, StatusCode::OK);
    app.finish().await;
}

async fn member(app: &TestApp, name: &str, public: bool, trust: &str, secs: f64) {
    let c = app.st.pool.get().await.unwrap();
    let id: i64 = c
        .query_one(
            "INSERT INTO users (hca_sub, username, display_name, is_public, trust) VALUES ($1, $1, $2, $3, $4) RETURNING id",
            &[&name, &format!("{} Name", name.to_uppercase()), &public, &trust],
        )
        .await
        .unwrap()
        .get(0);
    let today = Utc::now().date_naive();
    for ago in 0..3u64 {
        let d = today.checked_sub_days(Days::new(ago)).unwrap();
        c.execute("INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ($1, $2, 'o/p', 'typing', $3)", &[&id, &d, &secs])
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn the_dashboard_leaderboard_lists_public_people_and_is_cached() {
    let app = TestApp::new().await;
    member(&app, "ada", true, "unscored", 3000.0).await;
    member(&app, "bob", true, "trusted", 1800.0).await;
    member(&app, "eve", false, "unscored", 9000.0).await;
    member(&app, "mal", true, "banned", 9000.0).await;
    let mut b = app.browser();
    assert_eq!(
        b.get("/api/app/leaderboard").await.status,
        StatusCode::UNAUTHORIZED
    );
    b.sign_in("Reader", "reader@example.com").await;
    let page = b.get("/api/app/leaderboard").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.headers[header::CACHE_CONTROL], "no-store");
    let rows = page.json();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["username"], "ada");
    assert_eq!(rows[0]["counted_s"], 3000.0);
    assert_eq!(rows[0]["streak_days"], 3);
    assert_eq!(rows[1]["username"], "bob");

    let week = b.get("/api/app/leaderboard?period=week").await.json();
    assert_eq!(week[0]["counted_s"], 9000.0);
    member(&app, "cyd", true, "unscored", 6000.0).await;
    let cached = b.get("/api/app/leaderboard").await.json();
    assert_eq!(cached, rows);
    app.finish().await;
}

#[tokio::test]
async fn the_dashboard_leaderboard_returns_an_empty_list() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Reader", "reader@example.com").await;
    let page = b.get("/api/app/leaderboard").await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.json(), serde_json::json!([]));
    app.finish().await;
}

#[tokio::test]
async fn the_landing_page_mentions_the_tray_pause() {
    let app = TestApp::new().await;
    let page = app.browser().get("/").await;
    for text in ["tray", "pause", "Cursor"] {
        assert!(
            page.body.to_lowercase().contains(&text.to_lowercase()),
            "missing {text:?}"
        );
    }
    assert!(!page.body.contains('\u{2014}'));
    app.finish().await;
}

#[tokio::test]
async fn new_pages_never_use_em_dashes_or_cheat_talk() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    busy_user(&app, &mut b, "Ada Lovelace", "ada@example.com").await;
    for path in ["/me", "/@ada", "/"] {
        let page = b.get(path).await;
        let text = page.body.to_lowercase();
        assert!(!text.contains('\u{2014}'), "{path}");
        for word in [
            "cheat",
            "fraud",
            "suspicious",
            "doesn't count",
            "does not count",
        ] {
            assert!(!text.contains(word), "{path} says {word}");
        }
    }
    app.finish().await;
}

#[tokio::test]
async fn html_responses_get_csp_and_vary_fetch_metadata() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    let page = b.get("/").await;
    assert_eq!(page.status, StatusCode::OK);
    let csp = page
        .headers
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(csp.contains("default-src 'self'"), "{csp}");
    let vary: Vec<String> = page
        .headers
        .get_all(header::VARY)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(String::from)
        .collect();
    let vary = vary.join(", ");
    assert!(vary.contains("Sec-Fetch-Dest"), "{vary}");
    assert!(vary.contains("Sec-Fetch-Site"), "{vary}");
    app.finish().await;
}

#[tokio::test]
async fn the_browser_sets_the_timezone_once_and_settings_win() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let token = b.pair("laptop").await;
    let mut chain = Chain::default();
    let late = 1_773_014_400.0 - 1800.0;
    chain.editing("ada/site", late, late + 1200.0);
    assert_eq!(
        upload(&app, &token, chain.take()).await.status,
        StatusCode::OK
    );
    let uid = user_id(&app, "ada").await;
    let day = "SELECT count(*) FROM user_days WHERE user_id = $1 AND day = '2026-03-09'";
    assert_eq!(app.count(day, uid).await, 0, "23:30 UTC is still March 8");
    assert!(b.get("/me").await.body.contains("data-auto=\"1\""));

    let csrf = b.csrf().await;
    assert_eq!(
        b.post(
            "/me/timezone",
            &[("csrf", &csrf), ("timezone", "Mars/Olympus")]
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        b.post(
            "/me/timezone",
            &[("csrf", "00"), ("timezone", "Europe/Berlin")]
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let first = b
        .post(
            "/me/timezone",
            &[("csrf", &csrf), ("timezone", "Europe/Berlin")],
        )
        .await;
    assert_eq!(
        (first.status, first.body.as_str()),
        (StatusCode::OK, r#"{"changed":true}"#)
    );
    assert!(
        app.count(day, uid).await > 0,
        "in Berlin it was past midnight"
    );
    let again = b
        .post(
            "/me/timezone",
            &[("csrf", &csrf), ("timezone", "Asia/Tokyo")],
        )
        .await;
    assert_eq!(
        again.body, r#"{"changed":false}"#,
        "only the first browser zone is taken"
    );
    assert_eq!(
        app.count(
            "SELECT count(*) FROM users WHERE id = $1 AND timezone = 'Europe/Berlin'",
            uid
        )
        .await,
        1
    );
    assert!(
        !b.get("/me").await.body.contains("data-auto"),
        "after that a different zone only shows the hint"
    );

    let mut bea = app.browser();
    bea.sign_in("Bea Hacker", "bea@example.com").await;
    let csrf = bea.csrf().await;
    bea.post(
        "/settings/profile",
        &[("csrf", &csrf), ("username", "bea"), ("timezone", "UTC")],
    )
    .await;
    let taken = bea
        .post(
            "/me/timezone",
            &[("csrf", &csrf), ("timezone", "Europe/Berlin")],
        )
        .await;
    assert_eq!(
        taken.body, r#"{"changed":false}"#,
        "UTC picked in settings stays"
    );
    app.finish().await;
}
