mod common;

use common::{form, user_id, Browser, TestApp};
use parallax_server::{accounts, programs, util};
use reqwest::redirect::Policy;
use serde_json::json;

fn cookie_header(browser: &Browser<'_>) -> String {
    browser
        .jar
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

async fn local_get(
    app: &TestApp,
    path: &str,
    browser: Option<&Browser<'_>>,
    bearer: Option<&str>,
) -> (u16, String) {
    let client = reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();
    let mut request = client.get(format!("{}{}", app.url, path));
    if let Some(browser) = browser {
        request = request.header("cookie", cookie_header(browser));
    }
    if let Some(token) = bearer {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.text().await.unwrap())
}

async fn local_post_form(
    app: &TestApp,
    browser: &Browser<'_>,
    path: &str,
    pairs: &[(&str, &str)],
) -> (u16, String) {
    let client = reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();
    let response = client
        .post(format!("{}{}", app.url, path))
        .header("cookie", cookie_header(browser))
        .header("origin", &app.url)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form(pairs))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.text().await.unwrap())
}

async fn local_post_json(
    app: &TestApp,
    browser: &Browser<'_>,
    path: &str,
    body: serde_json::Value,
) -> (u16, String) {
    let client = reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();
    let response = client
        .post(format!("{}{}", app.url, path))
        .header("cookie", cookie_header(browser))
        .header("origin", &app.url)
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.text().await.unwrap())
}

#[tokio::test]
async fn a_program_key_cannot_read_an_unenrolled_private_users_data_over_local_http() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Private", "ada.private@example.test").await;
    let _device_token = ada.pair("ada-laptop").await;
    let mut bea = app.browser();
    bea.sign_in("Bea Builder", "bea@example.test").await;

    let ada_id = user_id(&app, "ada").await;
    let device_id: i64 = app
        .st
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT id FROM devices WHERE user_id = $1", &[&ada_id])
        .await
        .unwrap()
        .get(0);
    let stamp = util::now();
    let c = app.st.pool.get().await.unwrap();
    c.execute(
        "UPDATE users SET is_public = false, email = $2, slack_id = 'SLACK_ADA' WHERE id = $1",
        &[&ada_id, &"ada.private@example.test"],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO projects (user_id, id, first_seen, last_seen, hidden) VALUES ($1, 'ada/private-project', $2, $2, true)",
        &[&ada_id, &stamp],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO user_days (user_id, day, project, class, seconds) VALUES ($1, CURRENT_DATE, 'ada/private-project', 'editing', 300)",
        &[&ada_id],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO spans (device_id, user_id, start_ts, end_ts, project, class, rule) VALUES ($1, $2, $3, $4, 'ada/private-project', 'editing', 'V10')",
        &[&device_id, &ada_id, &(stamp - 300.0), &stamp],
    )
    .await
    .unwrap();
    drop(c);

    programs::create(&app.st.pool, None, "stardance", "Stardance", "test")
        .await
        .unwrap();
    let program_key = programs::new_key(&app.st.pool, None, "stardance", None, "test")
        .await
        .unwrap()
        .0;
    let bea_key = accounts::new_editor_key(&app.st, user_id(&app, "bea").await)
        .await
        .unwrap();

    // Bea's own account key cannot use Ada's name as an object identifier.
    for path in [
        "/api/v1/users/ada/stats",
        "/api/v1/users/ada/projects",
        "/api/v1/users/ada/heartbeats/spans",
        "/api/v1/users/ada/spans",
    ] {
        let (status, body) = local_get(&app, path, None, Some(&bea_key)).await;
        assert!(
            status == 403 || status == 404,
            "{path}: HTTP {status} {body}"
        );
        assert!(!body.contains("ada/private-project"), "{path}: {body}");
    }
    let (status, _) = local_get(&app, "/@ada", Some(&bea), None).await;
    assert_eq!(
        status, 404,
        "a signed-in user cannot read another user's private profile"
    );

    // Program keys have no per-user enrollment/consent record to authorize broader reads.
    // Private profiles, hidden projects, exact spans, and email/Slack lookups therefore fail closed.
    for path in [
        "/api/v1/users/ada/stats?features=projects",
        "/api/v1/users/ada/projects",
        "/api/v1/users/ada/projects/details",
        "/api/v1/users/ada/project/ada/private-project",
        "/api/v1/users/ada/heartbeats/spans",
        "/api/v1/users/lookup_email/ada.private%40example.test",
        "/api/v1/users/lookup_slack_uid/SLACK_ADA",
    ] {
        let (status, body) = local_get(&app, path, None, Some(&program_key)).await;
        assert_eq!(status, 403, "{path}: {body}");
        assert!(
            !body.contains("ada.private@example.test") && !body.contains("SLACK_ADA"),
            "{path}: {body}"
        );
    }
    app.finish().await;
}

#[tokio::test]
async fn session_forms_cannot_change_another_users_devices_projects_or_role_over_local_http() {
    let app = TestApp::new().await;
    let mut ada = app.browser();
    ada.sign_in("Ada Owner", "ada.owner@example.test").await;
    let _ada_token = ada.pair("ada-device").await;
    let mut bea = app.browser();
    bea.sign_in("Bea User", "bea.user@example.test").await;
    let _bea_token = bea.pair("bea-device").await;

    let ada_id = user_id(&app, "ada").await;
    let b_csrf = bea.csrf().await;
    let c = app.st.pool.get().await.unwrap();
    let ada_device: i64 = c
        .query_one("SELECT id FROM devices WHERE user_id = $1", &[&ada_id])
        .await
        .unwrap()
        .get(0);
    c.execute(
        "INSERT INTO projects (user_id, id, first_seen, last_seen) VALUES ($1, 'ada/secret', 1, 2)",
        &[&ada_id],
    )
    .await
    .unwrap();
    drop(c);

    // Explicit target identifiers are still scoped to Bea's session user id.
    let (status, _) = local_post_form(
        &app,
        &bea,
        "/settings/devices/rename",
        &[
            ("csrf", &b_csrf),
            ("device_id", &ada_device.to_string()),
            ("name", "renamed-by-bea"),
        ],
    )
    .await;
    assert!(status == 200 || status == 303);
    let (status, _) = local_post_form(
        &app,
        &bea,
        "/settings/devices/revoke",
        &[("csrf", &b_csrf), ("device_id", &ada_device.to_string())],
    )
    .await;
    assert!(status == 200 || status == 303);
    let (status, _) = local_post_form(
        &app,
        &bea,
        "/api/app/devices/unlink",
        &[("csrf", &b_csrf), ("device_id", &ada_device.to_string())],
    )
    .await;
    assert_eq!(status, 404);

    let (status, _) = local_post_json(
        &app,
        &bea,
        "/api/app/projects/archive",
        json!({ "name": "ada/secret", "archived": true, "csrf": b_csrf }),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = local_post_json(
        &app,
        &bea,
        "/api/app/projects/repository",
        json!({ "name": "ada/secret", "url": "https://attacker.example/ada/secret", "csrf": b_csrf }),
    )
    .await;
    assert_eq!(status, 404);

    // Unknown form fields do not mass-assign identity or staff columns.
    let b_csrf = bea.csrf().await;
    let (status, body) = local_post_form(
        &app,
        &bea,
        "/settings/profile",
        &[
            ("csrf", &b_csrf),
            ("username", "bea"),
            ("timezone", "UTC"),
            ("user_id", &ada_id.to_string()),
            ("role", "admin"),
            ("email", "ada.owner@example.test"),
        ],
    )
    .await;
    assert_eq!(status, 303, "{body}");

    let c = app.st.pool.get().await.unwrap();
    let ada_device_row = c
        .query_one(
            "SELECT name, revoked_at IS NOT NULL FROM devices WHERE id = $1",
            &[&ada_device],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            ada_device_row.get::<_, String>(0).as_str(),
            ada_device_row.get::<_, bool>(1)
        ),
        ("ada-device", false)
    );
    let project_row = c.query_one("SELECT archived, private_repo_url FROM projects WHERE user_id = $1 AND id = 'ada/secret'", &[&ada_id]).await.unwrap();
    assert!(!project_row.get::<_, bool>(0));
    assert_eq!(project_row.get::<_, Option<String>>(1), None);
    let roles: Vec<(String, String)> = c
        .query(
            "SELECT username, role FROM users WHERE username IN ('ada', 'bea') ORDER BY username",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(
        roles,
        [
            ("ada".to_string(), "user".to_string()),
            ("bea".to_string(), "user".to_string())
        ]
    );
    drop(c);
    app.finish().await;
}
