//! Sends the sealed log as parallaxd recorded it. Nothing on the way should add to it or change it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use parallax_core::account::{self, Account};
use parallax_core::attest::Receipt;
use parallax_core::health;
use parallax_core::upload::{self, State};
use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde_json::Value;

use crate::diag::diag;
use crate::status::{self, Shared};
use crate::now;

const FIRST: Duration = Duration::from_secs(5);
const EVERY: Duration = Duration::from_secs(60);
const MAX_BACKOFF: Duration = Duration::from_secs(15 * 60);
const REFUSED_EVERY: Duration = Duration::from_secs(3600);
const BATCH: usize = 5000;
// Between batches, so signing in gets the cursor during a long backlog.
const BETWEEN: Duration = Duration::from_millis(50);
const REJECTED: &str = "the server rejected the token, run parallax login again";

#[derive(Debug)]
enum Fail {
    Retry(String),
    /// The server won't take this batch as it is. Tried again now and then: a clock that ran ahead catches up, a
    /// proxy that answered for the server goes away.
    Refused(String),
    Rejected,
    UpdateRequired { min_version: Option<String>, latest_version: Option<String> },
}

enum Reply {
    /// With the server's receipt, where it gives one.
    Accepted(Option<Receipt>),
    Mismatch(Option<String>),
}

fn post(client: &Client, acct: &Account, body: String) -> Result<Reply, Fail> {
    let res = client
        .post(format!("{}/api/v1/events", acct.server.trim_end_matches('/')))
        .bearer_auth(&acct.token)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|e| Fail::Retry(e.to_string()))?;
    let status = res.status();
    match status {
        // An older server sends no receipt; whatever it answers, the batch is in.
        StatusCode::OK => Ok(Reply::Accepted(
            res.json::<Value>().ok().and_then(|mut v| serde_json::from_value(v.get_mut("receipt")?.take()).ok()),
        )),
        StatusCode::CONFLICT => {
            let v: Value = res.json().map_err(|e| Fail::Retry(format!("unreadable 409 body: {e}")))?;
            Ok(Reply::Mismatch(v["last_hash"].as_str().map(str::to_string)))
        }
        StatusCode::UNAUTHORIZED => Err(Fail::Rejected),
        StatusCode::UPGRADE_REQUIRED => {
            let body: Value =
                res.json().map_err(|e| Fail::Retry(format!("unreadable 426 response: {e}")))?;
            if body["error"].as_str() == Some("update_required") {
                Err(Fail::UpdateRequired {
                    min_version: body["min_version"].as_str().map(str::to_string),
                    latest_version: body["latest_version"].as_str().map(str::to_string),
                })
            } else {
                Err(Fail::Refused("server answered 426".into()))
            }
        }
        s if s.is_server_error()
            || s == StatusCode::TOO_MANY_REQUESTS
            || s == StatusCode::REQUEST_TIMEOUT =>
        {
            Err(Fail::Retry(format!("server answered {s}")))
        }
        s => Err(Fail::Refused(format!("server answered {s}"))),
    }
}

fn sync(dir: &Path, acct: &Account, client: &Client, max: usize) -> Result<usize, Fail> {
    let mut sent = 0;
    let mut stuck = false;
    let save = |s: &State| s.save(dir).map_err(|e| Fail::Retry(format!("saving upload.json: {e}")));
    loop {
        upload::flush(dir);
        let lock = upload::lock(dir).map_err(|e| Fail::Retry(format!("locking upload.json: {e}")))?;
        // Signed in again since this round began: what is left is for the next one, with the new account.
        if account::load(dir).is_some_and(|now| now != *acct) {
            return Ok(sent);
        }
        let state = State::load(dir);
        let Some(batch) = upload::next_batch(dir, &state, max) else {
            return Ok(sent);
        };
        match post(client, acct, batch.body())? {
            Reply::Accepted(receipt) => {
                if let Some(receipt) = &receipt {
                    upload::offer_receipt(dir, receipt);
                }
                sent += batch.lines.len();
                stuck = false;
                save(&batch.end)?;
            }
            Reply::Mismatch(server_last) => {
                let resume = match &server_last {
                    None => Some(State::default()),
                    Some(h) => upload::locate_next(dir, h).or_else(|| upload::locate(dir, h)),
                };
                match resume {
                    Some(at) if !stuck => {
                        stuck = true;
                        save(&at)?;
                    }
                    // The log doesn't continue from what the server has (a tail lost in a power cut after it was
                    // uploaded, files out of order): the recorder chains its next event from the server's last one,
                    // and what can't be linked to it is left behind.
                    _ => {
                        if let Some(h) = &server_last {
                            upload::request_reanchor(dir, h);
                        }
                        return Err(Fail::Retry("the local log does not continue from the server's last event, picking up from it".into()));
                    }
                }
            }
        }
        drop(lock);
        thread::sleep(BETWEEN);
    }
}

fn request_update(status: &Shared, updates: &Sender<()>, min_version: Option<String>, latest_version: Option<String>) {
    status::set(status, |s| {
        s.update_required = true;
        s.update_min_version = min_version;
        s.update_latest_version = latest_version;
        s.upload_error = None;
        s.token_rejected = false;
    });
    if updates.send(()).is_err() {
        diag!("parallaxd: update required, but the automatic updater is unavailable; run parallax update");
    }
}

pub fn spawn(dir: PathBuf, status: Shared, updates: Sender<()>) {
    thread::spawn(move || {
        // Built for the first linked account: a client loads the system's certificates and starts a thread of its own.
        let mut client = None;
        let mut wait = FIRST;
        let mut backoff = EVERY;
        let mut halted: Option<Account> = None;
        loop {
            thread::sleep(wait);
            wait = EVERY;
            let acct = match account::load_checked(&dir) {
                Ok(a) => a,
                Err(e) => {
                    diag!("parallaxd: upload: account unreadable: {e:#}");
                    status::set(&status, |s| {
                        s.upload_error = Some("account file unreadable or corrupt".into());
                    });
                    continue;
                }
            };
            status::set(&status, |s| {
                s.username = acct.as_ref().map(|a| a.username.clone());
                s.server = acct.as_ref().map(|a| a.server.clone());
            });
            let Some(acct) = acct else {
                health::note_upload(&dir, false, now());
                continue;
            };
            if halted.as_ref() == Some(&acct) {
                continue;
            }
            if client.is_none() {
                client = match crate::http::following() {
                    Ok(c) => Some(c),
                    Err(e) => return diag!("parallaxd: upload disabled: {e}"),
                };
            }
            let Some(client) = &client else { continue };
            match sync(&dir, &acct, client, BATCH) {
                Ok(n) => {
                    health::note_upload(&dir, false, now());
                    backoff = EVERY;
                    if n > 0 {
                        diag!("parallaxd: uploaded {n} events");
                    }
                    status::set(&status, |s| {
                        s.last_upload = Some(now());
                        s.upload_error = None;
                        s.token_rejected = false;
                    });
                }
                Err(Fail::Retry(e)) => {
                    health::note_upload(&dir, true, now());
                    diag!("parallaxd: upload failed: {e}, retrying in {}s", backoff.as_secs());
                    status::set(&status, |s| s.upload_error = Some(e));
                    wait = backoff;
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                }
                Err(Fail::Refused(e)) => {
                    health::note_upload(&dir, true, now());
                    diag!("parallaxd: upload refused: {e}, trying again in {}s", REFUSED_EVERY.as_secs());
                    status::set(&status, |s| s.upload_error = Some(e));
                    wait = REFUSED_EVERY;
                }
                Err(Fail::Rejected) => {
                    health::note_upload(&dir, true, now());
                    diag!("parallaxd: upload stopped: the server rejected the token");
                    status::set(&status, |s| {
                        s.upload_error = Some(REJECTED.into());
                        s.token_rejected = true;
                    });
                    halted = Some(acct);
                }
                Err(Fail::UpdateRequired { min_version, latest_version }) => {
                    health::note_upload(&dir, true, now());
                    diag!("parallaxd: server requires an agent update (minimum {}, latest {})", min_version.as_deref().unwrap_or("unknown"), latest_version.as_deref().unwrap_or("unknown"));
                    request_update(&status, &updates, min_version, latest_version);
                    // sync did not advance upload.json, so this batch stays queued for the updated daemon.
                    halted = Some(acct);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    use parallax_core::event::{Event, Kind, GENESIS};

    use super::*;

    #[derive(Default)]
    struct Srv {
        last: Option<String>,
        got: Vec<String>,
        posts: usize,
        force: Option<Option<String>>,
        update_required: bool,
        receipt: Option<Value>,
    }

    fn read_request(s: &mut TcpStream) -> Option<(String, Vec<u8>)> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let head_end = loop {
            let n = s.read(&mut chunk).ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
        let (mut len, mut auth) = (0, String::new());
        for line in head.lines() {
            if let Some((k, v)) = line.split_once(':') {
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => len = v.trim().parse().unwrap_or(0),
                    "authorization" => auth = v.trim().to_string(),
                    _ => {}
                }
            }
        }
        while buf.len() < head_end + len {
            let n = s.read(&mut chunk).ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        Some((auth, buf[head_end..head_end + len].to_vec()))
    }

    fn reply(s: &mut TcpStream, code: u16, body: &Value) {
        let body = body.to_string();
        let _ = write!(
            s,
            "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }

    fn stub(srv: Arc<Mutex<Srv>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let Some((auth, body)) = read_request(&mut s) else { continue };
                let mut srv = srv.lock().unwrap();
                if auth != "Bearer tok" {
                    reply(&mut s, 401, &serde_json::json!({ "error": "unauthorized" }));
                    continue;
                }
                srv.posts += 1;
                let v: Value = serde_json::from_slice(&body).unwrap();
                let events = v["events"].as_array().unwrap();
                assert!(events.len() <= 5000);
                if srv.update_required {
                    reply(&mut s, 426, &serde_json::json!({
                        "error": "update_required",
                        "min_version": "0.1.18",
                        "latest_version": "0.1.20",
                        "update_command": "parallax update"
                    }));
                    continue;
                }
                let mismatch = match srv.force.take() {
                    Some(f) => Some(f),
                    None if srv.last.is_some() && events[0]["prev"].as_str() != srv.last.as_deref() => {
                        Some(srv.last.clone())
                    }
                    None => None,
                };
                if let Some(last) = mismatch {
                    reply(&mut s, 409, &serde_json::json!({ "error": "chain_mismatch", "last_hash": last }));
                    continue;
                }
                srv.got.extend(events.iter().map(|e| e["hash"].as_str().unwrap().to_string()));
                srv.last = srv.got.last().cloned();
                let last = srv.last.clone();
                let mut body = serde_json::json!({ "accepted": events.len(), "last_hash": last });
                if let Some(receipt) = &srv.receipt {
                    body["receipt"] = receipt.clone();
                }
                reply(&mut s, 200, &body);
            }
        });
        url
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-agent-upload-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn chain(n: usize) -> Vec<Event> {
        let mut prev = GENESIS.to_string();
        (0..n)
            .map(|i| {
                let mut e = Event::new(1000.0 + i as f64, None, Kind::Present { input: None });
                e.seal(&prev);
                prev = e.hash.clone();
                e
            })
            .collect()
    }

    fn write_log(dir: &Path, day: &str, events: &[Event]) {
        let text: String = events.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
        fs::write(dir.join(format!("events-{day}.jsonl")), text).unwrap();
    }

    fn account(url: &str) -> Account {
        Account { server: url.to_string(), token: "tok".into(), username: "u".into() }
    }

    fn hashes(ev: &[Event]) -> Vec<String> {
        ev.iter().map(|e| e.hash.clone()).collect()
    }

    #[test]
    fn uploads_in_batches_then_only_new_events() {
        let dir = tmp("batches");
        let ev = chain(9);
        write_log(&dir, "2026-11-18", &ev[..4]);
        write_log(&dir, "2026-11-19", &ev[4..7]);
        let srv = Arc::new(Mutex::new(Srv::default()));
        let acct = account(&stub(srv.clone()));
        let client = Client::new();

        assert_eq!(sync(&dir, &acct, &client, 3).unwrap(), 7);
        assert_eq!(srv.lock().unwrap().got, hashes(&ev[..7]));
        assert_eq!(srv.lock().unwrap().posts, 3);
        let st = State::load(&dir);
        assert_eq!(st.last_hash.as_deref(), Some(ev[6].hash.as_str()));
        assert_eq!(upload::pending(&dir, &st), 0);

        assert_eq!(sync(&dir, &acct, &client, 3).unwrap(), 0);
        assert_eq!(srv.lock().unwrap().posts, 3);

        write_log(&dir, "2026-11-19", &ev[4..]);
        write_log(&dir, "2026-11-20", &[]);
        assert_eq!(sync(&dir, &acct, &client, 3).unwrap(), 2);
        assert_eq!(srv.lock().unwrap().got, hashes(&ev));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn signing_in_during_an_upload_keeps_the_new_accounts_starting_cursor() {
        let dir = tmp("switch");
        write_log(&dir, "2026-11-19", &chain(9));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        account::save(&dir, &account(&url)).unwrap();
        let posts = Arc::new(Mutex::new(0));
        let sign_in = Arc::new(Mutex::new(None));
        {
            let (dir, url, posts, sign_in) = (dir.clone(), url.clone(), posts.clone(), sign_in.clone());
            thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut s) = stream else { continue };
                    let (dir, url, posts, sign_in) = (dir.clone(), url.clone(), posts.clone(), sign_in.clone());
                    thread::spawn(move || {
                        let Some((_, body)) = read_request(&mut s) else { return };
                        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                        if v["events"].is_array() {
                            let first = {
                                let mut posts = posts.lock().unwrap();
                                *posts += 1;
                                *posts == 1
                            };
                            if !first {
                                // Signing in gave the old token up.
                                reply(&mut s, 401, &serde_json::json!({}));
                                return;
                            }
                            // Another account signs in while this batch is on its way.
                            sign_in.lock().unwrap().get_or_insert_with(|| {
                                thread::spawn(move || {
                                    let client = Client::builder().no_proxy().build().unwrap();
                                    let connect = parallax_core::pairing::Connect::with(client, &url).unwrap();
                                    connect.finish("code", &dir).unwrap();
                                })
                            });
                            thread::sleep(Duration::from_millis(500));
                            reply(&mut s, 200, &serde_json::json!({}));
                        } else {
                            reply(&mut s, 200, &serde_json::json!({ "token": "tok2", "username": "bea" }));
                        }
                    });
                }
            });
        }

        let synced = sync(&dir, &account(&url), &Client::builder().no_proxy().build().unwrap(), 3);
        sign_in.lock().unwrap().take().expect("a batch was posted").join().unwrap();

        assert_eq!(account::load(&dir).unwrap().token, "tok2");
        assert_eq!(State::load(&dir), upload::end(&dir), "the new account starts after what the old one had");
        assert_eq!(*posts.lock().unwrap(), 1, "nothing more goes to the account that was signed out");
        assert_eq!(synced.unwrap(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn chain_mismatch_resumes_after_servers_last_hash() {
        let dir = tmp("resume");
        let ev = chain(7);
        write_log(&dir, "2026-11-18", &ev[..3]);
        write_log(&dir, "2026-11-19", &ev[3..]);
        let srv = Arc::new(Mutex::new(Srv {
            last: Some(ev[3].hash.clone()),
            got: hashes(&ev[..4]),
            ..Srv::default()
        }));
        let acct = account(&stub(srv.clone()));

        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 3);
        assert_eq!(srv.lock().unwrap().got, hashes(&ev));
        assert_eq!(srv.lock().unwrap().posts, 2);
        assert_eq!(State::load(&dir).last_hash.as_deref(), Some(ev[6].hash.as_str()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_receipt_is_sealed_before_the_next_event_and_sends_nothing_on_its_own() {
        let dir = tmp("receipt");
        write_log(&dir, "2026-11-19", &chain(2));
        let key = parallax_core::attest::ServerKey::parse("k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=").unwrap();
        let receipt = key.receipt(1, "ab", 2, 5000, "cd");
        let srv = Arc::new(Mutex::new(Srv { receipt: Some(serde_json::to_value(&receipt).unwrap()), ..Srv::default() }));
        let acct = account(&stub(srv.clone()));

        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 2);
        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 0, "the receipt alone is not uploaded");
        let next = record(&dir, 2000.0);
        let log = parallax_core::event::load_events(&parallax_core::event::log_files(&dir).pop().unwrap()).unwrap();
        let all: Vec<Event> = parallax_core::event::log_files(&dir).iter().flat_map(|f| parallax_core::event::load_events(f).unwrap()).collect();
        assert!(!log.is_empty());
        let sealed = &all[all.len() - 2];
        assert_eq!(sealed.kind, Kind::Receipt(receipt));
        assert_eq!(next.prev, sealed.hash);
        assert!(!upload::receipt_path(&dir).exists());

        // An answer without a receipt, or with one that doesn't parse, is still an accepted batch.
        srv.lock().unwrap().receipt = Some(serde_json::json!({ "what": 1 }));
        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 2);
        assert!(!upload::receipt_path(&dir).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn null_server_hash_restarts_from_first_local_event() {
        let dir = tmp("null");
        let ev = chain(5);
        write_log(&dir, "2026-11-19", &ev);
        State { last_hash: Some(ev[2].hash.clone()), file: Some("events-2026-11-19.jsonl".into()), line: 3 }
            .save(&dir)
            .unwrap();
        let srv = Arc::new(Mutex::new(Srv { force: Some(None), ..Srv::default() }));
        let acct = account(&stub(srv.clone()));

        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 5);
        assert_eq!(srv.lock().unwrap().got, hashes(&ev));
        let _ = fs::remove_dir_all(&dir);
    }

    fn record(dir: &Path, ts: f64) -> Event {
        crate::log::Log::open(&dir.to_path_buf()).unwrap().append(Event::new(ts, None, Kind::Present { input: None })).unwrap()
    }

    #[test]
    fn a_log_that_lost_what_the_server_has_picks_up_from_the_servers_last_event() {
        let dir = tmp("unknown");
        let ev = chain(3);
        write_log(&dir, "2026-11-19", &ev);
        let lost = "f".repeat(64);
        let srv = Arc::new(Mutex::new(Srv { last: Some(lost.clone()), ..Srv::default() }));
        let acct = account(&stub(srv.clone()));

        assert!(matches!(sync(&dir, &acct, &Client::new(), 100), Err(Fail::Retry(_))));
        assert!(srv.lock().unwrap().got.is_empty());
        let next = record(&dir, 2000.0);
        assert_eq!(next.prev, lost);
        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 1);
        assert_eq!(srv.lock().unwrap().got, [next.hash.clone()]);
        let after = record(&dir, 2001.0);
        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 1);
        assert_eq!(srv.lock().unwrap().got, [next.hash, after.hash]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_chain_broken_after_the_servers_last_event_picks_up_from_it() {
        let dir = tmp("stuck");
        let mut broken = chain(3);
        broken[1].seal(&"a".repeat(64));
        write_log(&dir, "2026-11-19", &broken);
        let srv = Arc::new(Mutex::new(Srv { last: Some(broken[0].hash.clone()), ..Srv::default() }));
        let acct = account(&stub(srv.clone()));

        assert!(matches!(sync(&dir, &acct, &Client::new(), 100), Err(Fail::Retry(_))));
        let next = record(&dir, 2000.0);
        assert_eq!(next.prev, broken[0].hash);
        assert_eq!(sync(&dir, &acct, &Client::new(), 100).unwrap(), 1);
        assert_eq!(srv.lock().unwrap().got, [next.hash]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_token_is_rejected_and_dead_server_retries() {
        let dir = tmp("auth");
        write_log(&dir, "2026-11-19", &chain(2));
        let srv = Arc::new(Mutex::new(Srv::default()));
        let mut acct = account(&stub(srv));
        acct.token = "nope".into();
        assert!(matches!(sync(&dir, &acct, &Client::new(), 100), Err(Fail::Rejected)));

        let dead = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", dead.local_addr().unwrap());
        drop(dead);
        assert!(matches!(sync(&dir, &account(&url), &Client::new(), 100), Err(Fail::Retry(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn required_update_keeps_events_queued_and_wakes_the_updater() {
        let dir = tmp("required-update");
        let events = chain(3);
        write_log(&dir, "2026-11-19", &events);
        let srv = Arc::new(Mutex::new(Srv { update_required: true, ..Srv::default() }));
        let acct = account(&stub(srv.clone()));
        let (tx, rx) = std::sync::mpsc::channel();
        let status = status::shared();

        let failure = sync(&dir, &acct, &Client::new(), 100).unwrap_err();
        let Fail::UpdateRequired { min_version, latest_version } = failure else { panic!("unexpected result: {failure:?}") };
        assert_eq!(min_version.as_deref(), Some("0.1.18"));
        assert_eq!(latest_version.as_deref(), Some("0.1.20"));
        request_update(&status, &tx, min_version, latest_version);

        assert!(rx.recv_timeout(Duration::from_secs(1)).is_ok(), "the required update should wake the updater immediately");
        let state = State::load(&dir);
        assert_eq!(state.last_hash, None, "a rejected batch must not advance the local upload checkpoint");
        assert_eq!(upload::pending(&dir, &state), events.len(), "events stay queued until the updated daemon uploads them");
        let status = status.read().unwrap();
        assert!(status.update_required);
        assert_eq!(status.update_min_version.as_deref(), Some("0.1.18"));
        assert_eq!(status.update_latest_version.as_deref(), Some("0.1.20"));
        assert!(!status.token_rejected);
        assert_eq!(status.upload_error, None);
        assert!(srv.lock().unwrap().got.is_empty(), "the server did not accept events");
        let _ = fs::remove_dir_all(&dir);
    }
}
