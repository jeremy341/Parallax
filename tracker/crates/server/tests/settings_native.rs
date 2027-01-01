mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{form, Browser, Resp, TestApp};
use serde_json::Value;

async fn native(b: &Browser<'_>, path: &str, pairs: &[(&str, &str)], origin: &str) -> Resp {
    let cookie = b.jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    b.app.send(Request::post(path).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::ACCEPT, "application/json").header(header::COOKIE, cookie)
        .header(header::ORIGIN, origin).body(Body::from(form(pairs))).unwrap()).await
}

fn json(r: Resp, status: StatusCode) -> Value {
    assert_eq!(r.status, status, "{}", r.body);
    assert_eq!(r.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(r.headers[header::CONTENT_TYPE], "application/json");
    r.json()
}

#[tokio::test]
async fn native_settings_share_legacy_permissions_and_mutations() {
    let app = TestApp::new().await;
    let mut anonymous = app.browser();
    let mut ava = app.browser();
    let mut bea = app.browser();
    ava.sign_in("Ava Demo", "ava@example.test").await;
    bea.sign_in("Bea Demo", "bea@example.test").await;
    let token = ava.pair("Demo notebook").await;
    let csrf = ava.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    let bea_csrf = bea.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    app.exec("INSERT INTO projects (user_id,id,first_seen,last_seen)
        SELECT id,p,1,2 FROM users CROSS JOIN unnest(ARRAY['studio-app','studio-alias']) p WHERE username = 'ava'").await;

    json(anonymous.get("/api/app/settings").await, StatusCode::UNAUTHORIZED);
    let initial = json(ava.get("/api/app/settings").await, StatusCode::OK);
    assert_eq!(initial["profile"]["username"], "ava");
    assert_eq!(initial["self_delete"], false);
    assert!(initial["timezones"].as_array().unwrap().iter().any(|z| z == "Europe/Berlin"));
    assert!(initial.get("new_key").is_none());
    assert_eq!(initial["devices"][0]["name"], "Demo notebook");
    assert_eq!(bea.get("/api/app/settings").await.json()["devices"].as_array().unwrap().len(), 0);
    assert_eq!(bea.get("/api/app/settings").await.json()["projects"].as_array().unwrap().len(), 0);
    let raw_id = initial["devices"][0]["id"].as_i64().unwrap().to_string();

    let url = app.url.as_str();
    let form_profile = &[("csrf", csrf.as_str()), ("username", "ava-example"), ("display_name", "Ava Example"),
        ("timezone", "Europe/Berlin"), ("is_public", "1"), ("show_ai_tools", "1"), ("hide_projects", "1")];
    assert_eq!(native(&ava, "/settings/profile", form_profile, "https://elsewhere.example").await.status, StatusCode::FORBIDDEN);
    json(native(&ava, "/settings/profile", &[("csrf", &csrf), ("username", "admin"), ("timezone", "UTC")], url).await, StatusCode::BAD_REQUEST);
    json(native(&ava, "/settings/profile", form_profile, url).await, StatusCode::OK);
    let next = ava.get("/api/app/settings").await.json();
    assert_eq!(next["profile"]["username"], "ava-example");
    assert_eq!(next["profile"]["timezone"], "Europe/Berlin");
    assert_eq!(next["profile"]["is_public"], true);
    assert!(next["projects"].as_array().unwrap().iter().all(|r| r["hidden"] == true));

    json(native(&ava, "/settings/projects", &[("csrf", &csrf), ("project", "studio-app"), ("hidden", "0")], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["projects"].as_array().unwrap().iter().find(|r| r["id"] == "studio-app").unwrap()["hidden"], false);
    json(native(&ava, "/settings/projects/merge", &[("csrf", &csrf), ("from", "studio-alias"), ("into", "studio-app")], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["projects"][0]["merged"][0], "studio-alias");
    json(native(&ava, "/settings/projects/unmerge", &[("csrf", &csrf), ("alias", "studio-alias")], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["projects"].as_array().unwrap().len(), 2);

    json(native(&ava, "/settings/tokens", &[("csrf", &csrf), ("on", "1"), ("public", "on")], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["tokens"]["public"], true);
    app.exec("INSERT INTO token_hours (user_id,device_id,hour,harness,model,input,output,cache_read,cache_write)
        SELECT user_id,id,date_trunc('hour',now()),'codex','fixture-model',10,20,0,0 FROM devices WHERE name = 'Demo notebook'").await;
    assert_eq!(ava.get("/api/app/settings").await.json()["token_data"], true);
    json(native(&ava, "/settings/tokens", &[("csrf", &csrf), ("on", "0"), ("delete", "1")], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["token_data"], false);
    assert_eq!(ava.get("/api/app/settings").await.json()["tokens"]["on"], false);

    let first = json(native(&ava, "/settings/key", &[("csrf", &csrf)], url).await, StatusCode::OK)["editor_key"].as_str().unwrap().to_owned();
    let second = json(native(&ava, "/settings/key", &[("csrf", &csrf)], url).await, StatusCode::OK)["editor_key"].as_str().unwrap().to_owned();
    assert_ne!(first, second);
    assert!(!ava.get("/api/app/settings").await.body.contains(&second));
    assert!(!ava.get("/settings").await.body.contains(&second));
    assert_eq!(parallax_server::accounts::editor_key_user(&app.st, &first).await.unwrap(), None);
    assert!(parallax_server::accounts::editor_key_user(&app.st, &second).await.unwrap().is_some());

    for path in ["/settings/devices/rename", "/settings/devices/revoke"] {
        assert_eq!(native(&bea, path, &[("csrf", &bea_csrf), ("device_id", &raw_id), ("name", "Other")], url).await.status, StatusCode::NOT_FOUND);
        assert_eq!(native(&ava, path, &[("csrf", "bad"), ("device_id", &raw_id), ("name", "Other")], url).await.status, StatusCode::FORBIDDEN);
    }
    json(native(&ava, "/settings/devices/rename", &[("csrf", &csrf), ("device_id", &raw_id), ("name", "Studio notebook")], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["devices"][0]["name"], "Studio notebook");
    json(native(&ava, "/settings/devices/revoke", &[("csrf", &csrf), ("device_id", &raw_id)], url).await, StatusCode::OK);
    assert_eq!(ava.get("/api/app/settings").await.json()["devices"][0]["revoked"], true);
    assert_eq!(app.api(Method::GET, "/api/v1/device/me", None, Some(&token)).await.status, StatusCode::UNAUTHORIZED);

    let export = ava.get("/settings/export").await;
    assert_eq!(export.status, StatusCode::OK);
    assert!(!export.body.contains(&second));
    assert_eq!(ava.get("/settings").await.status, StatusCode::OK);
    assert_eq!(ava.post("/settings/delete", &[("csrf", &csrf), ("confirm", "ava-example")]).await.status, StatusCode::NOT_FOUND);
    app.finish().await;
}

#[tokio::test]
async fn native_snapshot_respects_conditional_self_delete_and_real_form_clears_the_session() {
    let app = TestApp::with(&[("PARALLAX_SELF_DELETE", "1")]).await;
    let mut ava = app.browser();
    ava.sign_in("Ava Demo", "ava@example.test").await;
    assert_eq!(ava.get("/api/app/settings").await.json()["self_delete"], true);
    let csrf = ava.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    assert_eq!(ava.post("/settings/delete", &[("csrf", &csrf), ("confirm", "wrong")]).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(ava.post("/settings/delete", &[("csrf", &csrf), ("confirm", "ava")]).await.status, StatusCode::OK);
    json(ava.get("/api/app/settings").await, StatusCode::UNAUTHORIZED);
    app.finish().await;
}

#[tokio::test]
async fn tracking_comparison_replays_only_the_signed_in_accounts_day() {
    use parallax_core::event::{input_bits, Class, Kind};
    use common::{upload, Chain};

    let app = TestApp::new().await;
    let mut anonymous = app.browser();
    let mut owner = app.browser();
    let mut other = app.browser();
    owner.sign_in("Owner Demo", "owner@example.test").await;
    other.sign_in("Other Demo", "other@example.test").await;
    let token = owner.pair("Tracking notebook").await;
    let date = chrono::Utc::now().date_naive().pred_opt().unwrap();
    let noon = date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp() as f64;
    let mut events = Chain::default();
    events.push(noon, Some("private-project"), Kind::Focus { class: Class::AgentApp, app: None });
    events.push(noon + 10.0, Some("private-project"), Kind::ReadingOffer {});
    events.push(noon + 60.0, None, Kind::Present { input: Some(input_bits(noon + 60.0, &[noon + 4.0])) });
    events.push(noon + 120.0, None, Kind::Present { input: Some(input_bits(noon + 120.0, &[noon + 100.0])) });
    assert_eq!(upload(&app, &token, events.take()).await.status, StatusCode::OK);
    let path = format!("/api/app/settings/tracking-comparison?date={date}&rule=v9");
    json(anonymous.get(&path).await, StatusCode::UNAUTHORIZED);
    let owner_result = json(owner.get(&path).await, StatusCode::OK);
    assert_eq!(owner_result["rule"], "v9");
    // parallax_1: the second of input at 4 and the 30 s after it, and at 100 as far as the log goes.
    assert_eq!(owner_result["current_s"].as_f64(), Some(51.0));
    assert_eq!(owner_result["reading_review_s"].as_f64(), Some(50.0));
    assert!(!owner_result.to_string().contains("private-project"));
    let v11 = json(owner.get(&path.replace("v9", "v11")).await, StatusCode::OK);
    assert_eq!((v11["rule"].as_str(), v11["counted_s"].as_f64()), (Some("v11"), Some(0.0)), "input in an agent window with no prompt or reply");
    let other_result = json(other.get(&path).await, StatusCode::OK);
    assert!(other_result["counted_s"].is_null());
    assert!(other_result["current_s"].is_null());
    let review = format!("/api/app/review/@owner?from={date}&to={date}");
    json(other.get(&review).await, StatusCode::NOT_FOUND);
    app.exec("UPDATE users SET role = 'reviewer' WHERE username = 'other'").await;
    let visible = json(other.get(&review).await, StatusCode::OK);
    assert!(visible["signals"].as_array().unwrap().iter().any(|s| s["id"] == "reading-pilot"));
    let filtered = json(other.get(&format!("{review}&projects=unrelated-project")).await, StatusCode::OK);
    assert!(!filtered["signals"].as_array().unwrap().iter().any(|s| s["id"] == "reading-pilot"));
    let invalid = path.replace("v9", "v2");
    json(owner.get(&invalid).await, StatusCode::BAD_REQUEST);
    app.finish().await;
}

// A pause from days before the compared day, shortened before it: up to V10 the first deadline holds, V11 goes by the last.
#[tokio::test]
async fn tracking_comparison_knows_the_pause_in_force_before_the_day() {
    use common::{upload, Chain};
    use parallax_core::event::{Class, Kind};
    let app = TestApp::new().await;
    let mut owner = app.browser();
    owner.sign_in("Owner Demo", "owner@example.test").await;
    let token = owner.pair("Notebook").await;
    let date = chrono::Utc::now().date_naive().pred_opt().unwrap();
    let start = date.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp() as f64;
    let compare = |rule: &str| format!("/api/app/settings/tracking-comparison?date={date}&rule={rule}");
    let mut events = Chain::default();
    // Both pauses are more than the 28 hours of context before the day.
    events.push(start - 40.0 * 3600.0, Some("app"), Kind::Focus { class: Class::Terminal, app: None });
    events.push(start - 39.0 * 3600.0, None, Kind::Pause { until: 253_402_300_799.0 });
    for m in 1..=10 {
        events.push(start + 3600.0 + 60.0 * f64::from(m), None, Kind::Present { input: Some("f".repeat(15)) });
    }
    assert_eq!(upload(&app, &token, events.take()).await.status, StatusCode::OK);
    assert_eq!(json(owner.get(&compare("v11")).await, StatusCode::OK)["counted_s"].as_f64(), Some(0.0), "tracking is still off");
    assert_eq!(json(owner.get(&compare("v10")).await, StatusCode::OK)["counted_s"].as_f64(), Some(600.0), "V10 stops holding it after 25 hours");
    app.finish().await;
}

#[tokio::test]
async fn dashboard_markdown_reading_preference_is_private_opt_in_and_device_scoped() {
    let app = TestApp::new().await;
    let mut owner = app.browser();
    let mut other = app.browser();
    owner.sign_in("Markdown Reader", "markdown@example.test").await;
    other.sign_in("Other Demo", "other@example.test").await;
    let token = owner.pair("Markdown notebook").await;
    let other_token = other.pair("Other notebook").await;
    let csrf = owner.get("/api/app/me").await.json()["csrf"].as_str().unwrap().to_string();
    let prefs = "/api/v1/device/tracking-preferences";
    let form = "/settings/markdown-reading";
    assert_eq!(app.api(Method::GET, prefs, None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.api(Method::GET, prefs, None, Some(&token)).await.json()["markdown_reading"], false);
    assert_eq!(native(&owner, form, &[("csrf", "invalid"), ("enabled", "1")], &app.url).await.status, StatusCode::FORBIDDEN);
    json(native(&owner, form, &[("csrf", &csrf), ("enabled", "1")], &app.url).await, StatusCode::OK);
    assert_eq!(owner.get("/api/app/settings").await.json()["markdown_reading"], true);
    assert_eq!(app.api(Method::GET, prefs, None, Some(&token)).await.json()["markdown_reading"], true);
    assert_eq!(app.api(Method::GET, prefs, None, Some(&other_token)).await.json()["markdown_reading"], false);
    json(native(&owner, form, &[("csrf", &csrf)], &app.url).await, StatusCode::OK);
    assert_eq!(app.api(Method::GET, prefs, None, Some(&token)).await.json()["markdown_reading"], false);
    app.finish().await;
}

#[tokio::test]
async fn dashboard_shows_observed_input_separately_from_counted_work() {
    use common::{upload, Chain};
    use parallax_core::event::{input_bits, Class, Kind};
    let app = TestApp::new().await;
    let mut owner = app.browser();
    let mut other = app.browser();
    owner.sign_in("Input Tester", "input@example.test").await;
    other.sign_in("Other Account", "other@example.test").await;
    let token = owner.pair("Tracker").await;
    let day = chrono::Utc::now().date_naive();
    let day0 = day.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp() as f64;
    let mut events = Chain::default();
    events.push(day0, None, Kind::Focus { class: Class::BrowserUnknown, app: None });
    events.push(day0 + 8.0, Some("repo"), Kind::Focus { class: Class::Editor, app: None });
    events.push(day0 + 20.0, None, Kind::Present { input: Some(input_bits(day0 + 20.0, &[day0 + 5.0, day0 + 10.0])) });
    assert_eq!(upload(&app, &token, events.take()).await.status, StatusCode::OK);
    let owner_today = json(owner.get("/api/app/dashboard").await, StatusCode::OK);
    assert_eq!(owner_today["today"]["counted_s"].as_f64(), Some(10.0), "the second of input at 10 and the seconds after it, as far as the log goes");
    assert_eq!(owner_today["today_detail"]["you"].as_array().unwrap().len(), 2);
    let other_today = json(other.get("/api/app/dashboard").await, StatusCode::OK);
    assert!(other_today["today_detail"].get("you").is_none());
    app.finish().await;
}
