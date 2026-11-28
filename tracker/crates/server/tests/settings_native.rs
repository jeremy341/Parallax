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
