//! Proof requests (`tracker/docs/proof.md`): the server asks for the pictures of a few minutes, and the user may send
//! them. Nothing leaves this computer before they press send, and the pictures go through the tracker, which holds the
//! device token. The page names a request and nothing else: which pictures those are is worked out here, and each one
//! is read with `review_picture`, so what is cut is not sent and what is covered is painted over first.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::thread;
use std::time::Duration;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager};

use super::edit_review::{joined, masks_on, Range};
use super::footage::{Entry, LATE_MS};
use super::identity::digest;
use super::replay::Recorder;
use super::{lock, wall_ms, Shared};
use crate::bridge;
use crate::notice::Asked;

const SENDING_EVENT: &str = "proof://sending";
/// What the server takes for one picture.
const PICTURE_BYTES: usize = 4 * 1024 * 1024;
/// Fewer than this show no captured time, and the server refuses them.
const FEWEST: usize = 2;
/// How often one call is made before the send stops. Sending again goes on where it stopped.
const TRIES: u32 = 4;
const CHANGED: &str = "What would be sent has changed. Look at it again, then send.";

/// One request, as the server describes it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Request {
    id: i64,
    why: String,
    start_ms: i64,
    end_ms: i64,
    due_ms: i64,
    status: String,
    note: Option<String>,
    /// How many pictures the server has
    pictures: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Checks {
    /// `ok`, `signed_out`, or `unsupported` where the server or the tracker has no proof requests
    state: String,
    #[serde(default)]
    on: bool,
    #[serde(default)]
    requests: Vec<Request>,
    #[serde(default, skip_deserializing)]
    sending: Option<Sending>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sending {
    id: i64,
    sent: u32,
    total: u32,
    done: bool,
    error: Option<String>,
}

/// What the server already has of a send that did not finish.
#[derive(Debug, Default)]
struct Uploaded {
    id: i64,
    version: String,
    at_ms: HashSet<i64>,
}

#[derive(Default)]
pub struct Proof {
    /// As last heard from the server. The minutes of a request come from here and never from the page.
    requests: Mutex<Vec<Request>>,
    sending: Mutex<Option<Sending>>,
    uploaded: Mutex<Uploaded>,
}

/// One picture that would be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Chosen {
    /// When it was taken, by the clock of the computer
    pub at_ms: i64,
    /// The recording it is read from, and its time there
    pub recording: String,
    pub source_ms: i64,
}

/// A recording with pictures from the minutes asked for, where the user can cut and cover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: String,
    pub name: String,
    /// The part of it that lies in the minutes asked for, in its own times
    pub range: Range,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Plan {
    pub pictures: Vec<Chosen>,
    pub recordings: Vec<Part>,
    /// Captured time of the minutes that the pictures show, and all that was captured of them, cut or not
    pub covered_ms: i64,
    pub recorded_ms: i64,
    /// Recordings left out because their cuts cannot be read
    pub unreadable: u32,
    /// Changes whenever the pictures or what is painted on them does
    pub version: String,
}

#[derive(Debug, Serialize)]
pub struct Prepared {
    id: i64,
    version: String,
    /// When each picture was taken
    pictures: Vec<i64>,
    covered_ms: i64,
    cut_ms: i64,
    missing_ms: i64,
    recordings: Vec<Part>,
    unreadable: u32,
}

fn total(ranges: Vec<Range>) -> i64 {
    joined(ranges).iter().map(|r| r.end_ms - r.start_ms).sum()
}

impl Recorder {
    /// The pictures of every kept recording that a reviewer could get and that were taken from `from_ms` to `to_ms`.
    pub(super) fn requested(&self, from_ms: i64, to_ms: i64) -> Plan {
        let asked = |at: i64| (from_ms..=to_ms).contains(&at);
        let window = Range { start_ms: from_ms, end_ms: to_ms };
        let mut pictures = BTreeMap::new();
        let (mut covered, mut recorded) = (Vec::new(), Vec::new());
        let mut parts: Vec<(Part, BTreeSet<i64>)> = Vec::new();
        let mut marks = BTreeMap::new();
        let mut unreadable = 0;
        for id in self.kept_ids() {
            let Ok(position) = self.position(&id) else {
                continue;
            };
            let (Some(run), segments) = self.segments(&self.kept[position]) else {
                continue;
            };
            // When each picture was taken. It differs from its time in the recording only if the clock was set.
            let taken: BTreeMap<u32, i64> = (segments.iter())
                .flat_map(|segment| segment.entries.iter().filter_map(|entry| match entry {
                    Entry::Frame { t, n, .. } => Some((*n, segment.wall(*t)?)),
                    _ => None,
                }))
                .filter(|(_, at)| asked(*at))
                .collect();
            if taken.is_empty() {
                continue;
            }
            let Ok((source, edits, outcome)) = self.written_source(&id).and_then(|found| self.review_of(found)) else {
                unreadable += 1;
                continue;
            };
            let here: Vec<_> = source.shots.iter().filter_map(|shot| Some((shot, *taken.get(&shot.n)?))).collect();
            let Some((first, last)) = here.first().zip(here.last()) else {
                continue;
            };
            let offset = first.1 - first.0.at_ms;
            let by_clock = |ranges: &[Range]| {
                let moved = ranges.iter().filter_map(|r| Range::new(r.start_ms + offset, r.end_ms + offset));
                moved.filter_map(|r| r.within(&window)).collect::<Vec<_>>()
            };
            recorded.extend(by_clock(&source.captured()));
            covered.extend(by_clock(&outcome.review.covered));
            for shot in &outcome.sent {
                let Some(&at_ms) = taken.get(&shot.n) else {
                    continue;
                };
                let chosen = Chosen { at_ms, recording: id.clone(), source_ms: shot.at_ms };
                pictures.entry(at_ms).or_insert(chosen);
                marks.entry(at_ms).or_insert_with(|| (shot.n, masks_on(shot, &edits.masks).into_iter().cloned().collect::<Vec<_>>()));
            }
            let part = Part {
                name: run.surface.name.clone(),
                range: Range { start_ms: first.0.at_ms, end_ms: last.0.at_ms + 1 },
                id,
            };
            parts.push((part, here.iter().map(|(_, at)| *at).collect()));
        }
        // A clip and a session often hold the same minutes, and edits count for both, so one of them is enough.
        parts.sort_by_key(|(_, times)| std::cmp::Reverse(times.len()));
        let mut recordings: Vec<(Part, BTreeSet<i64>)> = Vec::new();
        for (part, times) in parts {
            if !recordings.iter().any(|(_, known)| times.is_subset(known)) {
                recordings.push((part, times));
            }
        }
        recordings.sort_by_key(|(_, times)| times.first().copied());
        let version = digest(&serde_json::to_vec(&marks).unwrap_or_default());
        Plan {
            pictures: pictures.into_values().collect(),
            recordings: recordings.into_iter().map(|(part, _)| part).collect(),
            covered_ms: total(covered),
            recorded_ms: total(recorded),
            unreadable,
            version,
        }
    }
}

/// How a call went that did not work.
enum Fail {
    /// Worth another try, after so many seconds if the server said
    Again(Option<u64>, &'static str),
    Stop(String),
}

/// The tracker's local API, see `bridge::proof_call`.
type Call = dyn Fn(bool, &str, Option<(&str, &[u8])>) -> Result<(u16, Vec<u8>), String>;

fn answer(reply: Result<(u16, Vec<u8>), String>) -> Result<Value, Fail> {
    let Ok((status, body)) = reply else {
        return Err(Fail::Again(None, "The tracker is not running or did not answer."));
    };
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let said = body["error"].as_str().unwrap_or("refused");
    let stop = |words: &str| Err(Fail::Stop(words.to_string()));
    match status {
        200 => Ok(body),
        429 | 503 => Err(Fail::Again(body["retry_after"].as_u64(), "The server is busy. Try again in a while.")),
        502 => Err(Fail::Again(None, "The server cannot be reached.")),
        401 => stop("Sign in on this computer again to use picture checks."),
        404 => stop("This request is not there any more."),
        410 => stop("This request has run out."),
        _ => {
            let mut letters = said.chars();
            let first = letters.next().map(|c| c.to_ascii_uppercase()).unwrap_or_default();
            Err(Fail::Stop(format!("{first}{}.", letters.as_str())))
        }
    }
}

fn patiently(call: &Call, path: &str, body: Option<(&str, &[u8])>, wait: &dyn Fn(Duration)) -> Result<Value, String> {
    let mut tries = 1;
    loop {
        match answer(call(true, path, body)) {
            Ok(value) => return Ok(value),
            Err(Fail::Again(after, _)) if tries < TRIES => {
                wait(Duration::from_secs(after.unwrap_or(1 << tries).min(60)));
                tries += 1;
            }
            Err(Fail::Again(_, words)) => return Err(words.to_string()),
            Err(Fail::Stop(words)) => return Err(words),
        }
    }
}

/// Puts the pictures on the server and hands them to reviewers. `version` is what the user looked at: nothing else is
/// sent, also not when it changes on the way.
#[allow(clippy::too_many_arguments)]
fn deliver(
    call: &Call,
    id: i64,
    version: &str,
    uploaded: &mut Uploaded,
    plan: &dyn Fn() -> Plan,
    picture: &dyn Fn(&Chosen) -> Result<Vec<u8>, String>,
    progress: &dyn Fn(u32, u32),
    wait: &dyn Fn(Duration),
) -> Result<(), String> {
    let wanted = plan();
    if wanted.version != version {
        return Err(CHANGED.to_string());
    }
    if wanted.pictures.len() < FEWEST {
        return Err("At least two pictures are needed.".to_string());
    }
    let withdraw = format!("/v1/proof/{id}/withdraw");
    // Whatever an earlier send left there may hold what has been cut or covered since.
    if (uploaded.id, uploaded.version.as_str()) != (id, version) {
        patiently(call, &withdraw, None, wait)?;
        *uploaded = Uploaded { id, version: version.to_string(), at_ms: HashSet::new() };
    }
    let total = wanted.pictures.len() as u32;
    let result = (|| {
        for chosen in &wanted.pictures {
            if !uploaded.at_ms.contains(&chosen.at_ms) {
                let bytes = picture(chosen)?;
                let path = format!("/v1/proof/{id}/pictures/{}", chosen.at_ms);
                patiently(call, &path, Some(("image/jpeg", &bytes)), wait)?;
                uploaded.at_ms.insert(chosen.at_ms);
            }
            progress(uploaded.at_ms.len() as u32, total);
        }
        if plan().version != version {
            return Err(CHANGED.to_string());
        }
        // Version 1 of the Send text, the one that says programs can fetch the pictures and keep them.
        let terms: (&str, &[u8]) = ("application/json", br#"{"terms":1}"#);
        match patiently(call, &format!("/v1/proof/{id}/send"), Some(terms), wait) {
            // The answer to an earlier try got lost on the way.
            Err(words) if words == "Already sent." => Ok(()),
            sent => sent.map(drop),
        }
    })();
    if result.is_ok() {
        *uploaded = Uploaded::default();
    } else if plan().version != version && patiently(call, &withdraw, None, wait).is_ok() {
        // Cut or covered while the pictures were on their way: what got there goes.
        *uploaded = Uploaded::default();
    }
    result
}

/// What is sent: a JPEG the server takes. The recorder's own JPEG files go as they are.
fn as_jpeg(file: Vec<u8>) -> Result<Vec<u8>, String> {
    if file.starts_with(&[0xff, 0xd8, 0xff]) && file.len() <= PICTURE_BYTES {
        return Ok(file);
    }
    smaller(&file, PICTURE_BYTES).ok_or_else(|| "A picture could not be made into one that can be sent.".to_string())
}

#[cfg(windows)]
fn smaller(file: &[u8], most: usize) -> Option<Vec<u8>> {
    use image::codecs::jpeg::JpegEncoder;
    use image::imageops::{resize, FilterType};

    let mut picture = image::load_from_memory(file).ok()?.into_rgb8();
    while picture.width() >= 16 && picture.height() >= 16 {
        for quality in [90, 75, 60] {
            let mut out = Vec::new();
            picture.write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality)).ok()?;
            if out.len() <= most {
                return Some(out);
            }
        }
        let (width, height) = picture.dimensions();
        picture = resize(&picture, width * 3 / 4, height * 3 / 4, FilterType::Triangle);
    }
    None
}

/// There is nothing to convert: only Windows can capture.
#[cfg(not(windows))]
fn smaller(_: &[u8], _: usize) -> Option<Vec<u8>> {
    None
}

/// The one way a picture leaves for the server, and the preview of it.
fn outgoing(app: &AppHandle, chosen: &Chosen) -> Result<Vec<u8>, String> {
    let shared = app.state::<Shared>();
    let picture = lock(&shared.inner).recorder.review_picture(&chosen.recording, chosen.source_ms)?;
    as_jpeg(picture.open()?)
}

fn plan_for(app: &AppHandle, request: &Request) -> Plan {
    lock(&app.state::<Shared>().inner).recorder.requested(request.start_ms, request.end_ms)
}

/// Asks the server through the tracker. A tracker without the endpoint means no proof requests.
fn fetch(app: &AppHandle) -> Result<Checks, String> {
    let reply = bridge::proof_call(false, "/v1/proof", None)?;
    let state = app.state::<Proof>();
    let mut checks: Checks = match reply.0 {
        404 => Checks { state: "unsupported".to_string(), ..Checks::default() },
        _ => {
            let body = answer(Ok(reply)).map_err(|fail| match fail {
                Fail::Again(_, words) => words.to_string(),
                Fail::Stop(words) => words,
            })?;
            serde_json::from_value(body).map_err(|_| "The list of requests could not be read.".to_string())?
        }
    };
    lock(&state.requests).clone_from(&checks.requests);
    checks.sending = lock(&state.sending).clone();
    Ok(checks)
}

/// The requests to tell about: the open ones, and none while picture checks are off.
pub(crate) fn asked(app: &AppHandle) -> Result<Vec<Asked>, String> {
    let checks = fetch(app)?;
    let now = wall_ms();
    let open = |r: &&Request| checks.on && r.status == "open" && r.due_ms > now;
    let told = |r: &Request| Asked {
        id: r.id,
        start_ms: r.start_ms,
        end_ms: r.end_ms,
        due_ms: r.due_ms,
    };
    Ok(checks.requests.iter().filter(open).map(told).collect())
}

/// The request as the server told it, if it still takes pictures.
fn open_request(app: &AppHandle, id: i64) -> Result<Request, String> {
    let known = || lock(&app.state::<Proof>().requests).iter().find(|r| r.id == id).cloned();
    let request = match known() {
        Some(request) => request,
        None => {
            fetch(app)?;
            known().ok_or("This request is not there any more.")?
        }
    };
    if request.status != "open" || request.due_ms <= wall_ms() {
        return Err("This request does not take pictures any more.".to_string());
    }
    Ok(request)
}

fn busy(proof: &Proof) -> bool {
    lock(&proof.sending).as_ref().is_some_and(|s| !s.done)
}

async fn blocking<T: Send + 'static>(run: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let done = tauri::async_runtime::spawn_blocking(run).await;
    done.map_err(|_| "The app could not complete that.".to_string())?
}

/// Whether checks are on, and what was asked of this computer.
#[tauri::command]
pub async fn proof_list(app: AppHandle) -> Result<Checks, String> {
    blocking(move || fetch(&app)).await
}

#[tauri::command]
pub async fn proof_set(app: AppHandle, on: bool) -> Result<Checks, String> {
    blocking(move || {
        let body = json!({ "on": on }).to_string();
        let reply = bridge::proof_call(true, "/v1/proof", Some(("application/json", body.as_bytes())));
        answer(reply).map_err(|fail| match fail {
            Fail::Again(_, words) => words.to_string(),
            Fail::Stop(words) => words,
        })?;
        fetch(&app)
    })
    .await
}

/// What would be sent for a request right now. Sends nothing.
#[tauri::command]
pub async fn proof_prepare(app: AppHandle, id: i64) -> Result<Prepared, String> {
    blocking(move || {
        let request = open_request(&app, id)?;
        let plan = plan_for(&app, &request);
        let length = request.end_ms - request.start_ms;
        Ok(Prepared {
            id,
            version: plan.version,
            pictures: plan.pictures.iter().map(|p| p.at_ms).collect(),
            covered_ms: plan.covered_ms,
            cut_ms: (plan.recorded_ms - plan.covered_ms).max(0),
            // Less than a picture short of the whole is not worth a word.
            missing_ms: Some(length - plan.recorded_ms).filter(|ms| *ms > LATE_MS as i64).unwrap_or(0),
            recordings: plan.recordings,
            unreadable: plan.unreadable,
        })
    })
    .await
}

/// One picture of what would be sent, as the very bytes that would leave.
#[tauri::command]
pub async fn proof_picture(app: AppHandle, id: i64, at_ms: i64) -> Result<Response, String> {
    blocking(move || {
        let plan = plan_for(&app, &open_request(&app, id)?);
        let chosen = plan.pictures.iter().find(|p| p.at_ms == at_ms);
        outgoing(&app, chosen.ok_or("That picture would not be sent.")?).map(Response::new)
    })
    .await
}

/// Sends what the user looked at, in the background. `proof://sending` says how far it is.
#[tauri::command]
pub async fn proof_send(app: AppHandle, id: i64, version: String) -> Result<Sending, String> {
    blocking(move || {
        // Fresh, so that a request that was answered or ran out meanwhile gets nothing.
        fetch(&app)?;
        let request = open_request(&app, id)?;
        let total = plan_for(&app, &request).pictures.len() as u32;
        let started = Sending { id, sent: 0, total, done: false, error: None };
        {
            let proof = app.state::<Proof>();
            let mut sending = lock(&proof.sending);
            if sending.as_ref().is_some_and(|s| !s.done) {
                return Err("Another send is still going on.".to_string());
            }
            *sending = Some(started.clone());
        }
        let report = started.clone();
        thread::Builder::new()
            .name("proof-send".to_string())
            .spawn(move || {
                let proof = app.state::<Proof>();
                let tell = |sending: Sending| {
                    *lock(&proof.sending) = Some(sending.clone());
                    let _ = app.emit(SENDING_EVENT, &sending);
                };
                let mut uploaded = std::mem::take(&mut *lock(&proof.uploaded));
                let result = deliver(
                    &bridge::proof_call,
                    id,
                    &version,
                    &mut uploaded,
                    &|| plan_for(&app, &request),
                    &|chosen| outgoing(&app, chosen),
                    &|sent, total| tell(Sending { sent, total, ..report.clone() }),
                    &thread::sleep,
                );
                let sent = lock(&proof.sending).as_ref().map_or(0, |s| s.sent);
                *lock(&proof.uploaded) = uploaded;
                tell(Sending { sent, done: true, error: result.err(), ..report.clone() });
            })
            .map_err(|_| "Could not start sending.".to_string())?;
        Ok(started)
    })
    .await
}

/// Takes pictures back from the server, for as long as no reviewer has answered.
#[tauri::command]
pub async fn proof_withdraw(app: AppHandle, id: i64) -> Result<Checks, String> {
    blocking(move || {
        let proof = app.state::<Proof>();
        if busy(&proof) {
            return Err("Wait until sending is done.".to_string());
        }
        patiently(&bridge::proof_call, &format!("/v1/proof/{id}/withdraw"), None, &thread::sleep)?;
        *lock(&proof.uploaded) = Uploaded::default();
        *lock(&proof.sending) = None;
        fetch(&app)
    })
    .await
}

#[cfg(all(test, windows))]
#[path = "proof_e2e.rs"]
mod e2e;

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    use super::*;

    fn plan(version: &str, pictures: &[i64]) -> Plan {
        let pictures = pictures.iter().map(|&at_ms| Chosen { at_ms, recording: "r".into(), source_ms: at_ms });
        Plan { version: version.into(), pictures: pictures.collect(), ..Plan::default() }
    }

    /// Answers with what is queued, then with 200, and notes every call.
    #[derive(Default)]
    struct Server {
        replies: RefCell<VecDeque<(u16, &'static str)>>,
        calls: RefCell<Vec<String>>,
    }

    fn run(server: &Rc<Server>, uploaded: &mut Uploaded, plans: &[Plan]) -> Result<(), String> {
        let to = server.clone();
        let call = move |_: bool, path: &str, _: Option<(&str, &[u8])>| {
            to.calls.borrow_mut().push(path.trim_start_matches("/v1/proof/7/").to_string());
            let (status, body) = to.replies.borrow_mut().pop_front().unwrap_or((200, "{}"));
            Ok((status, body.as_bytes().to_vec()))
        };
        // `Call` is for a `'static` closure.
        let call: Box<Call> = Box::new(call);
        let next = RefCell::new(0);
        let plan = || {
            let at = next.replace_with(|n| *n + 1);
            plans[at.min(plans.len() - 1)].clone()
        };
        deliver(&*call, 7, "v", uploaded, &plan, &|_| Ok(vec![0xff, 0xd8, 0xff]), &|_, _| {}, &|_| {})
    }

    #[test]
    fn a_send_clears_the_server_first_puts_each_picture_and_hands_them_over() {
        let server = Rc::new(Server::default());
        let mut uploaded = Uploaded::default();
        run(&server, &mut uploaded, &[plan("v", &[1, 2])]).unwrap();
        assert_eq!(*server.calls.borrow(), ["withdraw", "pictures/1", "pictures/2", "send"]);
        assert!(uploaded.at_ms.is_empty());
    }

    #[test]
    fn a_busy_or_unreachable_server_gets_the_same_picture_again() {
        let server = Rc::new(Server::default());
        server.replies.borrow_mut().extend([(200, "{}"), (503, r#"{"retry_after":1}"#), (502, "{}")]);
        run(&server, &mut Uploaded::default(), &[plan("v", &[1, 2])]).unwrap();
        assert_eq!(*server.calls.borrow(), ["withdraw", "pictures/1", "pictures/1", "pictures/1", "pictures/2", "send"]);
    }

    #[test]
    fn a_half_finished_send_goes_on_where_it_stopped() {
        let server = Rc::new(Server::default());
        let mut uploaded = Uploaded::default();
        server.replies.borrow_mut().extend([(200, "{}"), (200, "{}"), (502, "{}"), (502, "{}"), (502, "{}"), (502, "{}")]);
        let stopped = run(&server, &mut uploaded, &[plan("v", &[1, 2, 3])]);
        assert_eq!(stopped.unwrap_err(), "The server cannot be reached.");
        server.calls.borrow_mut().clear();
        run(&server, &mut uploaded, &[plan("v", &[1, 2, 3])]).unwrap();
        assert_eq!(*server.calls.borrow(), ["pictures/2", "pictures/3", "send"]);
    }

    #[test]
    fn a_cut_made_during_a_send_that_stops_takes_back_what_got_there() {
        let server = Rc::new(Server::default());
        server.replies.borrow_mut().extend([(200, "{}"), (200, "{}"), (410, "{}")]);
        run(&server, &mut Uploaded::default(), &[plan("v", &[1, 2]), plan("cut", &[1])]).unwrap_err();
        assert_eq!(*server.calls.borrow(), ["withdraw", "pictures/1", "pictures/2", "withdraw"]);
    }

    #[test]
    fn only_what_was_looked_at_is_sent() {
        let server = Rc::new(Server::default());
        let changed = run(&server, &mut Uploaded::default(), &[plan("other", &[1, 2])]);
        assert_eq!(changed.unwrap_err(), CHANGED);
        assert!(server.calls.borrow().is_empty());

        // A cut made while the pictures were on their way: they are taken back and not handed over.
        let changed = run(&server, &mut Uploaded::default(), &[plan("v", &[1, 2]), plan("cut", &[1])]);
        assert_eq!(changed.unwrap_err(), CHANGED);
        assert_eq!(*server.calls.borrow(), ["withdraw", "pictures/1", "pictures/2", "withdraw"]);
    }

    #[test]
    fn one_picture_or_a_request_that_ran_out_is_not_sent() {
        let server = Rc::new(Server::default());
        assert!(run(&server, &mut Uploaded::default(), &[plan("v", &[1])]).is_err());
        assert!(server.calls.borrow().is_empty());
        server.replies.borrow_mut().extend([(200, "{}"), (410, r#"{"error":"this request has run out"}"#)]);
        let out = run(&server, &mut Uploaded::default(), &[plan("v", &[1, 2])]);
        assert_eq!(out.unwrap_err(), "This request has run out.");
        assert_eq!(*server.calls.borrow(), ["withdraw", "pictures/1"]);
        // An earlier try did arrive.
        server.replies.borrow_mut().extend([(200, "{}"), (200, "{}"), (200, "{}"), (409, r#"{"error":"already sent"}"#)]);
        run(&server, &mut Uploaded::default(), &[plan("v", &[1, 2])]).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_picture_leaves_as_a_jpeg_under_the_limit() {
        use image::codecs::png::PngEncoder;
        use image::{Rgb, RgbImage};

        // Noise, which no encoder can make small.
        let noise = RgbImage::from_fn(320, 200, |x, y| {
            let v = (x * 2_654_435 + y * 40_503).wrapping_mul(2_246_822_519);
            Rgb([(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8])
        });
        let mut png = Vec::new();
        noise.write_with_encoder(PngEncoder::new(&mut png)).unwrap();
        let jpeg = as_jpeg(png.clone()).unwrap();
        assert!(jpeg.starts_with(&[0xff, 0xd8, 0xff]) && jpeg.len() <= PICTURE_BYTES);
        assert_eq!(as_jpeg(jpeg.clone()).unwrap(), jpeg, "a JPEG is not made anew");
        let small = smaller(&png, 8_000).unwrap();
        assert!(small.len() <= 8_000);
        assert!(image::load_from_memory(&small).unwrap().width() < 320);
    }
}
