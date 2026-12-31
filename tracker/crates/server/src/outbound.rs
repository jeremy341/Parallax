//! Where a webhook may send. The target must be an https URL on port 443 with a public domain name. Every address
//! the name resolves to must be public, and the request connects to the one address that was checked: reqwest is told
//! that address with `resolve_to_addrs`, so a second DNS answer can't move the connection to a private host. Redirects,
//! environment proxies and response bodies are not used. A response's status is the only thing read from it.

use std::net::{IpAddr, SocketAddr};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::Url;

use crate::config::Cidr;

pub const PORT: u16 = 443;
pub const MAX_URL_LEN: usize = 2048;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// A year of daily totals takes longer to put together than a delivery takes to accept.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(30);

/// Addresses that are never public: the IANA special-purpose registries (IPv4 and IPv6), plus the Azure wire server,
/// which is a public-looking address that serves VM metadata.
const NOT_PUBLIC: &[&str] = &[
    "0.0.0.0/8",
    "10.0.0.0/8",
    "100.64.0.0/10",
    "127.0.0.0/8",
    "169.254.0.0/16",
    "172.16.0.0/12",
    "192.0.0.0/24",
    "192.0.2.0/24",
    "192.31.196.0/24",
    "192.52.193.0/24",
    "192.88.99.0/24",
    "192.168.0.0/16",
    "192.175.48.0/24",
    "198.18.0.0/15",
    "198.51.100.0/24",
    "203.0.113.0/24",
    "224.0.0.0/4",
    "240.0.0.0/4",
    "168.63.129.16/32",
    "2001::/32",
    "2001:2::/48",
    "2001:10::/28",
    "2001:db8::/32",
    "3fff::/20",
    "2002::/16",
    "64:ff9b::/96",
    "64:ff9b:1::/48",
];

/// Only global unicast IPv6 can be public. Everything else (loopback, unspecified, link-local, unique-local, multicast,
/// IPv4-mapped and IPv4-compatible) falls outside it.
const GLOBAL_UNICAST_V6: &str = "2000::/3";

fn not_public() -> &'static [Cidr] {
    static RANGES: OnceLock<Vec<Cidr>> = OnceLock::new();
    RANGES.get_or_init(|| NOT_PUBLIC.iter().map(|r| Cidr::parse(r).expect("built-in range parses")).collect())
}

fn global_unicast() -> &'static Cidr {
    static RANGE: OnceLock<Cidr> = OnceLock::new();
    RANGE.get_or_init(|| Cidr::parse(GLOBAL_UNICAST_V6).expect("built-in range parses"))
}

/// Whether a connection to this address can reach the public internet. The IPv4-mapped form is refused whatever it
/// embeds: `Cidr::contains` would otherwise read it as IPv4 and let a public embedded address through.
pub fn is_public(ip: IpAddr) -> bool {
    if let IpAddr::V6(v6) = ip {
        if v6.to_ipv4_mapped().is_some() || !global_unicast().contains(ip) {
            return false;
        }
    }
    !not_public().iter().any(|range| range.contains(ip))
}

/// Why a webhook target was refused. The message is written for the person who typed the URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    BadUrl,
    NotHttps,
    Credentials,
    Port,
    IpLiteral,
    BadHost,
    Unresolved,
    NotPublic,
}

impl Refused {
    pub fn message(self) -> &'static str {
        match self {
            Refused::BadUrl => "Enter a full URL with no spaces and no # part.",
            Refused::NotHttps => "Use an https:// URL.",
            Refused::Credentials => "Remove the user name and password from the URL.",
            Refused::Port => "Use the default HTTPS port, 443, or leave the port out.",
            Refused::IpLiteral => "Use a host name, not an IP address.",
            Refused::BadHost => "Use a public domain name, like hooks.example.com.",
            Refused::Unresolved => "That host name didn't resolve. Check the spelling and try again.",
            Refused::NotPublic => "That host name points to a private or reserved address, so Parallax won't send to it.",
        }
    }

    /// Stored with a failed delivery. A word, never the response.
    pub fn label(self) -> &'static str {
        match self {
            Refused::BadUrl => "bad-url",
            Refused::NotHttps => "not-https",
            Refused::Credentials => "credentials",
            Refused::Port => "port",
            Refused::IpLiteral => "ip-literal",
            Refused::BadHost => "bad-host",
            Refused::Unresolved => "unresolved",
            Refused::NotPublic => "not-public",
        }
    }

    /// Only a lookup that failed can work on a later try. An address that was refused stays refused.
    pub fn retryable(self) -> bool {
        matches!(self, Refused::Unresolved)
    }
}

/// The syntax rules, checked without any network access. The address is checked separately by [`public_address`].
pub fn parse_target(raw: &str) -> Result<Url, Refused> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > MAX_URL_LEN || raw.bytes().any(|b| b.is_ascii_control() || b == b' ') {
        return Err(Refused::BadUrl);
    }
    let url = Url::parse(raw).map_err(|_| Refused::BadUrl)?;
    if url.scheme() != "https" {
        return Err(Refused::NotHttps);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Refused::Credentials);
    }
    if url.fragment().is_some() {
        return Err(Refused::BadUrl);
    }
    // The URL parser drops a port that is the scheme's default, so anything left here is another port.
    if url.port().is_some_and(|port| port != PORT) {
        return Err(Refused::Port);
    }
    let host = url.host_str().ok_or(Refused::BadUrl)?;
    if host.starts_with('[') || host.parse::<IpAddr>().is_ok() {
        return Err(Refused::IpLiteral);
    }
    check_name(host)?;
    Ok(url)
}

const SPECIAL_SUFFIXES: &[&str] = &["localhost", "local", "localdomain", "internal", "lan", "home.arpa"];

/// A public name has at least two labels, each a plain LDAP-style label, and is not under a name that only resolves
/// inside a network.
fn check_name(host: &str) -> Result<(), Refused> {
    let labels: Vec<&str> = host.split('.').collect();
    let plain = labels.len() >= 2
        && host.len() <= 253
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
    let internal = SPECIAL_SUFFIXES
        .iter()
        .any(|suffix| host == *suffix || host.ends_with(&format!(".{suffix}")));
    if plain && !internal {
        Ok(())
    } else {
        Err(Refused::BadHost)
    }
}

/// Resolves the host name and returns the address to connect to. Every address must be public: one private answer
/// refuses the whole name, rather than choosing the public one and hoping.
pub async fn public_address(host: &str) -> Result<IpAddr, Refused> {
    let lookup = tokio::time::timeout(LOOKUP_TIMEOUT, tokio::net::lookup_host((host, PORT)))
        .await
        .map_err(|_| Refused::Unresolved)?
        .map_err(|_| Refused::Unresolved)?;
    let addresses: Vec<IpAddr> = lookup.map(|addr| addr.ip()).collect();
    let first = *addresses.first().ok_or(Refused::Unresolved)?;
    if addresses.iter().any(|ip| !is_public(*ip)) {
        return Err(Refused::NotPublic);
    }
    Ok(first)
}

/// An `http` address on this computer, which a program's webhook may have on a server run for testing.
pub fn parse_local_target(raw: &str) -> Option<Url> {
    let url = Url::parse(raw.trim()).ok()?;
    let local = url.scheme() == "http"
        && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && raw.len() <= MAX_URL_LEN;
    local.then_some(url)
}

/// [`post_pinned`] for [`parse_local_target`]: `localhost` is only ever this computer.
pub async fn post_local(url: &Url, headers: HeaderMap, body: Vec<u8>) -> Result<u16, &'static str> {
    let port = url.port_or_known_default().ok_or("bad-url")?;
    let here = [SocketAddr::from(([127, 0, 0, 1], port)), SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, port))];
    post(client().resolve_to_addrs("localhost", &here), url, headers, body).await
}

fn client() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .pool_max_idle_per_host(0)
        .user_agent(concat!("parallax-webhooks/", env!("CARGO_PKG_VERSION")))
}

/// Sends one POST to `url`, connected to `ip` and nothing else, with no redirects, no proxy and short timeouts. Returns
/// the HTTP status. The body is never read, so a receiver's response can't fill memory or reach a user. The error is a
/// word for the delivery record.
pub async fn post_pinned(url: &Url, ip: IpAddr, headers: HeaderMap, body: Vec<u8>) -> Result<u16, &'static str> {
    let host = url.host_str().ok_or("bad-url")?;
    post(client().https_only(true).resolve_to_addrs(host, &[SocketAddr::new(ip, PORT)]), url, headers, body).await
}

async fn post(client: reqwest::ClientBuilder, url: &Url, headers: HeaderMap, body: Vec<u8>) -> Result<u16, &'static str> {
    let response = client
        .build()
        .map_err(|_| "client")?
        .post(url.clone())
        .headers(headers)
        .body(body)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "timeout"
            } else if e.is_connect() {
                "connect"
            } else {
                "request"
            }
        })?;
    Ok(response.status().as_u16())
}

/// A request whose answer is read, up to `max` bytes, for the one service the server talks to on a person's behalf.
/// The same rules as a delivery: a public address, pinned, no redirects, no proxy. `allow_local` lets a test server
/// on this computer stand in.
pub async fn exchange(
    url: &Url,
    method: reqwest::Method,
    headers: HeaderMap,
    body: Vec<u8>,
    max: usize,
    allow_local: bool,
) -> Result<(u16, Vec<u8>), &'static str> {
    let builder = match parse_local_target(url.as_str()).filter(|_| allow_local) {
        Some(local) => {
            let port = local.port_or_known_default().ok_or("bad-url")?;
            client().resolve_to_addrs("localhost", &[SocketAddr::from(([127, 0, 0, 1], port))])
        }
        None => {
            if url.scheme() != "https" || url.port().is_some() {
                return Err("bad-url");
            }
            let host = url.host_str().ok_or("bad-url")?;
            check_name(host).map_err(Refused::label)?;
            let ip = public_address(host).await.map_err(Refused::label)?;
            client().https_only(true).resolve_to_addrs(host, &[SocketAddr::new(ip, PORT)])
        }
    };
    let request = builder.timeout(EXCHANGE_TIMEOUT).build().map_err(|_| "client")?.request(method, url.clone()).headers(headers).body(body);
    let mut response = request.send().await.map_err(|e| if e.is_timeout() { "timeout" } else { "connect" })?;
    let status = response.status().as_u16();
    let mut answer = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "answer")? {
        if answer.len() + chunk.len() > max {
            return Err("answer-too-big");
        }
        answer.extend_from_slice(&chunk);
    }
    Ok((status, answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn public_addresses_pass_and_reserved_ones_do_not() {
        for public in ["8.8.8.8", "1.1.1.1", "93.184.216.34", "172.32.0.1", "100.128.0.1", "2606:4700:4700::1111", "2a00:1450:4001::200e"] {
            assert!(is_public(ip(public)), "{public} should be public");
        }
        for private in [
            "0.0.0.0",
            "10.1.2.3",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "100.64.0.1",
            "100.127.255.255",
            "168.63.129.16",
            "192.0.0.192",
            "198.18.0.1",
            "192.0.2.1",
            "203.0.113.5",
            "224.0.0.1",
            "239.1.1.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:8.8.8.8",
            "::ffff:127.0.0.1",
            "::127.0.0.1",
            "64:ff9b::808:808",
            "fc00::1",
            "fd00:ec2::254",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "2001::1",
            "2002:c000:204::1",
            "3fff::1",
            "3fff:fff::1",
        ] {
            assert!(!is_public(ip(private)), "{private} should not be public");
        }
    }

    #[test]
    fn only_https_on_the_default_port_with_a_public_name_is_accepted() {
        assert!(parse_target("https://hooks.example.com/parallax").is_ok());
        assert!(parse_target("https://hooks.example.com:443/parallax?x=1").is_ok());
        for (value, expected) in [
            ("http://hooks.example.com/x", Refused::NotHttps),
            ("ftp://hooks.example.com/x", Refused::NotHttps),
            ("https://user:pass@hooks.example.com/x", Refused::Credentials),
            ("https://user@hooks.example.com/x", Refused::Credentials),
            ("https://hooks.example.com:8443/x", Refused::Port),
            ("https://hooks.example.com/x#frag", Refused::BadUrl),
            ("https://hooks.example.com/has space", Refused::BadUrl),
            ("https://hooks.example.com/tab\tx", Refused::BadUrl),
            ("https://127.0.0.1/x", Refused::IpLiteral),
            ("https://[::1]/x", Refused::IpLiteral),
            ("https://[::ffff:8.8.8.8]/x", Refused::IpLiteral),
            ("https://2130706433/x", Refused::IpLiteral),
            ("https://0x7f.1/x", Refused::IpLiteral),
            ("https://localhost/x", Refused::BadHost),
            ("https://intranet/x", Refused::BadHost),
            ("https://printer.local/x", Refused::BadHost),
            ("https://db.internal/x", Refused::BadHost),
            ("https://example.com./x", Refused::BadHost),
            ("https://bad_name.example.com/x", Refused::BadHost),
            ("not a url", Refused::BadUrl),
            ("", Refused::BadUrl),
        ] {
            assert_eq!(parse_target(value).err(), Some(expected), "{value}");
        }
        let long = format!("https://hooks.example.com/{}", "a".repeat(MAX_URL_LEN));
        assert_eq!(parse_target(&long).err(), Some(Refused::BadUrl));
    }

    #[tokio::test]
    async fn a_name_that_resolves_only_to_reserved_addresses_is_refused_without_a_request() {
        assert_eq!(public_address("127.0.0.1").await, Err(Refused::NotPublic));
        assert_eq!(public_address("169.254.169.254").await, Err(Refused::NotPublic));
        assert_eq!(public_address("::1").await, Err(Refused::NotPublic));
    }
}
