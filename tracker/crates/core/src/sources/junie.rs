use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::snapshot::{now, Snapshots, Turn};
use super::{words, work, Found, Source};
use crate::{prompt_shape, prompt_stats};

const MAX_FILE: u64 = 64 * 1024 * 1024;
// Blocks whose steps count as tools in a turn.
const TOOL_BLOCKS: [&str; 4] =
    ["ToolBlockUpdatedEvent", "TerminalBlockUpdatedEvent", "ViewFilesBlockUpdatedEvent", "FileChangesBlockUpdatedEvent"];

pub fn default_root() -> PathBuf {
    dirs::home_dir().map(|h| h.join(".junie")).unwrap_or_default()
}

// One line per event in sessions/<session>/events.jsonl. A top-level `UserPromptEvent` is a prompt. `UserResponseEvent` is the
// answer to a question the agent asked, so it is not counted. Agent events are wrapped in `SessionA2uxEvent`, and a
// `TaskState` with state COMPLETED ends the turn.
#[derive(Default)]
struct Parsed {
    cwd: Option<PathBuf>,
    turns: Vec<Turn>,
    // (time, path, (added, removed)) for each file change block the agent finished.
    edits: Vec<(f64, String, (u32, u32))>,
}

#[derive(Default)]
struct Open {
    turn: Turn,
    files: BTreeSet<String>,
    steps: HashSet<String>,
}

impl Open {
    fn close(mut self, done: Option<f64>) -> Turn {
        self.turn.tools = self.steps.len();
        self.turn.files = self.files.len();
        self.turn.done = done;
        self.turn
    }
}

fn seconds(e: &Value) -> Option<f64> {
    Some(e.get("timestampMs")?.as_f64()? / 1000.0)
}

fn parse(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut open: Option<Open> = None;
    let mut last = 0.0;
    // Step ids whose file changes were already counted: a block can be sent again as it completes.
    let mut finished: HashSet<String> = HashSet::new();
    for line in text.lines() {
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        let Some(ts) = seconds(&e) else { continue };
        let before = last;
        last = ts;
        match e.get("kind").and_then(Value::as_str) {
            Some("UserPromptEvent") => {
                let prompt = e.get("prompt").and_then(Value::as_str).unwrap_or("");
                let (w, pasted) = prompt_stats(prompt);
                if w == 0 {
                    continue;
                }
                if let Some(t) = open.take() {
                    out.turns.push(t.close(Some(before.min(ts))));
                }
                open = Some(Open {
                    turn: Turn { ts, words: w, pasted, shape: Some(prompt_shape(prompt)), ..Turn::default() },
                    ..Open::default()
                });
            }
            Some("TaskState") if e.get("state").and_then(Value::as_str) == Some("COMPLETED") => {
                if let Some(t) = open.take() {
                    out.turns.push(t.close(Some(ts)));
                }
            }
            _ => {
                let Some(ae) = e.pointer("/event/agentEvent") else { continue };
                let kind = ae.get("kind").and_then(Value::as_str).unwrap_or("");
                if kind == "CurrentDirectoryUpdatedEvent" && out.cwd.is_none() {
                    out.cwd = ae.get("currentDirectory").and_then(Value::as_str).map(PathBuf::from);
                }
                let Some(o) = open.as_mut() else { continue };
                if o.turn.started.is_none() {
                    o.turn.started = Some(ts);
                }
                if kind == "LlmResponseMetadataEvent" && o.turn.model.is_none() {
                    o.turn.model = ae.pointer("/modelUsage/0/model").and_then(Value::as_str).filter(|m| !m.is_empty()).map(str::to_string);
                }
                let step = ae.get("stepId").and_then(Value::as_str).unwrap_or("");
                if TOOL_BLOCKS.contains(&kind) && !step.is_empty() {
                    o.steps.insert(step.to_string());
                }
                if kind == "ResultBlockUpdatedEvent" {
                    if let Some(r) = ae.get("result").and_then(Value::as_str) {
                        o.turn.reply_words = words(r);
                    }
                }
                let completed = ae.get("status").and_then(Value::as_str) == Some("COMPLETED");
                if kind == "FileChangesBlockUpdatedEvent" && completed && finished.insert(step.to_string()) {
                    for c in ae.get("changes").and_then(Value::as_array).into_iter().flatten() {
                        let path = ["afterAbsolutePath", "afterRelativePath"].iter().find_map(|k| c.get(*k).and_then(Value::as_str));
                        let Some(path) = path else { continue };
                        let text = |p: &str| c.pointer(p).and_then(Value::as_str).unwrap_or("");
                        let Some(counts) = work::diff_counts(text("/beforeContent/text"), text("/afterContent/text")) else { continue };
                        o.files.insert(path.to_string());
                        out.edits.push((ts, path.to_string(), counts));
                    }
                }
            }
        }
    }
    if let Some(t) = open.take() {
        out.turns.push(t.close(None));
    }
    out
}

pub struct Junie {
    root: PathBuf,
    snaps: Snapshots,
}

impl Junie {
    pub fn new(root: PathBuf) -> Junie {
        Junie { root, snaps: Snapshots::default() }
    }

    fn files(&self) -> Vec<PathBuf> {
        fs::read_dir(self.root.join("sessions"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("events.jsonl"))
            .filter(|p| p.is_file())
            .collect()
    }
}

impl Source for Junie {
    fn name(&self) -> &'static str {
        "junie"
    }

    fn poll(&mut self) -> Vec<Found> {
        let started = now();
        let mut out = Vec::new();
        for path in self.snaps.changed(self.files()) {
            if fs::metadata(&path).map_or(true, |m| m.len() > MAX_FILE) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let session = path.parent().and_then(Path::file_name).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let parsed = parse(&text);
            drop(text);
            let cwd = parsed.cwd.as_deref();
            self.snaps.emit(&session, cwd, &parsed.turns, &mut out);
            let mut work_found = Vec::new();
            for (ts, p, counts) in &parsed.edits {
                work::edit(*ts, cwd, &session, p, *counts, &mut work_found);
            }
            work_found.sort_by(|a, b| a.ts.total_cmp(&b.ts));
            self.snaps.emit_work(&session, work_found, &mut out);
        }
        self.snaps.finish(started);
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }

    fn state(&self) -> Value {
        self.snaps.state()
    }

    fn restore(&mut self, state: &Value) {
        self.snaps.restore(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Kind;
    use serde_json::json;

    const FIXTURE: &str = include_str!("../../tests/fixtures/junie/events.jsonl");

    // Moves every event's timestamp by `ms`, so the fixture lands inside the window the reader keeps.
    fn shifted(text: &str, ms: i64) -> String {
        text.lines()
            .map(|l| {
                let mut v: Value = serde_json::from_str(l).unwrap();
                let t = v["timestampMs"].as_i64().unwrap();
                v["timestampMs"] = json!(t + ms);
                v.to_string() + "\n"
            })
            .collect()
    }

    #[test]
    fn fixture_gives_two_prompts_and_one_counted_edit() {
        let p = parse(FIXTURE);
        assert_eq!(p.cwd.as_deref(), Some(Path::new("/home/dev/demo")));
        let words: Vec<usize> = p.turns.iter().map(|t| t.words).collect();
        assert_eq!(words, [9, 1]);
        assert_eq!(p.turns[0].started, Some(1000.2));
        assert_eq!(p.turns[0].done, Some(1000.9));
        assert_eq!(p.turns[0].reply_words, 8);
        assert_eq!(p.turns[0].tools, 2);
        assert_eq!(p.turns[0].files, 1);
        assert_eq!(p.turns[0].model.as_deref(), Some("example-model"));
        assert_eq!(p.turns[1].files, 0);
        assert_eq!(p.edits.len(), 1, "{:?}", p.edits);
        assert_eq!(p.edits[0].1, "/home/dev/demo/src/parser.rs");
        assert_eq!(p.edits[0].2, (2, 1));
    }

    #[test]
    fn reads_a_session_file_after_the_first_poll() {
        let dir = std::env::temp_dir().join(format!("parallax-junie-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let session = dir.join("sessions/session-fixture");
        fs::create_dir_all(&session).unwrap();
        let mut src = Junie::new(dir.clone());
        assert!(src.poll().is_empty());

        let t0_ms = (now() + 1.0) * 1000.0;
        let delta = t0_ms as i64 - 1_000_000;
        fs::write(session.join("events.jsonl"), shifted(FIXTURE, delta)).unwrap();
        let out = src.poll();
        let names: Vec<&str> = out.iter().map(|f| f.kind.name()).collect();
        assert_eq!(names, ["prompt", "agent_start", "agent_edit", "reply_done", "prompt", "agent_start", "reply_done"]);
        assert!(
            matches!(&out[0].kind, Kind::Prompt { words: 9, session, model: Some(m), .. } if session == "session-fixture" && m == "example-model")
        );
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/home/dev/demo")));
        assert!(matches!(&out[2].kind, Kind::AgentEdit { added: 2, removed: 1, path, .. } if path == "/home/dev/demo/src/parser.rs"));
        assert!(matches!(&out[3].kind, Kind::ReplyDone { reply_words: 8, tools: 2, files_changed: 1, .. }));
        let _ = fs::remove_dir_all(&dir);
    }
}
