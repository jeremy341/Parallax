use std::{path::PathBuf, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};
use parallax_core::account::{self, Account};
use parallax_core::summary::HIDDEN_FILE;

use crate::status::{self, Shared};

/// Between looks at the account file, and between questions while the setting is on or the server didn't say.
const CHECK: Duration = Duration::from_secs(12);
/// Between questions after the server said no: how long turning it on can take to get here.
const OFF: Duration = Duration::from_secs(300);

/// No cached or offline opt-in: the lease is only refreshed by the linked server.
#[derive(Default)]
pub struct ReadingPref(Mutex<Option<Instant>>);

impl ReadingPref {
    pub fn enabled(&self) -> bool {
        self.0.lock().is_ok_and(|deadline| deadline.is_some_and(|d| Instant::now() < d))
    }

    pub fn spawn(dir: PathBuf, pref: Arc<Self>, status: Shared) {
        thread::spawn(move || {
            let mut refused = Refused::default();
            loop {
                // As for uploads: no client until an account is linked.
                let account = account::load(&dir);
                let client = match &account {
                    Some(a) => match crate::http::direct(&a.server) {
                        Ok(c) => Some(c),
                        Err(_) => return,
                    },
                    None => None,
                };
                let asking = account.as_ref().zip(client.as_ref());
                let said = asking.filter(|(a, _)| !refused.holds(a, Instant::now())).and_then(|(a, client)| {
                    let url = format!("{}/api/v1/device/tracking-preferences", a.server.trim_end_matches('/'));
                    let reply = client.get(url).timeout(Duration::from_secs(4)).bearer_auth(&a.token).send().ok()?;
                    let skew = reply.headers().get("date").and_then(|d| clock_skew(d.to_str().ok()?, chrono::Utc::now()));
                    status::set(&status, |s| s.clock_skew_secs = skew);
                    let said = answer(reply.status().as_u16(), || {
                        let body: serde_json::Value = reply.json().ok()?;
                        keep_hidden(&dir, &body);
                        Some(body)
                    });
                    refused.note(a, said, Instant::now());
                    said
                });
                let enabled = said == Some(true) && account::load(&dir) == account;
                if let Ok(mut state) = pref.0.lock() {
                    *state = enabled.then(|| Instant::now() + Duration::from_secs(20));
                }
                thread::sleep(CHECK);
            }
        });
    }
}

/// The clock of this computer minus the server's, by the reply's Date header.
fn clock_skew(date: &str, here: chrono::DateTime<chrono::Utc>) -> Option<f64> {
    let there = chrono::DateTime::parse_from_rfc2822(date).ok()?;
    Some((here.timestamp() - there.timestamp()) as f64)
}

/// The projects hidden on the account, where the server names them: they are left out of the tray, the popup and the
/// status line.
fn keep_hidden(dir: &std::path::Path, body: &serde_json::Value) {
    let Some(hidden) = body.get("hidden_projects").and_then(|h| h.as_array()) else { return };
    let names: Vec<&str> = hidden.iter().filter_map(|n| n.as_str()).collect();
    let bytes = serde_json::to_vec(&names).unwrap_or_default();
    let path = dir.join(HIDDEN_FILE);
    if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
        let _ = account::atomic_write_private(&path, &bytes);
    }
}

/// What the server's reply says about the setting, or nothing when it didn't say. A server that rejects the token or has
/// no such setting (401, 403, 404) is a no.
fn answer(status: u16, body: impl FnOnce() -> Option<serde_json::Value>) -> Option<bool> {
    match status {
        200..=299 => body()?.get("markdown_reading")?.as_bool(),
        401 | 403 | 404 => Some(false),
        _ => None,
    }
}

/// The account the server last said no for, and when. Another account is asked about at once.
#[derive(Default)]
struct Refused(Option<(Account, Instant)>);

impl Refused {
    fn holds(&self, account: &Account, now: Instant) -> bool {
        self.0.as_ref().is_some_and(|(a, at)| a == account && now.saturating_duration_since(*at) < OFF)
    }

    fn note(&mut self, account: &Account, said: Option<bool>, now: Instant) {
        self.0 = (said == Some(false)).then(|| (account.clone(), now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn account(token: &str) -> Account {
        Account { server: "https://example.invalid".into(), token: token.into(), username: "ada".into() }
    }

    #[test]
    fn only_a_no_from_the_server_slows_the_questions() {
        let (ada, now) = (account("one"), Instant::now());
        let mut refused = Refused::default();
        assert!(!refused.holds(&ada, now), "a new account is asked about at once");
        refused.note(&ada, Some(false), now);
        assert!(refused.holds(&ada, now + CHECK));
        assert!(refused.holds(&ada, now + OFF - Duration::from_secs(1)));
        assert!(!refused.holds(&ada, now + OFF));
        assert!(!refused.holds(&account("two"), now + CHECK), "signing in again asks at once");
        for said in [Some(true), None] {
            refused.note(&ada, said, now);
            assert!(!refused.holds(&ada, now + CHECK), "{said:?}");
        }
    }

    #[test]
    fn replies() {
        assert_eq!(answer(200, || Some(json!({ "markdown_reading": true }))), Some(true));
        assert_eq!(answer(200, || Some(json!({ "markdown_reading": false }))), Some(false));
        for status in [401, 403, 404] {
            assert_eq!(answer(status, || None), Some(false), "{status}");
        }
        assert_eq!(answer(429, || None), None);
        assert_eq!(answer(503, || None), None);
        assert_eq!(answer(200, || None), None);
        assert_eq!(answer(200, || Some(json!({}))), None);
    }
}
