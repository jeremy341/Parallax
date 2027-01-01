//! The bounds that keep an upload from reading a device's whole history must not leave a row out.

mod common;

use parallax_core::credit::TURN_MAX_SECS;
use common::TestApp;
use parallax_server::credit::{rebuild_all, recompute_device, CONTEXT_EVENTS, MAX_SPAN};
use serde_json::{json, Value};

/// Midnight UTC, 2023-11-15.
const MIDNIGHT: f64 = 1_700_006_400.0;

async fn account(app: &TestApp) -> (i64, i64, i64) {
    let c = app.st.pool.get().await.unwrap();
    let user: i64 = c.query_one("INSERT INTO users (hca_sub, username) VALUES ('bounds', 'bounds') RETURNING id", &[]).await.unwrap().get(0);
    let mut devices = Vec::new();
    for token in ["one", "two"] {
        let r = c
            .query_one("INSERT INTO devices (user_id, token_hash, name, os) VALUES ($1, $2, $2, 'linux') RETURNING id", &[&user, &token])
            .await
            .unwrap();
        devices.push(r.get(0));
    }
    (user, devices[0], devices[1])
}

async fn rows(app: &TestApp, table: &str, device: i64) -> Vec<(f64, f64)> {
    let c = app.st.pool.get().await.unwrap();
    let sql = format!("SELECT start_ts, end_ts FROM {table} WHERE device_id = $1 ORDER BY start_ts, end_ts");
    c.query(&sql, &[&device]).await.unwrap().iter().map(|r| (r.get(0), r.get(1))).collect()
}

async fn days(app: &TestApp, user: i64) -> Vec<(String, String, String, f64)> {
    common::day_seconds(app, user).await
}

#[tokio::test]
async fn an_upload_still_truncates_the_longest_spans_that_cross_its_cut() {
    let app = TestApp::new().await;
    let (user, device, other) = account(&app).await;
    // No events: an upload from `from` cuts a turn and a short trip before it.
    let cut = MIDNIGHT - 1.0;
    let (from, to) = (cut + TURN_MAX_SECS + 30.0, cut);
    let tables = ["spans", "agent_spans", "reading_review_gaps"];
    let c = app.st.pool.get().await.unwrap();
    for table in tables {
        let (extra, values) = if table == "spans" { (", class, rule", ", 'editing', 'credit_v11'") } else { ("", "") };
        let insert = format!("INSERT INTO {table} (device_id, user_id, start_ts, end_ts, project{extra}) VALUES ($1, $2, $3, $4, $5{values})");
        for (dev, start, end, project) in [
            (device, cut - 50_000.0, cut - 40_000.0, "old"),
            // Ends exactly at the cut: untouched.
            (device, cut - MAX_SPAN, cut, "ends-at-cut"),
            // As long as a row may be, starting as far before the cut as one that crosses it can, and the only one that
            // reaches the next day: missing it in either query leaves a second there.
            (device, cut - MAX_SPAN + 2.0, cut + 2.0, "edge"),
            (device, cut - 100.0, cut + 0.5, "short-cross"),
            (device, cut, cut + 0.5, "starts-at-cut"),
            // Another computer's spans are this upload's too, as all are counted together; its other rows are not.
            (other, cut - 100.0, cut + 0.5, "other-device"),
        ] {
            c.execute(&insert, &[&dev, &user, &start, &end, &project]).await.unwrap();
        }
    }
    drop(c);

    let mut c = app.st.pool.get().await.unwrap();
    let tx = c.transaction().await.unwrap();
    rebuild_all(&tx, user, chrono_tz::UTC).await.unwrap();
    tx.commit().await.unwrap();
    assert!(days(&app, user).await.iter().any(|d| d.0 == "2023-11-15"), "the edge span reaches the next day before the upload");

    let tx = c.transaction().await.unwrap();
    recompute_device(&tx, device, user, from, to).await.unwrap();
    tx.commit().await.unwrap();

    for table in tables {
        assert_eq!(
            rows(&app, table, device).await,
            [(cut - 50_000.0, cut - 40_000.0), (cut - MAX_SPAN, cut), (cut - MAX_SPAN + 2.0, cut), (cut - 100.0, cut)],
            "{table}"
        );
        let end = if table == "spans" { cut } else { cut + 0.5 };
        assert_eq!(rows(&app, table, other).await, [(cut - 100.0, end)], "{table}");
    }
    let after = days(&app, user).await;
    let tx = c.transaction().await.unwrap();
    rebuild_all(&tx, user, chrono_tz::UTC).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(after, days(&app, user).await, "the upload rebuilt every day it changed");
    drop(c);
    app.finish().await;
}

/// The query as it was before the heartbeat bound: the reference for what an upload must read.
const REFERENCE: &str = "(SELECT seq, body FROM events WHERE device_id = $1 AND ts < $2 AND kind = 'focus' ORDER BY ts DESC, seq DESC LIMIT 1)
    UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts < $2 AND (kind = 'start' OR
                (kind = 'backends' AND COALESCE(body->>'focus', '') IN ('', 'none'))) ORDER BY ts DESC, seq DESC LIMIT 1)
    UNION ALL (SELECT e.seq, e.body FROM events e WHERE e.device_id = $1 AND e.ts < $2 AND e.kind = 'pause'
                AND CASE WHEN jsonb_typeof(e.body->'until') = 'number' THEN (e.body->>'until')::numeric END > $2::float8::numeric
                AND NOT EXISTS (SELECT 1 FROM events r WHERE r.device_id = e.device_id AND r.kind = 'resume'
                                AND r.ts < $2 AND (r.ts, r.seq) > (e.ts, e.seq))
                ORDER BY (e.body->>'until')::numeric DESC LIMIT 1)
    UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts < $3 AND kind IN ('pause', 'resume') ORDER BY ts DESC, seq DESC LIMIT 1)
    UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $3 AND ts < $2 AND kind IN ('pause', 'resume'))
    UNION ALL (SELECT h.seq, h.body FROM events h WHERE h.device_id = $1 AND h.ts < $2 AND h.kind = 'heartbeat'
                AND h.project IS NOT NULL AND COALESCE(h.body->>'path', '') <> ''
                AND CASE WHEN jsonb_typeof(h.body->'at') = 'number'
                         THEN abs(h.ts::numeric - (h.body->>'at')::numeric) <= 600 ELSE false END
                AND (COALESCE((h.body->'ai_lines') > '0'::jsonb AND jsonb_typeof(h.body->'ai_lines') = 'number', false) = false
                     OR COALESCE((h.body->'human_lines') > '0'::jsonb AND jsonb_typeof(h.body->'human_lines') = 'number', false))
                ORDER BY (h.body->>'at')::numeric DESC, h.seq DESC LIMIT 1)
    UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $3 AND ts < $2 AND kind IN
                ('agent_start', 'prompt', 'reply_done', 'answered', 'background_start', 'background_done'))
    UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $4 AND ts < $2 AND kind = 'agent_edit')
    UNION ALL (SELECT seq, body FROM events WHERE device_id = $1 AND ts >= $2)";

async fn read(app: &TestApp, sql: &str, device: i64, ctx: f64) -> Vec<i64> {
    let c = app.st.pool.get().await.unwrap();
    let rows = c.query(sql, &[&device, &ctx, &(ctx - 86_400.0), &(ctx - 28_800.0)]).await.unwrap();
    let mut seqs: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
    seqs.sort_unstable();
    seqs
}

async fn insert(app: &TestApp, device: i64, events: &[(i64, f64, &str, Value)]) {
    let c = app.st.pool.get().await.unwrap();
    for (seq, ts, kind, body) in events {
        let project = body.get("project").and_then(Value::as_str);
        c.execute(
            "INSERT INTO events (device_id, seq, ts, kind, project, body) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&device, seq, ts, kind, &project, body],
        )
        .await
        .unwrap();
    }
}

fn heartbeat(at: f64) -> Value {
    json!({ "project": "ada/site", "path": "src/main.rs", "at": at })
}

#[tokio::test]
async fn the_newest_heartbeat_by_at_can_be_1200_seconds_older_by_ts() {
    let app = TestApp::new().await;
    let (_, device, _) = account(&app).await;
    let t = MIDNIGHT;
    // Both were for the same moment: one arrived 600 s early, the other 600 s late. The later seq wins.
    insert(&app, device, &[(1, t, "heartbeat", heartbeat(t - 600.0)), (2, t - 1200.0, "heartbeat", heartbeat(t - 600.0))]).await;
    assert_eq!(read(&app, REFERENCE, device, t + 1.0).await, [2]);
    assert_eq!(read(&app, CONTEXT_EVENTS, device, t + 1.0).await, [2]);
    app.finish().await;
}

#[tokio::test]
async fn the_oldest_of_two_indefinite_pauses_is_still_the_one_read() {
    let app = TestApp::new().await;
    let (_, device, _) = account(&app).await;
    // Switched off twice with no resume between: both run until the same far date.
    let off = json!({ "until": 253_402_214_400.0_f64 });
    insert(&app, device, &[(1, MIDNIGHT, "pause", off.clone()), (2, MIDNIGHT + 60.0, "pause", off)]).await;
    // The open pause is the older one, and the latest pause or resume is the newer one.
    assert_eq!(read(&app, REFERENCE, device, MIDNIGHT + 100_000.0).await, [1, 2]);
    assert_eq!(read(&app, CONTEXT_EVENTS, device, MIDNIGHT + 100_000.0).await, [1, 2]);
    app.finish().await;
}

#[tokio::test]
async fn an_upload_reads_the_same_events_as_an_unbounded_search() {
    let app = TestApp::new().await;
    let (_, device, other) = account(&app).await;
    let mut state = 0x5eed_cafe_u64;
    let mut next = move |n: u64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % n
    };
    for (dev, count) in [(device, 1500), (other, 300)] {
        let mut events = Vec::new();
        let mut ts = MIDNIGHT;
        for seq in 1..=count {
            ts += next(400) as f64 + 0.25;
            // The second device has old state only: it is followed by hours of nothing else.
            let kind = if dev == other && seq > 20 {
                "present"
            } else {
                ["focus", "start", "backends", "pause", "resume", "heartbeat", "heartbeat", "heartbeat", "present", "prompt", "agent_edit", "reply_done", "agent_start"]
                    [next(13) as usize]
            };
            // Some clocks step back.
            let at_ts = if next(20) == 0 { ts - 900.0 } else { ts };
            let body = match kind {
                "heartbeat" => {
                    let offset = [-700.0, -600.0, -599.0, 0.0, 30.0, 599.0, 600.0, 601.0][next(8) as usize];
                    let mut body = heartbeat(at_ts + offset);
                    match next(12) {
                        0 => body["at"] = json!("soon"),
                        1 => body["project"] = Value::Null,
                        2 => body["path"] = json!(""),
                        3 => body["ai_lines"] = json!(3),
                        4 => (body["ai_lines"], body["human_lines"]) = (json!(3), json!(1)),
                        _ => {}
                    }
                    body
                }
                // Distinct, so both queries have one right answer.
                "pause" => json!({ "until": at_ts + next(100_000) as f64 + f64::from(seq) / 10_000.0 }),
                "backends" => json!({ "focus": (["", "none", "kwin"][next(3) as usize]) }),
                _ => json!({}),
            };
            events.push((i64::from(seq), at_ts, kind, body));
        }
        insert(&app, dev, &events).await;
        let last = ts;
        let mut ctx = MIDNIGHT - 1.0;
        let mut compared = 0;
        while ctx < last + 2000.0 {
            assert_eq!(read(&app, CONTEXT_EVENTS, dev, ctx).await, read(&app, REFERENCE, dev, ctx).await, "device {dev}, ctx {ctx}");
            ctx += if dev == other { 311.0 } else { 997.0 };
            compared += 1;
        }
        assert!(compared > 100);
    }
    app.finish().await;
}
