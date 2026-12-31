//! Zed's own agent. Format: zed-industries/zed at a83ce671, crates/agent/src/db.rs, thread.rs and agent.rs, and the table of
//! a real threads.db with no threads in it. Untested with a real session.
//!
//! One row per thread, the whole conversation as zstd JSON, saved when a prompt is sent and after each model response. No
//! message carries a time, so a prompt's time is when it was first seen here, and what was written while this wasn't
//! looking is left out. Threads with a parent are subagents: only their edits and commits count. Zed has no headless mode.
//! `ask_user` answers carry no time and are not reported.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{json, Map, Value};

use super::opencode::open;
use super::quiet::Quiet;
use super::snapshot::{now, Snapshots, Turn};
use super::{words, work, Found, Source};
use crate::parse::timestamp;
use crate::{prompt_shape, prompt_stats};

const MAX_DATA: u64 = 64 * 1024 * 1024;
// Longer without a poll than this and what is new may be old.
const GAP: f64 = 60.0;
const KEEP: f64 = 14.0 * 86400.0;

pub fn default_db() -> PathBuf {
    let name = if cfg!(any(windows, target_os = "macos")) { "Zed" } else { "zed" };
    dirs::data_local_dir().map(|d| d.join(name).join("threads/threads.db")).unwrap_or_default()
}

#[derive(Default)]
struct Known {
    /// When each prompt was first seen, by its id; 0 for one whose time isn't known.
    prompts: HashMap<String, f64>,
    /// Tool calls already reported, or too old to be.
    tools: HashSet<String>,
    updated: f64,
}

struct Row {
    id: String,
    parent: bool,
    folders: Option<String>,
    order: Option<String>,
    updated: f64,
    created: f64,
    len: u64,
}

fn rows(c: &Connection) -> rusqlite::Result<Vec<Row>> {
    let mut st = c.prepare("SELECT id, parent_id IS NOT NULL, folder_paths, folder_paths_order, updated_at, created_at, length(data) FROM threads")?;
    let time = |s: Option<String>| s.and_then(|s| timestamp(&json!({ "timestamp": s }))).unwrap_or(0.0);
    let rows = st.query_map([], |r| {
        Ok(Row {
            id: r.get(0)?,
            parent: r.get(1)?,
            folders: r.get(2)?,
            order: r.get(3)?,
            updated: time(r.get(4)?),
            created: time(r.get(5)?),
            len: r.get::<_, i64>(6)?.max(0) as u64,
        })
    })?;
    rows.collect()
}

// Paths are stored sorted, one a line; `order` says where each stood when the project listed them.
fn folder(paths: Option<&str>, order: Option<&str>) -> Option<PathBuf> {
    let first = order.and_then(|o| o.split(',').position(|i| i.trim() == "0")).unwrap_or(0);
    let mut lines = paths?.lines().filter(|l| !l.is_empty());
    lines.nth(first).map(PathBuf::from)
}

fn data(c: &Connection, id: &str) -> Option<Value> {
    let (kind, blob): (String, Vec<u8>) =
        c.query_row("SELECT data_type, data FROM threads WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).ok()?;
    if kind != "zstd" {
        return serde_json::from_slice(&blob).ok();
    }
    let mut text = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(blob.as_slice()).ok()?.take(MAX_DATA).read_to_end(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

// The agent names files from the worktree's own name (`project/src/a.rs`).
fn resolve(path: &str, cwd: Option<&Path>) -> String {
    let p = Path::new(path);
    match cwd {
        Some(c) if p.is_relative() => {
            let inside = c.file_name().and_then(|n| p.strip_prefix(n).ok()).unwrap_or(p);
            c.join(inside).to_string_lossy().into_owned()
        }
        _ => path.to_string(),
    }
}

fn user_text(m: &Value) -> String {
    let parts = m.get("content").and_then(Value::as_array).into_iter().flatten();
    // Mentions are files and selections the editor attaches; only the text was typed.
    parts.filter_map(|p| p.get("Text").and_then(Value::as_str)).collect::<Vec<_>>().join("")
}

struct Thread<'a> {
    session: &'a str,
    cwd: Option<&'a Path>,
    subagent: bool,
    updated: f64,
    model: Option<String>,
}

struct Open {
    turn: Turn,
    files: BTreeSet<String>,
    /// The last response called no tool, so the agent has stopped.
    stopped: bool,
}

impl Open {
    fn close(mut self, next: Option<f64>, updated: f64, out: &mut Vec<Turn>) {
        self.turn.files = self.files.len();
        let stopped = self.stopped.then_some(updated);
        self.turn.done = match (stopped, next) {
            (Some(at), Some(next)) => Some(at.min(next)),
            (at, next) => at.or(next),
        }
        .map(|at| at.max(self.turn.ts));
        out.push(self.turn);
    }
}

// The tool calls of one response: counted into the turn, and their edits and commits reported once.
fn tools(t: &Thread, m: &Value, open: Option<&mut Open>, known: &mut Known, report: bool, out: &mut Vec<Found>) {
    let content = m.get("content").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let mut calls = 0;
    let mut files = Vec::new();
    for call in content.iter().filter_map(|c| c.get("ToolUse")) {
        calls += 1;
        let Some(id) = call.get("id").and_then(Value::as_str) else { continue };
        let name = call.get("name").and_then(Value::as_str).unwrap_or("");
        let input = call.pointer("/input/value").or_else(|| call.get("input"));
        let arg = |k: &str| input.and_then(|i| i.get(k)).and_then(Value::as_str);
        let Some(result) = m.pointer("/tool_results").and_then(|r| r.get(id)) else { continue };
        let failed = result.get("is_error").and_then(Value::as_bool) == Some(true);
        if matches!(name, "edit_file" | "write_file") && !failed {
            if let Some(path) = arg("path") {
                files.push(resolve(path, t.cwd));
            }
        }
        if !known.tools.insert(id.to_string()) || !report {
            continue;
        }
        let at = t.updated.min(now());
        match name {
            "edit_file" | "write_file" => {
                let diff = result.pointer("/output/diff").and_then(Value::as_str);
                if let (Some(path), Some(diff), false) = (arg("path"), diff, failed) {
                    work::edit(at, t.cwd, t.session, &resolve(path, t.cwd), work::patch_counts(diff), out);
                }
            }
            "terminal" => {
                let Some(cmd) = arg("command").filter(|c| c.contains("commit")) else { continue };
                let dir = arg("cd").map(|d| resolve(d, t.cwd));
                let cmd = match dir {
                    Some(d) => format!("cd {} && {cmd}", work::shell_join([d.as_str()])),
                    None => cmd.to_string(),
                };
                let output = result.pointer("/content/0/Text").and_then(Value::as_str).unwrap_or("");
                work::commits(at, t.cwd, t.session, &cmd, output, out);
            }
            _ => {}
        }
    }
    let Some(o) = open else { return };
    o.turn.started.get_or_insert(o.turn.ts);
    o.turn.tools += calls;
    o.files.extend(files);
    o.stopped = calls == 0;
    let text = content.iter().filter_map(|c| c.get("Text").and_then(Value::as_str));
    o.turn.reply_words += text.map(words).sum::<usize>();
}

// `looking` is false for the first look after a start or a pause, when nothing new has a known time.
fn parse(t: &Thread, messages: &[Value], known: &mut Known, fresh: bool, looking: bool, out: &mut Vec<Found>) -> Vec<Turn> {
    let users = || messages.iter().enumerate().filter_map(|(i, m)| Some((i, m.get("User")?)));
    // In a thread seen for the first time that isn't new, only a prompt just sent can be timed.
    let last_user = users().last().map(|(i, _)| i);
    let just_sent = last_user.filter(|&i| i + 1 == messages.len() || now() - t.updated < GAP);
    let resumed = known.prompts.is_empty() && !fresh;
    let mut turns = Vec::new();
    let mut open: Option<Open> = None;
    let mut counting = !resumed;
    for (i, message) in messages.iter().enumerate() {
        if let Some(user) = message.get("User") {
            let Some(id) = user.get("id").and_then(Value::as_str) else { continue };
            let new = looking && (!resumed || Some(i) == just_sent);
            let ts = *known.prompts.entry(id.to_string()).or_insert(if new { now() } else { 0.0 });
            counting |= ts > 0.0;
            let text = user_text(user);
            let (n, pasted) = prompt_stats(&text);
            let prompt = !t.subagent && ts > 0.0 && n > 0;
            if let Some(o) = open.take() {
                o.close((ts > 0.0).then_some(ts), t.updated, &mut turns);
            }
            if prompt {
                let turn = Turn { ts, words: n, pasted, shape: Some(prompt_shape(&text)), model: t.model.clone(), seen: now(), ..Turn::default() };
                open = Some(Open { turn, files: BTreeSet::new(), stopped: false });
            }
        } else if let Some(agent) = message.get("Agent") {
            tools(t, agent, open.as_mut(), known, looking && counting, out);
        }
    }
    if let Some(o) = open {
        o.close(None, t.updated, &mut turns);
    }
    turns
}

pub struct Zed {
    db: PathBuf,
    snaps: Snapshots,
    quiet: Quiet,
    /// Each row's size and time when it was last read, or seen at the first look.
    rows: HashMap<String, (u64, u64)>,
    known: HashMap<String, Known>,
    polled: f64,
}

impl Zed {
    pub fn new(db: PathBuf) -> Zed {
        Zed { db, snaps: Snapshots::default(), quiet: Quiet::default(), rows: HashMap::new(), known: HashMap::new(), polled: 0.0 }
    }

    fn read(&mut self, c: &Connection, looking: bool, since: f64, out: &mut Vec<Found>) -> rusqlite::Result<()> {
        let all = rows(c)?;
        for row in &all {
            let key = (row.len, row.updated.to_bits());
            let changed = self.rows.get(&row.id) != Some(&key);
            // At the first look, only threads with a turn that may still be running are opened.
            if !changed || row.len > MAX_DATA || (!looking && !self.known.contains_key(&row.id)) {
                self.rows.insert(row.id.clone(), key);
                continue;
            }
            let Some(v) = data(c, &row.id) else { continue };
            self.rows.insert(row.id.clone(), key);
            let cwd = folder(row.folders.as_deref(), row.order.as_deref());
            let thread = Thread {
                session: &row.id,
                cwd: cwd.as_deref(),
                subagent: row.parent,
                updated: row.updated,
                model: v.pointer("/model/model").and_then(Value::as_str).map(str::to_string),
            };
            let messages = v.get("messages").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
            let known = self.known.entry(row.id.clone()).or_default();
            known.updated = row.updated;
            let mut done_work = Vec::new();
            let turns = parse(&thread, messages, known, row.created >= since, looking, &mut done_work);
            self.snaps.emit(&row.id, cwd.as_deref(), &turns, out);
            out.append(&mut done_work);
        }
        let live: HashSet<&str> = all.iter().map(|r| r.id.as_str()).collect();
        self.rows.retain(|id, _| live.contains(id.as_str()));
        self.known.retain(|id, k| live.contains(id.as_str()) && k.updated > now() - KEEP);
        Ok(())
    }
}

impl Source for Zed {
    fn name(&self) -> &'static str {
        "zed"
    }

    fn poll(&mut self) -> Vec<Found> {
        let started = now();
        let looking = started - self.polled < GAP;
        let mut out = Vec::new();
        if let Some(pending) = self.quiet.check(&self.db) {
            let since = self.snaps.state().get("since").and_then(Value::as_f64).unwrap_or(f64::MAX);
            let db = self.db.clone();
            if let Some(c) = open(&db) {
                if self.read(&c, looking, since, &mut out).is_ok() {
                    self.quiet.done(pending);
                } else {
                    return out;
                }
            }
        }
        self.polled = started;
        self.snaps.finish(started);
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }

    fn state(&self) -> Value {
        let threads: Map<String, Value> = self
            .known
            .iter()
            .map(|(id, k)| (id.clone(), json!({ "p": k.prompts, "t": k.tools, "u": k.updated })))
            .collect();
        json!({ "snaps": self.snaps.state(), "threads": threads })
    }

    fn restore(&mut self, state: &Value) {
        if let Some(s) = state.get("snaps") {
            self.snaps.restore(s);
        }
        for (id, k) in state.get("threads").and_then(Value::as_object).into_iter().flatten() {
            let get = |key: &str| k.get(key).cloned().unwrap_or_default();
            let known = Known {
                prompts: serde_json::from_value(get("p")).unwrap_or_default(),
                tools: serde_json::from_value(get("t")).unwrap_or_default(),
                updated: get("u").as_f64().unwrap_or(0.0),
            };
            self.known.insert(id.clone(), known);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Kind;

    // Made up, in the shape of zed-industries/zed a83ce671 crates/agent/src/thread.rs.
    const FIXTURE: &str = include_str!("../../tests/fixtures/zed/thread.json");

    fn save(db: &Path, id: &str, parent: Option<&str>, messages: &[Value], updated: f64) {
        let mut thread: Value = serde_json::from_str(FIXTURE).unwrap();
        thread["messages"] = json!(messages);
        let blob = ruzstd::encoding::compress_to_vec(thread.to_string().as_bytes(), ruzstd::encoding::CompressionLevel::Fastest);
        let time = chrono::DateTime::from_timestamp_millis((updated * 1000.0) as i64).unwrap().to_rfc3339();
        Connection::open(db)
            .unwrap()
            .execute(
                "INSERT INTO threads (id, parent_id, folder_paths, folder_paths_order, summary, updated_at, data_type, data, created_at)
                 VALUES (?1, ?2, '/w/p', '0', '', ?3, 'zstd', ?4, ?3)
                 ON CONFLICT(id) DO UPDATE SET updated_at = excluded.updated_at, data = excluded.data",
                rusqlite::params![id, parent, time, blob],
            )
            .unwrap();
    }

    fn names(out: &[Found]) -> Vec<&'static str> {
        out.iter().map(|f| f.kind.name()).collect()
    }

    #[test]
    fn a_thread_becomes_a_prompt_edits_and_one_reply() {
        let dir = std::env::temp_dir().join(format!("parallax-zed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("threads.db");
        Connection::open(&db)
            .unwrap()
            .execute_batch(
                "CREATE TABLE threads (id TEXT PRIMARY KEY, summary TEXT NOT NULL, updated_at TEXT NOT NULL, data_type TEXT NOT NULL,
                 data BLOB NOT NULL, parent_id TEXT, folder_paths TEXT, folder_paths_order TEXT, created_at TEXT)",
            )
            .unwrap();
        let all: Vec<Value> = serde_json::from_str::<Value>(FIXTURE).unwrap()["messages"].as_array().unwrap().clone();
        save(&db, "old", None, &all, now() - 3600.0);
        let mut src = Zed::new(db.clone());
        assert!(src.poll().is_empty());

        // The prompt is saved as it is sent, then each response.
        save(&db, "t1", None, &all[..1], now() + 1.0);
        let out = src.poll();
        assert_eq!(names(&out), ["prompt"]);
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, model: Some(m), .. } if m == "m1"));
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/w/p")));
        save(&db, "t1", None, &all[..2], now() + 2.0);
        let out = src.poll();
        assert_eq!(names(&out), ["agent_start", "agent_edit"]);
        assert!(matches!(&out[1].kind, Kind::AgentEdit { added: 2, removed: 1, path, .. } if path.ends_with("a.rs")));

        let mut again = Zed::new(db.clone());
        again.restore(&src.state());
        save(&db, "t1", None, &all[..3], now() + 3.0);
        let out = again.poll();
        assert_eq!(names(&out), ["reply_done"], "nothing twice after a restart");
        assert!(matches!(&out[0].kind, Kind::ReplyDone { reply_words: 4, tools: 1, files_changed: 1, .. }), "{:?}", out[0].kind);

        // A subagent's thread gives its edits alone, and an old thread only the prompt just sent.
        save(&db, "sub", Some("t1"), &all[..2], now() + 4.0);
        assert_eq!(names(&again.poll()), ["agent_edit"]);
        let mut resumed = all.clone();
        resumed.push(json!({"User": {"id": "u9", "content": [{"Text": "once more"}]}}));
        save(&db, "old", None, &resumed, now() + 5.0);
        assert_eq!(names(&again.poll()), ["prompt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_first_listed_folder_is_the_project() {
        assert_eq!(folder(Some("/a\n/b"), Some("1,0")), Some(PathBuf::from("/b")));
        assert_eq!(folder(Some("/a"), None), Some(PathBuf::from("/a")));
        assert_eq!(folder(Some(""), Some("")), None);
    }
}
