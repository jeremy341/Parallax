use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::quiet::Quiet;

// T3 Code runs agents through their SDKs and servers, so a transcript like Claude Code's shows one kind of prompt whether a person typed it in the
// app or an agent, the `t3 thread` command, a scheduled task or T3 Code itself sent it. T3 Code's own store says which:
// each message has `createdBy` (user, agent, system) and `creationSource` (web, mobile, mcp, provider, server), and each
// user message is a turn item stamped when it was sent, before Claude Code writes it down.

// $T3CODE_HOME, else ~/.t3 on every system (apps/desktop DesktopStatePaths, apps/server config.ts).
pub fn default_dbs() -> Vec<PathBuf> {
    // Tests never read the real store of whoever runs them.
    if cfg!(test) {
        return Vec::new();
    }
    let mut homes: Vec<PathBuf> = std::env::var_os("T3CODE_HOME").filter(|h| !h.is_empty()).map(PathBuf::from).into_iter().collect();
    homes.extend(dirs::home_dir().map(|h| h.join(".t3")));
    homes.into_iter().map(|h| h.join("userdata").join("statev2.sqlite")).collect()
}

// The app's projects, as (title, folder). Since 0.1.10 the window is titled after the open thread and its project.
pub fn projects(dbs: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let read = |db: &PathBuf| -> Option<Vec<(String, PathBuf)>> {
        if !db.exists() {
            return None;
        }
        let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
        conn.busy_timeout(Duration::from_millis(250)).ok()?;
        let mut stmt = conn.prepare("SELECT title, workspace_root FROM projection_projects WHERE deleted_at IS NULL").ok()?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, PathBuf::from(r.get::<_, String>(1)?)))).ok()?;
        rows.collect::<Result<_, _>>().ok()
    };
    dbs.iter().filter_map(read).flatten().collect()
}

/// The folder of the project a T3 Code window title names: `project / thread`, or `thread - project` (after a status
/// and a colon) with the screen reader title on. `None` unless exactly one folder fits.
pub fn titled_folder<'a>(title: &str, projects: &'a [(String, PathBuf)]) -> Option<&'a Path> {
    let title = title.trim();
    let mut found: Option<&Path> = None;
    for (name, folder) in projects {
        let name = name.trim();
        let named = !name.is_empty() && (title.strip_prefix(name).is_some_and(|rest| rest.starts_with(" / ")) || title.strip_suffix(name).is_some_and(|rest| rest.ends_with(" - ")));
        if named && found.is_some_and(|f| f != folder) {
            return None;
        }
        if named {
            found = Some(folder);
        }
    }
    found
}


const READING_OFFERS: &str = "
    SELECT m.message_id,
           (julianday(m.updated_at) - 2440587.5) * 86400.0,
           p.workspace_root
    FROM (
        SELECT message_id, thread_id, role, streaming, updated_at
        FROM orchestration_v2_projection_messages ORDER BY rowid DESC LIMIT 512
    ) m
    JOIN orchestration_v2_projection_threads t ON t.thread_id = m.thread_id
    JOIN projection_projects p ON p.project_id = t.project_id
    WHERE m.role = 'assistant' AND m.streaming = 0
      AND t.deleted_at IS NULL AND p.deleted_at IS NULL
    ORDER BY m.updated_at, m.message_id";

const READING_OFFER_WINDOW: f64 = 300.0;

/// V2 desktop reply visibility. Provider logs still own prompt/run metrics. This
/// source projects only a completed-reply marker and project folder, never text.
pub struct ReadingOffers {
    dbs: Vec<PathBuf>,
    since: f64,
    seen: std::collections::HashMap<String, f64>,
    quiet: Vec<Quiet>,
}

fn unix_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

impl ReadingOffers {
    pub fn new(dbs: Vec<PathBuf>) -> Self {
        let quiet = dbs.iter().map(|_| Quiet::default()).collect();
        Self { dbs, since: unix_now(), seen: Default::default(), quiet }
    }

    fn recent(&mut self, now: f64) -> Vec<super::Found> {
        let since = self.since.max(now - READING_OFFER_WINDOW);
        self.seen.retain(|_, at| *at >= since);
        let mut out = Vec::new();
        for (db, quiet) in self.dbs.iter().zip(&mut self.quiet) {
            let Some(pending) = quiet.check(db) else { continue };
            let Ok(conn) = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { continue };
            if conn.busy_timeout(Duration::from_millis(250)).is_err() { continue; }
            let Ok(mut query) = conn.prepare(READING_OFFERS) else { continue };
            let Ok(rows) = query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?))) else { continue };
            let mut all = true;
            for row in rows {
                let Ok((id, at, folder)) = row else {
                    all = false;
                    continue;
                };
                let id = blake3::hash(id.as_bytes()).to_hex().to_string();
                // A reply finished after `now` was taken is offered by the next poll.
                all &= at <= now;
                if at < since || at > now || folder.is_empty() || self.seen.contains_key(&id) { continue; }
                self.seen.insert(id, at);
                out.push(super::Found { ts: at, cwd: Some(PathBuf::from(folder)), kind: crate::event::Kind::ReadingOffer {} });
            }
            if all {
                quiet.done(pending);
            }
        }
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }
}

impl super::Source for ReadingOffers {
    fn name(&self) -> &'static str { "t3-code" }
    fn poll(&mut self) -> Vec<super::Found> { self.recent(unix_now()) }
    fn state(&self) -> serde_json::Value {
        serde_json::json!({ "since": self.since, "seen": self.seen })
    }
    fn restore(&mut self, state: &serde_json::Value) {
        let now = unix_now();
        self.since = state.get("since").and_then(serde_json::Value::as_f64)
            .filter(|t| t.is_finite() && *t <= now).unwrap_or(now).max(now - READING_OFFER_WINDOW);
        self.seen = state.get("seen").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    }
}

const ITEMS: &str = "
    SELECT (julianday(json_extract(i.payload_json, '$.startedAt')) - 2440587.5) * 86400.0,
           json_extract(m.payload_json, '$.createdBy'),
           json_extract(m.payload_json, '$.creationSource'),
           COALESCE(json_type(m.payload_json, '$.scheduledTaskId'), json_type(i.payload_json, '$.scheduledTaskId'),
                    json_type(m.payload_json, '$.senderThreadId'), json_type(i.payload_json, '$.senderThreadId'),
                    json_type(m.payload_json, '$.linkedSender'), json_type(i.payload_json, '$.linkedSender')),
           COALESCE(json_type(m.payload_json, '$.idleCompaction'), json_type(i.payload_json, '$.idleCompaction'))
    FROM orchestration_v2_projection_provider_threads p
    LEFT JOIN orchestration_v2_projection_turn_items i ON i.provider_thread_id = p.provider_thread_id AND i.type = 'user_message'
    LEFT JOIN orchestration_v2_projection_messages m ON m.message_id = json_extract(i.payload_json, '$.messageId')
    WHERE json_extract(p.payload_json, '$.nativeThreadRef.nativeId') = ?1";

// A new session's id reaches T3 Code's store a moment after Claude Code writes the first prompt down.
const WAIT: Duration = Duration::from_millis(500);
const TRIES: usize = 4;
const FRESH_SECS: f64 = 15.0;
// After a store could not be asked, lookups this soon after try once, so a broken store does not stall a long reread.
const FAILED_PAUSE: Duration = Duration::from_secs(10);

/// Sessions whose last prompt time is kept.
const LAST_KEPT: usize = 1000;

struct Item {
    at: f64,
    typed: Option<bool>,
}

// The store is there and could not be asked: locked, busy, unreadable, or the query failed.
struct Failed;

// What one look at the stores gave.
enum Answer {
    Says(bool),
    // A person's thread that T3 Code has no message of yet.
    NotYet,
    Never,
    // No store, or none with a layout this knows.
    NoStore,
    Failed,
}

pub struct T3Code {
    dbs: Vec<PathBuf>,
    // Sessions a store answered it never heard of.
    unknown: HashSet<String>,
    failed: Option<Instant>,
    // When each session got its last prompt, for `sent`.
    last: HashMap<String, f64>,
}

impl T3Code {
    pub fn new(dbs: Vec<PathBuf>) -> T3Code {
        T3Code { dbs, unknown: HashSet::new(), failed: None, last: HashMap::new() }
    }

    /// What `typed` says of a prompt, for a harness other than Claude Code. It keeps the time of each session's
    /// prompt before. `wait` as in `typed`. `marked`: the log itself says T3 Code runs the session, so when the store
    /// cannot be asked the prompt is not taken for a typed one.
    pub fn sent(&mut self, session: &str, ts: f64, text: &str, wait: bool, marked: bool) -> Option<bool> {
        // A log read again from its start gives prompts older than the last one.
        let after = self.last.get(session).copied().filter(|after| *after < ts);
        let answer = self.look_up(session, after, ts, wait, false);
        if matches!(answer, Answer::NotYet | Answer::Never | Answer::NoStore) {
            return None;
        }
        // T3 Code keeps no message for the prompt it wakes a thread with.
        if wakes_thread(text) {
            return Some(false);
        }
        self.last.insert(session.to_string(), ts);
        if self.last.len() > LAST_KEPT {
            let oldest = self.last.iter().min_by(|a, b| a.1.total_cmp(b.1)).map(|(k, _)| k.clone());
            oldest.and_then(|k| self.last.remove(&k));
        }
        match answer {
            Answer::Says(typed) => Some(typed),
            _ => marked.then_some(false),
        }
    }

    /// What a restart must not lose of `sent`.
    pub fn state(&self) -> serde_json::Value {
        serde_json::json!(self.last)
    }

    pub fn restore(&mut self, state: &serde_json::Value) {
        if let Some(last) = state.get("t3").cloned().and_then(|v| serde_json::from_value(v).ok()) {
            self.last = last;
        }
    }

    /// Whether the prompt Claude Code got at `ts` in `session` is one a person typed in the T3 Code app. `after` is the
    /// prompt before it in the session. `None` when T3 Code's store does not say: no store, a layout this does not
    /// know, or a session it never heard of. A store that cannot be asked gives `Some(false)`, as the caller only asks
    /// about sessions Claude Code says T3 Code runs.
    pub fn typed(&mut self, session: &str, after: Option<f64>, ts: f64) -> Option<bool> {
        match self.look_up(session, after, ts, true, true) {
            Answer::Says(typed) => Some(typed),
            Answer::Failed => Some(false),
            _ => None,
        }
    }

    // `wait`: give a session the store has not heard of yet a moment to get there. A store that cannot be asked is
    // tried again either way. Only "never heard of it" is remembered.
    fn look_up(&mut self, session: &str, after: Option<f64>, ts: f64, wait: bool, claude: bool) -> Answer {
        if self.unknown.contains(session) {
            return Answer::Never;
        }
        let fresh = wait && SystemTime::now().duration_since(UNIX_EPOCH).is_ok_and(|now| now.as_secs_f64() - ts < FRESH_SECS);
        let tries = if self.failed.is_some_and(|at| at.elapsed() < FAILED_PAUSE) { 1 } else { TRIES };
        let mut attempt = 1;
        loop {
            let answer = self.ask(session, after, ts, claude);
            let again = match answer {
                Answer::Failed => true,
                Answer::NotYet | Answer::Never => fresh,
                Answer::Says(_) | Answer::NoStore => false,
            };
            if again && attempt < tries {
                attempt += 1;
                thread::sleep(WAIT);
                continue;
            }
            match answer {
                Answer::Failed => self.failed = Some(Instant::now()),
                Answer::Never => {
                    self.unknown.insert(session.to_string());
                }
                _ => {}
            }
            return answer;
        }
    }

    // `claude`: a session with no message at all has no typed prompt, as the entrypoint already says T3 Code runs it.
    // Another harness's session may be one typed in elsewhere, so there only a thread no person made says that.
    fn ask(&self, session: &str, after: Option<f64>, ts: f64, claude: bool) -> Answer {
        let (mut answered, mut failed) = (false, false);
        for db in &self.dbs {
            match items(db, session) {
                Ok(Lookup::Session(false, _)) if !claude => {
                    return match made_without_a_person(db, session) {
                        Ok(true) => Answer::Says(false),
                        Ok(false) => Answer::NotYet,
                        Err(Failed) => Answer::Failed,
                    };
                }
                Ok(Lookup::Session(_, items)) => return verdict(&items, after, ts).map_or(Answer::NoStore, Answer::Says),
                Ok(Lookup::NoSession) => answered = true,
                Ok(Lookup::NoStore) => {}
                Err(Failed) => failed = true,
            }
        }
        match (failed, answered) {
            (true, _) => Answer::Failed,
            (false, true) => Answer::Never,
            (false, false) => Answer::NoStore,
        }
    }
}

fn open_store(db: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    conn.busy_timeout(Duration::from_millis(250))?;
    // Turn items have no index on their provider thread. Left to itself SQLite builds one for every query, a copy of
    // every item's payload, which took minutes on a store of a few GB. T3 Code's index of user messages is small to scan.
    conn.pragma_update(None, "automatic_index", false)?;
    Ok(conn)
}

// A layout this does not know says nothing, now or on another try.
fn other_layout(e: &rusqlite::Error) -> bool {
    let text = e.to_string();
    text.contains("no such table") || text.contains("no such column")
}

// Whether an agent or T3 Code itself, not a person, made the app thread of the agent's session `session`.
fn made_without_a_person(db: &Path, session: &str) -> Result<bool, Failed> {
    const SQL: &str = "
        SELECT json_extract(t.payload_json, '$.createdBy') FROM orchestration_v2_projection_provider_threads p
        JOIN orchestration_v2_projection_threads t ON t.thread_id = p.thread_id
        WHERE json_extract(p.payload_json, '$.nativeThreadRef.nativeId') = ?1";
    let by = open_store(db).and_then(|c| c.query_row(SQL, [session], |r| r.get::<_, Option<String>>(0)).optional());
    match by {
        Ok(by) => Ok(matches!(by.flatten().as_deref(), Some("agent" | "system"))),
        Err(e) if other_layout(&e) => Ok(false),
        Err(_) => Err(Failed),
    }
}

enum Lookup {
    NoStore,
    NoSession,
    // Whether T3 Code ever sent it a message, a compaction included, and the user messages, oldest first.
    Session(bool, Vec<Item>),
}

// What the store has of the agent's session `session`.
fn items(db: &Path, session: &str) -> Result<Lookup, Failed> {
    match db.try_exists() {
        Ok(true) => {}
        Ok(false) => return Ok(Lookup::NoStore),
        Err(_) => return Err(Failed),
    }
    match query(db, session) {
        Ok(found) => Ok(found),
        Err(e) if other_layout(&e) => Ok(Lookup::NoStore),
        Err(_) => Err(Failed),
    }
}

fn query(db: &Path, session: &str) -> rusqlite::Result<Lookup> {
    let conn = open_store(db)?;
    let mut stmt = conn.prepare(ITEMS)?;
    let rows = stmt.query_map([session], |r| {
        Ok((r.get::<_, Option<f64>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?))
    })?;
    let (mut known, mut any) = (false, false);
    let mut out = Vec::new();
    for row in rows {
        let (at, by, source, other, compaction) = row?;
        known = true;
        // T3 Code compacts a thread left idle by sending `/compact` ahead of the prompt the person typed next. Claude Code
        // logs a command for it and no prompt, so it says nothing about the prompt that follows.
        if compaction.is_some() {
            any = true;
            continue;
        }
        // A provider thread with no user message yet comes back as one row of nulls.
        let Some(at) = at else { continue };
        any = true;
        let typed = match (by.as_deref(), source.as_deref()) {
            (Some(by), Some(source)) => Some(by == "user" && matches!(source, "web" | "mobile") && other.is_none()),
            _ => None,
        };
        out.push(Item { at, typed });
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(if known { Lookup::Session(any, out) } else { Lookup::NoSession })
}

/// When a task it delegated ends, T3 Code wakes the thread with a prompt that starts like this.
pub(crate) fn wakes_thread(prompt: &str) -> bool {
    prompt.trim_start().starts_with("Delegated task node:")
}

// The message behind a prompt was sent before `ts` and after the prompt before it, unless it waited in the queue behind
// another. So a prompt counts only when every message sent in that stretch was typed: an agent's message in it could be
// this prompt. With no prompt before it to go by, only the newest message is looked at.
fn verdict(items: &[Item], after: Option<f64>, ts: f64) -> Option<bool> {
    let sent: Vec<&Item> = items.iter().filter(|i| i.at <= ts).collect();
    let stretch = match after {
        Some(after) => sent.into_iter().filter(|i| i.at > after).collect(),
        None => sent.last().copied().into_iter().collect::<Vec<_>>(),
    };
    if stretch.iter().any(|i| i.typed.is_none()) {
        return None;
    }
    Some(!stretch.is_empty() && stretch.iter().all(|i| i.typed == Some(true)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const SCHEMA: &str = "
        CREATE TABLE orchestration_v2_projection_provider_threads (provider_thread_id TEXT PRIMARY KEY, thread_id TEXT, payload_json TEXT NOT NULL);
        CREATE TABLE orchestration_v2_projection_threads (thread_id TEXT PRIMARY KEY, payload_json TEXT NOT NULL);
        CREATE TABLE orchestration_v2_projection_turn_items (turn_item_id TEXT PRIMARY KEY, provider_thread_id TEXT, type TEXT NOT NULL, payload_json TEXT NOT NULL);
        CREATE TABLE orchestration_v2_projection_messages (message_id TEXT PRIMARY KEY, payload_json TEXT NOT NULL);";

    pub(crate) struct Store {
        pub(crate) path: PathBuf,
        conn: Connection,
        n: usize,
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("parallax-t3code-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn store(name: &str) -> Store {
        let path = scratch(name).join("statev2.sqlite");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        Store { path, conn, n: 0 }
    }

    impl Drop for Store {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.path.parent().unwrap());
        }
    }

    impl Store {
        pub(crate) fn thread(&self, id: &str, session: &str) {
            let payload = serde_json::json!({ "id": id, "nativeThreadRef": { "nativeId": session, "strength": "strong" } }).to_string();
            self.conn.execute("INSERT INTO orchestration_v2_projection_provider_threads VALUES (?1, ?1, ?2)", [id, &payload]).unwrap();
        }

        // The app thread behind provider thread `id`, made by `by`.
        pub(crate) fn made_by(&self, id: &str, by: &str) {
            let payload = serde_json::json!({ "createdBy": by }).to_string();
            self.conn.execute("INSERT INTO orchestration_v2_projection_threads VALUES (?1, ?2)", [id, &payload]).unwrap();
        }

        // `at` is seconds past 2026-11-07T05:00:00Z; `extra` goes into the message as more fields.
        pub(crate) fn message(&mut self, thread: &str, at: u32, by: &str, source: &str, extra: &str) {
            self.n += 1;
            let (item, message) = (format!("i{}", self.n), format!("m{}", self.n));
            let started = format!("2026-11-07T05:{:02}:{:02}.500Z", at / 60, at % 60);
            let payload = format!(r#"{{"id":"{item}","type":"user_message","messageId":"{message}","startedAt":"{started}","text":"hi"}}"#);
            self.conn.execute("INSERT INTO orchestration_v2_projection_turn_items VALUES (?1, ?2, 'user_message', ?3)", [&item, thread, &payload]).unwrap();
            let fields = if by.is_empty() { String::new() } else { format!(r#","createdBy":"{by}","creationSource":"{source}""#) };
            let payload = format!(r#"{{"id":"{message}","role":"user","text":"hi"{fields}{extra}}}"#);
            self.conn.execute("INSERT INTO orchestration_v2_projection_messages VALUES (?1, ?2)", [&message, &payload]).unwrap();
        }

        fn typed(&self, session: &str, after: Option<u32>, at: u32) -> Option<bool> {
            T3Code::new(vec![self.path.clone()]).typed(session, after.map(secs), secs(at))
        }
    }

    // 2026-11-07T05:00:00Z, well in the past so nothing waits for a fresh session.
    fn secs(at: u32) -> f64 {
        1_794_027_600.0 + f64::from(at)
    }

    #[test]
    fn a_window_title_names_one_project_or_none() {
        let s = store("projects");
        s.conn.execute_batch("CREATE TABLE projection_projects (project_id TEXT, title TEXT, workspace_root TEXT, deleted_at TEXT);
            INSERT INTO projection_projects VALUES ('1', 'parallax', '/w/parallax', NULL), ('2', 'site', '/w/site', NULL), ('3', 'site / v2', '/w/v2', NULL),
            ('4', 'parallax', '/w/parallax', NULL), ('5', 'gone', '/w/gone', '2026-11-01T00:00:00Z'), ('6', 'twin', '/a/twin', NULL), ('7', 'twin', '/b/twin', NULL);").unwrap();
        let all = projects(&[s.path.clone(), s.path.with_file_name("missing.sqlite")]);
        assert_eq!(all.len(), 6);
        let folder = |title: &str| titled_folder(title, &all).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(folder("parallax / Fix the parser test"), Some("/w/parallax".into()));
        assert_eq!(folder("Fix the parser test - parallax"), Some("/w/parallax".into()));
        assert_eq!(folder("Working: Fix the parser test - parallax"), Some("/w/parallax".into()));
        assert_eq!(folder("parallax / look at site / again"), Some("/w/parallax".into()));
        assert_eq!(folder("T3 Code (Beta)"), None);
        assert_eq!(folder("parallax"), None);
        assert_eq!(folder("parallaxx / thread"), None);
        assert_eq!(folder("gone / thread"), None);
        // Two projects fit: `site` with a thread named `v2 / x`, or `site / v2`.
        assert_eq!(folder("site / v2 / x"), None);
        assert_eq!(folder("twin / thread"), None);
        assert_eq!(folder("parallax / compare - site"), None);
        assert!(projects(&[s.path.with_file_name("missing.sqlite")]).is_empty());
    }

    #[test]
    fn a_message_typed_in_the_app_counts() {
        let mut s = store("typed");
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "web", "");
        assert_eq!(s.typed("s1", None, 11), Some(true));
        s.message("p1", 60, "user", "web", "");
        assert_eq!(s.typed("s1", Some(11), 61), Some(true));
    }

    #[test]
    fn a_message_typed_in_the_phone_app_counts() {
        let mut s = store("phone");
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "mobile", "");
        assert_eq!(s.typed("s1", None, 11), Some(true));
    }

    #[test]
    fn sent_remembers_the_prompt_before_and_leaves_wake_ups_out() {
        let mut s = store("sent");
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "web", "");
        let mut t3 = T3Code::new(vec![s.path.clone()]);
        assert_eq!(t3.sent("s1", secs(11), "hi", false, false), Some(true));
        // Nothing was sent since the prompt at 11.
        assert_eq!(t3.sent("s1", secs(20), "hi", false, false), Some(false));
        s.message("p1", 25, "user", "mobile", "");
        assert_eq!(t3.sent("s1", secs(26), "Delegated task node:x done", false, false), Some(false));
        // The wake-up did not use up the typed message queued before it.
        assert_eq!(t3.sent("s1", secs(30), "hi", false, false), Some(true));
        let mut again = T3Code::new(vec![s.path.clone()]);
        again.restore(&serde_json::json!({ "t3": t3.state() }));
        assert_eq!(again.sent("s1", secs(40), "hi", false, false), Some(false));
        assert_eq!(t3.sent("other", secs(40), "Delegated task node:x", false, false), None);
    }

    #[test]
    fn a_thread_t3_code_never_sent_a_message_says_nothing_if_a_person_made_it() {
        let mut s = store("no-messages");
        s.thread("p1", "s1");
        s.made_by("p1", "user");
        s.thread("p2", "s2");
        s.made_by("p2", "agent");
        s.thread("p3", "s3");
        s.made_by("p3", "system");
        let mut t3 = T3Code::new(vec![s.path.clone()]);
        assert_eq!(t3.sent("s1", secs(11), "hi", false, false), None);
        assert_eq!(t3.sent("s2", secs(11), "hi", false, false), Some(false));
        assert_eq!(t3.sent("s3", secs(11), "hi", false, false), Some(false));
        // A message that reaches the store later is seen.
        s.message("p1", 20, "user", "web", "");
        assert_eq!(t3.sent("s1", secs(21), "hi", false, false), Some(true));
    }

    #[test]
    fn looking_up_a_session_does_not_index_the_whole_store() {
        let s = store("plan");
        s.conn.execute_batch("CREATE INDEX user_messages ON orchestration_v2_projection_turn_items(turn_item_id) WHERE type = 'user_message'").unwrap();
        let conn = open_store(&s.path).unwrap();
        let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {ITEMS}")).unwrap();
        let plan: Vec<String> = stmt.query_map(["s1"], |r| r.get(3)).unwrap().map(Result::unwrap).collect();
        assert!(plan.iter().any(|p| p.contains("user_messages")) && !plan.iter().any(|p| p.contains("AUTOMATIC")), "{plan:?}");
    }

    #[test]
    fn the_compaction_t3_code_sends_ahead_of_a_typed_message_does_not_hide_it() {
        let mut s = store("compaction");
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "web", "");
        s.message("p1", 60, "user", "web", r#","idleCompaction":{"reason":"idle"}"#);
        assert_eq!(s.typed("s1", Some(11), 65), Some(false), "it is no prompt itself");
        s.message("p1", 90, "user", "web", "");
        assert_eq!(s.typed("s1", Some(11), 91), Some(true));
        s.message("p1", 120, "agent", "mcp", "");
        assert_eq!(s.typed("s1", Some(11), 121), Some(false));
    }

    #[test]
    fn messages_from_agents_tools_and_tasks_do_not() {
        for (by, source, extra) in [
            ("agent", "mcp", ""),
            ("agent", "provider", ""),
            ("agent", "server", ""),
            ("system", "server", ""),
            ("user", "provider", ""),
            ("user", "mobile", r#","scheduledTaskId":"task-1""#),
            ("user", "mcp", ""),
            ("user", "server", ""),
            ("user", "web", r#","scheduledTaskId":"task-1""#),
            ("user", "web", r#","senderThreadId":"thread-2""#),
            ("user", "web", r#","linkedSender":{"threadId":"t","environmentId":"e"}"#),
            ("user", "web", r#","idleCompaction":"beforeCacheExpires""#),
        ] {
            let mut s = store("others");
            s.thread("p1", "s1");
            s.message("p1", 10, by, source, extra);
            assert_eq!(s.typed("s1", None, 11), Some(false), "{by} {source} {extra}");
        }
    }

    #[test]
    fn an_agent_message_in_the_same_stretch_keeps_the_prompt_out() {
        let mut s = store("stretch");
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "web", "");
        s.message("p1", 20, "user", "web", "");
        s.message("p1", 25, "agent", "mcp", "");
        // Either could be the prompt Claude Code got at 30.
        assert_eq!(s.typed("s1", Some(11), 30), Some(false));
        // Nothing was sent between 30 and 40, so the prompt at 40 came out of the queue: it may be the agent's.
        assert_eq!(s.typed("s1", Some(30), 40), Some(false));
        s.message("p1", 50, "user", "web", "");
        assert_eq!(s.typed("s1", Some(40), 51), Some(true));
    }

    #[test]
    fn a_message_sent_after_the_prompt_is_not_it() {
        let mut s = store("after");
        s.thread("p1", "s1");
        s.message("p1", 10, "agent", "mcp", "");
        s.message("p1", 30, "user", "web", "");
        assert_eq!(s.typed("s1", None, 11), Some(false));
        assert_eq!(s.typed("s1", Some(11), 31), Some(true));
        let mut s = store("after2");
        s.thread("p1", "s1");
        s.message("p1", 30, "user", "web", "");
        assert_eq!(s.typed("s1", None, 11), Some(false));
    }

    #[test]
    fn a_locked_store_is_not_taken_for_one_that_never_heard_of_the_session() {
        let mut s = store("locked");
        s.thread("p1", "s1");
        s.made_by("p1", "user");
        s.message("p1", 10, "agent", "mcp", "");
        let mut t3 = T3Code::new(vec![s.path.clone()]);
        s.conn.execute_batch("BEGIN EXCLUSIVE").unwrap();
        // The log says T3 Code runs the session: not a typed prompt. It says nothing: as with no store.
        assert_eq!(t3.typed("s1", None, secs(11)), Some(false));
        assert_eq!(t3.sent("s1", secs(11), "hi", false, true), Some(false));
        assert_eq!(t3.sent("s2", secs(11), "hi", false, false), None);
        assert_eq!(t3.sent("s2", secs(12), "Delegated task node:x", false, false), Some(false));
        assert!(t3.unknown.is_empty());
        s.conn.execute_batch("COMMIT").unwrap();
        s.thread("p2", "s2");
        s.message("p2", 20, "user", "web", "");
        s.message("p1", 20, "user", "web", "");
        // The prompt that could not be looked up still bounds the next one's stretch.
        assert_eq!(t3.sent("s1", secs(21), "hi", false, true), Some(true));
        assert_eq!(t3.sent("s2", secs(21), "hi", false, false), Some(true));
    }

    #[test]
    fn a_store_locked_for_a_moment_is_asked_again() {
        let mut s = store("briefly");
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "web", "");
        s.conn.execute_batch("BEGIN EXCLUSIVE").unwrap();
        let path = s.path.clone();
        let asked = std::thread::spawn(move || T3Code::new(vec![path]).typed("s1", None, secs(11)));
        std::thread::sleep(Duration::from_millis(600));
        s.conn.execute_batch("COMMIT").unwrap();
        assert_eq!(asked.join().unwrap(), Some(true));
    }

    #[test]
    fn a_file_that_cannot_be_read_as_a_store_is_not_an_answer() {
        let dir = scratch("broken");
        let path = dir.join("statev2.sqlite");
        std::fs::write(&path, "not a database, whatever its name says, and long enough to have a header").unwrap();
        let mut t3 = T3Code::new(vec![path]);
        assert_eq!(t3.typed("s1", None, secs(11)), Some(false));
        assert_eq!(t3.sent("s1", secs(11), "hi", false, false), None);
        assert!(t3.unknown.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_a_store_that_answered_is_remembered() {
        let mut s = store("remembered");
        let missing = s.path.with_file_name("missing.sqlite");
        let mut t3 = T3Code::new(vec![missing]);
        assert_eq!(t3.typed("s1", None, secs(11)), None);
        assert!(t3.unknown.is_empty());
        let mut t3 = T3Code::new(vec![s.path.clone()]);
        assert_eq!(t3.typed("s1", None, secs(11)), None);
        assert!(t3.unknown.contains("s1"));
        s.thread("p1", "s1");
        s.message("p1", 10, "user", "web", "");
        assert_eq!(t3.typed("s1", None, secs(11)), None);
    }

    #[test]
    fn sessions_are_kept_apart() {
        let mut s = store("apart");
        s.thread("p1", "s1");
        s.thread("p2", "s2");
        s.message("p1", 10, "agent", "mcp", "");
        s.message("p2", 10, "user", "web", "");
        assert_eq!(s.typed("s1", None, 11), Some(false));
        assert_eq!(s.typed("s2", None, 11), Some(true));
    }

    #[test]
    fn nothing_is_said_about_what_the_store_does_not_show() {
        let mut s = store("unknown");
        s.thread("p1", "s1");
        assert_eq!(s.typed("other", None, 11), None);
        // Written before T3 Code recorded who sent a message.
        s.message("p1", 10, "", "", "");
        assert_eq!(s.typed("s1", None, 11), None);

        let dir = scratch("missing");
        assert_eq!(T3Code::new(vec![dir.join("statev2.sqlite")]).typed("s1", None, secs(11)), None);
        let other = dir.join("other.sqlite");
        Connection::open(&other).unwrap().execute_batch("CREATE TABLE unrelated (x)").unwrap();
        assert_eq!(T3Code::new(vec![other]).typed("s1", None, secs(11)), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_with_no_message_yet_has_no_typed_prompt() {
        let s = store("empty");
        s.thread("p1", "s1");
        assert_eq!(s.typed("s1", None, 11), Some(false));
    }
}

// A schema fixture, not a physical-device integration test.
#[cfg(test)]
mod reading_offer_tests {
    use super::*;

    #[test]
    fn only_new_completed_project_replies_emit_content_free_offers() {
        let path = std::env::temp_dir().join(format!("parallax-t3-offers-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch("
            CREATE TABLE projection_projects (project_id TEXT PRIMARY KEY, workspace_root TEXT, deleted_at TEXT);
            CREATE TABLE orchestration_v2_projection_threads (thread_id TEXT PRIMARY KEY, project_id TEXT, deleted_at TEXT);
            CREATE TABLE orchestration_v2_projection_messages (
                message_id TEXT PRIMARY KEY, thread_id TEXT, role TEXT, streaming INTEGER, updated_at TEXT, payload_json TEXT
            );
            INSERT INTO projection_projects VALUES ('p','/work/parallax',NULL);
            INSERT INTO orchestration_v2_projection_threads VALUES ('t','p',NULL);
            INSERT INTO orchestration_v2_projection_messages VALUES
                ('old','t','assistant',0,'2026-01-01T00:00:01.000Z','OLD SECRET'),
                ('one','t','assistant',0,'2026-01-01T00:00:10.000Z','SECRET SHOULD NOT LEAVE SQLITE'),
                ('draft','t','assistant',1,'2026-01-01T00:00:11.000Z','STREAMING'),
                ('user','t','user',0,'2026-01-01T00:00:12.000Z','USER TEXT');
        ").unwrap();
        let start = 1_767_225_600.0;
        let mut reader = ReadingOffers::new(vec![path.clone()]);
        reader.since = start + 5.0;
        let out = reader.recent(start + 30.0);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/work/parallax")));
        assert!(matches!(out[0].kind, crate::event::Kind::ReadingOffer {}));
        assert!(reader.recent(start + 40.0).is_empty());
        drop(conn);
        std::fs::remove_file(path).unwrap();
    }
}
