use std::collections::{hash_map::RandomState, HashMap};
use std::hash::{BuildHasher, Hash, Hasher};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::extract::connect_info::{ConnectInfo, MockConnectInfo};
use axum::extract::{Request, State};
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::auth::session_cookie;
use crate::config::Cidr;
use crate::util::{cookie, hash, AppError};
use crate::St;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bucket {
    Web,
    Auth,
    DeviceStart,
    DevicePollIp,
    DevicePoll,
    Events,
    Heartbeats,
    Api,
    ApiRouter,
    ApiLookup,
    ApiKey,
    FailedAuth,
    Public,
    Program,
    Export,
    Rewind,
    TrackingComparison,
    Connect,
    ConnectToken,
    ConnectRead,
    Desk,
    Hackatime,
    SlackCommand,
    SlackLink,
}

impl Bucket {
    // Web, Auth and DeviceStart are per IP, and a club meeting or a hackathon puts dozens of people behind one address.
    /// Requests a second, and how many may come at once.
    pub fn rate(self) -> (u64, u64) {
        let (interval, burst) = self.quota();
        ((1.0 / interval).round() as u64, burst as u64)
    }

    fn quota(self) -> (f64, f64) {
        match self {
            Bucket::Web => (0.1, 300.0),
            Bucket::Auth => (0.5, 160.0),
            Bucket::DeviceStart => (1.0, 100.0),
            // Device sign-in polls every three seconds; allow several hundred people behind one NAT.
            Bucket::DevicePollIp => (0.01, 1_800.0),
            Bucket::DevicePoll => (3.0, 30.0),
            Bucket::Events => (0.5, 60.0),
            Bucket::Heartbeats => (0.1, 200.0),
            Bucket::Api => (0.5, 60.0),
            // 20 a second: a program's one server must be able to use what its key allows.
            Bucket::ApiRouter => (0.05, 600.0),
            Bucket::ApiLookup => (0.05, 600.0),
            Bucket::ApiKey => (0.5, 60.0),
            Bucket::FailedAuth => (1.0, 10.0),
            Bucket::Public => (0.1, 120.0),
            Bucket::Program => (0.05, 400.0),
            Bucket::Export => (600.0, 3.0),
            Bucket::TrackingComparison => (10.0, 6.0),
            Bucket::Rewind => (6.0 * 3600.0, 3.0),
            // Seeing and answering the consent page, per person.
            Bucket::Connect => (2.0, 30.0),
            // Per address. A program's one server trades codes for everyone who connects at once.
            Bucket::ConnectToken => (0.2, 120.0),
            // Per connection.
            Bucket::ConnectRead => (10.0, 30.0),
            // The review desk's pages and files, per IP.
            Bucket::Desk => (0.05, 1_200.0),
            // Saving a key and importing each call Hackatime, per person.
            Bucket::Hackatime => (30.0, 6.0),
            // Both per Slack account. Link codes are long, and guessing them is slowed as well.
            Bucket::SlackCommand => (2.0, 20.0),
            Bucket::SlackLink => (60.0, 5.0),
        }
    }
}

/// Lost on restart, which only ever makes it more lenient.
pub struct Limiter {
    epoch: Instant,
    hash: RandomState,
    shards: [Mutex<HashMap<(Bucket, String), f64>>; SHARDS],
    /// Tests stop the clock, so that how many requests a burst allows does not depend on how fast they are sent.
    stopped: std::sync::OnceLock<f64>,
}

const SHARDS: usize = 16;
const MAX_ENTRIES: usize = 16_384;
const MAX_ENTRIES_PER_SHARD: usize = MAX_ENTRIES / SHARDS;

impl Default for Limiter {
    fn default() -> Self {
        Limiter {
            epoch: Instant::now(),
            hash: RandomState::new(),
            shards: std::array::from_fn(|_| Mutex::new(HashMap::with_capacity(MAX_ENTRIES_PER_SHARD))),
            stopped: Default::default(),
        }
    }
}

impl Limiter {
    fn shard(&self, bucket: Bucket, key: &str) -> usize {
        let mut hash = self.hash.build_hasher();
        bucket.hash(&mut hash);
        key.hash(&mut hash);
        hash.finish() as usize % SHARDS
    }

    fn now(&self) -> f64 {
        self.stopped.get().copied().unwrap_or_else(|| self.epoch.elapsed().as_secs_f64())
    }

    /// Fills every bucket, and from here on nothing is given back. For tests.
    pub fn stop_clock(&self) {
        let _ = self.stopped.set(self.now().ceil() + 86_400.0);
    }

    pub fn check(&self, bucket: Bucket, key: &str) -> Result<(), u64> {
        let (interval, burst) = bucket.quota();
        let tolerance = interval * (burst - 1.0);
        let now = self.now();
        let entry = (bucket, key.to_string());
        let mut map = self.shards[self.shard(bucket, key)].lock().unwrap_or_else(|p| p.into_inner());
        let tat = map.get(&entry).copied().unwrap_or(now).max(now);
        if tat - tolerance > now {
            return Err((tat - tolerance - now).ceil().max(1.0) as u64);
        }
        if !map.contains_key(&entry) && map.len() >= MAX_ENTRIES_PER_SHARD {
            if let Some(evicted) = map.keys().next().cloned() {
                map.remove(&evicted);
            }
        }
        map.insert(entry, tat + interval);
        Ok(())
    }

    pub fn cleanup(&self) {
        let now = self.now();
        for shard in &self.shards {
            shard.lock().unwrap_or_else(|p| p.into_inner()).retain(|_, tat| *tat > now);
        }
    }

    pub fn len(&self) -> usize {
        self.shards.iter().map(|shard| shard.lock().unwrap_or_else(|p| p.into_inner()).len()).sum()
    }
}

/// How many of something may run at once: server-wide, and per user so one account can't hold every place.
pub struct Gate {
    all: Arc<Semaphore>,
    per_user: usize,
    held: Arc<Mutex<HashMap<i64, usize>>>,
}

/// A place in a `Gate`, given back when dropped.
pub struct Slot {
    user_id: i64,
    held: Arc<Mutex<HashMap<i64, usize>>>,
    _place: OwnedSemaphorePermit,
}

impl Gate {
    pub fn new(total: usize, per_user: usize) -> Gate {
        Gate { all: Arc::new(Semaphore::new(total)), per_user, held: Arc::default() }
    }

    pub fn try_enter(&self, user_id: i64) -> Option<Slot> {
        let mut held = self.held.lock().unwrap_or_else(|p| p.into_inner());
        if held.get(&user_id).copied().unwrap_or(0) >= self.per_user {
            return None;
        }
        let place = self.all.clone().try_acquire_owned().ok()?;
        *held.entry(user_id).or_default() += 1;
        Some(Slot { user_id, held: self.held.clone(), _place: place })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut held = self.held.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(n) = held.get_mut(&self.user_id) {
            *n -= 1;
            if *n == 0 {
                held.remove(&self.user_id);
            }
        }
    }
}

pub fn too_many(secs: u64) -> AppError {
    let mut e = crate::util::err(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    e.retry_after = Some(secs);
    e
}

pub fn check(st: &St, bucket: Bucket, key: &str) -> Result<(), AppError> {
    st.limits.check(bucket, key).map_err(too_many)
}

pub fn check_ip(st: &St, bucket: Bucket, ext: &Extensions, headers: &HeaderMap) -> Result<String, AppError> {
    let key = ip_key(client_ip(ext, headers, &st.config.trusted_proxies));
    check(st, bucket, &key)?;
    Ok(key)
}

/// The peer address, or behind trusted proxies the nearest X-Forwarded-For hop that isn't one of them.
pub fn client_ip(ext: &Extensions, headers: &HeaderMap, trusted: &[Cidr]) -> IpAddr {
    let mut ip = ext
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip())
        .or_else(|| ext.get::<MockConnectInfo<SocketAddr>>().map(|c| c.0.ip()))
        .unwrap_or(IpAddr::V6(Ipv6Addr::UNSPECIFIED));
    let hops = headers.get_all("x-forwarded-for").iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(','));
    for hop in hops.rev() {
        if !trusted.iter().any(|c| c.contains(ip)) {
            break;
        }
        match hop.trim().parse() {
            Ok(next) => ip = next,
            Err(_) => break,
        }
    }
    ip
}

pub fn ip_key(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
            }
        },
    }
}

pub async fn by_ip(State((st, bucket)): State<(St, Bucket)>, req: Request, next: Next) -> Response {
    let checked = match desk_session(&st, bucket, &req) {
        Some(key) => check(&st, bucket, &key),
        None => check_ip(&st, bucket, req.extensions(), req.headers()).map(drop),
    };
    if let Err(error) = checked {
        return error.into_response();
    }
    next.run(req).await
}

/// The review desk calls from this machine for all its visitors, so its calls are counted by session. A request a
/// proxy passed on carries `X-Forwarded-For` and is counted by address as usual.
fn desk_session(st: &St, bucket: Bucket, req: &Request) -> Option<String> {
    let desk = bucket == Bucket::Web
        && req.uri().path().starts_with("/api/programs")
        && !req.headers().contains_key("x-forwarded-for")
        && client_ip(req.extensions(), req.headers(), &[]).to_canonical().is_loopback();
    let token = cookie(req.headers(), session_cookie(&st.config)).filter(|_| desk)?;
    Some(format!("session:{}", hash(&token)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gate_bounds_each_user_and_everyone() {
        let gate = Gate::new(3, 2);
        let first = gate.try_enter(1).unwrap();
        let _second = gate.try_enter(1).unwrap();
        assert!(gate.try_enter(1).is_none(), "one user can't take a third place");
        let _third = gate.try_enter(2).unwrap();
        assert!(gate.try_enter(3).is_none(), "the server has no place left");
        drop(first);
        assert!(gate.try_enter(1).is_some());
    }

    #[test]
    fn burst_then_wait() {
        let l = Limiter::default();
        for _ in 0..3 {
            assert!(l.check(Bucket::Export, "u1").is_ok());
        }
        let wait = l.check(Bucket::Export, "u1").unwrap_err();
        assert!(wait > 500 && wait <= 600, "{wait}");
        assert!(l.check(Bucket::Export, "u2").is_ok());
    }

    #[test]
    fn entries_are_bounded_and_new_keys_evict_on_insert() {
        let l = Limiter::default();
        for i in 0..(MAX_ENTRIES + 64) {
            l.check(Bucket::ApiRouter, &i.to_string()).unwrap();
        }
        assert!(l.len() <= MAX_ENTRIES, "{} entries", l.len());
        assert!(l.check(Bucket::ApiRouter, "newest").is_ok());
    }

    #[test]
    fn cleanup_removes_stale_entries_from_the_shards() {
        let l = Limiter::default();
        let bucket = Bucket::Auth;
        let key = "expired";
        let shard = l.shard(bucket, key);
        l.shards[shard].lock().unwrap().insert((bucket, key.to_string()), 0.0);
        assert_eq!(l.len(), 1);
        l.cleanup();
        assert_eq!(l.len(), 0);
    }

    #[test]
    fn device_poll_allows_burst_but_limits_the_sustained_rate() {
        let l = Limiter::default();
        for _ in 0..30 {
            assert!(l.check(Bucket::DevicePoll, "poll-token").is_ok());
        }
        assert!(l.check(Bucket::DevicePoll, "poll-token").unwrap_err() >= 3);
    }

    #[test]
    fn forwarded_only_from_trusted_peers() {
        let mut ext = Extensions::new();
        ext.insert(ConnectInfo("172.18.0.1:5000".parse::<SocketAddr>().unwrap()));
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "6.6.6.6, 1.2.3.4".parse().unwrap());
        assert_eq!(client_ip(&ext, &h, &[]).to_string(), "172.18.0.1");
        let trusted = [Cidr::parse("172.16.0.0/12").unwrap()];
        assert_eq!(client_ip(&ext, &h, &trusted).to_string(), "1.2.3.4");
        h.insert("x-forwarded-for", "nonsense".parse().unwrap());
        assert_eq!(client_ip(&ext, &h, &trusted).to_string(), "172.18.0.1");
        assert_eq!(ip_key("2001:db8:1:2:3:4:5:6".parse().unwrap()), "2001:db8:1:2::/64");
    }

    #[test]
    fn forwarded_through_two_proxies() {
        let mut ext = Extensions::new();
        ext.insert(ConnectInfo("10.244.1.47:5000".parse::<SocketAddr>().unwrap()));
        let trusted = [Cidr::parse("10.244.0.0/16").unwrap(), Cidr::parse("104.16.0.0/13").unwrap()];
        let mut h = HeaderMap::new();
        h.append("x-forwarded-for", "6.6.6.6, 1.2.3.4".parse().unwrap());
        h.append("x-forwarded-for", "104.18.28.137".parse().unwrap());
        assert_eq!(client_ip(&ext, &h, &trusted).to_string(), "1.2.3.4");

        let mut direct = HeaderMap::new();
        direct.append("x-forwarded-for", "6.6.6.6, 104.18.28.137".parse().unwrap());
        direct.append("x-forwarded-for", "1.2.3.4".parse().unwrap());
        assert_eq!(client_ip(&ext, &direct, &trusted).to_string(), "1.2.3.4");

        let mut only_proxies = HeaderMap::new();
        only_proxies.append("x-forwarded-for", "104.18.28.137".parse().unwrap());
        assert_eq!(client_ip(&ext, &only_proxies, &trusted).to_string(), "104.18.28.137");
    }

    #[test]
    fn forwarded_chain_uses_the_rightmost_untrusted_hop() {
        let mut ext = Extensions::new();
        ext.insert(ConnectInfo("10.244.1.47:5000".parse::<SocketAddr>().unwrap()));
        let trusted = [Cidr::parse("10.244.0.0/16").unwrap(), Cidr::parse("104.16.0.0/13").unwrap()];
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "198.51.100.10, 104.18.28.137".parse().unwrap());
        assert_eq!(client_ip(&ext, &h, &trusted).to_string(), "198.51.100.10");
    }
}
