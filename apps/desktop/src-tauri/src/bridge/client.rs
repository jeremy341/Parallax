use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use reqwest::blocking::{Client as HttpClient, Response};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};

use super::local_auth::{self, Exchange};
use super::paths::{self, Environment, OperatingSystem, ProcessEnvironment};
use super::types::{DaemonStatus, DaemonWireStatus, ProgramDay};

const API_PORT: u16 = 24826;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(400);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
/// The tracker passes these on to the server, so they take as long as that does.
const PROOF_TIMEOUT: Duration = Duration::from_secs(35);
const MAX_RESPONSE_BYTES: u64 = 256 * 1024;
const START_WAIT: Duration = Duration::from_secs(5);
const LOCAL_SECRET: &str = "local-api.secret";
const CLIENT_HEADER: &str = "X-Parallax-Client";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PauseDuration {
    HalfHour,
    Hour,
    Tomorrow,
}

impl PauseDuration {
    pub fn parse(value: &str) -> Result<Self, BridgeError> {
        match value {
            "half_hour" => Ok(Self::HalfHour),
            "hour" => Ok(Self::Hour),
            "tomorrow" => Ok(Self::Tomorrow),
            _ => Err(BridgeError::InvalidPauseDuration),
        }
    }

    fn body(self) -> &'static [u8] {
        match self {
            Self::HalfHour => br#"{"minutes":30}"#,
            Self::Hour => br#"{"minutes":60}"#,
            Self::Tomorrow => br#"{"until":"tomorrow"}"#,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BridgeError {
    Unavailable,
    SecretRead,
    InvalidSecret,
    Unauthorized,
    Outdated,
    Forbidden,
    Conflict,
    UnexpectedResponse,
    InvalidStatus,
    ClientInitialization,
    InvalidPauseDuration,
    MissingDaemon,
    AlreadyRunning,
    PortInUse,
    LaunchFailed,
    LaunchUnconfirmed,
    NotSaved,
    NotConfirmed,
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Unavailable => "The Parallax tracker is not reachable.",
            Self::SecretRead => "The tracker's local secret file could not be read.",
            Self::InvalidSecret => "The tracker's local secret file is not valid.",
            Self::Unauthorized => "The tracker refused this app's local secret. Another account on this computer may be running it.",
            Self::Outdated => "The running Parallax tracker is older than this app. Update Parallax, or restart the tracker.",
            Self::Forbidden => "The tracker refused that command.",
            Self::Conflict => "Turn tracking on before pausing or resuming.",
            Self::UnexpectedResponse => "The tracker sent an unexpected response.",
            Self::InvalidStatus => "The tracker sent a status this app cannot read. The two may be different versions.",
            Self::ClientInitialization => "The local tracker client could not be initialized.",
            Self::InvalidPauseDuration => "Pause duration must be half_hour, hour, or tomorrow.",
            Self::MissingDaemon => "The Parallax tracker is not installed.",
            Self::AlreadyRunning => "The Parallax tracker is already running.",
            Self::PortInUse => "Another service is already listening on the tracker's port.",
            Self::LaunchFailed => "Could not start the Parallax tracker.",
            Self::LaunchUnconfirmed => "The tracker was asked to start but has not answered yet. Check again in a moment.",
            Self::NotSaved => "The tracker could not carry out the change, so nothing was changed.",
            Self::NotConfirmed => "The tracker did not confirm the change. Check the status before relying on it.",
        };
        formatter.write_str(message)
    }
}

pub(super) struct BridgeClient {
    environment: Arc<dyn Environment>,
    os: OperatingSystem,
    port: u16,
}

/// One client for the life of the app: a blocking client brings its own thread and runtime, far too much to
/// build for every poll. It keeps no connection open, as the tracker may restart between two requests.
fn http_client() -> Result<&'static HttpClient, BridgeError> {
    static CLIENT: OnceLock<HttpClient> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let client = HttpClient::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .pool_max_idle_per_host(0)
        .build()
        .map_err(|_| BridgeError::ClientInitialization)?;
    Ok(CLIENT.get_or_init(|| client))
}

#[derive(serde::Deserialize)]
struct Challenge {
    nonce: String,
    proof: String,
}

struct HttpResponse {
    status: StatusCode,
    body: Vec<u8>,
    proof: Option<String>,
}

impl BridgeClient {
    pub fn new() -> Self {
        Self::with_environment(
            Arc::new(ProcessEnvironment),
            OperatingSystem::current(),
            API_PORT,
        )
    }

    pub fn with_environment(
        environment: Arc<dyn Environment>,
        os: OperatingSystem,
        port: u16,
    ) -> Self {
        Self {
            environment,
            os,
            port,
        }
    }

    pub fn installed(&self) -> bool {
        paths::daemon_path(self.os, self.environment.as_ref()).is_some_and(|path| path.is_file())
    }

    pub fn status(&self) -> Result<DaemonStatus, BridgeError> {
        let installed = self.installed();
        match self.fetch_status() {
            Ok(status) => Ok(status),
            Err(BridgeError::Unavailable) => Ok(DaemonStatus::unavailable(installed)),
            Err(error) => Err(error),
        }
    }

    /// What the UI shows: a tracker that cannot be read is a state of its own, never "not running".
    pub fn observe(&self) -> DaemonStatus {
        self.status()
            .unwrap_or_else(|error| DaemonStatus::unreadable(self.installed(), error.to_string()))
    }

    pub fn pause(&self, duration: PauseDuration) -> Result<DaemonStatus, BridgeError> {
        self.mutate("/v1/pause", Some(duration.body()))
    }

    pub fn resume(&self) -> Result<DaemonStatus, BridgeError> {
        self.mutate("/v1/resume", Some(&[]))
    }

    pub fn set_tracking(&self, enabled: bool) -> Result<DaemonStatus, BridgeError> {
        let body: &[u8] = if enabled {
            br#"{"enabled":true}"#
        } else {
            br#"{"enabled":false}"#
        };
        self.mutate("/v1/tracking", Some(body))
    }

    pub fn set_window_kinds(&self, enabled: bool) -> Result<DaemonStatus, BridgeError> {
        let body: &[u8] = if enabled {
            br#"{"enabled":true}"#
        } else {
            br#"{"enabled":false}"#
        };
        self.mutate("/v1/window-kinds", Some(body))
    }

    pub fn set_programs(&self, enabled: bool) -> Result<DaemonStatus, BridgeError> {
        let body: &[u8] = if enabled {
            br#"{"enabled":true}"#
        } else {
            br#"{"enabled":false}"#
        };
        self.mutate("/v1/programs/setting", Some(body))
    }

    pub fn delete_programs(&self) -> Result<DaemonStatus, BridgeError> {
        self.mutate("/v1/programs/delete", Some(b"{}"))
    }

    /// The programs kept for a day, today when none is named.
    pub fn programs(&self, date: Option<&str>) -> Result<ProgramDay, BridgeError> {
        let path = match date {
            // It goes into the request line, so nothing but a date does.
            Some(date) if date.len() == 10 && date.bytes().all(|b| b.is_ascii_digit() || b == b'-') => {
                format!("/v1/programs?date={date}")
            }
            Some(_) => return Err(BridgeError::InvalidStatus),
            None => "/v1/programs".to_string(),
        };
        let response = self.request(Method::GET, &path, None)?;
        ensure_success(response.status)?;
        serde_json::from_slice(&response.body).map_err(|_| BridgeError::InvalidStatus)
    }

    pub fn start(&self) -> Result<DaemonStatus, BridgeError> {
        match self.fetch_status() {
            Ok(_) => return Err(BridgeError::AlreadyRunning),
            Err(BridgeError::Unavailable) => {}
            Err(BridgeError::Unauthorized) => return Err(BridgeError::PortInUse),
            Err(error) => return Err(error),
        }

        let executable = paths::daemon_path(self.os, self.environment.as_ref())
            .filter(|path| path.is_file())
            .ok_or(BridgeError::MissingDaemon)?;
        if !self.start_through_service_manager() {
            spawn_detached(&executable).map_err(|_| BridgeError::LaunchFailed)?;
        }
        wait_for_daemon(|| self.fetch_status(), START_WAIT)
    }

    /// Where the installer registered a service, start that: it restarts the tracker after an update
    /// and keeps it outside the app's process tree. A custom data folder is not what it would use.
    fn start_through_service_manager(&self) -> bool {
        if self.environment.value("PARALLAX_DIR").is_some() {
            return false;
        }
        service_start(self.os).is_some_and(|(program, args)| {
            Command::new(program)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
    }

    /// A call about proof requests. `body` is its content type and bytes. Returns the status and the body, whatever
    /// the status, which the caller reads.
    pub fn proof(
        &self,
        post: bool,
        path: &str,
        body: Option<(&str, &[u8])>,
    ) -> Result<(u16, Vec<u8>), BridgeError> {
        let method = if post { Method::POST } else { Method::GET };
        // Sending and taking back have nothing to say, but a POST without a body goes out with neither a length nor a
        // type, and the tracker refuses that.
        let body = body.or(post.then_some(("application/json", &[])));
        let response = self.send(method, path, body, PROOF_TIMEOUT)?;
        Ok((response.status.as_u16(), response.body))
    }

    fn mutate(&self, path: &str, body: Option<&[u8]>) -> Result<DaemonStatus, BridgeError> {
        let response = self.request(Method::POST, path, body)?;
        ensure_success(response.status).map_err(|error| match response.status.as_u16() {
            500 => BridgeError::NotSaved,
            503 => BridgeError::NotConfirmed,
            _ => error,
        })?;
        // The change was accepted. Failing to read it back must not report the command as failed.
        Ok(self.observe())
    }

    fn fetch_status(&self) -> Result<DaemonStatus, BridgeError> {
        let response = self.request(Method::GET, "/v1/status", None)?;
        ensure_success(response.status)?;
        let wire: DaemonWireStatus =
            serde_json::from_slice(&response.body).map_err(|_| BridgeError::InvalidStatus)?;
        Ok(wire.into_public(self.installed()))
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<&[u8]>,
    ) -> Result<HttpResponse, BridgeError> {
        let body = body.map(|body| ("application/json", body));
        self.send(method, path, body, REQUEST_TIMEOUT)
    }

    fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<(&str, &[u8])>,
        timeout: Duration,
    ) -> Result<HttpResponse, BridgeError> {
        let secret = self.read_secret()?;
        let client = http_client()?;
        let url = |path: &str| format!("http://127.0.0.1:{}{path}", self.port);

        // The secret is never sent: whatever has the port first shows it knows it, then the call is signed.
        let client_nonce = uuid::Uuid::new_v4().simple().to_string();
        let hello = client
            .get(url(local_auth::CHALLENGE_PATH))
            .header("Connection", "close")
            .header(local_auth::CLIENT_NONCE_HEADER, &client_nonce)
            .send()
            .map_err(|_| BridgeError::Unavailable)?;
        let hello = read_response(hello)?;
        if hello.status == StatusCode::NOT_FOUND {
            return Err(BridgeError::Outdated);
        }
        ensure_success(hello.status)?;
        let secret = secret.ok_or(BridgeError::Unauthorized)?;
        let hello: Challenge =
            serde_json::from_slice(&hello.body).map_err(|_| BridgeError::Unauthorized)?;
        let proven = local_auth::well_formed_nonce(&hello.nonce)
            && local_auth::same(
                &hello.proof,
                &local_auth::server_proof(&secret, &client_nonce, &hello.nonce),
            );
        if !proven {
            return Err(BridgeError::Unauthorized);
        }

        let exchange = Exchange {
            nonce: &hello.nonce,
            client_nonce: &client_nonce,
        };
        let bytes = body.map(|(_, bytes)| bytes).unwrap_or_default();
        let signature = exchange.sign(&secret, method.as_str(), path, bytes);
        let mut builder = client
            .request(method.clone(), url(path))
            .header("Connection", "close")
            .timeout(timeout)
            .header(local_auth::NONCE_HEADER, &hello.nonce)
            .header(local_auth::CLIENT_NONCE_HEADER, &client_nonce)
            .header(local_auth::AUTH_HEADER, signature);
        // Says this is a program on this computer, which a web page can't send without a preflight the tracker refuses.
        builder = builder.header(CLIENT_HEADER, "cli");
        if method == Method::POST {
            if let Some((content_type, body)) = body {
                builder = builder
                    .header(CONTENT_TYPE, content_type)
                    .body(body.to_vec());
            }
        }

        // All request construction inputs above are fixed or validated. A send failure therefore
        // means the loopback API could not complete an HTTP exchange (including an early close).
        let response = builder.send().map_err(|_| BridgeError::Unavailable)?;
        let response = read_response(response)?;
        // A success that is not signed back is not the tracker's.
        let signed = response.proof.as_deref().is_some_and(|proof| {
            let expected = exchange.reply_proof(&secret, response.status.as_u16(), &response.body);
            local_auth::same(proof, &expected)
        });
        if response.status.is_success() && !signed {
            return Err(BridgeError::Unauthorized);
        }
        Ok(response)
    }

    fn read_secret(&self) -> Result<Option<String>, BridgeError> {
        let path: PathBuf =
            paths::data_dir_for(self.os, self.environment.as_ref()).join(LOCAL_SECRET);
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(BridgeError::SecretRead),
        };
        let secret = String::from_utf8(bytes).map_err(|_| BridgeError::InvalidSecret)?;
        let secret = secret.trim().to_owned();
        if secret.chars().any(char::is_control) {
            return Err(BridgeError::InvalidSecret);
        }
        if secret.is_empty() {
            Ok(None)
        } else {
            Ok(Some(secret))
        }
    }
}

/// The names the installer registers (tracker/crates/core/src/paths.rs). Windows uses a Run key,
/// which cannot be asked to start anything, so the program is started directly there.
pub(super) fn service_start(
    os: OperatingSystem,
) -> Option<(&'static str, &'static [&'static str])> {
    match os {
        OperatingSystem::Linux => Some(("systemctl", &["--user", "start", "parallaxd.service"])),
        OperatingSystem::MacOS => Some(("launchctl", &["start", "dev.parallax.parallaxd"])),
        OperatingSystem::Windows => None,
    }
}

/// Starts a program that keeps running when this app closes, crashes or is killed.
pub(super) fn spawn_detached(executable: &Path) -> std::io::Result<()> {
    let mut command = Command::new(executable);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    let mut child = {
        use std::os::unix::process::CommandExt;
        command.process_group(0).spawn()?
    };
    #[cfg(windows)]
    let mut child = {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const ERROR_ACCESS_DENIED: i32 = 5;
        let flags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW;
        // Some launchers put the app in a job object that ends every member with it.
        match command
            .creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB)
            .spawn()
        {
            // The job does not allow leaving it.
            Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED) => {
                command.creation_flags(flags).spawn()?
            }
            result => result?,
        }
    };
    // Collect the exit status so an early exit does not linger as a zombie.
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub(super) fn wait_for_daemon(
    mut fetch: impl FnMut() -> Result<DaemonStatus, BridgeError>,
    wait: Duration,
) -> Result<DaemonStatus, BridgeError> {
    let deadline = Instant::now() + wait;
    let mut saw_unauthorized = false;
    loop {
        match fetch() {
            Ok(status) => return Ok(status),
            Err(BridgeError::Unavailable) => {}
            Err(BridgeError::Unauthorized) => saw_unauthorized = true,
            Err(error) => return Err(error),
        }
        if Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(if saw_unauthorized {
        BridgeError::PortInUse
    } else {
        BridgeError::LaunchUnconfirmed
    })
}

fn read_response(response: Response) -> Result<HttpResponse, BridgeError> {
    let status = response.status();
    let proof = response
        .headers()
        .get(local_auth::PROOF_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    response
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::TimedOut
            | std::io::ErrorKind::WouldBlock
            | std::io::ErrorKind::ConnectionAborted
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::BrokenPipe
            | std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::NotConnected => BridgeError::Unavailable,
            _ => BridgeError::UnexpectedResponse,
        })?;
    if body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(BridgeError::UnexpectedResponse);
    }
    Ok(HttpResponse {
        status,
        body,
        proof,
    })
}

fn ensure_success(status: StatusCode) -> Result<(), BridgeError> {
    if status.is_success() {
        return Ok(());
    }
    Err(match status.as_u16() {
        401 => BridgeError::Unauthorized,
        403 => BridgeError::Forbidden,
        409 => BridgeError::Conflict,
        _ => BridgeError::UnexpectedResponse,
    })
}
