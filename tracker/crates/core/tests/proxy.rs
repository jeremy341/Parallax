//! Its own test program: it sets the proxy variables, which every client built in a process reads.
#![cfg(feature = "client")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use parallax_core::net;
use reqwest::blocking::Client;

/// A server on this computer that answers every request with `body`.
fn serve(body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    url
}

/// A SOCKS5 proxy that says yes to anything and answers the HTTP request behind it itself.
fn socks() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0; 4096];
            // Greeting (no password), then the connect request, whatever address it names.
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(&[5, 0]);
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nsocks");
        }
    });
    addr
}

#[test]
fn proxies_are_used_but_never_for_this_computer() {
    let (proxy, target) = (serve("proxy"), serve("target"));
    // The only test here, so no other thread reads the environment meanwhile.
    for name in ["NO_PROXY", "no_proxy", "REQUEST_METHOD"] {
        std::env::remove_var(name);
    }
    std::env::set_var("HTTP_PROXY", &proxy);
    let get = |client: reqwest::blocking::ClientBuilder, url: &str| {
        client.timeout(Duration::from_secs(5)).build().unwrap().get(url).send().unwrap().text().unwrap()
    };
    assert_eq!(get(net::bypass(Client::builder(), &target), &target), "target");
    let away = "http://elsewhere.invalid/";
    assert_eq!(get(net::bypass(Client::builder(), away), away), "proxy");

    // SOCKS5, by a name the proxy looks up and by an address.
    let socks = socks();
    std::env::remove_var("HTTP_PROXY");
    for (scheme, url) in [("socks5h", away), ("socks5", "http://192.0.2.1/")] {
        std::env::set_var("ALL_PROXY", format!("{scheme}://{socks}"));
        assert_eq!(get(net::bypass(Client::builder(), url), url), "socks", "{scheme}");
        assert_eq!(get(net::bypass(Client::builder(), &target), &target), "target");
    }
    // Windows settings write a SOCKS-only proxy as `socks://`, which is not used: the call goes direct.
    std::env::set_var("ALL_PROXY", "socks://127.0.0.1:1");
    assert_eq!(get(Client::builder(), &target), "target");
}
