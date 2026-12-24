//! The HTTP clients parallaxd's threads share, each built for its first use: a client loads the system's certificates
//! and starts a thread of its own.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use reqwest::blocking::{Client, ClientBuilder};
use reqwest::redirect::Policy;

pub const USER_AGENT: &str = concat!("parallaxd/", env!("CARGO_PKG_VERSION"));

/// Follows redirects: uploads and token stats.
pub fn following() -> reqwest::Result<Client> {
    static CLIENT: Mutex<Option<Client>> = Mutex::new(None);
    shared(&CLIENT, || Client::builder().timeout(Duration::from_secs(30)).user_agent(USER_AGENT))
}

/// Never follows a redirect: preferences, and editor heartbeats passed on with their key. Each request sets its own
/// time limit.
pub fn direct() -> reqwest::Result<Client> {
    static CLIENT: Mutex<Option<Client>> = Mutex::new(None);
    shared(&CLIENT, || Client::builder().connect_timeout(Duration::from_secs(10)).redirect(Policy::none()))
}

fn shared(slot: &Mutex<Option<Client>>, builder: fn() -> ClientBuilder) -> reqwest::Result<Client> {
    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(client) = &*slot {
        return Ok(client.clone());
    }
    let client = builder().build()?;
    *slot = Some(client.clone());
    Ok(client)
}
