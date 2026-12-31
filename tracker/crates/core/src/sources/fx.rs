//! fx (vercel-labs/fx). Format: eeccdb63, src/core/session_manager/schema.zig and log.zig, src/core/session/session_event.zig,
//! src/core/shared/types.zig. Untested with a real session.
//!
//! sessions/v2/<id>/log.jsonl, one numbered record a line. `session_created` says where and how the session runs: `ask` and
//! `sdk` hosts are driven by programs and `child` sessions are subagents, so only their edits and commits count. Answers to
//! the agent's questions are not reported, and the legacy v1 layout is not read.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::snapshot::now;
use super::{work, words, Found, Source, Tail};
use crate::event::Kind;
use crate::stat;
use crate::{prompt_shape, prompt_stats};

// A session quiet for this long is not kept in the saved state.
const KEEP: f64 = 14.0 * 86400.0;

pub fn default_root() -> PathBuf {
    std::env::var_os("FX_HOME").map(PathBuf::from).or_else(|| dirs::home_dir().map(|h| h.join(".fx"))).unwrap_or_default()
}

fn skip(p: &Path) -> bool {
    p.file_name().is_none_or(|n| n != "log.jsonl")
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Turn {
    session: String,
    cwd: Option<PathBuf>,
    created: f64,
    /// A person types here.
    typed: bool,
    /// The last record read; the log is cut and read again after a torn write.
    seq: u64,
    seen: f64,
    open: bool,
    armed: bool,
    reply_words: usize,
    tools: usize,
    files: BTreeSet<String>,
    model: Option<String>,
    #[serde(skip)]
    commands: HashMap<String, String>,
}

impl Turn {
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

    fn prompt(&mut self, text: &str, ts: f64, out: &mut Vec<Found>) {
        let (w, pasted) = prompt_stats(text);
        if !self.typed || w == 0 {
            return;
        }
        if !self.open {
            (self.open, self.armed, self.reply_words, self.tools) = (true, true, 0, 0);
            self.files.clear();
        }
        let kind = Kind::Prompt {
            words: w,
            pasted,
            model: self.model.clone(),
            session: self.session.clone(),
            shape: Some(prompt_shape(text)),
            version: None,
            via: None,
        };
        out.push(self.found(ts, kind));
    }

    fn item(&mut self, kind: &str, data: &Value, ts: f64, out: &mut Vec<Found>) {
        let text = |k: &str| data.get(k).and_then(Value::as_str).unwrap_or("");
        if self.open && self.armed && matches!(kind, "assistant" | "tool_call" | "model_call") {
            self.armed = false;
            out.push(self.found(ts, Kind::AgentStart { session: self.session.clone() }));
        }
        match kind {
            // Sent while the agent worked, `steering` stays in the running turn.
            "user" | "steering" => self.prompt(text("text"), ts, out),
            "assistant" => self.reply_words += words(text("text")),
            "model_call" => {
                if !text("model").is_empty() {
                    self.model = Some(text("model").to_string());
                }
            }
            "tool_call" => {
                self.tools += 1;
                if text("tool_name") == "shell" {
                    let args: Value = serde_json::from_str(text("arguments_json")).unwrap_or_default();
                    let arg = |k: &str| args.get(k).and_then(Value::as_str);
                    let Some(cmd) = arg("command").filter(|c| c.contains("commit")) else { return };
                    let cmd = match arg("cwd") {
                        Some(d) => format!("cd {} && {cmd}", work::shell_join([d])),
                        None => cmd.to_string(),
                    };
                    work::remember(&mut self.commands, text("call_id").to_string(), cmd);
                }
            }
            "tool_result" => {
                let command = self.commands.remove(text("call_id"));
                if text("status") != "success" {
                    return;
                }
                if let Some(cmd) = command {
                    work::commits(ts, self.cwd.as_deref(), &self.session, &cmd, text("preview"), out);
                }
                let Some(file) = data.get("committed_file_presentation") else { return };
                let count = |k: &str| file.get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
                let Some(path) = file.get("path").and_then(Value::as_str) else { return };
                let path = match &self.cwd {
                    Some(c) if Path::new(path).is_relative() => c.join(path).to_string_lossy().into_owned(),
                    _ => path.to_string(),
                };
                work::edit(ts, self.cwd.as_deref(), &self.session, &path, (count("additions"), count("deletions")), out);
                if self.open {
                    self.files.insert(path);
                }
            }
            _ => {}
        }
    }
}

fn feed(t: &mut Turn, e: &Value, out: &mut Vec<Found>) {
    let (Some(seq), Some(ts)) = (e.get("seq").and_then(Value::as_u64), e.get("ts").and_then(Value::as_f64)) else { return };
    let ts = ts / 1000.0;
    if seq <= t.seq {
        return;
    }
    (t.seq, t.seen) = (seq, t.seen.max(ts));
    let text = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    match text("kind") {
        "session_created" => {
            t.session = text("id").to_string();
            t.cwd = (!text("workspace").is_empty()).then(|| PathBuf::from(text("workspace")));
            t.created = ts;
            t.typed = matches!(text("host"), "app" | "acp") && text("role") == "root";
        }
        // A fork begins with its parent's records.
        _ if ts < t.created - 5.0 => {}
        "set" if text("key") == "workspace" => {
            if let Some(w) = e.get("value").and_then(Value::as_str) {
                t.cwd = Some(PathBuf::from(w));
            }
        }
        "item" => {
            if let Some(data) = e.get("data") {
                t.item(text("type"), data, ts, out);
            }
        }
        "turn_committed" | "turn_interrupted" => t.close(ts, out),
        _ => {}
    }
}

pub struct Fx {
    tail: Tail,
    turns: HashMap<PathBuf, Turn>,
}

impl Fx {
    pub fn new(root: PathBuf) -> Fx {
        Fx { tail: Tail::new(vec![root.join("sessions/v2")], "jsonl", skip), turns: HashMap::new() }
    }
}

impl Source for Fx {
    fn name(&self) -> &'static str {
        "fx"
    }

    fn poll(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        let turns = &mut self.turns;
        self.tail.poll(|path, line| {
            if let Ok(e) = serde_json::from_str::<Value>(line) {
                feed(turns.entry(path.to_path_buf()).or_default(), &e, &mut out);
            }
        });
        self.turns.retain(|p, _| self.tail.lists(p) || stat::exists(p));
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

    // Made up, in the shape of vercel-labs/fx eeccdb63 src/core/session_manager/schema.zig.
    const FIXTURE: &str = include_str!("../../tests/fixtures/fx/log.jsonl");

    fn names(out: &[Found]) -> Vec<&'static str> {
        out.iter().map(|f| f.kind.name()).collect()
    }

    #[test]
    fn a_turn_with_steering_an_edit_and_a_commit() {
        let dir = std::env::temp_dir().join(format!("parallax-fx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("sessions/v2/s1/log.jsonl");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        let mut src = Fx::new(dir.clone());
        assert!(src.poll().is_empty());
        // Times as of now, so the saved state keeps the session.
        let text = FIXTURE.replace("\"ts\":1798", &format!("\"ts\":{}", (now() as u64) / 1_000_000));
        let lines: Vec<&str> = text.lines().collect();
        std::fs::write(&log, format!("{}\n{}", lines[..4].join("\n"), &lines[4][..20])).unwrap();
        let mut out = src.poll();
        assert_eq!(names(&out), ["prompt", "agent_start"]);
        let mut again = Fx::new(dir.clone());
        again.restore(&src.state());
        std::fs::write(&log, lines.join("\n") + "\n").unwrap();
        out.extend(again.poll());
        assert_eq!(names(&out), ["prompt", "agent_start", "prompt", "agent_commit", "agent_edit", "reply_done"]);
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/w/p")));
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, session, .. } if session == "s1"));
        assert!(matches!(&out[4].kind, Kind::AgentEdit { added: 2, removed: 1, .. }));
        assert!(matches!(&out[5].kind, Kind::ReplyDone { reply_words: 4, tools: 2, files_changed: 1, model: Some(m), .. } if m == "m1"), "{:?}", out[5].kind);
        // Cut back and written again, nothing comes twice.
        std::fs::write(&log, lines[..3].join("\n") + "\n").unwrap();
        assert!(again.poll().is_empty());
        std::fs::write(&log, lines.join("\n") + "\n").unwrap();
        assert!(again.poll().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn programs_and_subagents_give_no_prompts() {
        for (host, role) in [("ask", "root"), ("sdk", "root"), ("child", "child")] {
            let mut t = Turn::default();
            let mut out = Vec::new();
            for line in FIXTURE.replace("\"host\":\"app\"", &format!("\"host\":\"{host}\"")).replace("\"role\":\"root\"", &format!("\"role\":\"{role}\"")).lines() {
                feed(&mut t, &serde_json::from_str(line).unwrap(), &mut out);
            }
            assert_eq!(names(&out), ["agent_commit", "agent_edit"], "{host}");
        }
    }
}
