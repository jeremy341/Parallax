use std::{path::PathBuf, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};
use parallax_core::account;
use reqwest::{blocking::Client, redirect::Policy};

/// No cached or offline opt-in: the lease is only refreshed by the linked server.
#[derive(Default)]
pub struct ReadingPref(Mutex<Option<Instant>>);

impl ReadingPref {
    pub fn enabled(&self) -> bool {
        self.0.lock().is_ok_and(|deadline| deadline.is_some_and(|d| Instant::now() < d))
    }

    pub fn spawn(dir: PathBuf, pref: Arc<Self>) {
        thread::spawn(move || {
            // As for uploads: no client until an account is linked.
            let mut client = None;
            loop {
                let account = account::load(&dir);
                if account.is_some() && client.is_none() {
                    let Ok(built) = Client::builder().timeout(Duration::from_secs(4)).redirect(Policy::none()).build() else { return };
                    client = Some(built);
                }
                let enabled = account.as_ref().zip(client.as_ref()).is_some_and(|(a, client)| {
                    let url = format!("{}/api/v1/device/tracking-preferences", a.server.trim_end_matches('/'));
                    client.get(url).bearer_auth(&a.token).send().ok()
                        .filter(|r| r.status().is_success())
                        .and_then(|r| r.json::<serde_json::Value>().ok())
                        .is_some_and(|v| v.get("markdown_reading").and_then(serde_json::Value::as_bool) == Some(true))
                        && account::load(&dir).as_ref() == Some(a)
                });
                if let Ok(mut state) = pref.0.lock() {
                    *state = enabled.then(|| Instant::now() + Duration::from_secs(20));
                }
                thread::sleep(Duration::from_secs(12));
            }
        });
    }
}
