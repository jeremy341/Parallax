//! parallax_1 on the server: all of a person's computers are counted together. All data here is made up.

mod common;

use std::collections::BTreeMap;

use axum::http::{Method, StatusCode};
use common::review::{self, ago, H};
use common::{day_seconds, upload, user_id, Browser, TestApp};
use parallax_core::credit::{Rule, TRACKING_OFF_UNTIL};
use parallax_core::event::{App, Class, Event, Kind, GENESIS, VERSION};
use parallax_server::signals;
use parallax_server::credit::{rebuild_all, rebuild_stale, rebuild_user};
use parallax_server::{db, util::now};
use serde_json::Value;

const T0: f64 = 1_760_000_400.0;
const TYPED: f64 = 60.0 * 150.0 / 35.0;

fn ev(t: f64, project: Option<&str>, kind: Kind) -> Event {
    Event::new(T0 + t, project.map(str::to_string), kind)
}

/// Input every second of each minute that ends in (from, to].
fn present(from: u32, to: u32) -> Vec<Event> {
    (from / 60 + 1..=to / 60).map(|m| ev(f64::from(m * 60), None, Kind::Present { input: Some("fffffffffffffff".into()) })).collect()
}

fn window(t: f64, class: Class, project: Option<&str>) -> Event {
    ev(t, project, Kind::Focus { class, app: None })
}

fn t3_window(t: f64) -> Event {
    ev(t, None, Kind::Focus { class: Class::AgentApp, app: Some(App::T3Code) })
}

fn prompt(t: f64, session: &str, via: Option<App>) -> Event {
    ev(t, Some("ada/site"), Kind::Prompt { words: 150, pasted: false, model: None, session: session.into(), shape: None, version: None, via })
}

fn start(t: f64, session: &str) -> Event {
    ev(t, Some("ada/site"), Kind::AgentStart { session: session.into() })
}

fn reply(t: f64, session: &str) -> Event {
    ev(t, Some("ada/site"), Kind::ReplyDone { session: session.into(), reply_words: 400, tools: 20, files_changed: 3, model: None })
}

/// Ten minutes of editing by hand.
fn editing() -> Vec<Event> {
    [vec![window(0.0, Class::Editor, Some("ada/site"))], present(0, 600)].concat()
}

/// A project nobody can tell: a computer that adds nothing.
fn elsewhere() -> Vec<Event> {
    [vec![window(1.0, Class::Other, None)], present(0, 600)].concat()
}

fn sorted(mut log: Vec<Event>) -> Vec<Event> {
    log.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    log
}

fn sealed(events: &[Event], prev: &mut String) -> Vec<Value> {
    events
        .iter()
        .map(|e| {
            let mut e = e.clone();
            e.v = VERSION;
            e.seal(prev);
            *prev = e.hash.clone();
            serde_json::to_value(&e).unwrap()
        })
        .collect()
}

/// A person with a computer for each log, paired in order.
async fn person<'a>(app: &'a TestApp, name: &str, computers: usize) -> (Browser<'a>, i64, Vec<String>) {
    let mut browser = app.browser();
    let username = name.to_lowercase();
    browser.sign_in(name, &format!("{username}@example.test")).await;
    app.exec(&format!("UPDATE users SET timezone = 'UTC' WHERE username = '{username}'")).await;
    let mut tokens = Vec::new();
    for n in 0..computers {
        tokens.push(browser.pair(&format!("{username}-{n}")).await);
    }
    let id = user_id(app, &username).await;
    (browser, id, tokens)
}

/// Sends a batch, again when the server is busy with two of this person's uploads, as a computer does.
async fn send(app: &TestApp, token: &str, rows: Vec<Value>) {
    let mut res = upload(app, token, rows.clone()).await;
    // Every try counts against the address's upload allowance, which refills two a second.
    while res.status == StatusCode::SERVICE_UNAVAILABLE || res.status == StatusCode::TOO_MANY_REQUESTS {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        res = upload(app, token, rows.clone()).await;
    }
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

type Spans = Vec<(usize, i64, i64, String, String, String)>;

/// Stored spans by the computer's position, joined where uploads cut them, in milliseconds after T0.
async fn spans(app: &TestApp, user: i64) -> Spans {
    let c = app.st.pool.get().await.unwrap();
    let rows = c
        .query(
            "SELECT (SELECT count(*) FROM devices o WHERE o.user_id = s.user_id AND o.id < s.device_id), start_ts, end_ts, project, class, rule
             FROM spans s WHERE user_id = $1 ORDER BY 1, 2",
            &[&user],
        )
        .await
        .unwrap();
    let mut out: Spans = Vec::new();
    for r in rows {
        let ms = |i: usize| ((r.get::<_, f64>(i) - T0) * 1000.0).round() as i64;
        let next = (r.get::<_, i64>(0) as usize, ms(1), ms(2), r.get::<_, String>(3), r.get::<_, String>(4), r.get::<_, String>(5));
        match out.last_mut() {
            Some(l) if (l.0, l.2, &l.3, &l.4, &l.5) == (next.0, next.1, &next.3, &next.4, &next.5) => l.2 = next.2,
            _ => out.push(next),
        }
    }
    out
}

/// Counted seconds in `user_days`, by day, project and class, to the millisecond.
async fn days(app: &TestApp, user: i64) -> Vec<(String, String, String, i64)> {
    day_seconds(app, user).await.into_iter().map(|(d, p, c, s)| (d, p, c, (s * 1000.0).round() as i64)).collect()
}

fn counted(days: &[(String, String, String, i64)]) -> f64 {
    days.iter().filter(|d| d.2 != "agent").map(|d| d.3 as f64 / 1000.0).sum()
}

/// What the rule says over the whole logs, which the server must store whatever order they arrive in.
fn rule_total(logs: &[Vec<Event>]) -> f64 {
    let logs: Vec<Vec<Event>> = logs.iter().cloned().map(sorted).collect();
    let slices: Vec<&[Event]> = logs.iter().map(Vec::as_slice).collect();
    Rule::Parallax1.apply_joined(&slices).iter().map(|(_, c)| c.end - c.start).sum()
}

/// Uploads the logs first computer first, last computer first, and in three turns each, and holds all three to one answer.
async fn any_order(name: &str, logs: &[Vec<Event>], want: f64) {
    let app = TestApp::new().await;
    let logs: Vec<Vec<Event>> = logs.iter().cloned().map(sorted).collect();
    let n = logs.len();
    let whole: Vec<(usize, usize, usize)> = (0..n).map(|d| (d, 0, logs[d].len())).collect();
    let mut backwards = whole.clone();
    backwards.reverse();
    let thirds: Vec<(usize, usize, usize)> = (0..3)
        .flat_map(|k| (0..n).rev().map(move |d| (d, k)))
        .map(|(d, k)| (d, logs[d].len() * k / 3, logs[d].len() * (k + 1) / 3))
        .filter(|&(_, a, b)| b > a)
        .collect();
    let mut first: Option<(Spans, Vec<(String, String, String, i64)>)> = None;
    for (i, order) in [whole, backwards, thirds].into_iter().enumerate() {
        let (_browser, user, tokens) = person(&app, &format!("Ada{i}"), n).await;
        let mut prev = vec![GENESIS.to_string(); n];
        for (d, a, b) in order {
            send(&app, &tokens[d], sealed(&logs[d][a..b], &mut prev[d])).await;
        }
        let got = (spans(&app, user).await, days(&app, user).await);
        assert!((counted(&got.1) - want).abs() < 0.75, "{name}, order {i}: {} s, want {want} s: {:?}", counted(&got.1), got.0);
        assert!((counted(&got.1) - rule_total(&logs)).abs() < 0.01, "{name}, order {i}: days differ from the rule");
        assert!(got.0.iter().all(|s| s.5 == "parallax_1"), "{name}: {:?}", got.0);
        rebuild_user(&app.st.pool, user).await.unwrap();
        assert_eq!((spans(&app, user).await, days(&app, user).await), got, "{name}, order {i}: a full rebuild");
        match &first {
            Some(f) => assert_eq!(&got, f, "{name}, order {i}"),
            None => first = Some(got),
        }
    }
    app.finish().await;
}

#[tokio::test]
async fn t3_code_on_a_laptop_and_an_agent_on_a_server_in_either_order() {
    let laptop = [vec![t3_window(0.0)], present(0, 1800)].concat();
    let server = vec![prompt(300.0, "a", Some(App::T3Code)), start(301.0, "a"), reply(1500.0, "a")];
    // The spec's scenario D: ten minutes, where the server's log alone holds only the prompt's words and the laptop's nothing.
    assert_eq!((rule_total(&[laptop.clone()]), rule_total(&[server.clone()]).round()), (0.0, TYPED.round()));
    any_order("D", &[laptop, server], 600.0).await;
}

#[tokio::test]
async fn two_phone_prompts_in_either_order() {
    let server = vec![
        prompt(300.0, "a", Some(App::T3Code)),
        start(301.0, "a"),
        reply(360.0, "a"),
        prompt(960.0, "a", Some(App::T3Code)),
        start(961.0, "a"),
    ];
    // Scenario F2, beside a computer that has nothing to add.
    any_order("F2", &[server, elsewhere()], 619.0).await;
}

#[tokio::test]
async fn typing_beside_an_agent_on_another_machine_in_either_order() {
    let server = vec![prompt(-600.0, "a", None), start(-599.0, "a"), reply(900.0, "a")];
    // Scenario I: ten minutes in the editor count in full while the agent works on the server.
    any_order("I", &[editing(), server], 600.0).await;
}

#[tokio::test]
async fn a_timed_pause_on_one_computer_stops_both_and_tracking_off_only_its_own() {
    let pause = ev(300.0, None, Kind::Pause { until: T0 + 900.0 });
    any_order("timed pause", &[editing(), [elsewhere(), vec![pause]].concat()], 300.0).await;

    let off = ev(300.0, None, Kind::Pause { until: TRACKING_OFF_UNTIL });
    any_order("tracking off", &[[editing(), vec![off]].concat(), editing()], 600.0).await;
}

/// Sends each batch in turn, then holds what the uploads stored to `want`, to the rule and to a full rebuild.
async fn in_batches(app: &TestApp, name: &str, batches: &[(usize, Vec<Event>)], want: &[f64]) {
    let n = batches.iter().map(|b| b.0 + 1).max().unwrap_or(1);
    let (_browser, user, tokens) = person(app, name, n).await;
    let mut prev = vec![GENESIS.to_string(); n];
    let mut logs: Vec<Vec<Event>> = vec![Vec::new(); n];
    for ((d, batch), want) in batches.iter().zip(want) {
        send(app, &tokens[*d], sealed(batch, &mut prev[*d])).await;
        logs[*d].extend(batch.iter().cloned());
        let got = (spans(app, user).await, days(app, user).await);
        assert!((counted(&got.1) - want).abs() < 0.75, "{name}: {} s, want {want} s: {:?}", counted(&got.1), got.0);
        assert!((counted(&got.1) - rule_total(&logs)).abs() < 0.01, "{name}: {} s, the rule says {}", counted(&got.1), rule_total(&logs));
        rebuild_user(&app.st.pool, user).await.unwrap();
        assert_eq!((spans(app, user).await, days(app, user).await), got, "{name}: a full rebuild");
    }
}

#[tokio::test]
async fn a_resume_uploaded_by_another_computer_brings_the_paused_time_back() {
    let app = TestApp::new().await;
    let pause = ev(300.0, None, Kind::Pause { until: T0 + 900.0 });
    let laptop = sorted([editing(), vec![pause]].concat());
    let desktop = sorted([vec![window(600.0, Class::Editor, Some("ada/api"))], present(600, 900)].concat());
    let resume = vec![ev(400.0, None, Kind::Resume {})];
    // 300 s before the pause; then 200 more of the laptop's and all 300 of the desktop's.
    in_batches(&app, "Ada", &[(0, laptop), (1, desktop), (2, resume)], &[300.0, 300.0, 800.0]).await;
    app.finish().await;
}

/// An upload long after reads only the marks its context holds: the resume that lifted the pause is not the desktop's last.
#[tokio::test]
async fn an_old_resume_still_counts_after_its_computer_paused_again() {
    let app = TestApp::new().await;
    let pause = vec![ev(0.0, None, Kind::Pause { until: T0 + 86_400.0 })];
    let desktop = vec![ev(600.0, None, Kind::Resume {}), ev(1200.0, None, Kind::Pause { until: T0 + 1260.0 })];
    let later = 12.0 * H;
    let work = sorted([vec![window(later, Class::Editor, Some("ada/site"))], present(43_200, 43_800)].concat());
    in_batches(&app, "Ada", &[(0, pause), (1, desktop), (0, work)], &[0.0, 0.0, 600.0]).await;
    app.finish().await;
}

/// The resume tracking writes when switched on is told apart by the off pause before it, however far back that is read.
#[tokio::test]
async fn tracking_switched_on_elsewhere_never_lifts_a_pause() {
    let app = TestApp::new().await;
    let pause = vec![ev(0.0, None, Kind::Pause { until: T0 + 86_400.0 })];
    let desktop = vec![ev(60.0, None, Kind::Pause { until: TRACKING_OFF_UNTIL }), ev(600.0, None, Kind::Resume {})];
    let later = 12.0 * H;
    let work = sorted([vec![window(later, Class::Editor, Some("ada/site"))], present(43_200, 43_800)].concat());
    in_batches(&app, "Ada", &[(0, pause), (1, desktop), (0, work)], &[0.0, 0.0, 0.0]).await;
    app.finish().await;
}

/// Which computers an upload reads goes by the newest time each ever sent, not by what it sent last.
#[tokio::test]
async fn a_computer_whose_clock_was_set_back_still_bears_on_the_others() {
    let app = TestApp::new().await;
    let (_ada, user, tokens) = person(&app, "Ada", 2).await;
    let mut prev = vec![GENESIS.to_string(); 2];
    send(&app, &tokens[1], sealed(&[ev(300.0, None, Kind::Pause { until: T0 + 900.0 })], &mut prev[1])).await;
    send(&app, &tokens[1], sealed(&[ev(-3.0 * 86_400.0, None, Kind::Present { input: None })], &mut prev[1])).await;
    send(&app, &tokens[0], sealed(&editing(), &mut prev[0])).await;
    let got = days(&app, user).await;
    assert!((counted(&got) - 300.0).abs() < 0.01, "{got:?}");
    app.finish().await;
}

#[tokio::test]
async fn uploads_at_the_same_time_and_a_sign_in_between_them_end_right() {
    let app = TestApp::new().await;
    let (mut ada, user, tokens) = person(&app, "Ada", 3).await;
    let logs: Vec<Vec<Event>> = vec![
        sorted([vec![t3_window(0.0)], present(0, 1800)].concat()),
        vec![prompt(300.0, "a", Some(App::T3Code)), start(301.0, "a"), reply(1500.0, "a")],
        sorted([vec![window(0.0, Class::Editor, Some("ada/api"))], present(900, 2400)].concat()),
    ];
    // Each computer sends its own log in small batches, all three at once.
    let one = |d: usize| {
        let (app, log, token) = (&app, &logs[d], &tokens[d]);
        async move {
            let mut prev = GENESIS.to_string();
            for batch in log.chunks(3) {
                send(app, token, sealed(batch, &mut prev)).await;
            }
        }
    };
    let signs_in = async {
        for n in 0..4 {
            ada.pair(&format!("ada-extra-{n}")).await;
        }
    };
    tokio::join!(one(0), one(1), one(2), signs_in);

    let got = (spans(&app, user).await, days(&app, user).await);
    assert!((counted(&got.1) - rule_total(&logs)).abs() < 0.01, "{} s, the rule says {}", counted(&got.1), rule_total(&logs));
    rebuild_user(&app.st.pool, user).await.unwrap();
    assert_eq!((spans(&app, user).await, days(&app, user).await), got);
    app.finish().await;
}

#[tokio::test]
async fn a_disconnected_computer_keeps_counting_and_still_bears_on_the_others() {
    let app = TestApp::new().await;
    let (mut ada, user, tokens) = person(&app, "Ada", 3).await;
    let day = 86_400.0;
    let server = vec![prompt(300.0, "a", Some(App::T3Code)), start(301.0, "a"), reply(1500.0, "a")];
    let laptop = sorted([vec![t3_window(0.0)], present(0, 1800)].concat());
    let pauser = vec![ev(day, None, Kind::Pause { until: T0 + day + 3600.0 })];
    let mut prev = vec![GENESIS.to_string(); 3];
    send(&app, &tokens[1], sealed(&server, &mut prev[1])).await;
    send(&app, &tokens[2], sealed(&pauser, &mut prev[2])).await;
    send(&app, &tokens[0], sealed(&laptop, &mut prev[0])).await;
    let before = (spans(&app, user).await, days(&app, user).await);
    assert!((counted(&before.1) - 600.0).abs() < 0.01, "{:?}", before.0);

    // The server signs out and the pausing computer is removed on the website.
    assert_eq!(app.api(Method::POST, "/api/v1/device/logout", None, Some(&tokens[1])).await.status, StatusCode::OK);
    let c = app.st.pool.get().await.unwrap();
    let last: i64 = c.query_one("SELECT max(id) FROM devices WHERE user_id = $1", &[&user]).await.unwrap().get(0);
    drop(c);
    let csrf = ada.csrf().await;
    let res = ada.post("/api/app/devices/unlink", &[("csrf", &csrf), ("device_id", &last.to_string())]).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    rebuild_user(&app.st.pool, user).await.unwrap();
    assert_eq!((spans(&app, user).await, days(&app, user).await), before, "removing a computer changes no total");

    // Editing later, inside the removed computer's pause: still paused.
    let later: Vec<Event> = [vec![window(day + 600.0, Class::Editor, Some("ada/site"))], (1..=10).map(|m| ev(day + 600.0 + 60.0 * f64::from(m), None, Kind::Present { input: Some("fffffffffffffff".into()) })).collect()].concat();
    send(&app, &tokens[0], sealed(&later, &mut prev[0])).await;
    assert_eq!(days(&app, user).await, before.1);
    app.finish().await;
}

/// Puts an account back the way the server before parallax_1 left it: credit_v11 for each computer alone.
async fn as_stored_by_v11(app: &TestApp, user: i64, logs: &[Vec<Event>]) {
    let mut c = app.st.pool.get().await.unwrap();
    let devices = c.query("SELECT id FROM devices WHERE user_id = $1 ORDER BY id", &[&user]).await.unwrap();
    let tx = c.transaction().await.unwrap();
    tx.batch_execute("ALTER TABLE users DROP COLUMN p1_effective_from; DELETE FROM schema_migrations WHERE version = 31").await.unwrap();
    tx.execute("DELETE FROM spans WHERE user_id = $1", &[&user]).await.unwrap();
    for (row, log) in devices.iter().zip(logs) {
        let device: i64 = row.get(0);
        for span in Rule::V11.apply(log) {
            tx.execute(
                "INSERT INTO spans (device_id,user_id,start_ts,end_ts,project,class,rule) VALUES ($1,$2,$3,$4,$5,$6,'credit_v11')",
                &[&device, &user, &span.start, &span.end, &span.project, &span.class.as_str()],
            )
            .await
            .unwrap();
        }
    }
    rebuild_all(&tx, user, chrono_tz::UTC).await.unwrap();
    tx.execute("UPDATE users SET credit_revision = 16 WHERE id = $1", &[&user]).await.unwrap();
    tx.commit().await.unwrap();
}

/// Minutes of input in an editor from `at`, at times of this run.
fn typing_from(at: f64, minutes: u32) -> Vec<Event> {
    let focus = Event::new(at, Some("ada/site".into()), Kind::Focus { class: Class::Editor, app: None });
    let presents = (1..=minutes).map(|m| Event::new(at + 60.0 * f64::from(m), None, Kind::Present { input: Some("fffffffffffffff".into()) }));
    std::iter::once(focus).chain(presents).collect()
}

async fn rows(app: &TestApp, user: i64) -> Vec<(i64, f64, f64, String)> {
    let c = app.st.pool.get().await.unwrap();
    c.query("SELECT device_id, start_ts, end_ts, rule FROM spans WHERE user_id = $1 ORDER BY 1, 2", &[&user])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
        .collect()
}

#[tokio::test]
async fn the_switch_keeps_every_earlier_span_and_day_and_counts_the_rest_together() {
    let app = TestApp::new().await;
    let (_ada, user, tokens) = person(&app, "Ada", 2).await;
    let yesterday = ago(1.0) + 10.0 * H;
    // Two computers at the same time yesterday, and one an hour ago.
    let logs = vec![[typing_from(yesterday, 10), typing_from(now() - 3600.0, 5)].concat(), typing_from(yesterday + 300.0, 10)];
    let mut prev = vec![GENESIS.to_string(); 2];
    for d in 0..2 {
        send(&app, &tokens[d], sealed(&logs[d], &mut prev[d])).await;
    }
    as_stored_by_v11(&app, user, &logs).await;
    let (old_spans, old_days) = (rows(&app, user).await, days(&app, user).await);
    assert!(old_spans.iter().all(|r| r.3 == "credit_v11") && !old_spans.is_empty());

    assert_eq!(db::migrate(&app.st.pool).await.unwrap(), [31]);
    let c = app.st.pool.get().await.unwrap();
    let cut: f64 = c.query_one("SELECT p1_effective_from FROM users WHERE id = $1", &[&user]).await.unwrap().get(0);
    drop(c);
    assert_eq!(rebuild_stale(&app.st.pool).await.unwrap(), 1, "the new revision rebuilds the account");
    rebuild_user(&app.st.pool, user).await.unwrap();
    assert_eq!((rows(&app, user).await, days(&app, user).await), (old_spans.clone(), old_days.clone()));

    // Events from before the switch that arrive late change nothing.
    send(&app, &tokens[1], sealed(&typing_from(yesterday + 3600.0, 10), &mut prev[1])).await;
    assert_eq!((rows(&app, user).await, days(&app, user).await), (old_spans.clone(), old_days.clone()));

    // Two computers at once after it: together, and the day of the switch keeps its V11 part.
    let new = cut.ceil() + 60.0;
    for d in [1, 0] {
        send(&app, &tokens[d], sealed(&typing_from(new, 2), &mut prev[d])).await;
    }
    let after = rows(&app, user).await;
    let (before, since): (Vec<_>, Vec<_>) = after.into_iter().partition(|r| r.1 < cut);
    assert_eq!(before, old_spans);
    assert!(since.iter().all(|r| r.3 == "parallax_1"), "{since:?}");
    assert!((since.iter().map(|r| r.2 - r.1).sum::<f64>() - 120.0).abs() < 1e-3, "once for both: {since:?}");
    let now_days = days(&app, user).await;
    assert!((counted(&now_days) - counted(&old_days) - 120.0).abs() < 0.01);
    let yesterday_date = review::date(yesterday);
    let on = |days: &[(String, String, String, i64)]| days.iter().filter(|d| d.0 == yesterday_date).cloned().collect::<Vec<_>>();
    assert_eq!(on(&now_days), on(&old_days));
    rebuild_user(&app.st.pool, user).await.unwrap();
    assert_eq!(days(&app, user).await, now_days);

    // An account made since has no switch: parallax_1 counts all of it.
    let (_bea, bea, bea_tokens) = person(&app, "Bea", 1).await;
    send(&app, &bea_tokens[0], sealed(&typing_from(yesterday, 10), &mut GENESIS.to_string())).await;
    assert!(rows(&app, bea).await.iter().all(|r| r.3 == "parallax_1"));
    assert!((counted(&days(&app, bea).await) - 600.0).abs() < 0.01);
    app.finish().await;
}

/// A V11 row can run past the switch only if its device's clock was ahead. The first upload after it replaces it, on
/// whichever computer it arrives.
#[tokio::test]
async fn a_v11_span_past_the_switch_is_replaced_by_the_first_upload_from_any_computer() {
    let app = TestApp::new().await;
    let (_ada, user, tokens) = person(&app, "Ada", 2).await;
    let logs = vec![typing_from(now() - 3600.0, 1), typing_from(now() - 120.0, 4)];
    let mut prev = vec![GENESIS.to_string(); 2];
    for d in 0..2 {
        send(&app, &tokens[d], sealed(&logs[d], &mut prev[d])).await;
    }
    as_stored_by_v11(&app, user, &logs).await;
    db::migrate(&app.st.pool).await.unwrap();
    let c = app.st.pool.get().await.unwrap();
    let cut: f64 = c.query_one("SELECT p1_effective_from FROM users WHERE id = $1", &[&user]).await.unwrap().get(0);
    drop(c);
    assert!(rows(&app, user).await.iter().any(|r| r.2 > cut));
    // The other computer types through the same minutes.
    send(&app, &tokens[0], sealed(&typing_from(cut.ceil(), 1), &mut prev[0])).await;
    let after = rows(&app, user).await;
    assert!(after.iter().all(|r| if r.3 == "credit_v11" { r.2 <= cut } else { r.1 >= cut }), "{after:?}");
    let mut new: Vec<(f64, f64)> = after.iter().filter(|r| r.1 >= cut).map(|r| (r.1, r.2)).collect();
    new.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(new.windows(2).all(|w| w[0].1 <= w[1].0 + 1e-6), "no second twice: {new:?}");
    app.finish().await;
}

#[tokio::test]
async fn a_claim_holds_what_the_computers_counted_together() {
    let app = TestApp::new().await;
    let mut ada = review::person(&app, "Ada").await;
    let second = ada.browser.pair("server").await;
    let games = review::program(&app, "games").await;
    let at = ago(3.0) + 10.0 * H;
    // Scenario D: the server's words and the laptop's hands, ten minutes together.
    let shift = |log: Vec<Event>| log.into_iter().map(|mut e| { e.ts += at - T0; e }).collect::<Vec<_>>();
    let laptop = shift([vec![t3_window(0.0)], present(0, 1800)].concat());
    let server = shift(vec![prompt(300.0, "a", Some(App::T3Code)), start(301.0, "a"), reply(1500.0, "a")]);
    send(&app, &ada.token.clone(), sealed(&sorted(laptop), &mut GENESIS.to_string())).await;
    send(&app, &second, sealed(&server, &mut GENESIS.to_string())).await;
    let (from, to) = (review::date(ago(3.0)), review::date(ago(1.0)));
    review::allow(&app, &mut ada, &games, "review").await;
    let body = serde_json::json!({ "user": "ada", "projects": ["ada/site"], "start": from, "end": to, "external_ref": "g-1" });
    let res = review::api(&app, &games, "/api/v1/program/claims", Some(body)).await;
    assert!(res.status.is_success(), "{}", res.body);
    assert_eq!(res.json()["counted_secs"], 600);
    let seen: BTreeMap<String, i64> = days(&app, ada.id).await.into_iter().filter(|d| d.2 != "agent").fold(BTreeMap::new(), |mut m, d| {
        *m.entry(d.0).or_default() += d.3;
        m
    });
    assert_eq!(seen.values().sum::<i64>(), 600_000);
    app.finish().await;
}

#[tokio::test]
async fn two_computers_with_input_at_once_are_still_flagged_when_one_holds_the_seconds() {
    let app = TestApp::new().await;
    let (_ada, user, tokens) = person(&app, "Ada", 2).await;
    let log = sorted([vec![window(0.0, Class::Editor, Some("ada/site"))], present(0, 1800)].concat());
    for token in &tokens {
        send(&app, token, sealed(&log, &mut GENESIS.to_string())).await;
    }
    assert!(spans(&app, user).await.iter().all(|s| s.0 == 0), "a tie goes to the computer added first");
    let found = signals::for_user(&app.st, user, chrono_tz::UTC, (T0 - 3600.0, T0 + 3600.0)).await.unwrap();
    assert!(found.iter().any(|s| s.id == "overlap"), "{:?}", found.iter().map(|s| s.id).collect::<Vec<_>>());
    app.finish().await;
}
