mod common;

use axum::http::{Method, StatusCode};
use chrono::{Timelike, Utc};
use common::review::{person, Person};
use common::{upload, Chain, TestApp};
use parallax_server::prices::{self, Price};
use parallax_server::util::now;
use serde_json::{json, Value};

fn hour_ago(n: i64) -> i64 {
    let t = now() as i64;
    t - t % 3600 - n * 3600
}

fn row(hour: i64, harness: &str, model: &str, project: &str, input: u64, output: u64) -> Value {
    json!({ "hour": hour, "harness": harness, "model": model, "project": project,
            "input": input, "output": output, "cache_read": 0, "cache_write": 0 })
}

/// A zone where it is around noon now, so the hours a test uses are all today.
fn midday_zone() -> String {
    format!("Etc/GMT{:+}", i64::from(Utc::now().hour()) - 12)
}

fn close(a: &Value, b: f64) {
    assert!((a.as_f64().unwrap() - b).abs() < 1e-6, "{a} and {b}");
}

async fn setup(app: &TestApp) -> Person<'_> {
    let ada = person(app, "Ada").await;
    app.exec(&format!("UPDATE users SET tokens_on = TRUE, timezone = '{}' WHERE id = {}", midday_zone(), ada.id)).await;
    let price = Price { input: 1e-6, output: 2e-6, cache_read: None, cache_write: None };
    prices::store(&app.st.pool.get().await.unwrap(), &[("known".to_string(), price)]).await.unwrap();
    ada
}

#[tokio::test]
async fn tokens_are_priced_by_day_model_tool_and_project_and_unknown_ones_are_not_free() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let mut chain = Chain::default();
    chain.editing("ada/game", now() - 3600.0, now() - 1800.0);
    let r = upload(&app, &ada.token, chain.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let hours = vec![
        row(hour_ago(1), "claude-code", "known", "ada/game", 1_000_000, 500_000),
        row(hour_ago(1), "codex", "mystery", "ada/game", 100, 20),
        row(hour_ago(2), "codex", "mystery", "ada/other", 5, 5),
    ];
    let r = app.api(Method::POST, "/api/v1/tokens", Some(json!({ "hours": hours })), Some(&ada.token)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);

    let u = ada.read("/api/app/ai-usage").await;
    assert_eq!((&u["collecting"], &u["has_data"], &u["plan_month_cents"]), (&json!(true), &json!(true), &Value::Null));
    assert!(u["estimate"].as_str().unwrap().contains("estimates"));
    assert_eq!(u["days"].as_array().unwrap().len(), 30);
    let today = u["days"].as_array().unwrap().last().unwrap();
    assert_eq!(today["tokens"]["total"], 1_500_130);
    close(&today["cost_usd"], 2.0);
    assert_eq!(u["totals"]["unpriced_tokens"], 130);
    let counted = u["totals"]["counted_s"].as_f64().unwrap();
    let dash = ada.read("/api/app/dashboard").await;
    assert!((counted - dash["today"]["counted_s"].as_f64().unwrap()).abs() < 1.0, "{counted}");
    close(&u["totals"]["cost_per_counted_hour_usd"], 2.0 / (counted / 3600.0));

    assert_eq!(u["models"][0]["model"], "known");
    assert_eq!((&u["models"][1]["model"], &u["models"][1]["cost_usd"]), (&json!("mystery"), &Value::Null));
    assert_eq!((&u["tools"][0]["name"], &u["tools"][1]["cost_usd"]), (&json!("Claude Code"), &Value::Null));
    assert_eq!(u["projects"][0]["project"], "ada/game");
    assert_eq!((&u["projects"][1]["project"], &u["projects"][1]["cost_usd"], &u["projects"][1]["cost_per_counted_hour_usd"]), (&json!("ada/other"), &Value::Null, &Value::Null));
    app.finish().await;
}

#[tokio::test]
async fn the_plan_amount_and_the_figures_are_the_owners_alone() {
    let app = TestApp::new().await;
    let mut ada = setup(&app).await;
    let mut eve = person(&app, "Eve").await;
    assert_eq!(app.api(Method::GET, "/api/app/ai-usage", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.api(Method::GET, "/api/app/ai-usage", None, Some(&ada.token)).await.status, StatusCode::UNAUTHORIZED);

    assert_eq!(ada.write("/api/app/ai-usage/plan", json!({ "month_cents": 2000 })).await["plan_month_cents"], 2000);
    assert_eq!(ada.read("/api/app/ai-usage").await["plan_month_cents"], 2000);
    let theirs = eve.read("/api/app/ai-usage").await;
    assert_eq!((&theirs["plan_month_cents"], &theirs["has_data"]), (&Value::Null, &json!(false)));
    for bad in [-1i64, 10_000_001] {
        assert_eq!(ada.send("/api/app/ai-usage/plan", json!({ "month_cents": bad })).await.status, StatusCode::BAD_REQUEST);
    }
    assert!(ada.send("/api/app/ai-usage/plan", json!({ "month_cents": 1, "csrf": "no" })).await.status.is_client_error());
    let export = ada.get("/settings/export").await;
    assert_eq!(export.json()["profile"]["ai_plan_month_cents"], 2000);
    ada.write("/api/app/ai-usage/plan", json!({ "month_cents": null })).await;
    assert_eq!(ada.read("/api/app/ai-usage").await["plan_month_cents"], Value::Null);

    for range in ["from=2026-01-01&to=2028-01-01", "from=bad", "from=2027-02-02&to=2027-01-01"] {
        assert_eq!(ada.get(&format!("/api/app/ai-usage?{range}")).await.status, StatusCode::BAD_REQUEST, "{range}");
    }
    app.finish().await;
}
