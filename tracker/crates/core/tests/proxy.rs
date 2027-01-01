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

#[test]
fn a_call_to_this_computer_skips_the_proxy() {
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
}
