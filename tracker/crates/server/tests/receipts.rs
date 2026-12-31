mod common;

use axum::http::{Method, StatusCode};
use common::review::{ago, allow, api, date, ok, person, program};
use common::{day_seconds, upload, user_id, Chain, TestApp};
use parallax_core::attest::{PublicKey, Receipt, ServerKey};
use parallax_core::claim::{self, Signed};
use parallax_core::event::{Kind, Remote, Vm};
use parallax_server::api::stats::load_carved;
use parallax_server::receipts::{written, Written};
use parallax_server::signals;
use parallax_server::util::now;

// Seed 32 bytes of 0x01.
const KEY: (&str, &str) = ("PARALLAX_SERVER_KEY", "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=");

async fn paired(app: &TestApp, name: &str) -> (i64, String) {
    let mut b = app.browser();
    b.sign_in(name, &format!("{name}@example.com")).await;
    let token = b.pair("laptop").await;
    (user_id(app, name).await, token)
}

async fn accepted(app: &TestApp, token: &str, chain: &mut Chain) -> Option<Receipt> {
    let r = upload(app, token, chain.take()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.json().get("receipt").map(|v| serde_json::from_value(v.clone()).unwrap())
}

async fn not_befores(app: &TestApp, user: i64) -> Vec<Option<f64>> {
    let c = app.st.pool.get().await.unwrap();
    c.query(
        "SELECT s.not_before FROM chain_stretches s JOIN devices d ON d.id = s.device_id WHERE d.user_id = $1 ORDER BY s.first_seq",
        &[&user],
    )
    .await
    .unwrap()
    .iter()
    .map(|r| r.get(0))
    .collect()
}

#[tokio::test]
async fn without_a_key_nothing_is_issued_and_uploads_go_on() {
    let app = TestApp::new().await;
    let (user, token) = paired(&app, "ada").await;
    let mut chain = Chain::default();
    chain.editing("a/b", now() - 7200.0, now() - 3600.0);
    // A receipt some other server gave, and a kind this server has never heard of, are both just kept.
    let other = ServerKey::parse(KEY.1).unwrap().receipt(1, "ab", 1, 1000, "cd");
    chain.push(now() - 100.0, None, Kind::Receipt(other));
    chain.push(now() - 90.0, None, Kind::Unknown);
    assert_eq!(accepted(&app, &token, &mut chain).await, None);
    assert_eq!(not_befores(&app, user).await, [None]);
    let keys = app.api(Method::GET, "/api/v1/keys", None, None).await.json();
    assert_eq!(keys, serde_json::json!({ "keys": [], "signing": false }));
    app.finish().await;
}

#[tokio::test]
async fn a_sealed_receipt_bounds_what_follows_and_no_other_does() {
    let app = TestApp::with(&[KEY]).await;
    let (ada, token) = paired(&app, "ada").await;
    let (_, other_token) = paired(&app, "bea").await;
    let key: PublicKey = serde_json::from_value(app.api(Method::GET, "/api/v1/keys", None, None).await.json()["keys"][0].clone()).unwrap();

    let mut other = Chain::default();
    other.editing("x/y", now() - 600.0, now() - 300.0);
    let foreign = accepted(&app, &other_token, &mut other).await.unwrap();

    let mut chain = Chain::default();
    chain.editing("a/b", now() - 3600.0, now() - 3000.0);
    let first = accepted(&app, &token, &mut chain).await.unwrap();
    assert!(key.signed(&first));
    assert_eq!(first.events, 11);

    let mut moved = first.clone();
    moved.at_ms -= 1000;
    chain.push(now(), None, Kind::Receipt(foreign));
    chain.push(now(), None, Kind::Receipt(moved));
    chain.editing("a/b", now() - 900.0, now() - 600.0);
    let second = accepted(&app, &token, &mut chain).await.unwrap();
    assert_ne!(first.nonce, second.nonce);
    assert_eq!(not_befores(&app, ada).await, [None, None]);

    // Issued for this chain: the events from it on were written after it, in this batch and the next.
    chain.editing("a/b", now() - 500.0, now() - 400.0);
    chain.push(now(), None, Kind::Receipt(second.clone()));
    chain.editing("a/b", now() - 300.0, now() - 100.0);
    accepted(&app, &token, &mut chain).await.unwrap();
    chain.editing("a/b", now() - 90.0, now() - 30.0);
    accepted(&app, &token, &mut chain).await.unwrap();
    let at = Some(second.at_ms as f64 / 1000.0);
    assert_eq!(not_befores(&app, ada).await, [None, None, None, at, at]);
    app.finish().await;
}

#[tokio::test]
async fn receipts_in_a_log_change_no_counted_time() {
    let app = TestApp::with(&[KEY]).await;
    let (plain, plain_token) = paired(&app, "ada").await;
    let (sealed, sealed_token) = paired(&app, "bea").await;
    let key = ServerKey::parse(KEY.1).unwrap();
    // Across a midnight, with a gap, a turn and receipts in the middle of each.
    let midnight = (now() / 86_400.0).floor() * 86_400.0 - 2.0 * 86_400.0;
    let fill = |seals: bool| {
        let mut chain = Chain::default();
        let seal = |chain: &mut Chain, t: f64| {
            if seals {
                chain.push(t, None, Kind::Receipt(key.receipt(1, "ab", 1, (t * 1000.0) as i64, "cd")));
                chain.push(t, None, Kind::Environment { vm: Vm::Vmware, remote: Remote::Rdp });
            }
        };
        chain.editing("a/b", midnight - 1800.0, midnight - 900.0);
        seal(&mut chain, midnight - 890.0);
        chain.prompt(midnight - 880.0, Some("a/b"), "claude-code");
        seal(&mut chain, midnight - 600.0);
        chain.reply(midnight - 300.0, Some("a/b"), "claude-code");
        seal(&mut chain, midnight - 1.0);
        chain.editing("a/b", midnight - 240.0, midnight + 600.0);
        seal(&mut chain, midnight + 5000.0);
        chain.editing("c/d", midnight + 7200.0, midnight + 8000.0);
        seal(&mut chain, now());
        chain
    };
    accepted(&app, &plain_token, &mut fill(false)).await;
    accepted(&app, &sealed_token, &mut fill(true)).await;
    let counted = day_seconds(&app, plain).await;
    assert!(!counted.is_empty());
    assert_eq!(counted, day_seconds(&app, sealed).await);
    app.finish().await;
}

#[tokio::test]
async fn late_time_is_told_apart_by_whether_a_receipt_from_around_then_precedes_it() {
    let app = TestApp::with(&[KEY]).await;
    let (ada, token) = paired(&app, "ada").await;
    let key = ServerKey::parse(KEY.1).unwrap();
    let start = now() - 6.0 * 86_400.0;
    let measure = |from: f64, to: f64| {
        let app = &app;
        async move {
            let spans = load_carved(&app.st, ada, from, to).await.unwrap();
            written(&**app.st.pool.get().await.unwrap(), &spans, &[(from, to)]).await.unwrap()
        }
    };

    let mut chain = Chain::default();
    chain.editing("a/b", start, start + 1800.0);
    let now_receipt = accepted(&app, &token, &mut chain).await.unwrap();
    let w = measure(start - 60.0, start + 3600.0).await;
    assert!(w.counted_secs >= 1700, "{w:?}");
    assert_eq!((w.uploaded_late_secs, w.late_without_receipt_secs, w.receipts_in_use), (w.counted_secs, 0, false), "a computer that never sealed one is not said to lack it");
    let said = |app: &TestApp| {
        let st = app.st.clone();
        async move {
            let found = signals::for_user(&st, ada, chrono_tz::UTC, (start - 3600.0, start + 86_400.0)).await.unwrap();
            let late = found.into_iter().find(|s| s.id == "late_upload").unwrap();
            late.evidence.iter().any(|e| e.text.contains("no receipt"))
        }
    };
    assert!(!said(&app).await);

    // A receipt given today, sealed before events claiming six days ago, places nothing near then.
    chain.push(now(), None, Kind::Receipt(now_receipt));
    chain.editing("a/b", start + 7200.0, start + 9000.0);
    accepted(&app, &token, &mut chain).await.unwrap();
    let w = measure(start + 7100.0, start + 9100.0).await;
    assert_eq!((w.late_without_receipt_secs, w.receipts_in_use), (w.counted_secs, true), "{w:?}");
    assert!(said(&app).await);

    // One given around then, as a computer that uploaded and then went offline holds.
    let c = app.st.pool.get().await.unwrap();
    let r = c.query_one("SELECT id, event_count, head FROM devices WHERE user_id = $1", &[&ada]).await.unwrap();
    let (device, events, head): (i64, i64, String) = (r.get(0), r.get(1), r.get(2));
    let then = key.receipt(device, &head, events, ((now() + 60.0) * 1000.0) as i64 - 3 * 86_400_000, "ee");
    c.execute(
        "INSERT INTO receipts (device_id, nonce, events, head, at_ms, key_id, sig) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &[&device, &then.nonce, &then.events, &then.head, &then.at_ms, &then.key_id, &then.sig],
    )
    .await
    .unwrap();
    c.execute("UPDATE devices SET sealed_at = NULL WHERE id = $1", &[&device]).await.unwrap();
    drop(c);
    let later = now() - 3.0 * 86_400.0 + 600.0;
    chain.push(now(), None, Kind::Receipt(then));
    chain.editing("a/b", later, later + 1800.0);
    accepted(&app, &token, &mut chain).await.unwrap();
    let w = measure(later - 60.0, later + 1900.0).await;
    assert_eq!((w.uploaded_late_secs, w.late_without_receipt_secs), (w.counted_secs, 0), "{w:?}");

    // Sent as it happened: not late at all.
    let fresh = now() - 1200.0;
    chain.editing("a/b", fresh, fresh + 900.0);
    accepted(&app, &token, &mut chain).await.unwrap();
    let w = measure(fresh - 60.0, fresh + 1000.0).await;
    assert_eq!((w.uploaded_late_secs, w.late_without_receipt_secs), (0, 0), "{w:?}");
    assert_eq!(written(&**app.st.pool.get().await.unwrap(), &[], &[]).await.unwrap(), Written::default());
    app.finish().await;
}

#[tokio::test]
async fn a_claim_verifies_offline_from_the_programs_copy_and_from_the_owners_export() {
    let app = TestApp::with(&[KEY]).await;
    let games = program(&app, "games").await;
    let mut ada = person(&app, "Ada").await;
    let mut chain = Chain::default();
    chain.editing("ada/game", ago(2.0) + 3600.0, ago(2.0) + 7200.0);
    accepted(&app, &ada.token, &mut chain).await;
    allow(&app, &mut ada, &games, "review", &["ada/game"], &date(ago(3.0)), &date(ago(1.0))).await;
    let body = serde_json::json!({ "user": "ada", "projects": ["ada/game"], "start": date(ago(3.0)), "end": date(ago(1.0)),
                                    "external_ref": "ext-1" });
    let answer = ok(&api(&app, &games, "/api/v1/program/claims", Some(body)).await);
    let keys: Vec<PublicKey> =
        serde_json::from_value(app.api(Method::GET, "/api/v1/keys", None, None).await.json()["keys"].clone()).unwrap();

    let theirs: Signed = serde_json::from_value(serde_json::json!({
        "claim": answer["claim"], "hash": answer["hash"], "key_id": answer["key_id"], "signature": answer["signature"],
    }))
    .unwrap();
    let claim = claim::verify(&theirs, &keys).unwrap();
    assert!(claim["counted_secs"].as_i64().unwrap() >= 3500, "{claim}");
    assert_eq!(claim["spans"][0]["project"], "ada/game");
    assert!(claim.get("chains").is_none() && claim["chains_hash"].is_string(), "{claim}");
    assert!(!claim["rules"].as_array().unwrap().is_empty() && !claim["days"].as_array().unwrap().is_empty());
    assert!(theirs.chains.is_none(), "a program is not told how much each computer recorded");

    let export = ada.read("/settings/export").await;
    let file = export["program_claims"][0]["file"].clone();
    let mine: Signed = serde_json::from_value(file).unwrap();
    claim::verify(&mine, &keys).unwrap();
    let chains: serde_json::Value = serde_json::from_str(mine.chains.as_deref().unwrap()).unwrap();
    assert_eq!(chains[0]["receipt"]["events"], chains[0]["events"]);
    app.finish().await;
}

/// What the old review desk left in the database still reaches its owner, and still verifies.
#[tokio::test]
async fn a_claim_of_an_old_submission_is_still_its_owners() {
    let app = TestApp::with(&[KEY]).await;
    let games = program(&app, "games").await;
    let mut ada = person(&app, "Ada").await;
    let mut eve = person(&app, "Eve").await;
    let server_key = ServerKey::parse(KEY.1).unwrap();
    let said = serde_json::json!({ "type": claim::TYPE, "submission": 1, "round": 1, "chains_hash": claim::hash("[]") });
    let frozen = claim::freeze(&said, Some(&server_key));
    let c = app.st.pool.get().await.unwrap();
    let id: i64 = c
        .query_one(
            "INSERT INTO submissions (user_id, program_id, external_id, content_hash, title, description, repo_url, repo_key,
                 demo_url, projects, tz, from_day, to_day, start_ts, end_ts, claimed_secs, counted_secs, agent_secs, stretches, github_state)
             SELECT $1, id, 'old', 'h', 't', 'd', '', '', '', '{ada/game}', 'UTC', '2026-01-01', '2026-01-02', 0, 1, 60, 60, 0, '[]', 'off'
             FROM programs WHERE slug = $2 RETURNING id",
            &[&ada.id, &games.slug],
        )
        .await
        .unwrap()
        .get(0);
    c.execute(
        "INSERT INTO claims (submission_id, round, body, hash, key_id, sig, chains) VALUES ($1, 1, $2, $3, $4, $5, '[]')",
        &[&id, &frozen.claim, &frozen.hash, &frozen.key_id, &frozen.signature],
    )
    .await
    .unwrap();
    drop(c);
    let keys: Vec<PublicKey> =
        serde_json::from_value(app.api(Method::GET, "/api/v1/keys", None, None).await.json()["keys"].clone()).unwrap();
    let file: Signed = serde_json::from_value(ada.read(&format!("/api/app/claims/{id}")).await).unwrap();
    claim::verify(&file, &keys).unwrap();
    assert_eq!(eve.get(&format!("/api/app/claims/{id}")).await.status, StatusCode::NOT_FOUND);
    let export = ada.read("/settings/export").await;
    assert_eq!(export["program_claims"][0]["file"]["hash"], frozen.hash);
    assert_eq!(export["program_claims"][0]["program"], "GAMES");
    app.finish().await;
}
