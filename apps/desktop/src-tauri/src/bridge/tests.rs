use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::json;

use super::client::{
    service_start, spawn_detached, wait_for_daemon, BridgeClient, BridgeError, PauseDuration,
};
use super::local_auth::{self, Exchange};
use super::paths::{data_dir_for, install_dir_for, Environment, OperatingSystem};

const SECRET: &str = "test-local-api-secret";

struct TestEnvironment(HashMap<String, OsString>);

impl TestEnvironment {
    fn new(values: &[(&str, &str)]) -> Self {
        Self(
            values
                .iter()
                .map(|(key, value)| ((*key).to_string(), OsString::from(value)))
                .collect(),
        )
    }
}

impl Environment for TestEnvironment {
    fn value(&self, key: &str) -> Option<OsString> {
        self.0.get(key).cloned()
    }
}

/// The tracker's side of the handshake, then the scripted reply to each signed call.
struct FakeServer {
    port: u16,
    requests: mpsc::Receiver<String>,
    challenges: mpsc::Receiver<String>,
    stop: Arc<AtomicBool>,
    worker: JoinHandle<()>,
}

/// What the program holding the port is.
#[derive(Clone, Copy, PartialEq)]
enum Holder {
    /// The tracker, whose secret is this.
    Tracker(&'static str),
    /// A tracker from before the challenge.
    Older,
    /// Passes the challenge but does not sign its replies.
    Unsigned,
}

impl FakeServer {
    fn new(responses: Vec<(u16, String)>) -> Self {
        Self::of(Holder::Tracker(SECRET), responses, |_, _| None)
    }

    /// `hook` runs on each signed call and may give the tracker a new secret.
    fn of<F>(holder: Holder, responses: Vec<(u16, String)>, hook: F) -> Self
    where
        F: Fn(usize, &str) -> Option<&'static str> + Send + 'static,
    {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (send, requests) = mpsc::channel();
        let (send_challenge, challenges) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let worker = thread::spawn(move || {
            let mut secret = match holder {
                Holder::Tracker(secret) => secret,
                _ => SECRET,
            };
            let mut responses = responses.into_iter().enumerate();
            while !stopped.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let request = read_request(&mut stream);
                let client_nonce = header(&request, local_auth::CLIENT_NONCE_HEADER);
                let nonce = "server-nonce-0123456789";
                if request.starts_with("GET /v1/challenge ") {
                    send_challenge.send(request).unwrap();
                    let (status, body) = if holder == Holder::Older {
                        (404, r#"{"error":"not found"}"#.to_string())
                    } else {
                        let proof = local_auth::server_proof(secret, &client_nonce, nonce);
                        (200, json!({ "nonce": nonce, "proof": proof }).to_string())
                    };
                    reply(&mut stream, status, &body, None);
                    continue;
                }
                let exchange = Exchange {
                    nonce,
                    client_nonce: &client_nonce,
                };
                let mut line = request.split(' ');
                let (method, path) = (line.next().unwrap(), line.next().unwrap());
                let body = request.split_once("\r\n\r\n").unwrap().1;
                assert_eq!(
                    header(&request, local_auth::AUTH_HEADER),
                    exchange.sign(secret, method, path, body.as_bytes()),
                    "the call is signed"
                );
                let (index, (status, body)) = responses.next().expect("an unexpected call");
                let proof = (holder != Holder::Unsigned)
                    .then(|| exchange.reply_proof(secret, status, body.as_bytes()));
                let next = hook(index, &request);
                send.send(request).unwrap();
                reply(&mut stream, status, &body, proof);
                secret = next.unwrap_or(secret);
            }
        });
        Self {
            port,
            requests,
            challenges,
            stop,
            worker,
        }
    }

    /// The signed calls it got.
    fn finish(self) -> Vec<String> {
        self.stop.store(true, Ordering::SeqCst);
        self.worker.join().unwrap();
        self.requests.try_iter().collect()
    }
}

fn reply(stream: &mut TcpStream, status: u16, body: &str, proof: Option<String>) {
    let proof = proof
        .map(|proof| format!("{}: {proof}\r\n", local_auth::PROOF_HEADER))
        .unwrap_or_default();
    let response = format!(
        "HTTP/1.1 {status} Fake\r\nContent-Type: application/json\r\n{proof}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).unwrap();
}

fn header(request: &str, name: &str) -> String {
    request
        .lines()
        .find_map(|line| {
            let (found, value) = line.split_once(':')?;
            found
                .eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
        .unwrap_or_default()
}

fn read_request(stream: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut chunk = [0; 1024];
    loop {
        let count = stream.read(&mut chunk).unwrap();
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..count]);
        let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let headers = String::from_utf8_lossy(&bytes[..end]);
        let length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        if bytes.len() >= end + 4 + length {
            break;
        }
    }
    String::from_utf8(bytes).unwrap()
}

fn client(port: u16, extra_env: &[(&str, &str)]) -> (BridgeClient, PathBuf) {
    // Tests that expect no server share a port, and each removes its folder when it is done.
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let data = std::env::temp_dir().join(format!(
        "parallax-desktop-bridge-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("local-api.secret"), SECRET).unwrap();

    let data_string = data.to_string_lossy().into_owned();
    let mut vars = vec![("PARALLAX_DIR", data_string.as_str())];
    let mut owned = Vec::with_capacity(extra_env.len());
    for (key, value) in extra_env {
        owned.push(((*key).to_string(), (*value).to_string()));
    }
    vars.extend(
        owned
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    );
    let env = Arc::new(TestEnvironment::new(&vars));
    let client = BridgeClient::with_environment(env, OperatingSystem::Linux, port);
    (client, data)
}

fn status_json(tracking_off: bool) -> String {
    json!({
        "version": "0.7.1",
        "local_only": false,
        "focus": "Editor",
        "idle": "",
        "today_secs": 128.5,
        "paused_until": null,
        "tracking_off": tracking_off,
        "tracking_error": false,
        "username": "sample",
        "server": "https://parallax.example",
        "last_upload": 1_800_000_000.0,
        "upload_error": null,
        "token_rejected": false,
        "update": null,
        "update_required": false,
        "update_min_version": null,
        "update_latest_version": null,
        "signin": { "waiting": { "code": "ABCD-EFGH" } },
        "extension_seen_secs_ago": 3
    })
    .to_string()
}

#[test]
fn daemon_up_maps_status_and_reads_the_install_folder() {
    let data =
        std::env::temp_dir().join(format!("parallax-desktop-bridge-up-{}", std::process::id()));
    let home = std::env::temp_dir().join(format!(
        "parallax-desktop-bridge-home-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&data);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("local-api.secret"), SECRET).unwrap();
    let data_string = data.to_string_lossy().into_owned();
    let home_string = home.to_string_lossy().into_owned();
    let env = TestEnvironment::new(&[("HOME", &home_string), ("PARALLAX_DIR", &data_string)]);
    let install = install_dir_for(OperatingSystem::Linux, &env).unwrap();
    std::fs::create_dir_all(&install).unwrap();
    std::fs::write(install.join("parallaxd"), b"daemon").unwrap();

    let server = FakeServer::new(vec![(200, status_json(false))]);
    let client = BridgeClient::with_environment(Arc::new(env), OperatingSystem::Linux, server.port);
    let status = client.status().unwrap();

    assert!(status.reachable);
    assert!(status.installed);
    assert_eq!(status.version.as_deref(), Some("0.7.1"));
    assert!(!status.local_only);
    assert_eq!(status.focus.as_deref(), Some("Editor"));
    assert_eq!(status.idle, None);
    assert_eq!(status.today_secs, 128.5);
    assert_eq!(status.paused_until, None);
    assert!(!status.tracking_off);
    assert!(!status.tracking_error);
    assert_eq!(status.window_kinds, None, "a tracker without the setting");
    assert_eq!(status.username.as_deref(), Some("sample"));
    assert_eq!(status.server.as_deref(), Some("https://parallax.example"));
    assert_eq!(status.last_upload, Some(1_800_000_000.0));
    assert_eq!(status.upload_error, None);
    assert!(!status.token_rejected);
    assert_eq!(status.update, None);
    assert!(!status.update_required);
    assert_eq!(status.update_min_version, None);
    assert_eq!(status.update_latest_version, None);
    assert_eq!(status.signin, json!({ "waiting": { "code": "ABCD-EFGH" } }));
    let requests = server.finish();
    let request = requests[0].to_ascii_lowercase();
    assert!(request.starts_with("get /v1/status http/1.1"));
    assert!(!request.contains(SECRET), "the secret is never sent");
    let _ = std::fs::remove_dir_all(data);
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn daemon_down_is_a_reachable_false_status() {
    // Port zero is reserved for ephemeral bind requests and cannot be a listening destination.
    let (client, data) = client(0, &[]);

    let status = client.status().unwrap();
    assert!(!status.reachable);
    assert!(!status.installed);
    assert_eq!(status.signin, serde_json::Value::Null);
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn daemon_disappearing_during_a_request_is_still_reported_as_unreachable() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        drop(stream);
    });
    let (client, data) = client(port, &[]);

    let status = client.status().unwrap();
    assert!(!status.reachable);
    assert!(!status.installed);
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn daemon_start_refuses_an_already_running_daemon() {
    let server = FakeServer::new(vec![(200, status_json(false))]);
    let (client, data) = client(server.port, &[]);

    let error = client.start().unwrap_err().to_string();
    assert!(error.contains("already running"));
    assert_eq!(server.finish().len(), 1);
    let _ = std::fs::remove_dir_all(data);
}

#[test]
#[ignore = "requires parallaxd --local with an isolated PARALLAX_DIR"]
fn bridge_reaches_a_real_local_daemon() {
    let status = BridgeClient::new()
        .status()
        .expect("bridge status request should succeed");
    assert!(
        status.reachable,
        "the real local daemon should be reachable"
    );
}

#[test]
fn wrong_and_missing_secrets_are_rejected_without_leaking_secret_values() {
    for secret in [Some("incorrect-secret"), None] {
        let server = FakeServer::new(vec![]);
        let data = std::env::temp_dir().join(format!("parallax-bridge-secret-{}", server.port));
        std::fs::create_dir_all(&data).unwrap();
        if let Some(secret) = secret {
            std::fs::write(data.join("local-api.secret"), secret).unwrap();
        }
        let env = Arc::new(TestEnvironment::new(&[(
            "PARALLAX_DIR",
            data.to_string_lossy().as_ref(),
        )]));
        let client = BridgeClient::with_environment(env, OperatingSystem::Linux, server.port);
        let error = client.status().unwrap_err().to_string();
        assert!(error.contains("secret"));
        assert!(!error.contains("incorrect-secret"));
        assert!(!error.contains(SECRET));

        let challenges: Vec<String> = server.challenges.try_iter().collect();
        assert_eq!(challenges.len(), 1);
        assert!(!challenges[0].contains("incorrect-secret"));
        assert!(server.finish().is_empty(), "nothing follows the challenge");
        let _ = std::fs::remove_dir_all(data);
    }
}

#[test]
fn a_program_that_cannot_prove_itself_gets_no_call_and_is_never_believed() {
    for (holder, expected, calls) in [
        (Holder::Tracker("another-accounts-secret"), "refused", 0),
        (Holder::Older, "older than this app", 0),
        (Holder::Unsigned, "refused", 1),
    ] {
        let server = FakeServer::of(holder, vec![(200, status_json(false))], |_, _| None);
        let (client, data) = client(server.port, &[]);

        let error = client.status().unwrap_err().to_string();

        assert!(error.contains(expected), "{error}");
        let sent: Vec<String> = server.challenges.try_iter().collect();
        assert!(sent.iter().all(|request| !request.contains(SECRET)));
        assert_eq!(server.finish().len(), calls);
        let _ = std::fs::remove_dir_all(data);
    }
}

#[test]
fn malformed_status_json_is_reported_without_echoing_response_or_secret() {
    let server = FakeServer::new(vec![(200, format!("malformed {SECRET}"))]);
    let (client, data) = client(server.port, &[]);
    let error = client.status().unwrap_err().to_string();

    assert!(error.to_ascii_lowercase().contains("status"));
    assert!(!error.contains(SECRET));
    let _ = server.finish();
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn pause_durations_use_the_daemon_api_values_and_refresh_status() {
    let responses = [
        (200, "{}".into()),
        (200, status_json(false)),
        (200, "{}".into()),
        (200, status_json(false)),
        (200, "{}".into()),
        (200, status_json(false)),
    ];
    let server = FakeServer::new(responses.to_vec());
    let (client, data) = client(server.port, &[]);
    for duration in [
        PauseDuration::HalfHour,
        PauseDuration::Hour,
        PauseDuration::Tomorrow,
    ] {
        assert!(client.pause(duration).unwrap().reachable);
    }

    let requests = server.finish();
    assert!(requests[0].starts_with("POST /v1/pause HTTP/1.1"));
    assert!(requests[0]
        .to_ascii_lowercase()
        .contains("x-parallax-client: cli"));
    assert!(requests[0].ends_with("{\"minutes\":30}"));
    assert!(requests[2].ends_with("{\"minutes\":60}"));
    assert!(requests[4].ends_with("{\"until\":\"tomorrow\"}"));
    assert!(requests[1].starts_with("GET /v1/status HTTP/1.1"));
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn each_request_reads_the_current_secret_from_disk() {
    let data = std::env::temp_dir().join(format!(
        "parallax-desktop-bridge-rotated-secret-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("local-api.secret"), SECRET).unwrap();
    let data_for_hook = data.clone();
    let server = FakeServer::of(
        Holder::Tracker(SECRET),
        vec![(200, "{}".into()), (200, status_json(false))],
        move |index, _request| {
            (index == 0).then(|| {
                std::fs::write(data_for_hook.join("local-api.secret"), "rotated-secret").unwrap();
                "rotated-secret"
            })
        },
    );
    let data_string = data.to_string_lossy().into_owned();
    let env = Arc::new(TestEnvironment::new(&[("PARALLAX_DIR", &data_string)]));
    let client = BridgeClient::with_environment(env, OperatingSystem::Linux, server.port);

    let status = client.pause(PauseDuration::Hour).unwrap();

    assert!(status.reachable, "{status:?}");
    assert_eq!(server.finish().len(), 2);
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn resume_posts_an_empty_request_and_returns_refreshed_status() {
    let server = FakeServer::new(vec![(200, "{}".into()), (200, status_json(false))]);
    let (client, data) = client(server.port, &[]);

    assert!(client.resume().unwrap().reachable);
    let requests = server.finish();
    assert!(requests[0].starts_with("POST /v1/resume HTTP/1.1"));
    assert!(requests[0]
        .to_ascii_lowercase()
        .contains("x-parallax-client: cli"));
    assert_eq!(requests[0].split_once("\r\n\r\n").unwrap().1, "");
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn tracking_toggle_uses_enabled_and_returns_refreshed_status() {
    let server = FakeServer::new(vec![
        (200, "{}".into()),
        (200, status_json(true)),
        (200, "{}".into()),
        (200, status_json(false)),
    ]);
    let (client, data) = client(server.port, &[]);

    assert!(client.set_tracking(false).unwrap().tracking_off);
    assert!(!client.set_tracking(true).unwrap().tracking_off);
    let requests = server.finish();
    assert!(requests[0].ends_with("{\"enabled\":false}"));
    assert!(requests[2].ends_with("{\"enabled\":true}"));
    assert!(requests[0]
        .to_ascii_lowercase()
        .contains("x-parallax-client: cli"));
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn the_kept_programs_are_asked_for_signed_and_as_this_computers_program() {
    let day = json!({ "on": true, "date": "2026-12-31", "any": true, "rows": [{ "hour": 14, "program": "VS Code", "project": null, "seconds": 2040.0 }] });
    let server = FakeServer::new(vec![(200, day.to_string())]);
    let (client, data) = client(server.port, &[]);
    let got = client.programs(Some("2026-12-31")).unwrap();
    assert_eq!((got.on, got.rows[0].program.as_str(), got.rows[0].seconds), (true, "VS Code", 2040.0));
    assert!(client.programs(Some("2026-12-31&x=1")).is_err(), "only a date goes into the request");
    let requests = server.finish();
    let request = requests[0].to_ascii_lowercase();
    assert!(request.starts_with("get /v1/programs?date=2026-12-31 http/1.1"));
    assert!(request.contains("x-parallax-client: cli"));
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn data_and_install_paths_match_each_daemon_platform() {
    let windows = TestEnvironment::new(&[("LOCALAPPDATA", "C:/Users/Test/AppData/Local")]);
    assert_eq!(
        data_dir_for(OperatingSystem::Windows, &windows),
        PathBuf::from("C:/Users/Test/AppData/Local/Parallax")
    );
    assert_eq!(
        install_dir_for(OperatingSystem::Windows, &windows),
        Some(PathBuf::from(
            "C:/Users/Test/AppData/Local/Programs/Parallax"
        ))
    );

    let macos = TestEnvironment::new(&[("HOME", "/Users/test")]);
    assert_eq!(
        data_dir_for(OperatingSystem::MacOS, &macos),
        PathBuf::from("/Users/test/Library/Application Support/Parallax")
    );
    assert_eq!(
        install_dir_for(OperatingSystem::MacOS, &macos),
        Some(PathBuf::from(
            "/Users/test/Library/Application Support/Parallax/bin"
        ))
    );

    let linux = TestEnvironment::new(&[
        ("HOME", "/home/test"),
        ("XDG_DATA_HOME", "/var/tmp/parallax-data"),
    ]);
    assert_eq!(
        data_dir_for(OperatingSystem::Linux, &linux),
        PathBuf::from("/var/tmp/parallax-data/parallax")
    );
    assert_eq!(
        install_dir_for(OperatingSystem::Linux, &linux),
        Some(PathBuf::from("/home/test/.local/bin"))
    );

    let relative_xdg = TestEnvironment::new(&[
        ("HOME", "C:/Users/Test"),
        ("XDG_DATA_HOME", "relative-data"),
    ]);
    assert_eq!(
        data_dir_for(OperatingSystem::Linux, &relative_xdg),
        PathBuf::from("C:/Users/Test/.local/share/parallax")
    );

    let override_env = TestEnvironment::new(&[("PARALLAX_DIR", "/isolated/parallax")]);
    assert_eq!(
        data_dir_for(OperatingSystem::Windows, &override_env),
        PathBuf::from("/isolated/parallax")
    );
}

#[test]
fn invalid_secret_data_does_not_escape_into_errors() {
    let server = FakeServer::new(vec![]);
    let data = std::env::temp_dir().join(format!("parallax-bridge-invalid-secret-{}", server.port));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("local-api.secret"), "sensitive\r\nX-Evil: value").unwrap();
    let env = Arc::new(TestEnvironment::new(&[(
        "PARALLAX_DIR",
        data.to_string_lossy().as_ref(),
    )]));
    let client = BridgeClient::with_environment(env, OperatingSystem::Linux, server.port);

    let error = client.resume().unwrap_err().to_string();
    assert!(!error.contains("sensitive"));
    assert!(!error.contains("X-Evil"));
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn a_tracker_that_refuses_the_app_is_not_reported_as_stopped() {
    let server = FakeServer::new(vec![(401, "local API secret required".into())]);
    let (client, data) = client(server.port, &[]);

    let status = client.observe();

    assert!(!status.reachable);
    let problem = status.problem.expect("a refused secret is a problem");
    assert!(problem.contains("refused"));
    assert!(!problem.contains(SECRET));
    let _ = server.finish();
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn a_stopped_tracker_has_no_problem_to_report() {
    let (client, data) = client(0, &[]);
    assert_eq!(client.observe().problem, None);
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn failed_changes_say_that_nothing_was_changed() {
    for (code, expected) in [(500, "nothing was changed"), (503, "did not confirm")] {
        let server = FakeServer::new(vec![(code, "{}".into())]);
        let (client, data) = client(server.port, &[]);
        let error = client.set_tracking(false).unwrap_err().to_string();
        assert!(error.contains(expected), "{code}: {error}");
        let _ = server.finish();
        let _ = std::fs::remove_dir_all(data);
    }
}

#[test]
fn an_accepted_change_succeeds_even_if_the_status_cannot_be_read_back() {
    let server = FakeServer::new(vec![(200, "{}".into()), (200, "not json".into())]);
    let (client, data) = client(server.port, &[]);

    let status = client.pause(PauseDuration::Hour).unwrap();

    assert!(status.problem.is_some());
    let _ = server.finish();
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn a_start_is_only_reported_once_the_tracker_answers() {
    let brief = Duration::from_millis(30);
    assert_eq!(
        wait_for_daemon(|| Err(BridgeError::Unavailable), brief),
        Err(BridgeError::LaunchUnconfirmed)
    );
    assert_eq!(
        wait_for_daemon(|| Err(BridgeError::Unauthorized), brief),
        Err(BridgeError::PortInUse)
    );
    let mut calls = 0;
    let started = wait_for_daemon(
        || {
            calls += 1;
            if calls < 2 {
                Err(BridgeError::Unavailable)
            } else {
                Ok(Default::default())
            }
        },
        Duration::from_secs(2),
    );
    assert!(started.is_ok());
}

#[test]
fn start_uses_the_registered_service_where_the_installer_makes_one() {
    assert_eq!(
        service_start(OperatingSystem::Linux),
        Some((
            "systemctl",
            ["--user", "start", "parallaxd.service"].as_slice()
        ))
    );
    assert_eq!(
        service_start(OperatingSystem::MacOS),
        Some(("launchctl", ["start", "dev.parallax.parallaxd"].as_slice()))
    );
    assert_eq!(service_start(OperatingSystem::Windows), None);
}

#[test]
fn a_detached_program_starts_and_a_missing_one_fails() {
    // Any program that exits at once.
    let present = if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/whoami.exe")
    } else {
        PathBuf::from("/bin/true")
    };
    assert!(spawn_detached(&present).is_ok());
    assert!(spawn_detached(&present.with_file_name("parallax-no-such-program")).is_err());
}

type ProofCall = (bool, &'static str, Option<(&'static str, &'static [u8])>);

/// The tracker takes a POST only with `Content-Length: 0` or the content type of what it carries (`check` in
/// `tracker/crates/agent/src/api.rs`). These are the calls `recorder/proof.rs` makes, as it makes them.
#[test]
fn every_proof_call_goes_out_as_the_tracker_takes_it() {
    // The picture is stood in for by text, as the fake tracker reads requests as text.
    let calls: [ProofCall; 5] = [
        (false, "/v1/proof", None),
        (
            true,
            "/v1/proof",
            Some(("application/json", br#"{"on":true}"#)),
        ),
        (
            true,
            "/v1/proof/7/pictures/90",
            Some(("image/jpeg", b"picture")),
        ),
        (
            true,
            "/v1/proof/7/send",
            Some(("application/json", br#"{"terms":1}"#)),
        ),
        (true, "/v1/proof/7/withdraw", None),
    ];
    let server = FakeServer::new(vec![(200, "{}".into()); 5]);
    let (client, data) = client(server.port, &[]);
    for (post, path, body) in calls {
        assert_eq!(client.proof(post, path, body).unwrap().0, 200, "{path}");
    }

    let requests = server.finish();
    for ((post, path, body), request) in calls.iter().zip(&requests) {
        let method = if *post { "POST" } else { "GET" };
        assert!(
            request.starts_with(&format!("{method} {path} HTTP/1.1")),
            "{request}"
        );
        if !post {
            continue;
        }
        let expected = body.map_or("application/json", |(kind, _)| kind);
        assert_eq!(header(request, "content-type"), expected, "{path}");
        assert_eq!(header(request, "x-parallax-client"), "cli", "{path}");
        assert_eq!(
            request.split_once("\r\n\r\n").unwrap().1.as_bytes(),
            body.map_or(&b""[..], |(_, bytes)| bytes),
            "{path}"
        );
    }
    let _ = std::fs::remove_dir_all(data);
}
