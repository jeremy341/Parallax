//! Still reading (docs/screen-reading.md) through uploads: the credit appears only when input returns, and what the
//! server loads again must count the same as a full rebuild.

mod common;

use axum::http::StatusCode;
use common::{upload, user_id, Chain, TestApp};
use parallax_core::event::{Class, Kind, Place, TextBlock};
use parallax_server::credit::rebuild_user;

const D: f64 = 1773100800.0;
const HOUR: f64 = 3600.0;
const PROJECT: &str = "ada/site";

const COUNTED_MILLIS: &str = "SELECT COALESCE(sum(end_ts - start_ts) * 1000, 0)::bigint FROM spans WHERE user_id = $1";
const READING_SECS: &str = "SELECT COALESCE(sum(end_ts - start_ts), 0)::bigint FROM spans WHERE user_id = $1 AND class = 'reading'";

fn editor(a: &mut Chain, t: f64) {
    a.push(t, Some(PROJECT), Kind::Focus { class: Class::Editor, app: None });
}

/// Two parts of 230 words: two minutes of reading.
fn text(a: &mut Chain, t: f64) {
    let blocks = (1..=2).map(|i| TextBlock { key: format!("{i:016x}"), words: 230 }).collect();
    a.push(t, None, Kind::ScreenText { place: Place::Editor, blocks });
}

fn present(a: &mut Chain, t: f64, from: u32, to: u32) {
    let bits: u64 = (from..to).map(|i| 1 << i).sum();
    a.push(t, None, Kind::Present { input: Some(format!("{bits:015x}")) });
}

/// Text on screen, idle after a minute without input, and input again 100 s after the last: uploaded in `pieces`.
async fn upload_pieces(pieces: bool, start: f64) -> (i64, i64, i64) {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let uid = user_id(&app, "ada").await;
    let laptop = b.pair("laptop").await;
    let mut a = Chain::default();
    editor(&mut a, start);
    text(&mut a, start + 10.0);
    present(&mut a, start + 60.0, 0, 20);
    a.push(start + 80.0, None, Kind::Idle {});
    let mut batches = vec![a.take()];
    a.push(start + 120.5, None, Kind::Back { since: start + 19.5 });
    present(&mut a, start + 180.0, 0, 1);
    batches.push(a.take());
    if !pieces {
        batches = vec![batches.concat()];
    }
    for batch in batches {
        assert_eq!(upload(&app, &laptop, batch).await.status, StatusCode::OK);
    }
    let (live, reading) = (app.count(COUNTED_MILLIS, uid).await, app.count(READING_SECS, uid).await);
    rebuild_user(&app.st.pool, uid).await.unwrap();
    let rebuilt = app.count(COUNTED_MILLIS, uid).await;
    app.finish().await;
    (live, rebuilt, reading)
}

#[tokio::test]
async fn text_and_the_return_in_separate_uploads_count_as_a_rebuild_does() {
    let (live, rebuilt, reading) = upload_pieces(true, D).await;
    let (whole, ..) = upload_pieces(false, D).await;
    assert_eq!((live, live), (rebuilt, whole));
    // 20 s of input, the quiet stretch to the return, and the input then with the seconds after it.
    assert_eq!(reading, 120 - 50);
}

/// The same text a day earlier, uploaded long before: the recompute must read it back to see it was shown.
async fn shown_again_after(ago: f64) -> i64 {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let uid = user_id(&app, "ada").await;
    let laptop = b.pair("laptop").await;
    let mut a = Chain::default();
    editor(&mut a, D - ago);
    text(&mut a, D - ago + 10.0);
    a.push(D - ago + 20.0, None, Kind::Focus { class: Class::Other, app: None });
    assert_eq!(upload(&app, &laptop, a.take()).await.status, StatusCode::OK);
    editor(&mut a, D);
    text(&mut a, D + 10.0);
    present(&mut a, D + 60.0, 0, 20);
    assert_eq!(upload(&app, &laptop, a.take()).await.status, StatusCode::OK);
    present(&mut a, D + 180.0, 0, 1);
    assert_eq!(upload(&app, &laptop, a.take()).await.status, StatusCode::OK);
    let reading = app.count(READING_SECS, uid).await;
    rebuild_user(&app.st.pool, uid).await.unwrap();
    assert_eq!(app.count(READING_SECS, uid).await, reading);
    app.finish().await;
    reading
}

#[tokio::test]
async fn a_part_shown_23_hours_earlier_is_not_paid_again_after_a_partial_upload() {
    assert_eq!(shown_again_after(23.0 * HOUR).await, 0);
    assert_eq!(shown_again_after(25.0 * HOUR).await, 70);
}

#[tokio::test]
async fn malformed_text_events_are_refused_and_unknown_kinds_pass() {
    let app = TestApp::new().await;
    let mut b = app.browser();
    b.sign_in("Ada Lovelace", "ada@example.com").await;
    let laptop = b.pair("laptop").await;
    let block = |key: &str, words: u32| TextBlock { key: key.into(), words };
    let good = "0123456789abcdef";
    for kind in [
        Kind::ScreenText { place: Place::Docs, blocks: vec![block("not a key", 3)] },
        Kind::ScreenText { place: Place::Docs, blocks: vec![block(good, 401)] },
        Kind::ScreenText { place: Place::Docs, blocks: vec![block(good, 1); 65] },
        Kind::Back { since: D + 5.0 },
        Kind::Back { since: -1.0 },
    ] {
        let mut a = Chain::default();
        a.push(D, None, kind.clone());
        assert_eq!(upload(&app, &laptop, a.take()).await.status, StatusCode::BAD_REQUEST, "{kind:?}");
    }
    let mut a = Chain::default();
    a.push(D, None, Kind::ScreenText { place: Place::Unknown, blocks: vec![block(good, 400)] });
    a.push(D + 1.0, None, Kind::ScreenText { place: Place::Editor, blocks: Vec::new() });
    a.push(D + 2.0, None, Kind::Back { since: D });
    a.push(D + 3.0, None, Kind::Unknown);
    let answer = upload(&app, &laptop, a.take()).await;
    assert_eq!(answer.status, StatusCode::OK);
    app.finish().await;
}
