//! Grok Build (xai-org/grok-build). Format: 2bdd1d6a, crates/codegen/xai-grok-shell/src/session/{storage/mod.rs,persistence.rs,
//! mod.rs,acp_session_impl/turn.rs,updates.rs,tool_calls.rs}. Untested with a real session.
//!
//! sessions/<cwd>/<id>/updates.jsonl holds the session as ACP updates, one a line, with `summary.json` beside it. A turn's
//! prompt is a `user_message_chunk` with a `promptIndex`. What woke the agent (a scheduled task, a finished task) shows only
//! in the prompt id that the lines after it carry, so a prompt is held until the first of those. `headless` (`-p`) and
//! `subagent` sessions give no prompts. Answers to questions are not reported.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::snapshot::now;
use super::{work, Found, Source, Tail};
use crate::event::Kind;
use crate::parse::timestamp;
use crate::stat;
use crate::{prompt_shape, prompt_stats, Shape};

// A session quiet for this long is not kept in the saved state.
const KEEP: f64 = 14.0 * 86400.0;
// Prompt ids the CLI makes for itself (session/mod.rs `PromptOrigin::from_prompt_id`).
const WAKES: [&str; 10] = [
    "task-completed-",
    "subagent-completed-",
    "parent-agent-message-",
    "parent-message-",
    "workflow-completed-",
    "notifications-",
    "goal-summary-",
    "goal-classifier-nudge-",
    "scheduler-fired-",
    "plan-resume-",
];

pub fn default_root() -> PathBuf {
    std::env::var_os("GROK_HOME").map(PathBuf::from).or_else(|| dirs::home_dir().map(|h| h.join(".grok"))).unwrap_or_default()
}

fn skip(p: &Path) -> bool {
    p.file_name().is_none_or(|n| n != "updates.jsonl")
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Held {
    ts: f64,
    index: Option<u64>,
    words: usize,
    pasted: bool,
    shape: Shape,
    /// What was typed. Never saved, only what is measured from it.
    #[serde(skip)]
    text: String,
}

impl Held {
    fn new(ts: f64, index: Option<u64>, text: &str) -> Held {
        let (words, pasted) = prompt_stats(text);
        Held { ts, index, words, pasted, shape: prompt_shape(text), text: text.to_string() }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Turn {
    session: String,
    cwd: Option<PathBuf>,
    /// A fork starts with its parent's lines, which are older.
    created: f64,
    /// Neither headless nor a subagent.
    typed: bool,
    seen: f64,
    open: bool,
    armed: bool,
    reply_words: usize,
    /// The reply so far stops in the middle of a word.
    mid_word: bool,
    tools: usize,
    files: BTreeSet<String>,
    model: Option<String>,
    held: Option<Held>,
    /// Paths and line counts, so a restart during a tool call keeps them.
    diffs: HashMap<String, Vec<(String, (u32, u32))>>,
    #[serde(skip)]
    commands: HashMap<String, String>,
}

impl Turn {
    fn new(log: &Path) -> Turn {
        let dir = log.parent();
        let meta = dir
            .and_then(|d| std::fs::read_to_string(d.join("summary.json")).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or_default();
        let kind = meta.get("session_kind").and_then(Value::as_str);
        Turn {
            session: dir.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            cwd: meta.pointer("/info/cwd").and_then(Value::as_str).map(PathBuf::from),
            created: meta.get("created_at").and_then(|t| timestamp(&json!({ "timestamp": t }))).unwrap_or(0.0),
            typed: !matches!(kind, Some("headless" | "subagent")),
            ..Turn::default()
        }
    }

    fn found(&self, ts: f64, kind: Kind) -> Found {
        Found { ts, cwd: self.cwd.clone(), kind }
    }

    fn close(&mut self, ts: f64, out: &mut Vec<Found>) {
        if !self.open {
            return;
        }
        self.open = false;
        out.push(self.found(
            ts,
            Kind::ReplyDone {
                session: self.session.clone(),
                reply_words: self.reply_words,
                tools: self.tools,
                files_changed: self.files.len(),
                model: self.model.clone(),
            },
        ));
    }

    fn release(&mut self, prompt_id: Option<&str>, out: &mut Vec<Found>) {
        let Some(held) = self.held.take() else { return };
        if held.words == 0 || prompt_id.is_some_and(|id| WAKES.iter().any(|p| id.starts_with(p))) {
            return;
        }
        (self.open, self.armed, self.mid_word, self.reply_words, self.tools) = (true, true, false, 0, 0);
        self.files.clear();
        let kind = Kind::Prompt {
            words: held.words,
            pasted: held.pasted,
            model: self.model.clone(),
            session: self.session.clone(),
            shape: Some(held.shape),
            version: None,
            via: None,
        };
        out.push(self.found(held.ts, kind));
    }

    fn user(&mut self, update: &Value, ts: f64, out: &mut Vec<Found>) {
        let meta = |k: &str| update.get("_meta").and_then(|m| m.get(k));
        let interjection = meta("interjection").and_then(Value::as_bool) == Some(true);
        let index = meta("promptIndex").and_then(Value::as_u64);
        // Text the CLI adds for the model has neither.
        if !self.typed || meta("hideFromScrollback").is_some() || meta("hostTurn").is_some() || (index.is_none() && !interjection) {
            return;
        }
        let Some(text) = update.pointer("/content/_meta/displayText").or_else(|| update.pointer("/content/text")).and_then(Value::as_str) else {
            return;
        };
        if let Some(m) = meta("modelId").and_then(Value::as_str) {
            self.model = Some(m.to_string());
        }
        // Each block of one prompt is a chunk of its own.
        if let Some(held) = self.held.as_mut().filter(|h| !interjection && h.index == index) {
            // After a restart the earlier blocks are gone, so what was measured from them stands.
            if !held.text.is_empty() {
                *held = Held::new(held.ts, index, &format!("{}\n{text}", held.text));
            }
            return;
        }
        self.release(None, out);
        if !interjection {
            self.close(ts, out);
        }
        let open = self.open;
        self.held = Some(Held::new(ts, index, text));
        if interjection && open {
            // Sent into the running turn: it neither waits for a prompt id nor starts a turn.
            let (tools, words, armed, files) = (self.tools, self.reply_words, self.armed, self.files.clone());
            self.release(None, out);
            (self.tools, self.reply_words, self.armed, self.files) = (tools, words, armed, files);
        }
    }

    fn tool(&mut self, update: &Value, ts: f64, out: &mut Vec<Found>) {
        let Some(id) = update.get("toolCallId").and_then(Value::as_str) else { return };
        let diffs: Vec<(String, (u32, u32))> = update
            .get("content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|c| c.get("type").and_then(Value::as_str) == Some("diff"))
            .filter_map(|c| {
                let text = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("");
                let counts = work::diff_counts(text("oldText"), text("newText"))?;
                Some((c.get("path")?.as_str()?.to_string(), counts))
            })
            .collect();
        if !diffs.is_empty() {
            work::remember(&mut self.diffs, id.to_string(), diffs);
        }
        if let Some(cmd) = update.pointer("/rawInput/command").and_then(Value::as_str).filter(|c| c.contains("commit")) {
            work::remember(&mut self.commands, id.to_string(), cmd.to_string());
        }
        let status = update.get("status").and_then(Value::as_str);
        if !matches!(status, Some("completed" | "failed")) {
            return;
        }
        let diffs = self.diffs.remove(id).unwrap_or_default();
        let command = self.commands.remove(id);
        if status == Some("failed") {
            return;
        }
        for (path, counts) in diffs {
            work::edit(ts, self.cwd.as_deref(), &self.session, &path, counts, out);
            if self.open {
                self.files.insert(path);
            }
        }
        if let Some(cmd) = command {
            let output = update
                .pointer("/rawOutput/output_for_prompt")
                .or_else(|| update.pointer("/content/0/content/text"))
                .and_then(Value::as_str)
                .unwrap_or("");
            work::commits(ts, self.cwd.as_deref(), &self.session, &cmd, output, out);
        }
    }
}

fn feed(t: &mut Turn, e: &Value, out: &mut Vec<Found>) {
    let Some(ts) = e.get("timestamp").and_then(Value::as_f64) else { return };
    // Times are whole seconds.
    if ts < t.created.floor() - 5.0 || ts < t.seen {
        return;
    }
    t.seen = ts;
    let Some(update) = e.pointer("/params/update") else { return };
    let kind = update.get("sessionUpdate").and_then(Value::as_str).unwrap_or("");
    if kind == "user_message_chunk" {
        t.user(update, ts, out);
        return;
    }
    let prompt_id = e.pointer("/params/_meta/promptId").or_else(|| update.get("prompt_id")).and_then(Value::as_str);
    if prompt_id.is_some() {
        t.release(prompt_id, out);
    }
    if t.open && t.armed && matches!(kind, "agent_message_chunk" | "agent_thought_chunk" | "tool_call") {
        t.armed = false;
        out.push(t.found(ts, Kind::AgentStart { session: t.session.clone() }));
    }
    match kind {
        "agent_message_chunk" => {
            let text = update.pointer("/content/text").and_then(Value::as_str).unwrap_or("");
            let mut n = text.split_whitespace().count();
            if t.mid_word && text.starts_with(|c: char| !c.is_whitespace()) {
                n = n.saturating_sub(1);
            }
            t.reply_words += n;
            if !text.is_empty() {
                t.mid_word = !text.ends_with(char::is_whitespace);
            }
        }
        "tool_call" => {
            t.tools += 1;
            t.mid_word = false;
            t.tool(update, ts, out);
        }
        "tool_call_update" => t.tool(update, ts, out),
        "turn_completed" => {
            t.release(prompt_id, out);
            t.close(ts, out);
        }
        _ => {}
    }
}

pub struct Grok {
    tail: Tail,
    turns: HashMap<PathBuf, Turn>,
}

impl Grok {
    pub fn new(root: PathBuf) -> Grok {
        Grok { tail: Tail::new(vec![root.join("sessions")], "jsonl", skip), turns: HashMap::new() }
    }
}

impl Source for Grok {
    fn name(&self) -> &'static str {
        "grok_build"
    }

    fn harness(&self) -> &'static str {
        "grok-build"
    }

    fn poll(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        let turns = &mut self.turns;
        self.tail.poll(|path, line| {
            if let Ok(e) = serde_json::from_str::<Value>(line) {
                feed(turns.entry(path.to_path_buf()).or_insert_with(|| Turn::new(path)), &e, &mut out);
            }
        });
        self.turns.retain(|p, _| self.tail.lists(p) || stat::exists(p));
        // A prompt nothing has followed yet is let go after a while, so that one the CLI never answers still counts.
        let stale = now() - 30.0;
        for t in self.turns.values_mut() {
            if t.held.as_ref().is_some_and(|h| h.ts < stale) {
                t.release(None, &mut out);
            }
        }
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }

    fn state(&self) -> Value {
        let mut state = self.tail.state();
        let cutoff = now() - KEEP;
        let kept: HashMap<_, _> = self.turns.iter().filter(|(_, t)| t.seen > cutoff).map(|(p, t)| (p.to_string_lossy(), t)).collect();
        state["turns"] = json!(kept);
        state
    }

    fn restore(&mut self, state: &Value) {
        self.tail.restore(state);
        for (path, turn) in state.get("turns").and_then(Value::as_object).into_iter().flatten() {
            if let Ok(turn) = serde_json::from_value(turn.clone()) {
                self.turns.insert(PathBuf::from(path), turn);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made up, in the shape of what xai-org/grok-build 2bdd1d6a writes.
    const FIXTURE: &str = include_str!("../../tests/fixtures/grok/updates.jsonl");

    fn names(out: &[Found]) -> Vec<&'static str> {
        out.iter().map(|f| f.kind.name()).collect()
    }

    fn text_of(line: &str) -> String {
        let v: Value = serde_json::from_str(line).unwrap();
        v.pointer("/params/update/content/text").and_then(Value::as_str).unwrap().to_string()
    }

    #[test]
    fn a_turn_counts_once_and_wakes_and_headless_do_not() {
        let dir = std::env::temp_dir().join(format!("parallax-grok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = dir.join("sessions/p/s1");
        std::fs::create_dir_all(&session).unwrap();
        std::fs::write(session.join("summary.json"), r#"{"info":{"id":"s1","cwd":"/w/p"}}"#).unwrap();
        let log = session.join("updates.jsonl");
        let mut src = Grok::new(dir.clone());
        assert!(src.poll().is_empty());
        // Times as of now, so the saved state keeps the session.
        let text: Vec<String> = FIXTURE
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let mut v: Value = serde_json::from_str(l).unwrap();
                v["timestamp"] = json!(now() as u64 - 20 + i as u64);
                v.to_string()
            })
            .collect();
        let lines: Vec<&str> = text.iter().map(String::as_str).collect();
        // A restart while the prompt is still held, then one during the tool call.
        std::fs::write(&log, format!("{}\n", lines[0])).unwrap();
        assert!(src.poll().is_empty());
        assert!(!src.state().to_string().contains(&text_of(lines[0])), "the text is not saved");
        let mut src2 = Grok::new(dir.clone());
        src2.restore(&src.state());
        std::fs::write(&log, format!("{}\n{}", lines[..4].join("\n"), &lines[4][..30])).unwrap();
        let mut out = src2.poll();
        assert_eq!(names(&out), ["prompt", "agent_start"]);
        let mut again = Grok::new(dir.clone());
        again.restore(&src2.state());
        std::fs::write(&log, lines.join("\n") + "\n").unwrap();
        out.extend(again.poll());
        assert_eq!(names(&out), ["prompt", "agent_start", "agent_edit", "reply_done"]);
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/w/p")));
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, model: Some(m), .. } if m == "grok-x"), "{:?}", out[0].kind);
        assert!(matches!(&out[2].kind, Kind::AgentEdit { added: 1, removed: 1, .. }));
        assert!(matches!(&out[3].kind, Kind::ReplyDone { reply_words: 4, tools: 1, files_changed: 1, .. }), "{:?}", out[3].kind);

        let headless = dir.join("sessions/p/s2");
        std::fs::create_dir_all(&headless).unwrap();
        std::fs::write(headless.join("summary.json"), r#"{"info":{"cwd":"/w/p"},"session_kind":"headless"}"#).unwrap();
        std::fs::write(headless.join("updates.jsonl"), FIXTURE).unwrap();
        let out = again.poll();
        assert_eq!(names(&out), ["agent_edit"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
