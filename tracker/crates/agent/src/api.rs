//! Requests are checked before their body is read: `Host` must be ours (DNS rebinding), `Origin` must be a
//! browser-extension origin, and mutating CLI calls need `X-Parallax-Client: cli` plus a signature with this run's local
//! API secret (`parallax_core::local_auth`), which a web page can't send without a preflight we refuse.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Local;
use parallax_core::health;
use parallax_core::local_auth::{self, Exchange};
use parallax_core::project::project_of;
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::api_proof::{self, Proof};
use crate::browser::{BrowserState, Tab};
use crate::diag::diag;
use crate::evidence;
use crate::exclusions::Excluded;
use crate::programs;
use crate::relay::{Entry, Relay};
use crate::screen::{self, Salt};
use crate::sessions::Sessions;
use crate::shadow::Shadow;
use crate::status::{self, Shared, Signin, Status};
use crate::tray::pause::Pause;
use crate::wakatime::Via;
use crate::{now, platform, ports, wakatime, Msg};
use parallax_core::event::{Category, Class, Event, Kind, Place, TextBlock, TEXT_KEY_LEN};

const MAX_BODY: usize = 16 * 1024;
const MAX_HEARTBEAT_BODY: usize = 1024 * 1024;
const WORKERS: usize = 4;
const RETRY: Duration = Duration::from_secs(60);
const MAX_PAUSE_MINUTES: u32 = 24 * 60;
const MAX_IN_FLIGHT: usize = 32;
const SECRET_FILE: &str = "local-api.secret";
/// How long a nonce from the challenge can be signed with.
const NONCE_TTL: Duration = Duration::from_secs(30);
/// Extension origin IDs we accept. Chrome Web Store ID is pending publish; keep this list as the single source.
const ALLOWED_EXTENSION_IDS: &[&str] = &[
    // Firefox AMO / manifest.firefox.json browser_specific_settings.gecko.id
    "parallax@parallax.example",
];
#[cfg(test)]
const TEST_EXTENSION_IDS: &[&str] = &["abcdefghijklmnopabcdefghijklmnop"];
const EXTENSION_SCHEMES: &[&str] = &[
    "chrome-extension://",
    "moz-extension://",
    "safari-web-extension://",
];

type PortProject = Box<dyn Fn(u16) -> Option<String> + Send + Sync>;
type EditorKey = Box<dyn Fn() -> Option<String> + Send + Sync>;
type PassOn = Box<dyn Fn(Entry) + Send + Sync>;

pub struct Ctx {
    hosts: [String; 2],
    local_only: bool,
    secret: String,
    started: Instant,
    /// Nonces signed with in the last `NONCE_TTL`: each counts once.
    used_nonces: Mutex<HashMap<String, Instant>>,
    status: Shared,
    browser: Arc<BrowserState>,
    excluded: Arc<Excluded>,
    msgs: Sender<Msg>,
    port_project: PortProject,
    editor_key: EditorKey,
    pass_on: PassOn,
    shadow: Arc<Shadow>,
    sessions: Arc<Sessions>,
    proof: Proof,
    /// Whether parallaxd has the port, which another account's parallaxd may hold instead.
    bound: Arc<AtomicBool>,
    in_flight: AtomicUsize,
    extension_seen: Mutex<Option<Instant>>,
    plugin_heard: evidence::Heard,
    salt: Salt,
    programs: Option<Arc<programs::Kept>>,
    data: PathBuf,
}

/// What the WakaTime calls need besides the editor key.
pub struct Wakatime {
    pub shadow: Arc<Shadow>,
    pub sessions: Arc<Sessions>,
    pub bound: Arc<AtomicBool>,
}

impl Ctx {
    pub fn new(
        port: u16,
        data: PathBuf,
        status: Shared,
        browser: Arc<BrowserState>,
        excluded: Arc<Excluded>,
        msgs: Sender<Msg>,
        relay: Option<Arc<Relay>>,
        waka: Wakatime,
    ) -> Ctx {
        let local_only = relay.is_none();
        status::set(&status, |s| s.local_only = local_only);
        let for_ports = excluded.clone();
        let secret = new_secret(&data);
        let proof = Proof::new(Some(data.clone()));
        let salt = Salt::new(Some(data.clone()));
        let data_dir = data.clone();
        let mut ctx = Ctx::with_lookups(
            port,
            secret,
            status,
            browser,
            excluded,
            msgs,
            Box::new(move |port| project_for_port(&for_ports, port)),
            Box::new(move || parallax_core::wakatime::state(&data).map(|s| s.key)),
            Box::new(move |entry| {
                if let Some(relay) = &relay {
                    relay.push(entry);
                }
            }),
            waka,
        );
        ctx.local_only = local_only;
        ctx.proof = proof;
        ctx.salt = salt;
        ctx.data = data_dir;
        ctx
    }

    fn with_lookups(
        port: u16,
        secret: String,
        status: Shared,
        browser: Arc<BrowserState>,
        excluded: Arc<Excluded>,
        msgs: Sender<Msg>,
        port_project: PortProject,
        editor_key: EditorKey,
        pass_on: PassOn,
        waka: Wakatime,
    ) -> Ctx {
        Ctx {
            hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
            local_only: false,
            secret,
            started: Instant::now(),
            used_nonces: Mutex::new(HashMap::new()),
            status,
            browser,
            excluded,
            msgs,
            port_project,
            editor_key,
            pass_on,
            shadow: waka.shadow,
            sessions: waka.sessions,
            proof: Proof::new(None),
            bound: waka.bound,
            in_flight: AtomicUsize::new(0),
            extension_seen: Mutex::new(None),
            plugin_heard: Default::default(),
            salt: Salt::new(None),
            programs: None,
            data: PathBuf::new(),
        }
    }

    pub fn with_programs(mut self, kept: Arc<programs::Kept>) -> Ctx {
        self.programs = Some(kept);
        self
    }

    fn host_ok(&self, host: Option<&str>) -> bool {
        host.is_some_and(|h| self.hosts.iter().any(|ok| ok.eq_ignore_ascii_case(h)))
    }

    fn mark_extension_seen(&self) {
        if let Ok(mut seen) = self.extension_seen.lock() {
            *seen = Some(Instant::now());
        }
    }

    fn extension_seen_secs_ago(&self) -> Option<u64> {
        self.extension_seen
            .lock()
            .ok()?
            .map(|at| at.elapsed().as_secs())
    }

    /// A nonce only this run can have made, which carries when it was made: nothing is kept for one never signed with.
    fn new_nonce(&self) -> Option<String> {
        let random = parallax_core::loopback::random_state().ok()?;
        let at = self.started.elapsed().as_millis().to_string();
        let tag = local_auth::mac(&self.secret, &["nonce", &at, &random]);
        Some(format!("{at}.{random}.{tag}"))
    }

    fn our_nonce(&self, nonce: &str) -> Option<()> {
        let (at, rest) = nonce.split_once('.')?;
        let (random, tag) = rest.split_once('.')?;
        if !local_auth::same(tag, &local_auth::mac(&self.secret, &["nonce", at, random])) {
            return None;
        }
        let age = self.started.elapsed().as_millis().checked_sub(at.parse().ok()?)?;
        (age <= NONCE_TTL.as_millis()).then_some(())
    }

    /// Checks a call's signature, from the headers alone: the body's digest it names is compared once the body is read.
    fn signed(&self, method: &str, path: &str, nonce: Option<&str>, client_nonce: Option<&str>, auth: Option<&str>) -> Option<Signed> {
        let (nonce, client_nonce) = (nonce?, client_nonce.filter(|n| local_auth::well_formed_nonce(n))?);
        let (body, given) = auth?.split_once('.')?;
        if self.secret.is_empty() || !local_auth::well_formed_nonce(nonce) {
            return None;
        }
        self.our_nonce(nonce)?;
        let exchange = Exchange { nonce, client_nonce };
        if !local_auth::same(given, &exchange.request_mac(&self.secret, method, path, body)) {
            return None;
        }
        let mut used = self.used_nonces.lock().ok()?;
        used.retain(|_, at| at.elapsed() <= NONCE_TTL);
        used.insert(nonce.to_string(), Instant::now()).is_none().then(|| Signed {
            nonce: nonce.to_string(),
            client_nonce: client_nonce.to_string(),
            body: body.to_string(),
        })
    }
}

/// A call whose signature checked out.
struct Signed {
    nonce: String,
    client_nonce: String,
    /// The digest its body has to have.
    body: String,
}

fn local_api_secret_path(dir: &Path) -> PathBuf {
    dir.join(SECRET_FILE)
}

/// A new secret for this run, so one that got out stops working. Empty when none could be made: then nothing is signed.
fn new_secret(dir: &Path) -> String {
    let secret = match parallax_core::wakatime::new_key() {
        Ok(secret) => secret,
        Err(e) => {
            diag!("parallaxd: no local API secret, the parallax command and the app can't reach this run: {e}");
            return String::new();
        }
    };
    let path = local_api_secret_path(dir);
    if let Err(e) = parallax_core::account::atomic_write_private(&path, secret.as_bytes()) {
        diag!(
            "parallaxd: could not persist local API secret to {}: {e}",
            path.display()
        );
    }
    secret
}

fn project_for_port(excluded: &Excluded, port: u16) -> Option<String> {
    let pid = ports::listener_pid(port)?;
    let cwd = platform::process_cwd(pid).filter(|c| !excluded.covers(c))?;
    project_of(&cwd).map(|project| project.id)
}

pub fn spawn(ctx: Ctx, port: u16) {
    let ctx = Arc::new(ctx);
    thread::spawn(move || serve_forever(("127.0.0.1", port), &ctx, RETRY));
}

fn serve_forever(addr: (&str, u16), ctx: &Arc<Ctx>, retry: Duration) {
    loop {
        match Server::http(addr) {
            Ok(server) => {
                diag!("parallaxd: local API listening");
                ctx.bound.store(true, Ordering::Relaxed);
                serve(Arc::new(server), ctx);
                ctx.bound.store(false, Ordering::Relaxed);
                diag!("parallaxd: local API stopped, rebinding");
            }
            // The data folder's lock keeps a second parallaxd of this account out, so whatever has the port is not this
            // one and is told nothing.
            Err(e) => {
                diag!("parallaxd: local API port {} is held by something that is not this parallaxd; not retrying silently ({e})", addr.1);
                ctx.bound.store(false, Ordering::Relaxed);
                return;
            }
        }
        thread::sleep(retry);
    }
}

fn serve(server: Arc<Server>, ctx: &Arc<Ctx>) {
    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (server, ctx) = (server.clone(), ctx.clone());
            thread::spawn(move || {
                while let Ok(request) = server.recv() {
                    handle_request(&ctx, request);
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
}

enum ReadBodyError {
    TooLarge,
    Read,
}

fn read_body<R: Read>(reader: R, limit: usize, out: &mut Vec<u8>) -> Result<(), ReadBodyError> {
    let mut buf = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| ReadBodyError::Read)?;
    if buf.len() > limit {
        return Err(ReadBodyError::TooLarge);
    }
    *out = buf;
    Ok(())
}

fn handle_request(ctx: &Ctx, mut request: Request) {
    let prev = ctx.in_flight.fetch_add(1, Ordering::SeqCst);
    if prev >= MAX_IN_FLIGHT {
        ctx.in_flight.fetch_sub(1, Ordering::SeqCst);
        let _ = request.respond(Resp::error(503, "too many requests").into_response());
        return;
    }
    let resp = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        handle_request_inner(ctx, &mut request)
    }))
    .unwrap_or_else(|_| Resp::error(500, "internal error"));
    ctx.in_flight.fetch_sub(1, Ordering::SeqCst);
    let _ = request.respond(resp.into_response());
}

fn handle_request_inner(ctx: &Ctx, request: &mut Request) -> Resp {
    let method = match request.method() {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Options => "OPTIONS",
        _ => "",
    };
    let url = request.url().to_string();
    let (host, origin) = (header(request, "Host"), header(request, "Origin"));
    let (client, content_type) = (
        header(request, "X-Parallax-Client"),
        header(request, "Content-Type"),
    );
    let (authorization, user_agent) = (
        header(request, "Authorization"),
        header(request, "User-Agent"),
    );
    let (machine_name, timezone) = (
        header(request, "X-Machine-Name"),
        header(request, "Timezone"),
    );
    let client_nonce = header(request, local_auth::CLIENT_NONCE_HEADER);
    let signed = ctx.signed(
        method,
        &url,
        header(request, local_auth::NONCE_HEADER).as_deref(),
        client_nonce.as_deref(),
        header(request, local_auth::AUTH_HEADER).as_deref(),
    );
    let req = Req {
        method,
        path: &url,
        host: host.as_deref(),
        origin: origin.as_deref(),
        client: client.as_deref(),
        content_type: content_type.as_deref(),
        authorization: authorization.as_deref(),
        user_agent: user_agent.as_deref(),
        machine_name: machine_name.as_deref(),
        timezone: timezone.as_deref(),
        authed: signed.is_some(),
        client_nonce: client_nonce.as_deref(),
        length: request.body_length(),
    };
    let mut resp = match check(ctx, &req) {
        Err(resp) => resp,
        Ok(route) => {
            let mut body = Vec::new();
            let limit = route.max_body();
            let read = match route {
                Route::Tab
                | Route::Text
                | Route::Pause
                | Route::Resume
                | Route::Tracking
                | Route::WindowKinds
                | Route::SetPrograms
                | Route::DeletePrograms
                | Route::Heartbeats
                | Route::Shadow
                | Route::Evidence
                | Route::FolderFigures
                | Route::Proof(_) => read_body(request.as_reader(), limit, &mut body),
                _ => Ok(()),
            };
            let cors = origin
                .as_deref()
                .and_then(extension_origin)
                .map(str::to_string);
            match read {
                Ok(()) if signed.as_ref().is_some_and(|s| !local_auth::same(&s.body, &local_auth::digest(&body))) => {
                    Resp::error(401, "the body is not the one that was signed").with_cors(cors)
                }
                Ok(()) if body.len() <= limit => dispatch(ctx, &req, route, &body).with_cors(cors),
                Ok(()) => Resp::error(413, "body too large").with_cors(cors),
                Err(ReadBodyError::TooLarge) => Resp::error(413, "body too large").with_cors(cors),
                Err(ReadBodyError::Read) => Resp::error(400, "could not read body").with_cors(cors),
            }
        }
    };
    if let Some(s) = &signed {
        let exchange = Exchange { nonce: &s.nonce, client_nonce: &s.client_nonce };
        resp.proof = Some(exchange.reply_proof(&ctx.secret, resp.status, resp.body.as_bytes()));
    }
    resp
}

#[derive(Clone, Copy)]
struct Req<'a> {
    method: &'a str,
    path: &'a str,
    host: Option<&'a str>,
    origin: Option<&'a str>,
    client: Option<&'a str>,
    content_type: Option<&'a str>,
    authorization: Option<&'a str>,
    user_agent: Option<&'a str>,
    machine_name: Option<&'a str>,
    timezone: Option<&'a str>,
    /// The call was signed with this run's secret.
    authed: bool,
    client_nonce: Option<&'a str>,
    length: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    Challenge,
    Status,
    Tab,
    Text,
    Pause,
    Resume,
    Tracking,
    WindowKinds,
    /// The programs kept on this computer: read, switched and deleted.
    Programs,
    SetPrograms,
    DeletePrograms,
    Heartbeats,
    Shadow,
    Today,
    /// Today's time and top projects, for the extension's popup and the command.
    Figures,
    /// The same, with one folder's project: for the editor plugin.
    FolderFigures,
    /// Whether time is being counted (`parallax_core::health`).
    Health,
    Evidence,
    Preflight,
    Proof(api_proof::Call),
}

impl Route {
    fn max_body(self) -> usize {
        match self {
            Route::Heartbeats | Route::Shadow => MAX_HEARTBEAT_BODY,
            Route::Proof(api_proof::Call::Picture { .. }) => api_proof::PICTURE_BYTES,
            _ => MAX_BODY,
        }
    }
}

struct Resp {
    status: u16,
    body: String,
    cors: Option<String>,
    allow: Option<&'static str>,
    proof: Option<String>,
}

impl Resp {
    fn json(status: u16, value: &impl Serialize) -> Resp {
        let body = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
        Resp {
            status,
            body,
            cors: None,
            allow: None,
            proof: None,
        }
    }

    fn error(status: u16, message: &str) -> Resp {
        Resp::json(status, &serde_json::json!({ "error": message }))
    }

    fn with_cors(mut self, origin: Option<String>) -> Resp {
        self.cors = origin;
        self
    }

    fn into_response(self) -> Response<std::io::Cursor<Vec<u8>>> {
        let mut r = Response::from_string(self.body).with_status_code(self.status);
        let mut add = |name: &str, value: &str| {
            if let Ok(h) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
                r.add_header(h);
            }
        };
        add("Content-Type", "application/json");
        add("Cache-Control", "no-store");
        add("X-Content-Type-Options", "nosniff");
        if let Some(allow) = self.allow {
            add("Allow", allow);
        }
        if let Some(proof) = &self.proof {
            add(local_auth::PROOF_HEADER, proof);
        }
        if let Some(origin) = &self.cors {
            add("Access-Control-Allow-Origin", origin);
            add("Vary", "Origin");
            if self.status == 204 {
                add("Access-Control-Allow-Methods", "GET, POST");
                add(
                    "Access-Control-Allow-Headers",
                    "Content-Type, X-Parallax-Extension-Version",
                );
                add("Access-Control-Max-Age", "600");
            }
        }
        r
    }
}

fn extension_origin(origin: &str) -> Option<&str> {
    let id = EXTENSION_SCHEMES
        .iter()
        .find_map(|s| origin.strip_prefix(s))?;
    let well_formed = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    if !well_formed {
        return None;
    }
    let allowed = ALLOWED_EXTENSION_IDS.iter().any(|ok| ok == &id);
    #[cfg(test)]
    let allowed = allowed || TEST_EXTENSION_IDS.iter().any(|ok| ok == &id);
    allowed.then_some(origin)
}

fn is_json(content_type: &str) -> bool {
    let (essence, _) = content_type.split_once(';').unwrap_or((content_type, ""));
    essence.trim().eq_ignore_ascii_case("application/json")
}

fn check(ctx: &Ctx, req: &Req) -> Result<Route, Resp> {
    if !ctx.host_ok(req.host) {
        return Err(Resp::error(403, "unexpected Host"));
    }
    let ext = req.origin.and_then(extension_origin);
    if req.origin.is_some() && ext.is_none() {
        return Err(Resp::error(403, "origin not allowed"));
    }
    let cors = ext.map(str::to_string);
    let fail = |status: u16, message: &str| Resp::error(status, message).with_cors(cors.clone());

    let path = req.path.split('?').next().unwrap_or_default();
    let (route, method) = match path {
        local_auth::CHALLENGE_PATH => (Route::Challenge, "GET"),
        "/v1/status" => (Route::Status, "GET"),
        "/v1/today" => (Route::Figures, "GET"),
        "/v1/health" => (Route::Health, "GET"),
        "/v1/today/folder" => (Route::FolderFigures, "POST"),
        "/v1/browser/tab" => (Route::Tab, "POST"),
        "/v1/browser/text" => (Route::Text, "POST"),
        "/v1/pause" => (Route::Pause, "POST"),
        "/v1/resume" => (Route::Resume, "POST"),
        "/v1/evidence" => (Route::Evidence, "POST"),
        "/v1/tracking" => (Route::Tracking, "POST"),
        "/v1/window-kinds" => (Route::WindowKinds, "POST"),
        "/v1/programs" => (Route::Programs, "GET"),
        "/v1/programs/setting" => (Route::SetPrograms, "POST"),
        "/v1/programs/delete" => (Route::DeletePrograms, "POST"),
        "/wakatime/v1/users/current/heartbeats" | "/wakatime/v1/users/current/heartbeats.bulk" => {
            (Route::Heartbeats, "POST")
        }
        "/wakatime/v1/users/current/statusbar/today" => (Route::Today, "GET"),
        "/shadow/v1/users/current/heartbeats" | "/shadow/v1/users/current/heartbeats.bulk" => {
            (Route::Shadow, "POST")
        }
        _ => match api_proof::route(path, req.method) {
            Some((call, method)) => (Route::Proof(call), method),
            None => return Err(fail(404, "not found")),
        },
    };
    let v1 = matches!(
        route,
        Route::Status | Route::Figures | Route::FolderFigures | Route::Health | Route::Tab | Route::Text | Route::Pause | Route::Resume | Route::Tracking | Route::WindowKinds | Route::Programs | Route::SetPrograms | Route::DeletePrograms | Route::Evidence | Route::Proof(_)
    );
    if route == Route::Challenge && req.origin.is_some() {
        return Err(fail(403, "this call is for the parallax CLI"));
    }
    if ctx.local_only
        && (req.origin.is_some()
            || !matches!(
                route,
                Route::Challenge | Route::Status | Route::Figures | Route::FolderFigures | Route::Health | Route::Pause | Route::Resume | Route::Tracking | Route::WindowKinds | Route::Programs | Route::SetPrograms | Route::DeletePrograms | Route::Evidence
            ))
    {
        return Err(Resp::error(404, "not found in local mode"));
    }
    if req.method == "OPTIONS" {
        return match ext {
            Some(_) if matches!(route, Route::Tab | Route::Text | Route::Status | Route::Figures) => Ok(Route::Preflight),
            _ => Err(fail(403, "preflight refused")),
        };
    }
    if req.method != method {
        let mut resp = fail(405, "method not allowed");
        resp.allow = Some(method);
        return Err(resp);
    }
    if v1 && !req.authed {
        // Extension auth with a per-install token is deferred; allow only extension-origin
        // status/today/tab/text requests without the secret, and never expose pairing codes to them.
        let ext_deferred = ext.is_some() && matches!(route, Route::Status | Route::Figures | Route::Tab | Route::Text);
        if !ext_deferred {
            return Err(fail(401, "local API secret required: the request has to be signed, so update this program"));
        }
    }
    match route {
        Route::Evidence if req.origin.is_some() => return Err(fail(403, "this call is for Parallax's editor plugin and command")),
        Route::Tab | Route::Text if ext.is_none() => return Err(fail(403, "extension origin required")),
        // Names folders of this computer.
        Route::Health if req.origin.is_some() || req.client != Some("cli") => {
            return Err(fail(403, "this call is for the parallax command and app"))
        }
        // Takes a folder's path, so only what holds the secret may ask.
        Route::FolderFigures if req.origin.is_some() || req.client != Some("cli") => {
            return Err(fail(403, "this call is for Parallax's editor plugin"))
        }
        // For the desktop app alone: an extension never reads or sends proof.
        Route::Proof(call) if req.origin.is_some() || (call != api_proof::Call::List && req.client != Some("cli")) => {
            return Err(fail(403, "this call is for the parallax app"))
        }
        Route::Pause | Route::Resume | Route::Tracking | Route::WindowKinds | Route::Programs | Route::SetPrograms | Route::DeletePrograms
            if req.origin.is_some() || req.client != Some("cli") || !req.authed =>
        {
            return Err(fail(403, "this call is for the parallax CLI"));
        }
        Route::Heartbeats | Route::Today | Route::Shadow if req.origin.is_some() => {
            return Err(fail(403, "this call is for WakaTime plugins"))
        }
        Route::Heartbeats | Route::Today if !key_ok(req, (ctx.editor_key)().as_deref()) => {
            return Err(fail(401, "unknown api key"))
        }
        Route::Shadow if !key_ok(req, Some(ctx.shadow.key())) => {
            return Err(fail(401, "unknown api key"))
        }
        _ => {}
    }
    if method == "POST" {
        if req.length.is_some_and(|n| n > route.max_body()) {
            return Err(fail(413, "body too large"));
        }
        if matches!(route, Route::Proof(api_proof::Call::Picture { .. })) {
            if req.content_type != Some("image/jpeg") {
                return Err(fail(415, "content type must be image/jpeg"));
            }
        } else if req.length != Some(0) && !req.content_type.is_some_and(is_json) {
            return Err(fail(415, "content type must be application/json"));
        }
    }
    Ok(route)
}

/// wakatime-cli sends the key as basic auth, other clients as a bearer token or an `api_key` parameter.
fn key_ok(req: &Req, key: Option<&str>) -> bool {
    let Some(key) = key else {
        return false;
    };
    let given = match req.authorization.and_then(|a| a.trim().split_once(' ')) {
        Some((scheme, value)) if scheme.eq_ignore_ascii_case("basic") => BASE64
            .decode(value.trim())
            .ok()
            .and_then(|b| String::from_utf8(b).ok()),
        Some((scheme, value)) if scheme.eq_ignore_ascii_case("bearer") => {
            Some(value.trim().to_string())
        }
        _ => req
            .path
            .split_once('?')
            .and_then(|(_, q)| q.split('&').find_map(|p| p.strip_prefix("api_key=")))
            .map(String::from),
    };
    given.is_some_and(|g| g.split(':').any(|part| part == key))
}

fn dispatch(ctx: &Ctx, req: &Req, route: Route, body: &[u8]) -> Resp {
    match route {
        Route::Preflight => Resp {
            status: 204,
            body: String::new(),
            cors: None,
            allow: None,
            proof: None,
        },
        Route::Challenge => challenge(ctx, req),
        Route::Proof(call) => {
            let (status, reply) = ctx.proof.answer(call, body);
            Resp::json(status, &reply)
        }
        Route::Status => status(ctx, req.authed),
        Route::Figures => figures(ctx, None),
        Route::Health => health_facts(ctx),
        Route::FolderFigures => folder_figures(ctx, body),
        Route::Tab => tab(ctx, body),
        Route::Text => page_text(ctx, body),
        Route::Pause => pause(ctx, body),
        Route::Resume => resume(ctx, body),
        Route::Tracking => set_tracking(ctx, body),
        Route::WindowKinds => set_window_kinds(ctx, body),
        Route::Programs => kept_programs(ctx, req.path),
        Route::SetPrograms => set_programs(ctx, body),
        Route::DeletePrograms => delete_programs(ctx),
        Route::Evidence => report_evidence(ctx, body),
        Route::Heartbeats => heartbeats(ctx, body, req, Via::Relay),
        Route::Shadow => heartbeats(ctx, body, req, Via::Shadow),
        Route::Today => Resp::json(
            200,
            &wakatime::today(ctx.status.read().map(|s| s.today_secs).unwrap_or(0.0)),
        ),
    }
}

/// Proves this is the parallaxd that wrote the secret, before a client signs anything with it.
fn challenge(ctx: &Ctx, req: &Req) -> Resp {
    let Some(client_nonce) = req.client_nonce.filter(|n| local_auth::well_formed_nonce(n)) else {
        return Resp::error(400, "a client nonce is needed");
    };
    match ctx.new_nonce().filter(|_| !ctx.secret.is_empty()) {
        Some(nonce) => {
            let proof = local_auth::server_proof(&ctx.secret, client_nonce, &nonce);
            Resp::json(200, &serde_json::json!({ "nonce": nonce, "proof": proof }))
        }
        None => Resp::error(503, "no local API secret"),
    }
}

#[derive(Serialize)]
struct StatusBody {
    #[serde(flatten)]
    status: Status,
    extension_seen_secs_ago: Option<u64>,
}

fn status(ctx: &Ctx, authed: bool) -> Resp {
    let Ok(mut status) = ctx.status.read().map(|s| s.clone()) else {
        return Resp::error(500, "status unavailable");
    };
    // Any installed extension can call us, and whoever approves a pairing code owns the device's
    // uploads, so the code is only shown to signed callers.
    if !authed {
        if let Signin::Waiting { code } = &mut status.signin {
            code.clear();
        }
    }
    Resp::json(
        200,
        &StatusBody {
            status,
            extension_seen_secs_ago: ctx.extension_seen_secs_ago(),
        },
    )
}

/// What can keep time from being counted, as facts and as sentences.
fn health_facts(ctx: &Ctx) -> Resp {
    let Ok(status) = ctx.status.read().map(|s| s.clone()) else {
        return Resp::error(500, "status unavailable");
    };
    let mut facts = health::from_log(&ctx.data, now());
    facts.clock_skew_secs = status.clock_skew_secs;
    facts.upload_error = status.upload_error.clone();
    let problems = health::problems(&facts);
    Resp::json(200, &serde_json::json!({ "problems": problems, "facts": facts }))
}

/// Today's time and the three projects with most of it. No excluded or hidden project is named.
fn figures(ctx: &Ctx, folder: Option<serde_json::Value>) -> Resp {
    let Ok(status) = ctx.status.read() else {
        return Resp::error(500, "status unavailable");
    };
    let projects: Vec<_> =
        status.today_public.iter().take(3).map(|(project, secs)| serde_json::json!({ "project": project, "secs": secs })).collect();
    let mut body = serde_json::json!({
        "secs": status.today_secs,
        "projects": projects,
        "paused_until": status.paused_until,
        "tracking_off": status.tracking_off,
    });
    if let Some(folder) = folder {
        body["folder"] = folder;
    }
    Resp::json(200, &body)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderReq {
    folder: PathBuf,
}

/// The same figures, with today's time for the project a folder belongs to. An excluded folder and a hidden project have
/// none.
fn folder_figures(ctx: &Ctx, body: &[u8]) -> Resp {
    let req: FolderReq = match parse(body) {
        Ok(req) => req,
        Err(resp) => return resp,
    };
    let readable = req.folder.is_absolute() && ctx.excluded.known() && !ctx.excluded.covers(&req.folder);
    let hidden = parallax_core::summary::private_projects(&ctx.data, &Default::default());
    let project = readable.then(|| project_of(&req.folder)).flatten().map(|p| p.id).filter(|id| !hidden.contains(id));
    let secs = project.as_ref().and_then(|p| ctx.status.read().ok()?.today.projects.get(&Some(p.clone())).copied());
    let folder = match project {
        Some(project) => serde_json::json!({ "project": project, "secs": secs.unwrap_or(0.0) }),
        None => serde_json::Value::Null,
    };
    figures(ctx, Some(folder))
}

fn parse<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, Resp> {
    serde_json::from_slice(body).map_err(|e| Resp::error(400, &format!("invalid body: {e}")))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Browser {
    Chrome,
    Edge,
    Brave,
    Vivaldi,
    Opera,
    Arc,
    Firefox,
}

impl Browser {
    fn family(self) -> &'static str {
        match self {
            Browser::Chrome => "chrome",
            Browser::Edge => "edge",
            Browser::Brave => "brave",
            Browser::Vivaldi => "vivaldi",
            Browser::Opera => "opera",
            Browser::Arc => "arc",
            Browser::Firefox => "firefox",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TabKind {
    Local,
    Docs,
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TabReport {
    browser: Browser,
    kind: TabKind,
    port: Option<u16>,
    /// What the site is for, by its host name, which stays in the browser. Sent only while /v1/status says
    /// `window_kinds`.
    category: Option<Category>,
}

fn tab(ctx: &Ctx, body: &[u8]) -> Resp {
    let report: TabReport = match parse(body) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if tracking_off(ctx) || !ctx.excluded.known() {
        return Resp::json(200, &serde_json::json!({}));
    }
    let tab = match resolve(ctx, &report) {
        Ok(t) => t,
        Err(message) => return Resp::error(400, message),
    };
    ctx.browser.report(report.browser.family(), tab);
    // A category from a newer extension that this version doesn't know is none.
    let on = ctx.status.read().is_ok_and(|s| s.window_kinds);
    ctx.browser.report_category(report.browser.family(), report.category.filter(|&c| on && c != Category::Unknown));
    ctx.mark_extension_seen();
    Resp::json(200, &serde_json::json!({}))
}

fn resolve(ctx: &Ctx, r: &TabReport) -> Result<Tab, &'static str> {
    let tab = |class, project| Tab { class, project };
    match (r.kind, r.port) {
        (TabKind::Local, Some(port)) if port != 0 => Ok(match (ctx.port_project)(port) {
            Some(id) => tab(Class::Testing, Some(id)),
            None => tab(Class::Other, None),
        }),
        (TabKind::Local, _) => Err("kind local needs a port"),
        (TabKind::Docs, None) => Ok(tab(Class::Docs, None)),
        (TabKind::Docs, Some(_)) => Err("a port is only for kind local"),
        (TabKind::Other, Some(_)) => Err("a port is only for kind local"),
        (TabKind::Other, None) => Ok(tab(Class::Other, None)),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextReport {
    browser: Browser,
    blocks: Vec<PageBlock>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageBlock {
    key: String,
    words: u32,
}

/// The parts of a docs page on screen. Taken only while that browser's tab is a docs page; anything else reads as none.
fn page_text(ctx: &Ctx, body: &[u8]) -> Resp {
    let report: TextReport = match parse(body) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let hex = |k: &str| k.len() == TEXT_KEY_LEN && k.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !report.blocks.iter().all(|b| hex(&b.key)) {
        return Resp::error(400, "a key is 16 lowercase hex digits");
    }
    if tracking_off(ctx) || !ctx.excluded.known() {
        return Resp::json(200, &serde_json::json!({}));
    }
    ctx.mark_extension_seen();
    if !ctx.salt.ready() {
        return Resp::json(200, &serde_json::json!({}));
    }
    let shown = if ctx.browser.docs(report.browser.family()) { report.blocks } else { Vec::new() };
    let keyed = shown.into_iter().filter_map(|b| Some(TextBlock { key: ctx.salt.page_block(&b.key)?, words: b.words }));
    let kind = Kind::ScreenText { place: Place::Docs, blocks: screen::bounded(keyed) };
    if ctx.msgs.send(Msg::Event(Event::new(now(), None, kind))).is_err() {
        return Resp::error(503, "recorder is not running");
    }
    Resp::json(200, &serde_json::json!({}))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PauseReq {
    minutes: Option<u32>,
    until: Option<String>,
}

fn tracking_off(ctx: &Ctx) -> bool {
    ctx.status.read().map_or(true, |s| s.tracking_off)
}

fn pause(ctx: &Ctx, body: &[u8]) -> Resp {
    if tracking_off(ctx) {
        return Resp::error(409, "tracking is off; run parallax tracking on first");
    }
    let req: PauseReq = match parse(body) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let until = match (req.minutes, req.until.as_deref()) {
        (Some(m), None) if (1..=MAX_PAUSE_MINUTES).contains(&m) => now() + f64::from(m) * 60.0,
        (Some(_), None) => return Resp::error(400, "minutes must be between 1 and 1440"),
        (None, Some("tomorrow")) => match Pause::Tomorrow.until(&Local::now()) {
            Some(t) => t,
            None => return Resp::error(500, "could not work out tomorrow"),
        },
        (None, Some(_)) => return Resp::error(400, "until must be \"tomorrow\""),
        _ => return Resp::error(400, "give either minutes or until"),
    };
    if ctx.msgs.send(Msg::Pause(until)).is_err() {
        return Resp::error(503, "recorder is not running");
    }
    status::set(&ctx.status, |s| s.paused_until = Some(until));
    Resp::json(200, &serde_json::json!({ "paused_until": until }))
}

fn resume(ctx: &Ctx, body: &[u8]) -> Resp {
    if tracking_off(ctx) {
        return Resp::error(409, "tracking is off; run parallax tracking on first");
    }
    if !body.is_empty()
        && !matches!(serde_json::from_slice::<serde_json::Value>(body), Ok(v) if v.as_object().is_some_and(|o| o.is_empty()))
    {
        return Resp::error(400, "resume takes no fields");
    }
    // Whether this computer had a pause of its own, so the caller can say what a resume without one still does.
    let local_pause = ctx.status.read().is_ok_and(|s| s.paused_until.is_some_and(|until| until > now()));
    if ctx.msgs.send(Msg::Resume).is_err() {
        return Resp::error(503, "recorder is not running");
    }
    status::set(&ctx.status, |s| s.paused_until = None);
    Resp::json(200, &serde_json::json!({ "local_pause": local_pause }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackingReq {
    enabled: bool,
}

fn set_tracking(ctx: &Ctx, body: &[u8]) -> Resp {
    let req: TrackingReq = match parse(body) {
        Ok(req) => req,
        Err(resp) => return resp,
    };
    let (reply, done) = std::sync::mpsc::sync_channel(1);
    if ctx
        .msgs
        .send(Msg::SetTracking(req.enabled, Some(reply)))
        .is_err()
    {
        return Resp::error(503, "recorder is not running");
    }
    match done.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => Resp::json(200, &serde_json::json!({ "enabled": req.enabled })),
        Ok(false) => Resp::error(
            500,
            "could not read or save the tracking setting; it was not changed",
        ),
        Err(_) => Resp::error(503, "recorder did not confirm; check parallax status"),
    }
}

fn set_window_kinds(ctx: &Ctx, body: &[u8]) -> Resp {
    let req: TrackingReq = match parse(body) {
        Ok(req) => req,
        Err(resp) => return resp,
    };
    let (reply, done) = std::sync::mpsc::sync_channel(1);
    if ctx.msgs.send(Msg::SetWindowKinds(req.enabled, reply)).is_err() {
        return Resp::error(503, "recorder is not running");
    }
    match done.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => Resp::json(200, &serde_json::json!({ "enabled": req.enabled })),
        Ok(false) => Resp::error(500, "could not save the setting; it was not changed"),
        Err(_) => Resp::error(503, "recorder did not confirm; check parallax status"),
    }
}

fn kept_programs(ctx: &Ctx, path: &str) -> Resp {
    let Some(kept) = &ctx.programs else { return Resp::error(503, "not running") };
    let asked = path.split_once('?').and_then(|(_, q)| q.split('&').find_map(|p| p.strip_prefix("date=")));
    let day = match asked.map(|d| d.parse::<chrono::NaiveDate>()) {
        Some(Ok(day)) => day,
        Some(Err(_)) => return Resp::error(400, "date must be YYYY-MM-DD"),
        None => chrono::Local::now().date_naive(),
    };
    Resp::json(200, &serde_json::json!({ "on": kept.setting.on(), "date": day.to_string(), "any": kept.any(), "rows": kept.day(day) }))
}

fn set_programs(ctx: &Ctx, body: &[u8]) -> Resp {
    let Some(kept) = &ctx.programs else { return Resp::error(503, "not running") };
    let req: TrackingReq = match parse(body) {
        Ok(req) => req,
        Err(resp) => return resp,
    };
    if kept.setting.set(req.enabled).is_err() {
        return Resp::error(500, "could not save the setting; it was not changed");
    }
    status::set(&ctx.status, |s| s.programs = req.enabled);
    Resp::json(200, &serde_json::json!({ "enabled": req.enabled }))
}

fn delete_programs(ctx: &Ctx) -> Resp {
    let Some(kept) = &ctx.programs else { return Resp::error(503, "not running") };
    match kept.delete() {
        Ok(()) => Resp::json(200, &serde_json::json!({})),
        Err(_) => Resp::error(500, "could not delete it"),
    }
}

fn oversize_json_array(body: &[u8], max: usize) -> bool {
    let mut i = 0;
    while i < body.len() && body[i].is_ascii_whitespace() {
        i += 1;
    }
    if body.get(i) != Some(&b'[') {
        return false;
    }
    i += 1;
    let mut depth: usize = 0;
    let mut in_str = false;
    let mut esc = false;
    let mut count: usize = 0;
    let mut started = false;
    while i < body.len() {
        let b = body[i];
        i += 1;
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'[' | b'{' => {
                if depth == 0 {
                    count += 1;
                    if count > max {
                        return true;
                    }
                }
                depth += 1;
                started = true;
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
            }
            b',' | b':' | b' ' | b'\n' | b'\r' | b'\t' => {}
            _ => {
                if depth == 0 && !started {
                    count += 1;
                    started = true;
                    if count > max {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// What the editor plugin and the command report. Answered the same whatever is kept, so a caller learns nothing about
/// what is excluded. The recorder drops it while paused.
fn report_evidence(ctx: &Ctx, body: &[u8]) -> Resp {
    let report: evidence::Report = match parse(body) {
        Ok(report) => report,
        Err(resp) => return resp,
    };
    if !ctx.excluded.known() {
        return Resp::error(503, "exclusions.json can't be read, so nothing is taken");
    }
    if tracking_off(ctx) {
        return Resp::json(200, &serde_json::json!({}));
    }
    if let Some(e) = evidence::event(report, &ctx.plugin_heard, &ctx.excluded.current(), &ctx.salt) {
        if ctx.msgs.send(Msg::Event(e)).is_err() {
            return Resp::error(503, "recorder is not running");
        }
    }
    Resp::json(200, &serde_json::json!({}))
}

/// The body to pass on without the heartbeats from excluded folders: as it came when none is, none when all are.
fn without_excluded(ctx: &Ctx, beats: &serde_json::Value, body: &[u8]) -> Option<Vec<u8>> {
    let ex = ctx.excluded.current();
    let excluded = |h: &serde_json::Value| wakatime::in_excluded_folder(h, |s| ctx.sessions.cwd(s), &ex);
    let serde_json::Value::Array(list) = beats else {
        return (!excluded(beats)).then(|| body.to_vec());
    };
    let kept: Vec<&serde_json::Value> = list.iter().filter(|h| !excluded(h)).collect();
    if kept.len() == list.len() {
        return Some(body.to_vec());
    }
    if kept.is_empty() {
        return None;
    }
    serde_json::to_vec(&kept).ok()
}

/// Answered even while tracking is paused and the recorder drops them: a plugin keeps heartbeats it got no
/// answer for and sends them again later. Relayed ones are passed on, and wakatime-cli just ran, so the shadow
/// runs too.
fn heartbeats(ctx: &Ctx, body: &[u8], req: &Req, via: Via) -> Resp {
    // Neither recorded nor passed on: the plugin keeps them and sends them again once the list can be read.
    if !ctx.excluded.known() {
        return Resp::error(503, "exclusions.json can't be read, so nothing is taken");
    }
    if oversize_json_array(body, wakatime::MAX_HEARTBEATS) {
        return Resp::error(400, "too many heartbeats");
    }
    let beats: serde_json::Value = match parse(body) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    if let serde_json::Value::Array(list) = &beats {
        if list.len() > wakatime::MAX_HEARTBEATS {
            return Resp::error(400, "too many heartbeats");
        }
    }
    let on = !tracking_off(ctx);
    let session = |s: &str| if on { ctx.sessions.cwd(s) } else { None };
    let project = |p: &std::path::Path| if on { project_of(p) } else { None };
    let (events, responses) = wakatime::heartbeats(
        &beats,
        req.user_agent,
        via,
        project,
        session,
        &ctx.excluded.current(),
    );
    if on {
        for mut e in events {
            ctx.plugin_heard.defer(&mut e);
            if ctx.msgs.send(Msg::Event(e)).is_err() {
                return Resp::error(503, "recorder is not running");
            }
        }
    }
    if via == Via::Shadow {
        return Resp::json(202, &serde_json::json!({ "responses": responses }));
    }
    if on {
        ctx.shadow.nudge(None);
    }
    let path = req.path.split('?').next().unwrap_or_default();
    if let Some(body) = without_excluded(ctx, &beats, body) {
        (ctx.pass_on)(Entry {
            bulk: path.ends_with(".bulk"),
            user_agent: req.user_agent.map(str::to_string),
            machine_name: req.machine_name.map(str::to_string),
            timezone: req.timezone.map(str::to_string),
            body,
        });
    }
    Resp::json(202, &serde_json::json!({ "responses": responses }))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{self, Receiver};

    use parallax_core::event::Kind;
    use serde_json::{json, Value};

    use super::*;

    const PORT: u16 = 24816;
    const EXT: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";
    const KEY: &str = "0b5f1c2d-3e4f-4a5b-8c6d-7e8f9a0b1c2d";
    const SECRET: &str = "test-local-api-secret";

    fn ctx() -> (Arc<Ctx>, Receiver<Msg>) {
        ctx_on(PORT)
    }

    fn ctx_on(port: u16) -> (Arc<Ctx>, Receiver<Msg>) {
        ctx_with(port, no_exclusions())
    }

    fn no_exclusions() -> Arc<Excluded> {
        Arc::new(Excluded::new(
            std::env::temp_dir().join(format!("parallax-api-none-{}", std::process::id())),
        ))
    }

    const SHADOW_KEY: &str = "5a1d0c2e-3f4a-4b5c-8d6e-7f8a9b0c1d2e";

    fn waka() -> Wakatime {
        Wakatime {
            shadow: Arc::new(Shadow::with_key(SHADOW_KEY.into())),
            sessions: Arc::new(Sessions::in_memory()),
            bound: Arc::new(AtomicBool::new(false)),
        }
    }

    fn ctx_with(port: u16, excluded: Arc<Excluded>) -> (Arc<Ctx>, Receiver<Msg>) {
        let (tx, rx) = mpsc::channel();
        let port_project: PortProject =
            Box::new(|port| (port == 3000).then(|| "o/app".to_string()));
        let ctx = Ctx::with_lookups(
            port,
            SECRET.to_string(),
            status::shared(),
            Arc::new(BrowserState::default()),
            excluded,
            tx,
            port_project,
            Box::new(|| Some(KEY.to_string())),
            Box::new(|_| {}),
            waka(),
        );
        (Arc::new(ctx), rx)
    }

    fn req<'a>(method: &'a str, path: &'a str) -> Req<'a> {
        Req {
            method,
            path,
            host: Some("127.0.0.1:24816"),
            origin: None,
            client: None,
            content_type: None,
            authorization: None,
            user_agent: None,
            machine_name: None,
            timezone: None,
            authed: false,
            client_nonce: None,
            length: Some(0),
        }
    }

    fn handle(ctx: &Ctx, r: &Req, body: &[u8]) -> Resp {
        let r = Req {
            length: Some(body.len()),
            ..*r
        };
        match check(ctx, &r) {
            Ok(route) => {
                let cors = r.origin.and_then(extension_origin).map(str::to_string);
                dispatch(ctx, &r, route, body).with_cors(cors)
            }
            Err(resp) => resp,
        }
    }

    fn json_of(resp: &Resp) -> Value {
        serde_json::from_str(&resp.body).unwrap_or(Value::Null)
    }

    fn post<'a>(path: &'a str, origin: Option<&'a str>, client: Option<&'a str>) -> Req<'a> {
        Req {
            origin,
            client,
            content_type: Some("application/json"),
            authed: client == Some("cli"),
            ..req("POST", path)
        }
    }

    fn authed<'a>(method: &'a str, path: &'a str) -> Req<'a> {
        Req {
            authed: true,
            ..req(method, path)
        }
    }

    #[test]
    fn tracking_toggle_is_cli_only_and_requires_the_recorder_to_confirm() {
        let (ctx, rx) = ctx();
        let body = br#"{"enabled":false}"#;
        for (call, expected) in [
            (post("/v1/tracking", None, None), 401),
            (post("/v1/tracking", Some(EXT), Some("cli")), 403),
            (
                post("/v1/tracking", Some("https://web.example"), Some("cli")),
                403,
            ),
        ] {
            assert_eq!(handle(&ctx, &call, body).status, expected);
        }
        let cli = post("/v1/tracking", None, Some("cli"));
        assert_eq!(handle(&ctx, &cli, br#"{"enabled":"off"}"#).status, 400);
        assert_eq!(
            handle(&ctx, &cli, br#"{"enabled":false,"ignored":true}"#).status,
            400
        );
        let store = ctx.status.clone();
        let recorder = thread::spawn(move || {
            let Msg::SetTracking(false, Some(reply)) = rx.recv().unwrap() else {
                panic!("expected Off")
            };
            status::set(&store, |s| s.tracking_off = true);
            reply.send(true).unwrap();
            let Msg::SetTracking(true, Some(reply)) = rx.recv().unwrap() else {
                panic!("expected On")
            };
            reply.send(false).unwrap();
        });
        assert_eq!(json_of(&handle(&ctx, &cli, body))["enabled"], false);
        assert_eq!(
            json_of(&handle(&ctx, &authed("GET", "/v1/status"), b""))["tracking_off"],
            true
        );
        assert_eq!(
            handle(&ctx, &post("/v1/resume", None, Some("cli")), b"{}").status,
            409
        );
        assert_eq!(handle(&ctx, &cli, br#"{"enabled":true}"#).status, 500);
        recorder.join().unwrap();
    }

    #[test]
    fn todays_figures_are_never_for_a_website_and_name_no_private_project() {
        let base = std::env::temp_dir().join(format!("parallax-api-figures-{}", std::process::id()));
        let (data, secret, open) = (base.join("data"), base.join("secret"), base.join("open"));
        for dir in [&data, &secret.join(".git"), &open.join(".git")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        parallax_core::exclude::add(&data, &secret).unwrap();
        let (mut ctx, _rx) = ctx_with(PORT, Arc::new(Excluded::new(data.clone())));
        Arc::get_mut(&mut ctx).unwrap().data = data;
        status::set(&ctx.status, |s| {
            s.today_secs = 600.0;
            s.today.projects.insert(Some("open".into()), 240.0);
            s.today.projects.insert(Some("secret".into()), 360.0);
            s.today_public = vec![("open".into(), 240.0), ("b".into(), 3.0), ("c".into(), 2.0), ("d".into(), 1.0)];
        });
        let web = Some("https://web.example");
        for (call, expected) in [
            (req("GET", "/v1/today"), 401),
            (Req { origin: web, ..req("GET", "/v1/today") }, 403),
            (Req { origin: web, authed: true, ..req("GET", "/v1/today") }, 403),
            (Req { origin: Some("chrome-extension://someoneelses"), ..req("GET", "/v1/today") }, 403),
            (Req { host: Some("web.example:24816"), ..authed("GET", "/v1/today") }, 403),
        ] {
            let resp = handle(&ctx, &call, b"");
            assert_eq!(resp.status, expected);
            assert!(!resp.body.contains("open"), "{}", resp.body);
        }
        let popup = handle(&ctx, &Req { origin: Some(EXT), ..req("GET", "/v1/today") }, b"");
        assert_eq!(popup.status, 200);
        let popup = json_of(&popup);
        assert_eq!(popup["secs"], 600.0);
        assert_eq!(popup["projects"].as_array().unwrap().len(), 3);
        assert_eq!(popup["projects"][0], json!({ "project": "open", "secs": 240.0 }));
        assert!(!popup.to_string().contains("secret"));
        assert!(!handle(&ctx, &authed("GET", "/v1/status"), b"").body.contains("open"), "status names no project");

        let ask = |dir: &Path| json!({ "folder": dir }).to_string().into_bytes();
        let cli = post("/v1/today/folder", None, Some("cli"));
        assert_eq!(json_of(&handle(&ctx, &cli, &ask(&open)))["folder"], json!({ "project": "open", "secs": 240.0 }));
        assert_eq!(json_of(&handle(&ctx, &cli, &ask(&secret)))["folder"], Value::Null);
        std::fs::write(ctx.data.join(parallax_core::summary::HIDDEN_FILE), r#"["open"]"#).unwrap();
        assert_eq!(json_of(&handle(&ctx, &cli, &ask(&open)))["folder"], Value::Null, "hidden on the account");
        assert_eq!(handle(&ctx, &post("/v1/today/folder", Some(EXT), Some("cli")), &ask(&open)).status, 403);
        assert_eq!(handle(&ctx, &post("/v1/today/folder", web, Some("cli")), &ask(&open)).status, 403);
        assert_eq!(handle(&ctx, &post("/v1/today/folder", None, None), &ask(&open)).status, 401);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn health_is_for_the_command_and_app_alone() {
        let data = std::env::temp_dir().join(format!("parallax-api-health-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        parallax_core::health::note_upload(&data, true, 100.0);
        let (mut ctx, _rx) = ctx();
        Arc::get_mut(&mut ctx).unwrap().data = data.clone();
        status::set(&ctx.status, |s| s.clock_skew_secs = Some(900.0));
        let cli = Req { client: Some("cli"), ..authed("GET", "/v1/health") };
        let resp = handle(&ctx, &cli, b"");
        assert_eq!(resp.status, 200, "{}", resp.body);
        let body = json_of(&resp);
        assert_eq!(body["facts"]["upload_failing_since"], 100.0);
        assert_eq!(body["problems"].as_array().unwrap().len(), 2, "{body}");
        for (call, expected) in [
            (req("GET", "/v1/health"), 401),
            (Req { origin: Some(EXT), ..req("GET", "/v1/health") }, 401),
            (Req { origin: Some(EXT), ..cli }, 403),
            (Req { origin: Some("https://web.example"), ..cli }, 403),
        ] {
            assert_eq!(handle(&ctx, &call, b"").status, expected);
        }
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn turning_parallax_off_still_passes_editor_requests_on_unchanged() {
        let (mut ctx, rx) = ctx();
        let (pass, upstream) = mpsc::channel();
        Arc::get_mut(&mut ctx).unwrap().pass_on = Box::new(move |entry| pass.send(entry).unwrap());
        status::set(&ctx.status, |s| s.tracking_off = true);
        let authorization = format!("Bearer {KEY}");
        let path = "/wakatime/v1/users/current/heartbeats.bulk";
        let r = Req {
            authorization: Some(&authorization),
            user_agent: Some("wakatime fixture"),
            machine_name: Some("fixture"),
            timezone: Some("UTC"),
            ..post(path, None, None)
        };
        let body = br#"[{"time":1730000000,"entity":"/fixture/editor.rs","type":"file"}]"#;
        let resp = handle(&ctx, &r, body);
        assert_eq!(resp.status, 202);
        assert_eq!(json_of(&resp)["responses"][0][1], 201);
        let forwarded = upstream.try_recv().unwrap();
        assert!(forwarded.bulk);
        assert_eq!(forwarded.body, body);
        assert_eq!(forwarded.user_agent.as_deref(), Some("wakatime fixture"));
        assert_eq!(forwarded.machine_name.as_deref(), Some("fixture"));
        assert_eq!(forwarded.timezone.as_deref(), Some("UTC"));
        assert!(rx.try_recv().is_err(), "no Parallax copy while Off");
        assert!(!ctx.shadow.nudged(), "no Parallax shadow scan while Off");
    }

    #[test]
    fn local_mode_keeps_tracker_controls_available_without_integrations() {
        let (tx, rx) = mpsc::channel();
        let mut ctx = Ctx::with_lookups(
            24816,
            SECRET.to_string(),
            status::shared(),
            Arc::new(BrowserState::default()),
            no_exclusions(),
            tx,
            Box::new(|_| None),
            Box::new(|| Some(KEY.to_string())),
            Box::new(|_| {}),
            waka(),
        );
        ctx.local_only = true;
        status::set(&ctx.status, |s| s.local_only = true);
        let response = handle(&ctx, &authed("GET", "/v1/status"), b"");
        assert_eq!(response.status, 200);
        assert_eq!(json_of(&response)["local_only"], true);

        let pause = post("/v1/pause", None, Some("cli"));
        assert_eq!(handle(&ctx, &pause, br#"{"minutes":30}"#).status, 200);
        assert!(matches!(rx.try_recv(), Ok(Msg::Pause(_))));
        let resume = post("/v1/resume", None, Some("cli"));
        assert_eq!(handle(&ctx, &resume, b"{}").status, 200);
        assert!(matches!(rx.try_recv(), Ok(Msg::Resume)));

        let tab = post("/v1/browser/tab", Some(EXT), None);
        assert_eq!(handle(&ctx, &tab, b"{}").status, 404);
        let editor = post("/wakatime/v1/users/current/heartbeats", None, None);
        assert_eq!(handle(&ctx, &editor, b"{}").status, 404);
        let shadow = post("/shadow/v1/users/current/heartbeats", None, None);
        assert_eq!(handle(&ctx, &shadow, b"{}").status, 404);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn proof_is_for_the_signed_app_only_and_takes_a_jpeg_of_bounded_size() {
        let (ctx, _rx) = ctx();
        let list = "/v1/proof";
        assert_eq!(handle(&ctx, &req("GET", list), b"").status, 401);
        let from_extension = Req { origin: Some(EXT), ..authed("GET", list) };
        assert_eq!(handle(&ctx, &from_extension, b"").status, 403);
        // No account here, which is an answer and not an error.
        let resp = handle(&ctx, &authed("GET", list), b"");
        assert_eq!((resp.status, &json_of(&resp)["state"]), (200, &json!("signed_out")));

        let picture = "/v1/proof/1/pictures/2";
        let jpeg = Req { content_type: Some("image/jpeg"), ..post(picture, None, Some("cli")) };
        assert_eq!(handle(&ctx, &jpeg, &[0xff, 0xd8, 0xff]).status, 401, "signed out");
        assert_eq!(handle(&ctx, &post(picture, None, Some("cli")), b"{}").status, 415);
        assert_eq!(handle(&ctx, &Req { client: None, ..jpeg }, b"x").status, 403);
        assert_eq!(handle(&ctx, &jpeg, &vec![0; api_proof::PICTURE_BYTES + 1]).status, 413);
        assert_eq!(handle(&ctx, &authed("GET", picture), b"").status, 405);
    }

    #[test]
    fn host_header_must_be_ours() {
        let (ctx, _rx) = ctx();
        for host in [
            None,
            Some("evil.com"),
            Some("127.0.0.1"),
            Some("127.0.0.1:1"),
            Some("localhost.evil.com:24816"),
            Some("[::1]:24816"),
        ] {
            let r = Req {
                host,
                ..req("GET", "/v1/status")
            };
            assert_eq!(handle(&ctx, &r, b"").status, 403, "{host:?}");
        }
        for host in ["127.0.0.1:24816", "localhost:24816", "LOCALHOST:24816"] {
            let r = Req {
                host: Some(host),
                ..authed("GET", "/v1/status")
            };
            assert_eq!(handle(&ctx, &r, b"").status, 200, "{host}");
        }
    }

    #[test]
    fn only_extension_origins_get_through_and_cors() {
        let (ctx, _rx) = ctx();
        for origin in [
            "https://evil.com",
            "http://localhost:24816",
            "null",
            "chrome-extension://",
            "chrome-extension://a b",
            "chrome-extension://a/b",
            "file://",
        ] {
            let r = Req {
                origin: Some(origin),
                ..req("GET", "/v1/status")
            };
            let resp = handle(&ctx, &r, b"");
            assert_eq!(resp.status, 403, "{origin}");
            assert_eq!(resp.cors, None);
        }
        for origin in [EXT] {
            let r = Req {
                origin: Some(origin),
                ..req("GET", "/v1/status")
            };
            let resp = handle(&ctx, &r, b"");
            assert_eq!(resp.status, 200, "{origin}");
            assert_eq!(resp.cors.as_deref(), Some(origin));
        }
        // Unknown but well-formed extension IDs are rejected until added to ALLOWED_EXTENSION_IDS.
        for origin in [
            "moz-extension://6b2f4c1e-0000-4000-8000-123456789abc",
            "safari-web-extension://AB12-cd",
        ] {
            let r = Req {
                origin: Some(origin),
                ..req("GET", "/v1/status")
            };
            let resp = handle(&ctx, &r, b"");
            assert_eq!(resp.status, 403, "{origin}");
        }
        let none = handle(&ctx, &authed("GET", "/v1/status"), b"");
        assert_eq!((none.status, none.cors), (200, None));
        let unauth = handle(&ctx, &req("GET", "/v1/status"), b"");
        assert_eq!(unauth.status, 401);
    }

    #[test]
    fn pairing_code_is_hidden_from_extensions() {
        let (ctx, _rx) = ctx();
        status::set(&ctx.status, |s| {
            s.signin = Signin::Waiting {
                code: "ABCD-1234".into(),
            }
        });
        let ext = json_of(&handle(
            &ctx,
            &Req {
                origin: Some(EXT),
                ..req("GET", "/v1/status")
            },
            b"",
        ));
        assert_eq!(ext["signin"]["waiting"]["code"], "");
        let cli = json_of(&handle(&ctx, &authed("GET", "/v1/status"), b""));
        assert_eq!(cli["signin"]["waiting"]["code"], "ABCD-1234");
    }

    #[test]
    fn preflight_is_answered_for_extensions_only() {
        let (ctx, _rx) = ctx();
        let ok = handle(
            &ctx,
            &Req {
                origin: Some(EXT),
                ..req("OPTIONS", "/v1/browser/tab")
            },
            b"",
        );
        assert_eq!((ok.status, ok.cors.as_deref()), (204, Some(EXT)));
        for origin in [Some("https://evil.com"), None] {
            let r = Req {
                origin,
                ..req("OPTIONS", "/v1/browser/tab")
            };
            assert_eq!(handle(&ctx, &r, b"").status, 403, "{origin:?}");
        }
        let pause = Req {
            origin: Some(EXT),
            ..req("OPTIONS", "/v1/pause")
        };
        assert_eq!(handle(&ctx, &pause, b"").status, 403);
    }

    #[test]
    fn unknown_paths_and_methods() {
        let (ctx, _rx) = ctx();
        assert_eq!(handle(&ctx, &req("GET", "/"), b"").status, 404);
        assert_eq!(handle(&ctx, &req("GET", "/v1/nope"), b"").status, 404);
        let wrong = handle(&ctx, &authed("POST", "/v1/status"), b"");
        assert_eq!((wrong.status, wrong.allow), (405, Some("GET")));
        assert_eq!(
            handle(&ctx, &authed("GET", "/v1/status?x=1"), b"").status,
            200
        );
        assert_eq!(
            handle(&ctx, &authed("DELETE", "/v1/status"), b"").status,
            405
        );
    }

    #[test]
    fn tab_reports_need_an_extension_origin() {
        let (ctx, _rx) = ctx();
        let body = br#"{"browser":"chrome","kind":"other"}"#;
        assert_eq!(
            handle(&ctx, &post("/v1/browser/tab", None, None), body).status,
            401
        );
        assert_eq!(
            handle(&ctx, &post("/v1/browser/tab", None, Some("cli")), body).status,
            403
        );
        assert_eq!(
            handle(
                &ctx,
                &post("/v1/browser/tab", Some("https://evil.com"), None),
                body
            )
            .status,
            403
        );
        assert_eq!(
            handle(&ctx, &post("/v1/browser/tab", Some(EXT), None), body).status,
            200
        );
    }

    #[test]
    fn tab_kinds_resolve_to_classes() {
        let (ctx, _rx) = ctx();
        let send = |body: Value| {
            let resp = handle(
                &ctx,
                &post("/v1/browser/tab", Some(EXT), None),
                body.to_string().as_bytes(),
            );
            (resp.status, ctx.browser.current("chrome"))
        };
        let tab = |class, project: Option<&str>| {
            Some(Tab {
                class,
                project: project.map(String::from),
            })
        };
        assert_eq!(
            send(json!({"browser":"chrome","kind":"local","port":3000})),
            (200, tab(Class::Testing, Some("o/app")))
        );
        assert_eq!(
            send(json!({"browser":"chrome","kind":"local","port":4000})),
            (200, tab(Class::Other, None))
        );
        assert_eq!(
            send(json!({"browser":"chrome","kind":"other"})),
            (200, tab(Class::Other, None))
        );
        assert_eq!(ctx.browser.current("firefox"), None);
    }

    #[test]
    fn tab_bodies_are_validated_strictly() {
        let (ctx, _rx) = ctx();
        let bad = |body: &str| {
            handle(
                &ctx,
                &post("/v1/browser/tab", Some(EXT), None),
                body.as_bytes(),
            )
            .status
        };
        assert_eq!(bad(""), 400);
        assert_eq!(bad("not json"), 400);
        assert_eq!(bad("[]"), 400);
        assert_eq!(bad(r#"{"browser":"chrome"}"#), 400);
        assert_eq!(bad(r#"{"browser":"safari","kind":"other"}"#), 400);
        assert_eq!(bad(r#"{"browser":"chrome","kind":"banking"}"#), 400);
        for gone in ["web_agent", "site"] {
            assert_eq!(
                bad(&format!(r#"{{"browser":"chrome","kind":"{gone}"}}"#)),
                400,
                "{gone}"
            );
        }
        assert_eq!(
            bad(r#"{"browser":"chrome","kind":"other","url":"https://x.com"}"#),
            400
        );
        assert_eq!(
            bad(r#"{"browser":"chrome","kind":"other","port":3000}"#),
            400
        );
        assert_eq!(
            bad(r#"{"browser":"chrome","kind":"other","host":"a.com"}"#),
            400
        );
        assert_eq!(bad(r#"{"browser":"chrome","kind":"local"}"#), 400);
        assert_eq!(bad(r#"{"browser":"chrome","kind":"local","port":0}"#), 400);
        assert_eq!(
            bad(r#"{"browser":"chrome","kind":"local","port":70000}"#),
            400
        );
        assert_eq!(
            bad(r#"{"browser":"chrome","kind":"local","port":3000,"host":"a.com"}"#),
            400
        );
        assert_eq!(ctx.browser.current("chrome"), None);
        assert_eq!(bad(r#"{"browser":"chrome","kind":"docs"}"#), 200);
        assert_eq!(
            ctx.browser.current("chrome").map(|tab| tab.class),
            Some(Class::Docs)
        );
        assert_eq!(
            bad(r#"{"browser":"chrome","kind":"docs","port":3000}"#),
            400
        );
    }

    #[test]
    fn bodies_must_be_small_json() {
        let (ctx, _rx) = ctx();
        let body = br#"{"browser":"chrome","kind":"other"}"#;
        let plain = Req {
            content_type: Some("text/plain"),
            ..post("/v1/browser/tab", Some(EXT), None)
        };
        assert_eq!(handle(&ctx, &plain, body).status, 415);
        let none = Req {
            content_type: None,
            ..post("/v1/browser/tab", Some(EXT), None)
        };
        assert_eq!(handle(&ctx, &none, body).status, 415);
        let charset = Req {
            content_type: Some("application/json; charset=utf-8"),
            ..post("/v1/browser/tab", Some(EXT), None)
        };
        assert_eq!(handle(&ctx, &charset, body).status, 200);
        let big = Req {
            length: Some(MAX_BODY + 1),
            ..post("/v1/browser/tab", Some(EXT), None)
        };
        assert_eq!(check(&ctx, &big).err().map(|r| r.status), Some(413));
        let max = vec![b' '; MAX_BODY];
        assert_eq!(
            handle(&ctx, &post("/v1/browser/tab", Some(EXT), None), &max).status,
            400
        );
    }

    #[test]
    fn pause_and_resume_are_for_the_cli() {
        let (ctx, rx) = ctx();
        let minutes = br#"{"minutes":30}"#;
        assert_eq!(
            handle(&ctx, &post("/v1/pause", None, None), minutes).status,
            401
        );
        assert_eq!(
            handle(&ctx, &post("/v1/pause", None, Some("browser")), minutes).status,
            401
        );
        assert_eq!(
            handle(
                &ctx,
                &post("/v1/pause", Some("https://evil.com"), Some("cli")),
                minutes
            )
            .status,
            403
        );
        assert_eq!(
            handle(&ctx, &post("/v1/pause", Some(EXT), Some("cli")), minutes).status,
            403
        );
        assert_eq!(
            handle(&ctx, &post("/v1/resume", None, None), b"").status,
            401
        );
        let missing_secret = Req {
            authed: false,
            ..post("/v1/pause", None, Some("cli"))
        };
        assert_eq!(handle(&ctx, &missing_secret, minutes).status, 401);
        assert!(rx.try_recv().is_err());

        let resp = handle(&ctx, &post("/v1/pause", None, Some("cli")), minutes);
        assert_eq!(resp.status, 200);
        let Ok(Msg::Pause(until)) = rx.try_recv() else {
            panic!("expected a pause")
        };
        assert!((until - now() - 1800.0).abs() < 5.0);
        assert_eq!(json_of(&resp)["paused_until"].as_f64(), Some(until));
        let shown =
            || json_of(&handle(&ctx, &authed("GET", "/v1/status"), b""))["paused_until"].as_f64();
        assert_eq!(shown(), Some(until));

        let cli_empty = Req {
            content_type: None,
            ..post("/v1/resume", None, Some("cli"))
        };
        let lifted = handle(&ctx, &cli_empty, b"");
        assert_eq!((lifted.status, json_of(&lifted)["local_pause"].as_bool()), (200, Some(true)));
        assert!(matches!(rx.try_recv(), Ok(Msg::Resume)));
        assert_eq!(shown(), None);
        let again = handle(&ctx, &post("/v1/resume", None, Some("cli")), b"{}");
        assert_eq!((again.status, json_of(&again)["local_pause"].as_bool()), (200, Some(false)));
        assert_eq!(
            handle(&ctx, &post("/v1/resume", None, Some("cli")), br#"{"x":1}"#).status,
            400
        );
    }

    #[test]
    fn pause_bodies_are_validated() {
        let (ctx, rx) = ctx();
        let bad = |body: &str| {
            handle(&ctx, &post("/v1/pause", None, Some("cli")), body.as_bytes()).status
        };
        for body in [
            "",
            "{}",
            r#"{"minutes":0}"#,
            r#"{"minutes":1441}"#,
            r#"{"minutes":-5}"#,
            r#"{"minutes":"30"}"#,
            r#"{"until":"never"}"#,
            r#"{"minutes":30,"until":"tomorrow"}"#,
            r#"{"minutes":30,"extra":1}"#,
        ] {
            assert_eq!(bad(body), 400, "{body}");
        }
        assert!(rx.try_recv().is_err());
        assert_eq!(bad(r#"{"until":"tomorrow"}"#), 200);
        let Ok(Msg::Pause(until)) = rx.try_recv() else {
            panic!("expected a pause")
        };
        assert!(until > now() && until <= now() + 25.0 * 3600.0);
        assert_eq!(bad(r#"{"minutes":1440}"#), 200);
    }

    #[test]
    fn tomorrow_is_the_next_local_midnight() {
        use chrono::TimeZone;
        let now = Local::now();
        let t = Pause::Tomorrow.until(&now).unwrap();
        let at = Local.timestamp_opt(t as i64, 0).unwrap();
        assert_eq!(at.date_naive(), now.date_naive().succ_opt().unwrap());
        assert_eq!(at.format("%H:%M").to_string(), "00:00");
    }

    #[test]
    fn status_reports_when_the_extension_was_last_seen() {
        let (ctx, _rx) = ctx();
        let get = || json_of(&handle(&ctx, &authed("GET", "/v1/status"), b""));
        let before = get();
        assert_eq!(before["extension_seen_secs_ago"], Value::Null);
        assert_eq!(before["today_secs"], json!(0.0));
        assert!(before["version"].is_string());
        handle(
            &ctx,
            &post("/v1/browser/tab", Some(EXT), None),
            br#"{"browser":"chrome","kind":"other"}"#,
        );
        assert_eq!(get()["extension_seen_secs_ago"], json!(0));
    }

    /// The whole way round with nothing stood in for: the official wakatime-cli, started as parallaxd starts it, reads a Claude
    /// Code log and sends what it makes of it to the API, which records it.
    #[test]
    #[ignore = "downloads the official wakatime-cli and runs it"]
    fn the_real_wakatime_cli_sends_what_it_makes_of_a_claude_log() {
        let tmp = std::env::temp_dir().join(format!("parallax-api-shadow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (claude, project) = (tmp.join("claude"), tmp.join("project"));
        let logs = claude.join("projects").join("-w-p");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        let cli = parallax_core::wakatime_cli::install_in(&tmp.join("cli")).unwrap();

        let server = Arc::new(Server::http(("127.0.0.1", 0)).unwrap());
        let port = server.server_addr().to_ip().unwrap().port();
        let (ctx, rx) = ctx_on(port);
        thread::spawn(move || serve(server, &ctx));
        let url = format!("http://127.0.0.1:{port}/shadow/v1");
        let run = || {
            crate::shadow::run(
                &tmp.join("hackatime-ai"),
                &cli,
                &url,
                SHADOW_KEY,
                Some(&claude),
            )
        };

        run().expect("the first run, which only notes that the logs were read up to now");
        assert!(
            rx.try_iter()
                .all(|m| !matches!(m, Msg::Event(e) if matches!(e.kind, Kind::AiHeartbeat { .. }))),
            "nothing from before it"
        );

        // A turn that wrote a file, every line later than the first run.
        thread::sleep(Duration::from_millis(1500));
        let file = project.join("notes.txt");
        std::fs::write(&file, "one\ntwo\n").unwrap();
        let started = chrono::Utc::now();
        let line = |kind: &str, before_ms: i64, message: Value, result: Value| {
            let at = (started - chrono::Duration::milliseconds(before_ms))
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string();
            json!({
                "parentUuid": null, "isSidechain": false, "type": kind, "uuid": format!("00000000-0000-4000-8000-{before_ms:012}"), "timestamp": at,
                "userType": "external", "cwd": project, "sessionId": "11111111-2222-4333-8444-555555555555", "version": "2.1.331", "gitBranch": "",
                "message": message, "toolUseResult": result,
            })
            .to_string()
        };
        let reply = |id: &str, stop: &str, content: Value| json!({ "id": id, "type": "message", "role": "assistant", "model": "claude-opus-5-5", "content": [content], "stop_reason": stop, "usage": { "input_tokens": 10, "output_tokens": 20 } });
        let log = [
            line(
                "user",
                900,
                json!({ "role": "user", "content": "write the two lines into notes.txt please" }),
                Value::Null,
            ),
            line(
                "assistant",
                700,
                reply(
                    "msg_1",
                    "tool_use",
                    json!({ "type": "tool_use", "id": "toolu_1", "name": "Write", "input": { "file_path": file, "content": "one\ntwo\n" } }),
                ),
                Value::Null,
            ),
            line(
                "user",
                500,
                json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_1", "content": "File created successfully" }] }),
                json!({ "type": "create", "filePath": file, "content": "one\ntwo\n", "structuredPatch": [] }),
            ),
            line(
                "assistant",
                300,
                reply(
                    "msg_2",
                    "end_turn",
                    json!({ "type": "text", "text": "Done." }),
                ),
                Value::Null,
            ),
        ];
        std::fs::write(
            logs.join("11111111-2222-4333-8444-555555555555.jsonl"),
            log.join("\n") + "\n",
        )
        .unwrap();

        run().expect("the run after the turn");
        let beats: Vec<(f64, bool)> = rx
            .try_iter()
            .filter_map(|m| match m {
                Msg::Event(e) => match e.kind {
                    Kind::AiHeartbeat {
                        at,
                        sent: false,
                        agent: Some(a),
                        write,
                        ..
                    } if a == "claude-code" => Some((at, write)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let turn = started.timestamp_millis() as f64 / 1000.0;
        assert!(
            beats.iter().any(|(_, write)| *write),
            "the file the agent wrote: {beats:?}"
        );
        assert!(
            beats.iter().all(|(at, _)| (turn - 1.0..=turn).contains(at)),
            "at the times in the log: {beats:?}, turn {turn}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // Not a test of its own: the test below re-runs this binary on it so a separate process, whose
    // working folder is a project, ends up owning a listening socket.
    #[test]
    fn port_listener_helper() {
        if std::env::var_os("PARALLAX_PORT_HELPER").is_none() {
            return;
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("PORT={}", listener.local_addr().unwrap().port());
        let _ = std::io::stdin().read(&mut [0u8; 1]);
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_local_port_resolves_to_the_project_of_its_listener() {
        use std::io::{BufRead, BufReader};
        use std::process::Stdio;

        let repo = std::env::temp_dir().join(format!("parallax-api-port-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(
            repo.join(".git/config"),
            "[remote \"origin\"]\n\turl = git@github.com:octo/widget.git\n",
        )
        .unwrap();

        let mut child = crate::fixture_command(std::env::current_exe().unwrap())
            .args(["--exact", "api::tests::port_listener_helper", "--nocapture"])
            .env("PARALLAX_PORT_HELPER", "1")
            .current_dir(&repo)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let port: u16 = out
            .lines()
            .map_while(Result::ok)
            .find_map(|l| l.strip_prefix("PORT=").and_then(|p| p.parse().ok()))
            .expect("the helper prints its port");

        let data = repo.with_extension("data");
        parallax_core::exclude::add(&data, &repo).unwrap();
        let hidden = project_for_port(&Excluded::new(data.clone()), port);
        let found = project_for_port(&no_exclusions(), port);
        let pid = ports::listener_pid(port);
        let _ = std::fs::remove_dir_all(&data);
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&repo);
        assert_eq!(pid, Some(child.id()));
        assert_eq!(found.as_deref(), Some("octo/widget"));
        assert_eq!(hidden, None, "a listener in an excluded folder");
        assert_eq!(ports::listener_pid(1), None);
    }

    fn start() -> (u16, Receiver<Msg>) {
        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let port = server.server_addr().to_ip().unwrap().port();
        let (ctx, rx) = ctx_on(port);
        thread::spawn(move || serve(server, &ctx));
        (port, rx)
    }

    fn raw(port: u16, head: &str, body: &str) -> (u16, String, String) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let req = format!(
            "{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(req.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        let (headers, body) = out.split_once("\r\n\r\n").unwrap_or((&out, ""));
        let status = headers
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, headers.to_string(), body.to_string())
    }

    /// The signature headers of one call, after checking the server's side of the challenge, as a client does.
    fn signed_headers(port: u16, secret: &str, method: &str, path: &str, body: &str) -> String {
        let client_nonce = "client-nonce-0123456789";
        let hello = format!("GET /v1/challenge HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Parallax-Client-Nonce: {client_nonce}");
        let (code, _, reply) = raw(port, &hello, "");
        assert_eq!(code, 200, "{reply}");
        let reply: Value = serde_json::from_str(&reply).unwrap();
        let nonce = reply["nonce"].as_str().unwrap();
        assert_eq!(reply["proof"].as_str(), Some(local_auth::server_proof(SECRET, client_nonce, nonce).as_str()));
        let auth = Exchange { nonce, client_nonce }.sign(secret, method, path, body.as_bytes());
        format!("X-Parallax-Nonce: {nonce}\r\nX-Parallax-Client-Nonce: {client_nonce}\r\nX-Parallax-Auth: {auth}")
    }

    #[test]
    fn a_signature_counts_once_for_one_call_and_replies_are_signed_back() {
        let (port, rx) = start();
        let head = |signature: &str, path: &str| {
            format!("POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nX-Parallax-Client: cli\r\n{signature}")
        };
        let body = r#"{"minutes":5}"#;
        let signature = signed_headers(port, SECRET, "POST", "/v1/pause", body);
        let (code, headers, reply) = raw(port, &head(&signature, "/v1/pause"), body);
        assert_eq!(code, 200);
        assert!(matches!(rx.try_recv(), Ok(Msg::Pause(_))));
        let field = |name: &str| signature.lines().find_map(|l| l.strip_prefix(name)).unwrap().to_string();
        let (nonce, client_nonce) = (field("X-Parallax-Nonce: "), field("X-Parallax-Client-Nonce: "));
        let proof = Exchange { nonce: &nonce, client_nonce: &client_nonce }.reply_proof(SECRET, 200, reply.as_bytes());
        assert!(headers.contains(&format!("X-Parallax-Proof: {proof}")), "{headers}");

        assert_eq!(raw(port, &head(&signature, "/v1/pause"), body).0, 401, "a replay");
        let fresh = |secret, path, body| signed_headers(port, secret, "POST", path, body);
        assert_eq!(raw(port, &head(&fresh("another-secret", "/v1/pause", body), "/v1/pause"), body).0, 401);
        assert_eq!(raw(port, &head(&fresh(SECRET, "/v1/resume", body), "/v1/pause"), body).0, 401, "signed for another call");
        assert_eq!(raw(port, &head(&fresh(SECRET, "/v1/pause", r#"{"minutes":9}"#), "/v1/pause"), body).0, 401, "another body");
        let raw_secret = format!("X-Parallax-Secret: {SECRET}");
        assert_eq!(raw(port, &head(&raw_secret, "/v1/pause"), body).0, 401, "the secret itself opens nothing");
        assert!(rx.try_recv().is_err());

        let from_page = format!("GET /v1/challenge HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {EXT}\r\nX-Parallax-Client-Nonce: client-nonce-0123456789");
        assert_eq!(raw(port, &from_page, "").0, 403);
    }

    #[test]
    fn a_nonce_from_another_run_or_past_its_time_is_refused() {
        let (ctx, _rx) = ctx();
        let (other, _rx2) = ctx_on(PORT);
        let sign = |nonce: &str| {
            let auth = Exchange { nonce, client_nonce: "client-nonce-0123456789" }.sign(SECRET, "GET", "/v1/status", b"");
            ctx.signed("GET", "/v1/status", Some(nonce), Some("client-nonce-0123456789"), Some(&auth)).is_some()
        };
        assert!(sign(&ctx.new_nonce().unwrap()));
        let tag = local_auth::mac("another-runs-secret", &["nonce", "0", "random"]);
        assert!(!sign(&format!("0.random.{tag}")));
        let later = other.started.elapsed().as_millis() + NONCE_TTL.as_millis() * 2;
        let tag = local_auth::mac(SECRET, &["nonce", &later.to_string(), "random"]);
        assert!(!sign(&format!("{later}.random.{tag}")), "a time it has not reached");
    }

    #[test]
    fn each_run_writes_a_new_secret() {
        let dir = std::env::temp_dir().join(format!("parallax-api-rotate-{}", std::process::id()));
        let first = new_secret(&dir);
        assert_eq!(std::fs::read_to_string(local_api_secret_path(&dir)).unwrap(), first);
        let second = new_secret(&dir);
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(local_api_secret_path(&dir)).unwrap(), second);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn plugin_project(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("parallax-evidence-{}-{name}", std::process::id())).join(name);
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        root
    }

    fn report(ctx: &Ctx, body: &Value) -> Resp {
        let r = Req { authed: true, content_type: Some("application/json"), ..req("POST", "/v1/evidence") };
        handle(ctx, &r, body.to_string().as_bytes())
    }

    fn events(rx: &Receiver<Msg>) -> Vec<parallax_core::event::Event> {
        rx.try_iter().filter_map(|m| if let Msg::Event(e) = m { Some(e) } else { None }).collect()
    }

    fn save(root: &Path, human: u32, ai: u32) -> Value {
        json!({ "event": "save", "editor": "cursor", "folder": root, "file": root.join("src").join("a.rs"), "language": "rust", "human_lines": human, "ai_lines": ai })
    }

    fn focus(root: &Path, focused: bool, active: bool) -> Value {
        json!({ "event": "focus", "editor": "vscode", "folder": root, "focused": focused, "active": active })
    }

    #[test]
    fn plugin_reports_need_the_signature_and_no_origin() {
        let (ctx, rx) = ctx();
        let body = focus(&plugin_project("auth"), true, true).to_string();
        let unsigned = Req { content_type: Some("application/json"), ..req("POST", "/v1/evidence") };
        assert_eq!(handle(&ctx, &unsigned, body.as_bytes()).status, 401);
        let page = Req { origin: Some(EXT), authed: true, ..unsigned };
        assert_eq!(handle(&ctx, &page, body.as_bytes()).status, 403);
        assert_eq!(handle(&ctx, &Req { method: "OPTIONS", origin: Some(EXT), ..unsigned }, b"").status, 403);
        assert!(events(&rx).is_empty());
    }

    #[test]
    fn a_save_is_a_heartbeat_that_keeps_typed_and_other_lines_apart() {
        let (ctx, rx) = ctx();
        let root = plugin_project("save");
        for (human, ai) in [(3, 0), (0, 40), (0, 0)] {
            assert_eq!(report(&ctx, &save(&root, human, ai)).status, 200);
        }
        let got: Vec<_> = events(&rx)
            .into_iter()
            .map(|e| match e.kind {
                Kind::Heartbeat { write, human_lines, ai_lines, path, category, .. } => {
                    assert_eq!((e.project.as_deref(), path.as_deref(), category.as_deref()), (Some("save"), Some("src/a.rs"), Some("parallax")));
                    (write, human_lines, ai_lines)
                }
                k => panic!("{k:?}"),
            })
            .collect();
        assert_eq!(got, [(true, Some(3), Some(0)), (true, Some(0), Some(40)), (false, Some(0), Some(0))]);
    }

    #[test]
    fn only_a_focused_window_in_use_names_its_project() {
        let (ctx, rx) = ctx();
        let root = plugin_project("focus");
        report(&ctx, &focus(&root, false, true));
        report(&ctx, &focus(&root, true, false));
        assert!(events(&rx).is_empty());
        report(&ctx, &focus(&root, true, true));
        assert!(matches!(events(&rx)[..], [ref e] if matches!(e.kind, Kind::Heartbeat { write: false, path: None, .. })));
    }

    #[test]
    fn a_wakatime_plugin_vouches_for_no_edit_while_parallaxs_own_reports_the_project() {
        let (ctx, rx) = ctx();
        let root = plugin_project("both");
        let beat = json!({ "entity": root.join("src").join("a.rs"), "type": "file", "time": 1_700_000_000.0, "is_write": true, "human_line_changes": 9,
            "user_agent": "wakatime/v1.102.1 (windows) go1.22 vscode/1.95.0 vscode-wakatime/24.6.2" });
        let key_auth = format!("Bearer {KEY}");
        let relayed = |ctx: &Ctx| {
            let r = Req { authorization: Some(key_auth.as_str()), content_type: Some("application/json"), ..req("POST", "/wakatime/v1/users/current/heartbeats") };
            assert_eq!(handle(ctx, &r, beat.to_string().as_bytes()).status, 202);
        };
        let claim = |rx: &Receiver<Msg>| match &events(rx)[..] {
            [e] => match e.kind {
                Kind::Heartbeat { write, human_lines, .. } => (write, human_lines),
                ref k => panic!("{k:?}"),
            },
            other => panic!("{other:?}"),
        };
        relayed(&ctx);
        assert_eq!(claim(&rx), (true, Some(9)), "without the plugin it is taken as before");
        report(&ctx, &focus(&root, false, false));
        relayed(&ctx);
        assert_eq!(claim(&rx), (false, None));
    }

    #[test]
    fn a_diff_review_keeps_the_project_and_two_numbers() {
        let (ctx, rx) = ctx();
        let root = plugin_project("review");
        report(&ctx, &json!({ "event": "review", "folder": root, "file": root.join("src").join("a.rs"), "seconds": 42, "lines": 7 }));
        let [e] = &events(&rx)[..] else { panic!("one event") };
        let line = serde_json::to_value(e).unwrap();
        assert_eq!((line["kind"].as_str(), line["project"].as_str(), line["seconds"].as_u64(), line["lines"].as_u64()), (Some("diff_review"), Some("review"), Some(42), Some(7)));
        assert!(!line.to_string().contains("a.rs"), "{line}");
        assert_eq!(report(&ctx, &json!({ "event": "review", "file": root, "seconds": 1, "lines": 1, "text": "x" })).status, 400, "nothing else is taken");
    }

    #[test]
    fn a_run_keeps_its_kind_how_it_ended_and_how_long() {
        let (ctx, rx) = ctx();
        let root = plugin_project("run");
        report(&ctx, &json!({ "event": "run", "folder": root, "tool": "test", "exit": "failed", "seconds": 3 }));
        let [e] = &events(&rx)[..] else { panic!("one event") };
        let mut line = serde_json::to_value(e).unwrap();
        let line = line.as_object_mut().unwrap();
        for key in ["v", "ts", "prev", "hash"] {
            line.remove(key);
        }
        assert_eq!(Value::Object(line.clone()), json!({ "kind": "tool_run", "project": "run", "tool": "test", "exit": "failed", "seconds": 3 }));
        let with_command = json!({ "event": "run", "folder": root, "tool": "test", "exit": "ok", "seconds": 3, "command": "pytest -k secret" });
        assert_eq!(report(&ctx, &with_command).status, 400, "a command line has no way in");
    }

    #[test]
    fn a_note_leaves_only_that_one_was_written() {
        let (ctx, rx) = ctx();
        let root = plugin_project("note");
        report(&ctx, &json!({ "event": "note", "folder": root }));
        let [e] = &events(&rx)[..] else { panic!("one event") };
        let mut line = serde_json::to_value(e).unwrap();
        let line = line.as_object_mut().unwrap();
        for key in ["v", "ts", "prev", "hash"] {
            line.remove(key);
        }
        assert_eq!(Value::Object(line.clone()), json!({ "kind": "note" }));
        assert_eq!(report(&ctx, &json!({ "event": "note", "folder": root, "text": "secret" })).status, 400, "a note's text has no way in");
    }

    #[test]
    fn the_plugin_is_answered_but_not_recorded_for_excluded_folders_or_with_tracking_off() {
        let root = plugin_project("kept-out");
        let data = root.parent().unwrap().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("exclusions.json"), serde_json::to_vec(&parallax_core::exclude::Exclusions { roots: vec![root.clone()] }).unwrap()).unwrap();
        let (ctx, rx) = ctx_with(PORT, Arc::new(Excluded::new(data.clone())));
        for body in [save(&root, 2, 0), focus(&root, true, true)] {
            let reply = report(&ctx, &body);
            assert_eq!((reply.status, reply.body.as_str()), (200, "{}"));
        }
        assert!(events(&rx).is_empty());

        std::fs::write(data.join("exclusions.json"), "not json").unwrap();
        let (ctx, rx) = ctx_with(PORT, Arc::new(Excluded::new(data)));
        assert_eq!(report(&ctx, &save(&root, 2, 0)).status, 503);
        assert!(events(&rx).is_empty());

        let (ctx, rx) = self::ctx();
        status::set(&ctx.status, |s| s.tracking_off = true);
        assert_eq!(report(&ctx, &save(&root, 2, 0)).status, 200);
        assert!(events(&rx).is_empty());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-text-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn salted(ctx: &mut Arc<Ctx>, data: &Path) {
        Arc::get_mut(ctx).unwrap().salt = Salt::new(Some(data.to_path_buf()));
    }

    /// A project with one file in it, and a context that has a salt.
    fn text_setup(name: &str, excluded: Arc<Excluded>) -> (Arc<Ctx>, Receiver<Msg>, PathBuf, PathBuf) {
        let root = plugin_project(name);
        let file = root.join("src").join("secret-name.rs");
        std::fs::write(&file, "fn main() {}\n").unwrap();
        let data = scratch(name);
        let (mut ctx, rx) = ctx_with(PORT, excluded);
        salted(&mut ctx, &data);
        (ctx, rx, root, file)
    }

    fn editor_text(editor: &str, folder: &Path, file: &Path, blocks: Value) -> Value {
        json!({ "event": "text", "editor": editor, "folder": folder, "file": file, "blocks": blocks })
    }

    fn shown(rx: &Receiver<Msg>) -> Vec<(Option<String>, Place, Vec<TextBlock>)> {
        events(rx)
            .into_iter()
            .map(|e| match e.kind {
                Kind::ScreenText { place, blocks } => (e.project, place, blocks),
                k => panic!("{k:?}"),
            })
            .collect()
    }

    const RAW_KEY: &str = "0123456789abcdef";

    fn page(ctx: &Ctx, body: &Value) -> Resp {
        handle(ctx, &post("/v1/browser/text", Some(EXT), None), body.to_string().as_bytes())
    }

    fn page_blocks(browser: &str) -> Value {
        json!({ "browser": browser, "blocks": [{ "key": RAW_KEY, "words": 50 }] })
    }

    fn docs_tab(ctx: &Ctx, browser: &str, kind: &str) {
        let body = json!({ "browser": browser, "kind": kind }).to_string();
        assert_eq!(handle(ctx, &post("/v1/browser/tab", Some(EXT), None), body.as_bytes()).status, 200);
    }

    #[test]
    fn two_editors_give_one_key_for_one_file() {
        let (ctx, rx, root, file) = text_setup("text-keys", no_exclusions());
        // Where case doesn't count, one editor may spell the file differently from another.
        let name = if cfg!(any(windows, target_os = "macos")) { "Secret-Name.rs" } else { "secret-name.rs" };
        let other_way = root.join("src").join(name);
        for (editor, path) in [("vscode", &file), ("cursor", &other_way)] {
            let body = editor_text(editor, &root, path, json!([{ "at": 0, "words": 30 }, { "at": 1, "words": 900 }, { "at": 2, "words": 0 }]));
            assert_eq!(report(&ctx, &body).status, 200);
        }
        let got = shown(&rx);
        assert_eq!(got[0], got[1]);
        let (project, place, blocks) = &got[0];
        assert_eq!((project.as_deref(), *place), (Some("text-keys"), Place::Editor));
        assert_eq!(blocks.iter().map(|b| b.words).collect::<Vec<_>>(), [30, 400]);
        assert_ne!(blocks[0].key, blocks[1].key);
        let many: Vec<Value> = (0..200).map(|i| json!({ "at": i, "words": 1 })).collect();
        report(&ctx, &editor_text("vscode", &root, &file, json!(many)));
        assert_eq!(shown(&rx)[0].2.len(), 64);
    }

    #[test]
    fn an_excluded_or_unknown_file_and_no_blocks_all_read_as_nothing_in_front() {
        let data = scratch("text-excluded-list");
        let (_, _, root, file) = text_setup("text-excluded", no_exclusions());
        let folder_only = plugin_project("text-excluded-folder");
        std::fs::write(data.join("exclusions.json"), serde_json::to_vec(&parallax_core::exclude::Exclusions { roots: vec![root.clone(), folder_only.clone()] }).unwrap()).unwrap();
        let (mut ctx, rx) = ctx_with(PORT, Arc::new(Excluded::new(data.clone())));
        salted(&mut ctx, &data);
        let blocks = json!([{ "at": 0, "words": 30 }]);
        let open = plugin_project("text-open");
        std::fs::write(open.join("a.rs"), "x").unwrap();
        let bodies = [
            editor_text("vscode", &root, &file, blocks.clone()),
            editor_text("vscode", &folder_only, &open.join("a.rs"), blocks.clone()),
            editor_text("vscode", &open, &open.join("never-saved.rs"), blocks.clone()),
            editor_text("vscode", &open, Path::new("relative.rs"), blocks.clone()),
            editor_text("vscode", &open, &open.join("a.rs"), json!([])),
            json!({ "event": "text", "editor": "vscode", "folder": null, "file": null, "blocks": blocks }),
            json!({ "event": "text", "editor": "windsurf", "folder": null, "file": null }),
        ];
        for body in &bodies {
            let reply = report(&ctx, body);
            assert_eq!((reply.status, reply.body.as_str()), (200, "{}"), "{body}");
            assert_eq!(shown(&rx), [(None, Place::Editor, vec![])], "{body}");
        }
    }

    #[test]
    fn text_reports_need_the_right_caller_and_shape() {
        let (ctx, rx, root, file) = text_setup("text-auth", no_exclusions());
        let body = editor_text("vscode", &root, &file, json!([{ "at": 0, "words": 3 }])).to_string();
        let unsigned = Req { content_type: Some("application/json"), ..req("POST", "/v1/evidence") };
        assert_eq!(handle(&ctx, &unsigned, body.as_bytes()).status, 401);
        assert_eq!(handle(&ctx, &Req { origin: Some(EXT), authed: true, ..unsigned }, body.as_bytes()).status, 403);
        for bad in [
            json!({ "event": "text", "editor": "vscode", "blocks": [{ "at": -1, "words": 3 }] }),
            json!({ "event": "text", "editor": "vscode", "blocks": [{ "at": 4294967296u64, "words": 3 }] }),
            json!({ "event": "text", "editor": "vscode", "blocks": [{ "at": 0, "words": 3, "text": "secret" }] }),
            json!({ "event": "text", "editor": "vscode", "title": "secret" }),
            json!({ "event": "text", "editor": "vim" }),
        ] {
            assert_eq!(report(&ctx, &bad).status, 400, "{bad}");
        }

        let path = "/v1/browser/text";
        let good = page_blocks("chrome").to_string();
        assert_eq!(handle(&ctx, &post(path, None, None), good.as_bytes()).status, 401);
        assert_eq!(handle(&ctx, &post(path, None, Some("cli")), good.as_bytes()).status, 403);
        assert_eq!(handle(&ctx, &post(path, Some("https://evil.example"), None), good.as_bytes()).status, 403);
        let from_extension = post(path, Some(EXT), None);
        assert_eq!(handle(&ctx, &Req { content_type: Some("text/plain"), ..from_extension }, good.as_bytes()).status, 415);
        assert_eq!(handle(&ctx, &from_extension, &vec![b' '; MAX_BODY + 1]).status, 413);
        assert_eq!(handle(&ctx, &Req { method: "GET", ..from_extension }, b"").status, 405);
        let preflight = handle(&ctx, &Req { method: "OPTIONS", ..from_extension }, b"");
        assert_eq!((preflight.status, preflight.cors.as_deref()), (204, Some(EXT)));
        for bad in [
            "".to_string(),
            "[]".to_string(),
            r#"{"browser":"chrome"}"#.to_string(),
            r#"{"browser":"safari","blocks":[]}"#.to_string(),
            r#"{"browser":"chrome","blocks":[],"url":"https://x"}"#.to_string(),
            format!(r#"{{"browser":"chrome","blocks":[{{"key":"{RAW_KEY}","words":1,"text":"x"}}]}}"#),
            format!(r#"{{"browser":"chrome","blocks":[{{"key":"{RAW_KEY}","words":-1}}]}}"#),
            r#"{"browser":"chrome","blocks":[{"key":"0123456789ABCDEF","words":1}]}"#.to_string(),
            r#"{"browser":"chrome","blocks":[{"key":"0123","words":1}]}"#.to_string(),
            r#"{"browser":"chrome","blocks":[{"key":"https://x.com/ab","words":1}]}"#.to_string(),
        ] {
            assert_eq!(handle(&ctx, &from_extension, bad.as_bytes()).status, 400, "{bad}");
        }
        assert!(events(&rx).is_empty());
    }

    #[test]
    fn page_text_is_taken_only_while_that_browsers_tab_is_a_docs_page() {
        let (ctx, rx, _, _) = text_setup("text-page", no_exclusions());
        let keys = |rx: &Receiver<Msg>| match &shown(rx)[..] {
            [(None, Place::Docs, blocks)] => blocks.iter().map(|b| b.key.clone()).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        page(&ctx, &page_blocks("chrome"));
        assert!(keys(&rx).is_empty(), "no tab report yet");
        docs_tab(&ctx, "firefox", "docs");
        page(&ctx, &page_blocks("chrome"));
        assert!(keys(&rx).is_empty(), "another browser's docs page");
        page(&ctx, &page_blocks("firefox"));
        let got = keys(&rx);
        assert_eq!(got.len(), 1);
        assert!(got[0].len() == 16 && got[0] != RAW_KEY);
        docs_tab(&ctx, "firefox", "other");
        page(&ctx, &page_blocks("firefox"));
        assert!(keys(&rx).is_empty());
        status::set(&ctx.status, |s| s.tracking_off = true);
        assert_eq!(page(&ctx, &page_blocks("firefox")).status, 200);
        assert!(events(&rx).is_empty());
    }

    #[test]
    fn without_a_salt_no_text_is_recorded() {
        let (mut ctx, rx, root, file) = text_setup("text-no-salt", no_exclusions());
        Arc::get_mut(&mut ctx).unwrap().salt = Salt::new(None);
        docs_tab(&ctx, "chrome", "docs");
        assert_eq!(page(&ctx, &page_blocks("chrome")).status, 200);
        assert_eq!(report(&ctx, &editor_text("vscode", &root, &file, json!([{ "at": 0, "words": 3 }]))).status, 200);
        assert_eq!(report(&ctx, &editor_text("vscode", &root, &file, json!([]))).status, 200);
        assert!(events(&rx).is_empty());
    }

    #[test]
    fn page_text_arrives_over_a_real_socket_and_the_local_mode_has_no_route() {
        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let port = server.server_addr().to_ip().unwrap().port();
        let (mut ctx, rx) = ctx_on(port);
        salted(&mut ctx, &scratch("text-socket"));
        ctx.browser.report("chrome", Tab { class: Class::Docs, project: None });
        thread::spawn(move || serve(server, &ctx));
        let head = format!("POST /v1/browser/text HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {EXT}\r\nContent-Type: application/json");
        let (code, headers, _) = raw(port, &head, &page_blocks("chrome").to_string());
        assert_eq!(code, 200);
        assert!(headers.contains("Access-Control-Allow-Origin"), "{headers}");
        let Ok(Msg::Event(e)) = rx.recv_timeout(Duration::from_secs(5)) else { panic!("an event") };
        assert!(matches!(e.kind, Kind::ScreenText { ref blocks, .. } if blocks.len() == 1), "{e:?}");

        let (mut local, _rx) = self::ctx();
        Arc::get_mut(&mut local).unwrap().local_only = true;
        assert_eq!(page(&local, &page_blocks("chrome")).status, 404);
    }

    #[test]
    fn the_log_holds_changes_only_and_no_path_raw_key_or_salt_through_a_pause_and_tracking_off() {
        use crate::recorder::Recorder;
        use crate::tracking::Tracking;

        let (ctx, rx, root, file) = text_setup("text-log", no_exclusions());
        let log = scratch("text-log-events");
        let recorder = Recorder::open(&log, status::shared(), false, Arc::new(Tracking::open(log.clone()))).unwrap();
        let send = ctx.msgs.clone();
        let running = thread::spawn(move || recorder.run(crate::platform::Backends::NONE, rx));
        let editor = editor_text("vscode", &root, &file, json!([{ "at": 0, "words": 30 }]));
        let both = || {
            docs_tab(&ctx, "chrome", "docs");
            for _ in 0..3 {
                report(&ctx, &editor);
                page(&ctx, &page_blocks("chrome"));
            }
        };
        // A report stamped before a pause or Off has ended is rightly left out, so each end is waited for. Times are to
        // the millisecond, hence the moment after it.
        let resumed = |n: usize| {
            let deadline = Instant::now() + Duration::from_secs(20);
            while parallax_core::event::log_files(&log).iter().map(|p| std::fs::read_to_string(p).unwrap().matches("\"kind\":\"resume\"").count()).sum::<usize>() < n {
                assert!(Instant::now() < deadline, "no resume in the log");
                thread::sleep(Duration::from_millis(5));
            }
            thread::sleep(Duration::from_millis(5));
        };
        both();
        send.send(Msg::Pause(now() + 1000.0)).unwrap();
        both();
        send.send(Msg::Resume).unwrap();
        resumed(1);
        both();
        send.send(Msg::SetTracking(false, None)).unwrap();
        send.send(Msg::SetTracking(true, None)).unwrap();
        resumed(2);
        both();
        send.send(Msg::Quit).unwrap();
        running.join().unwrap().unwrap();

        let text: String = parallax_core::event::log_files(&log).iter().map(|p| std::fs::read_to_string(p).unwrap()).collect();
        let lines: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let order: Vec<String> = lines
            .iter()
            .filter_map(|l| match l["kind"].as_str()? {
                "screen_text" => Some(format!("{}:{}", l["place"].as_str()?, l["blocks"].as_array().map_or(0, Vec::len))),
                kind @ ("pause" | "resume") => Some(kind.to_string()),
                _ => None,
            })
            .collect();
        let seen = ["editor:1", "docs:1"];
        let gone = ["editor:0", "docs:0"];
        let want: Vec<&str> = [&seen[..], &gone, &["pause", "resume"], &seen, &gone, &["pause", "resume"], &seen].concat();
        assert_eq!(order, want);
        let salt = std::fs::read_to_string(scratch_path("text-log").join("screen-text.salt")).unwrap();
        for secret in ["secret-name", RAW_KEY, salt.as_str(), "src/", "src\\"] {
            assert!(!text.contains(secret), "{secret} is in the log");
        }
    }

    fn scratch_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("parallax-text-{}-{name}", std::process::id()))
    }

    /// Serves the real API for a manual try of the editor plugin (tracker/editors/vscode/README.md):
    /// PARALLAX_TRY_DIR=<empty folder> PARALLAX_TRY_PORT=<free port> cargo test -p parallax-agent serve_for_a_try -- --ignored
    /// Events go to <dir>/events.jsonl until <dir>/stop exists.
    #[test]
    #[ignore]
    fn serve_for_a_try() {
        let dir = PathBuf::from(std::env::var_os("PARALLAX_TRY_DIR").expect("PARALLAX_TRY_DIR"));
        let port: u16 = std::env::var("PARALLAX_TRY_PORT").unwrap().parse().unwrap();
        std::fs::write(dir.join(SECRET_FILE), SECRET).unwrap();
        let (mut ctx, rx) = ctx_with(port, Arc::new(Excluded::new(dir.clone())));
        Arc::get_mut(&mut ctx).unwrap().salt = Salt::new(Some(dir.clone()));
        let server = Arc::new(Server::http(("127.0.0.1", port)).unwrap());
        thread::spawn(move || serve(server, &ctx));
        let mut log = std::fs::File::create(dir.join("events.jsonl")).unwrap();
        while !dir.join("stop").exists() {
            if let Ok(Msg::Event(e)) = rx.recv_timeout(Duration::from_millis(200)) {
                writeln!(log, "{}", serde_json::to_string(&e).unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn a_tabs_category_is_kept_only_while_the_setting_is_on() {
        let (ctx, _rx) = ctx_with(PORT, no_exclusions());
        let send = |category: &str| {
            let body = format!(r#"{{"browser":"firefox","kind":"other","category":"{category}"}}"#);
            assert_eq!(handle(&ctx, &post("/v1/browser/tab", Some(EXT), None), body.as_bytes()).status, 200);
            ctx.browser.category("firefox", "A page — Mozilla Firefox")
        };
        assert_eq!(send("video"), None, "off");
        status::set(&ctx.status, |s| s.window_kinds = true);
        assert_eq!(json_of(&handle(&ctx, &authed("GET", "/v1/status"), b""))["window_kinds"], true);
        assert_eq!(send("video"), Some(Category::Video));
        assert_eq!(send("a_later_one"), None);
        assert_eq!(send("video"), Some(Category::Video));
        let plain = br#"{"browser":"firefox","kind":"other"}"#;
        assert_eq!(handle(&ctx, &post("/v1/browser/tab", Some(EXT), None), plain).status, 200);
        assert_eq!(ctx.browser.category("firefox", "A page — Mozilla Firefox"), None, "a host that is not listed");
    }

    #[test]
    fn only_the_command_turns_window_kinds_on() {
        let (ctx, rx) = ctx_with(PORT, no_exclusions());
        let body = br#"{"enabled":true}"#;
        assert_eq!(handle(&ctx, &post("/v1/window-kinds", Some(EXT), None), body).status, 401);
        assert_ne!(handle(&ctx, &post("/v1/window-kinds", None, None), body).status, 200);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn the_kept_programs_are_for_the_apps_signed_calls_alone() {
        let data = std::env::temp_dir().join(format!("parallax-api-programs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let kept = programs::Kept::open(&data);
        let at = crate::now();
        kept.add(&("secret-program".into(), None), at, 9.0);
        let (ctx, _rx) = ctx();
        let ctx = Arc::into_inner(ctx).unwrap().with_programs(kept);
        let calls = [("GET", "/v1/programs"), ("POST", "/v1/programs/setting"), ("POST", "/v1/programs/delete")];
        let body = br#"{"enabled":true}"#;
        for (method, path) in calls {
            let body: &[u8] = if path.ends_with("setting") { body } else { b"" };
            let signed = Req { client: Some("cli"), content_type: Some("application/json"), ..authed(method, path) };
            for (who, call) in [
                ("unsigned", Req { authed: false, ..signed }),
                ("an extension", Req { origin: Some(EXT), ..signed }),
                ("an extension, unsigned", Req { origin: Some(EXT), authed: false, client: None, ..signed }),
                ("a web page", Req { origin: Some("https://evil.example"), ..signed }),
                ("no client header", Req { client: None, ..signed }),
                ("a preflight", Req { method: "OPTIONS", origin: Some(EXT), ..signed }),
            ] {
                let got = handle(&ctx, &call, body);
                assert!(matches!(got.status, 401 | 403), "{path} from {who}: {}", got.status);
                assert!(!got.body.contains("Secret"), "{}", got.body);
            }
        }
        let signed = |method, path| Req { client: Some("cli"), content_type: Some("application/json"), ..authed(method, path) };
        let on = |ctx: &Ctx| json_of(&handle(ctx, &authed("GET", "/v1/status"), b""))["programs"] == true;
        assert!(!on(&ctx), "no refused call switched it on");
        assert_eq!(handle(&ctx, &signed("POST", "/v1/programs/setting"), body).status, 200);
        assert!(on(&ctx));
        let got = json_of(&handle(&ctx, &signed("GET", "/v1/programs"), b""));
        assert_eq!((got["on"].as_bool(), got["rows"][0]["program"].as_str()), (Some(true), Some("Secret Program")), "{got}");
        assert_eq!(handle(&ctx, &signed("GET", "/v1/programs?date=yesterday"), b"").status, 400);
        assert_eq!(json_of(&handle(&ctx, &signed("GET", "/v1/programs?date=2001-01-01"), b""))["rows"], json!([]));
        assert_eq!(handle(&ctx, &signed("POST", "/v1/programs/delete"), b"").status, 200);
        assert_eq!(json_of(&handle(&ctx, &signed("GET", "/v1/programs"), b""))["rows"], json!([]));
        let _ = std::fs::remove_dir_all(data);
    }

    #[test]
    fn end_to_end_over_real_sockets() {
        let (port, rx) = start();
        let host = format!("Host: 127.0.0.1:{port}");
        let ext = format!("Origin: {EXT}");
        let json_type = "Content-Type: application/json";
        let signed = |method: &str, path: &str, body: &str| signed_headers(port, SECRET, method, path, body);

        let (code, _, body) = raw(
            port,
            &format!("GET /v1/status HTTP/1.1\r\n{host}\r\n{}", signed("GET", "/v1/status", "")),
            "",
        );
        assert_eq!(code, 200);
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["extension_seen_secs_ago"],
            Value::Null
        );
        assert_eq!(
            raw(port, &format!("GET /v1/status HTTP/1.1\r\n{host}"), "").0,
            401
        );

        let (code, _, body) = raw(
            port,
            "GET /v1/status HTTP/1.1\r\nHost: evil.example:24816",
            "",
        );
        assert_eq!(code, 403, "{body}");
        let (code, _, _) = raw(
            port,
            &format!("GET /v1/status HTTP/1.1\r\nHost: evil.example:{port}"),
            "",
        );
        assert_eq!(code, 403);

        let web = format!("{host}\r\nOrigin: https://evil.example");
        assert_eq!(
            raw(port, &format!("GET /v1/status HTTP/1.1\r\n{web}"), "").0,
            403
        );
        let tab = r#"{"browser":"firefox","kind":"other"}"#;
        let (code, headers, _) = raw(
            port,
            &format!("POST /v1/browser/tab HTTP/1.1\r\n{web}\r\n{json_type}"),
            tab,
        );
        assert_eq!(code, 403);
        assert!(!headers
            .to_ascii_lowercase()
            .contains("access-control-allow-origin"));
        assert_eq!(raw(port, &format!("OPTIONS /v1/browser/tab HTTP/1.1\r\n{web}\r\nAccess-Control-Request-Method: POST"), "").0, 403);
        let minutes = r#"{"minutes":5}"#;
        let from_web = format!("POST /v1/pause HTTP/1.1\r\n{web}\r\n{json_type}\r\nX-Parallax-Client: cli\r\n{}", signed("POST", "/v1/pause", minutes));
        assert_eq!(raw(port, &from_web, minutes).0, 403);
        assert!(rx.try_recv().is_err());

        let (code, headers, _) = raw(port, &format!("OPTIONS /v1/browser/tab HTTP/1.1\r\n{host}\r\n{ext}\r\nAccess-Control-Request-Method: POST"), "");
        assert_eq!(code, 204);
        assert!(headers.contains(&format!("Access-Control-Allow-Origin: {EXT}")));

        let (code, headers, _) = raw(
            port,
            &format!("POST /v1/browser/tab HTTP/1.1\r\n{host}\r\n{ext}\r\n{json_type}"),
            tab,
        );
        assert_eq!(code, 200);
        assert!(headers.contains(&format!("Access-Control-Allow-Origin: {EXT}")));
        let (_, _, body) = raw(
            port,
            &format!("GET /v1/status HTTP/1.1\r\n{host}\r\n{}", signed("GET", "/v1/status", "")),
            "",
        );
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["extension_seen_secs_ago"],
            json!(0)
        );

        assert_eq!(
            raw(
                port,
                &format!(
                    "POST /v1/browser/tab HTTP/1.1\r\n{host}\r\n{ext}\r\nContent-Type: text/plain"
                ),
                tab
            )
            .0,
            415
        );
        let huge = "x".repeat(MAX_BODY + 1);
        assert_eq!(
            raw(
                port,
                &format!("POST /v1/browser/tab HTTP/1.1\r\n{host}\r\n{ext}\r\n{json_type}"),
                &huge
            )
            .0,
            413
        );
        assert_eq!(
            raw(
                port,
                &format!("POST /v1/browser/tab HTTP/1.1\r\n{host}\r\n{ext}\r\n{json_type}"),
                r#"{"browser":"chrome","kind":"other","url":"https://x"}"#
            )
            .0,
            400
        );

        assert_eq!(
            raw(
                port,
                &format!("POST /v1/pause HTTP/1.1\r\n{host}\r\n{json_type}"),
                r#"{"minutes":5}"#
            )
            .0,
            401
        );
        let cli = |path: &str, body: &str| {
            format!("POST {path} HTTP/1.1\r\n{host}\r\n{json_type}\r\nX-Parallax-Client: cli\r\n{}", signed("POST", path, body))
        };
        assert_eq!(raw(port, &cli("/v1/pause", minutes), minutes).0, 200);
        assert!(matches!(rx.try_recv(), Ok(Msg::Pause(_))));
        assert_eq!(raw(port, &cli("/v1/resume", ""), "").0, 200);
        assert!(matches!(rx.try_recv(), Ok(Msg::Resume)));
        assert_eq!(
            raw(port, &format!("GET /v1/nope HTTP/1.1\r\n{host}"), "").0,
            404
        );
    }

    #[test]
    fn a_taken_port_held_by_non_parallaxd_surfaces_clear_error() {
        let held = TcpListener::bind("127.0.0.1:0").unwrap();
        held.set_nonblocking(true).unwrap();
        let port = held.local_addr().unwrap().port();
        let (ctx, _rx) = ctx_on(port);
        let handle = thread::spawn(move || {
            serve_forever(("127.0.0.1", port), &ctx, Duration::from_millis(100))
        });
        // serve_forever should detect the port is not our parallaxd and return instead of retrying forever.
        handle.join().expect("serve_forever should return");
        assert!(held.accept().is_err(), "nothing is sent to whatever holds the port");
        drop(held);
    }

    fn plugin<'a>(method: &'a str, path: &'a str, authorization: Option<&'a str>) -> Req<'a> {
        let content_type = (method == "POST").then_some("application/json");
        Req {
            authorization,
            content_type,
            user_agent: Some("wakatime/v1.102.1 (linux) go1.22.5 vim/9.1 vim-wakatime/11.2.0"),
            ..req(method, path)
        }
    }

    #[test]
    fn wakatime_plugins_need_the_key_and_no_origin() {
        let (ctx, rx) = ctx();
        let basic = format!("Basic {}", BASE64.encode(KEY));
        let bulk = "/wakatime/v1/users/current/heartbeats.bulk";
        let beats = br#"[{"entity":"/nowhere/a.rs","type":"file","time":1700000000.25,"language":"Rust"},{"type":"file"}]"#;
        let today = "/wakatime/v1/users/current/statusbar/today";
        let wrong = format!(
            "Basic {}",
            BASE64.encode("00000000-0000-4000-8000-000000000000")
        );
        for auth in [
            None,
            Some(wrong.as_str()),
            Some("Basic !!"),
            Some("Token x"),
        ] {
            assert_eq!(
                handle(&ctx, &plugin("POST", bulk, auth), beats).status,
                401,
                "{auth:?}"
            );
            assert_eq!(
                handle(&ctx, &plugin("GET", today, auth), b"").status,
                401,
                "{auth:?}"
            );
        }
        let from_page = Req {
            origin: Some("https://evil.com"),
            ..plugin("POST", bulk, Some(&basic))
        };
        assert_eq!(handle(&ctx, &from_page, beats).status, 403);
        let from_extension = Req {
            origin: Some(EXT),
            ..plugin("POST", bulk, Some(&basic))
        };
        assert_eq!(handle(&ctx, &from_extension, beats).status, 403);
        assert!(rx.try_recv().is_err());

        let resp = handle(&ctx, &plugin("POST", bulk, Some(&basic)), beats);
        assert_eq!(resp.status, 202);
        let body = json_of(&resp);
        assert_eq!(body["responses"][0][1], 201);
        assert_eq!(body["responses"][1][1], 400);
        match rx.try_recv() {
            Ok(Msg::Event(e)) => assert!(
                matches!(&e.kind, Kind::Heartbeat { at, editor: Some(ed), language: Some(l), .. } if *at == 1_700_000_000.25 && ed == "vim" && l == "Rust"),
                "{e:?}"
            ),
            Ok(_) => panic!("not an event"),
            Err(e) => panic!("{e:?}"),
        }
        assert!(
            rx.try_recv().is_err(),
            "the heartbeat without a time is answered, not recorded"
        );

        let single =
            "/wakatime/v1/users/current/heartbeats?api_key=0b5f1c2d-3e4f-4a5b-8c6d-7e8f9a0b1c2d";
        assert_eq!(
            handle(&ctx, &plugin("POST", single, None), br#"{"time":5}"#).status,
            202
        );
        let bearer = format!("Bearer {KEY}");
        assert_eq!(
            handle(&ctx, &plugin("POST", bulk, Some(&bearer)), b"[]").status,
            202
        );

        status::set(&ctx.status, |s| s.today_secs = 4_000.0);
        let resp = handle(&ctx, &plugin("GET", today, Some(&basic)), b"");
        assert_eq!(
            (
                resp.status,
                json_of(&resp)["data"]["grand_total"]["text"].as_str()
            ),
            (200, Some("1 hr 6 mins"))
        );
    }

    #[test]
    fn nothing_is_taken_or_passed_on_while_the_excluded_folders_are_unknown() {
        let data = std::env::temp_dir().join(format!("parallax-api-unread-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("exclusions.json"), "{ nope").unwrap();
        let (mut ctx, rx) = ctx_with(PORT, Arc::new(Excluded::new(data.clone())));
        let (pass, upstream) = mpsc::channel();
        Arc::get_mut(&mut ctx).unwrap().pass_on = Box::new(move |entry| pass.send(entry).unwrap());
        let basic = format!("Basic {}", BASE64.encode(KEY));
        let beats = br#"[{"entity":"/nowhere/a.rs","type":"file","time":1700000000.25}]"#;
        let bulk = "/wakatime/v1/users/current/heartbeats.bulk";
        assert_eq!(handle(&ctx, &plugin("POST", bulk, Some(&basic)), beats).status, 503);
        let tab = post("/v1/browser/tab", Some(EXT), None);
        assert_eq!(handle(&ctx, &tab, br#"{"browser":"chrome","kind":"docs"}"#).status, 200);
        assert_eq!(ctx.browser.current("chrome"), None);
        assert!(rx.try_recv().is_err() && upstream.try_recv().is_err());
        let _ = std::fs::remove_dir_all(data);
    }

    #[test]
    fn heartbeats_from_an_excluded_folder_are_answered_and_not_recorded() {
        let data =
            std::env::temp_dir().join(format!("parallax-api-excluded-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let secret = data.join("secret");
        parallax_core::exclude::add(&data, &secret).unwrap();
        let (ctx, rx) = ctx_with(PORT, Arc::new(Excluded::new(data.clone())));
        let basic = format!("Basic {}", BASE64.encode(KEY));
        let beats = json!([
            { "entity": secret.join("keys.rs"), "type": "file", "time": 1_700_000_000.0 },
            { "entity": data.join("secrets").join("a.rs"), "type": "file", "time": 1_700_000_001.0 },
        ]);
        let resp = handle(
            &ctx,
            &plugin(
                "POST",
                "/wakatime/v1/users/current/heartbeats.bulk",
                Some(&basic),
            ),
            beats.to_string().as_bytes(),
        );
        assert_eq!(resp.status, 202);
        let body = json_of(&resp);
        assert_eq!(
            (
                body["responses"][0][1].clone(),
                body["responses"][1][1].clone()
            ),
            (json!(201), json!(201))
        );
        let Ok(Msg::Event(e)) = rx.try_recv() else {
            panic!("the sibling folder's heartbeat is recorded")
        };
        assert!(matches!(e.kind, Kind::Heartbeat { at, .. } if at == 1_700_000_001.0));
        assert!(rx.try_recv().is_err());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn heartbeats_from_excluded_folders_are_never_queued_to_be_passed_on() {
        let data = std::env::temp_dir().join(format!("parallax-api-relay-excluded-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let secret = data.join("secret");
        parallax_core::exclude::add(&data, &secret).unwrap();
        let (tx, _rx) = mpsc::channel();
        let queued = Arc::new(Mutex::new(Vec::<Entry>::new()));
        let log = queued.clone();
        let waka = waka();
        waka.sessions.note("hidden", &secret);
        let ctx = Ctx::with_lookups(
            PORT,
            SECRET.to_string(),
            status::shared(),
            Arc::new(BrowserState::default()),
            Arc::new(Excluded::new(data.clone())),
            tx,
            Box::new(|_| None),
            Box::new(|| Some(KEY.to_string())),
            Box::new(move |entry| log.lock().unwrap().push(entry)),
            waka,
        );
        let basic = format!("Basic {}", BASE64.encode(KEY));
        let bulk = "/wakatime/v1/users/current/heartbeats.bulk";
        let single = "/wakatime/v1/users/current/heartbeats";
        let file = json!({ "entity": secret.join("keys.rs"), "type": "file", "time": 1.0, "project": "hush" });
        let session = json!({ "entity": "Claude hidden", "type": "app", "ai_session": "hidden", "time": 2.0, "project": "hush" });
        let open = json!({ "entity": data.join("open").join("a.rs"), "type": "file", "time": 3.0 });
        let post = |path, body: &Value| {
            let resp = handle(&ctx, &plugin("POST", path, Some(&basic)), body.to_string().as_bytes());
            assert_eq!(resp.status, 202);
            json_of(&resp)["responses"].as_array().unwrap().len()
        };
        let passed_on = || std::mem::take(&mut *queued.lock().unwrap());

        for off in [false, true] {
            status::set(&ctx.status, |s| s.tracking_off = off);
            assert_eq!(post(bulk, &json!([file.clone(), open.clone(), session.clone()])), 3, "each is answered");
            let entries = passed_on();
            assert_eq!(entries.len(), 1);
            assert_eq!(serde_json::from_slice::<Value>(&entries[0].body).unwrap(), json!([open.clone()]));
            post(bulk, &json!([file.clone(), session.clone()]));
            post(single, &file);
            post(single, &session);
            assert_eq!(passed_on(), Vec::<Entry>::new(), "nothing is left to pass on");
        }
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn accepted_heartbeat_requests_are_queued_to_be_passed_on_as_they_came() {
        let (tx, _rx) = mpsc::channel();
        let queued = Arc::new(Mutex::new(Vec::new()));
        let log = queued.clone();
        let ctx = Ctx::with_lookups(
            PORT,
            SECRET.to_string(),
            status::shared(),
            Arc::new(BrowserState::default()),
            no_exclusions(),
            tx,
            Box::new(|_| None),
            Box::new(|| Some(KEY.to_string())),
            Box::new(move |entry| log.lock().unwrap().push(entry)),
            waka(),
        );
        let basic = format!("Basic {}", BASE64.encode(KEY));
        let bulk = "/wakatime/v1/users/current/heartbeats.bulk";
        let single =
            "/wakatime/v1/users/current/heartbeats?api_key=0b5f1c2d-3e4f-4a5b-8c6d-7e8f9a0b1c2d";
        let machine = Req {
            machine_name: Some("laptop"),
            timezone: Some("Europe/Berlin"),
            ..plugin("POST", bulk, Some(&basic))
        };
        let beats = br#"[ {"entity":"/nowhere/a.rs","time":1700000000.25} ]"#;
        assert_eq!(handle(&ctx, &machine, beats).status, 202);
        assert_eq!(
            handle(&ctx, &plugin("POST", single, None), br#"{"time":5}"#).status,
            202
        );

        assert_eq!(handle(&ctx, &plugin("POST", bulk, None), beats).status, 401);
        assert_eq!(
            handle(&ctx, &plugin("POST", bulk, Some(&basic)), b"{ nope").status,
            400
        );
        let browser = Req {
            origin: Some(EXT),
            ..plugin("POST", bulk, Some(&basic))
        };
        assert_eq!(handle(&ctx, &browser, beats).status, 403);

        let queued = queued.lock().unwrap();
        let ua = Some("wakatime/v1.102.1 (linux) go1.22.5 vim/9.1 vim-wakatime/11.2.0".to_string());
        assert_eq!(queued.len(), 2, "only what was accepted");
        assert_eq!(
            queued[0],
            Entry {
                bulk: true,
                user_agent: ua.clone(),
                machine_name: Some("laptop".into()),
                timezone: Some("Europe/Berlin".into()),
                body: beats.to_vec()
            }
        );
        assert_eq!(
            queued[1],
            Entry {
                bulk: false,
                user_agent: ua,
                machine_name: None,
                timezone: None,
                body: br#"{"time":5}"#.to_vec()
            }
        );
        assert!(
            ctx.shadow.nudged(),
            "wakatime-cli just ran, so the shadow runs too"
        );
    }

    #[test]
    fn the_shadow_has_its_own_key_and_its_heartbeats_go_nowhere() {
        let (tx, rx) = mpsc::channel();
        let queued = Arc::new(Mutex::new(Vec::new()));
        let log = queued.clone();
        let ctx = Ctx::with_lookups(
            PORT,
            SECRET.to_string(),
            status::shared(),
            Arc::new(BrowserState::default()),
            no_exclusions(),
            tx,
            Box::new(|_| None),
            Box::new(|| Some(KEY.to_string())),
            Box::new(move |entry| log.lock().unwrap().push(entry)),
            waka(),
        );
        ctx.sessions.note("s1", std::path::Path::new("/nowhere/w"));
        let bulk = "/shadow/v1/users/current/heartbeats.bulk";
        let beats = br#"[
            {"entity":"/nowhere/a.rs","type":"file","time":1700000000.25},
            {"entity":"Claude s1","type":"app","time":1700000001.0,"ai_session":"s1","user_agent":"wakatime/v2 (x) go1 claude-code/2"}
        ]"#;
        let editor = format!("Basic {}", BASE64.encode(KEY));
        assert_eq!(
            handle(&ctx, &plugin("POST", bulk, Some(&editor)), beats).status,
            401,
            "the editor key is not the shadow's"
        );
        let shadow = format!("Basic {}", BASE64.encode(SHADOW_KEY));
        let relay = plugin(
            "POST",
            "/wakatime/v1/users/current/heartbeats.bulk",
            Some(&shadow),
        );
        assert_eq!(
            handle(&ctx, &relay, beats).status,
            401,
            "nor the other way round"
        );
        let resp = handle(&ctx, &plugin("POST", bulk, Some(&shadow)), beats);
        assert_eq!(resp.status, 202);
        assert_eq!(
            json_of(&resp)["responses"].as_array().map(Vec::len),
            Some(2)
        );
        let Ok(Msg::Event(e)) = rx.try_recv() else {
            panic!("the agent's heartbeat is recorded")
        };
        assert!(
            matches!(e.kind, Kind::AiHeartbeat { sent: false, at, .. } if at == 1_700_000_001.0)
        );
        assert!(
            rx.try_recv().is_err(),
            "an editor's heartbeat never comes from the shadow"
        );
        assert!(queued.lock().unwrap().is_empty(), "nothing is passed on");
        assert!(!ctx.shadow.nudged(), "and it doesn't set itself off again");
        let browser = Req {
            origin: Some(EXT),
            ..plugin("POST", bulk, Some(&shadow))
        };
        assert_eq!(handle(&ctx, &browser, beats).status, 403);
    }

    #[test]
    fn wakatime_calls_without_a_key_on_file_are_refused() {
        let (tx, _rx) = mpsc::channel();
        let ctx = Ctx::with_lookups(
            PORT,
            SECRET.to_string(),
            status::shared(),
            Arc::new(BrowserState::default()),
            no_exclusions(),
            tx,
            Box::new(|_| None),
            Box::new(|| None),
            Box::new(|_| {}),
            waka(),
        );
        let basic = format!("Basic {}", BASE64.encode(KEY));
        assert_eq!(
            handle(
                &ctx,
                &plugin(
                    "GET",
                    "/wakatime/v1/users/current/statusbar/today",
                    Some(&basic)
                ),
                b""
            )
            .status,
            401
        );
    }

    #[test]
    fn heartbeat_bodies_may_be_larger_than_other_calls() {
        let (ctx, _rx) = ctx();
        let basic = format!("Basic {}", BASE64.encode(KEY));
        let big = Req {
            length: Some(MAX_BODY * 4),
            ..plugin(
                "POST",
                "/wakatime/v1/users/current/heartbeats.bulk",
                Some(&basic),
            )
        };
        assert!(check(&ctx, &big).is_ok());
        let too_big = Req {
            length: Some(MAX_HEARTBEAT_BODY + 1),
            ..big
        };
        assert_eq!(check(&ctx, &too_big).err().map(|r| r.status), Some(413));
        let tab = Req {
            length: Some(MAX_BODY + 1),
            ..post("/v1/browser/tab", Some(EXT), None)
        };
        assert_eq!(check(&ctx, &tab).err().map(|r| r.status), Some(413));
    }
}
