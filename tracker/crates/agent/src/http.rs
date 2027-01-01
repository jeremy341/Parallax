//! The HTTP clients parallaxd's threads share, each built for its first use: a client loads the system's certificates
//! and starts a thread of its own.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use parallax_core::net;
use reqwest::blocking::{Client, ClientBuilder};
use reqwest::redirect::Policy;

pub const USER_AGENT: &str = concat!("parallaxd/", env!("CARGO_PKG_VERSION"));

/// Follows redirects: uploads and token stats. `url` is what will be called, as for [`direct`].
pub fn following(url: &str) -> reqwest::Result<Client> {
    static CLIENTS: [Mutex<Option<Client>>; 2] = [Mutex::new(None), Mutex::new(None)];
    shared(&CLIENTS, url, || Client::builder().timeout(Duration::from_secs(30)).user_agent(USER_AGENT))
}

/// Never follows a redirect: preferences, and editor heartbeats passed on with their key. Each request sets its own
/// time limit.
pub fn direct(url: &str) -> reqwest::Result<Client> {
    static CLIENTS: [Mutex<Option<Client>>; 2] = [Mutex::new(None), Mutex::new(None)];
    shared(&CLIENTS, url, || Client::builder().connect_timeout(Duration::from_secs(10)).redirect(Policy::none()))
}

/// One client for addresses on this computer, which never use a proxy, and one for the rest.
fn shared(slots: &[Mutex<Option<Client>>; 2], url: &str, builder: fn() -> ClientBuilder) -> reqwest::Result<Client> {
    let mut slot = slots[usize::from(net::is_loopback(url))].lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(client) = &*slot {
        return Ok(client.clone());
    }
    let client = net::bypass(builder(), url).build()?;
    *slot = Some(client.clone());
    Ok(client)
}
