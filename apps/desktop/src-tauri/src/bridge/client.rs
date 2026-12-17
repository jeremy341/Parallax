use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use reqwest::blocking::{Client as HttpClient, Response};
use reqwest::header::{HeaderValue, CONTENT_TYPE};
use reqwest::{Method, StatusCode};

use super::paths::{self, Environment, OperatingSystem, ProcessEnvironment};
use super::types::{DaemonStatus, DaemonWireStatus};

const API_PORT: u16 = 24826;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(400);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_RESPONSE_BYTES: u64 = 256 * 1024;
const START_WAIT: Duration = Duration::from_secs(5);
const LOCAL_SECRET: &str = "local-api.secret";
const SECRET_HEADER: &str = "X-Parallax-Secret";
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
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Unavailable => "The Parallax daemon is not reachable.",
            Self::SecretRead => "The Parallax daemon API secret could not be read.",
            Self::InvalidSecret => "The Parallax daemon API secret is invalid.",
            Self::Unauthorized => "The Parallax daemon rejected its local API secret.",
            Self::Forbidden => "The Parallax daemon refused that command.",
            Self::Conflict => "Turn tracking on before pausing or resuming.",
            Self::UnexpectedResponse => "The Parallax daemon returned an unexpected response.",
            Self::InvalidStatus => "The Parallax daemon returned invalid status data.",
            Self::ClientInitialization => "The local daemon client could not be initialized.",
            Self::InvalidPauseDuration => "Pause duration must be half_hour, hour, or tomorrow.",
            Self::MissingDaemon => "Parallax daemon is not installed.",
            Self::AlreadyRunning => "Parallax daemon is already running.",
            Self::PortInUse => "Another service is already listening on the Parallax daemon port.",
            Self::LaunchFailed => "Could not start the Parallax daemon.",
        };
        formatter.write_str(message)
    }
}

pub(super) struct BridgeClient {
    environment: Arc<dyn Environment>,
    os: OperatingSystem,
    port: u16,
}

struct HttpResponse {
    status: StatusCode,
    body: Vec<u8>,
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
        let mut command = Command::new(executable);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        command.spawn().map_err(|_| BridgeError::LaunchFailed)?;

        let deadline = Instant::now() + START_WAIT;
        let mut saw_unauthorized = false;
        while Instant::now() < deadline {
            match self.fetch_status() {
                Ok(status) => return Ok(status),
                Err(BridgeError::Unavailable) => {}
                Err(BridgeError::Unauthorized) => saw_unauthorized = true,
                Err(error) => return Err(error),
            }
            thread::sleep(Duration::from_millis(100));
        }
        if saw_unauthorized {
            return Err(BridgeError::PortInUse);
        }
        Ok(DaemonStatus::unavailable(self.installed()))
    }

    fn mutate(&self, path: &str, body: Option<&[u8]>) -> Result<DaemonStatus, BridgeError> {
        let response = self.request(Method::POST, path, body)?;
        ensure_success(response.status)?;
        self.status()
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
        let secret = self.read_secret()?;
        let client = HttpClient::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|_| BridgeError::ClientInitialization)?;

        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut builder = client
            .request(method.clone(), url)
            .header("Connection", "close");
        if let Some(secret) = secret.as_deref() {
            let header = HeaderValue::from_bytes(secret.as_bytes())
                .map_err(|_| BridgeError::InvalidSecret)?;
            builder = builder.header(SECRET_HEADER, header);
        }
        if method == Method::POST {
            builder = builder.header(CLIENT_HEADER, "cli");
            if let Some(body) = body {
                builder = builder
                    .header(CONTENT_TYPE, "application/json")
                    .body(body.to_vec());
            }
        }

        // All request construction inputs above are fixed or validated. A send failure therefore
        // means the loopback API could not complete an HTTP exchange (including an early close).
        let response = builder.send().map_err(|_| BridgeError::Unavailable)?;
        read_response(response)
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
        if secret.is_empty() {
            Ok(None)
        } else {
            Ok(Some(secret))
        }
    }
}

fn read_response(response: Response) -> Result<HttpResponse, BridgeError> {
    let status = response.status();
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
    Ok(HttpResponse { status, body })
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
