//! Proxies. Clients follow HTTPS_PROXY and friends, and the proxy set in Windows or macOS settings. A call to this
//! computer must never take one: it would leave the machine, and reqwest has no such exception of its own.

use std::net::IpAddr;

use reqwest::blocking::ClientBuilder;

/// Whether `url` points at this computer.
pub fn is_loopback(url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else { return false };
    let Some(host) = url.host_str() else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.');
    host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// `builder` with no proxy when `url`, the address it will call, is on this computer.
pub fn bypass(builder: ClientBuilder, url: &str) -> ClientBuilder {
    if is_loopback(url) {
        builder.no_proxy()
    } else {
        builder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_loopback() {
        for url in ["http://127.0.0.1:24826/v1", "http://127.9.9.9", "http://localhost:3000", "http://LOCALHOST.", "http://api.localhost", "http://[::1]:80/x"] {
            assert!(is_loopback(url), "{url}");
        }
        for url in ["https://parallax.example", "http://192.168.1.4", "http://localhost.example.com", "http://127.0.0.1.example.com", "not a url"] {
            assert!(!is_loopback(url), "{url}");
        }
    }
}
