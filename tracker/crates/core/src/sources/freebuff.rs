//! Freebuff (the Codebuff CLI). Format: CodebuffAI/codebuff at 0c18c154, cli/src/types/chat.ts, cli/src/project-files.ts
//! and sdk/src/run-state.ts, and real chats in ~/.config/manicode.
//!
//! Each chat is a folder holding chat-messages.json (rewritten whole) and run-state.json. A message's time of day has no
//! date, so times come from the milliseconds in its id. Only the terminal UI writes these files, so there is no headless
//! run to leave out. `!` shell commands and `/` commands are not prompts. Answers to questions carry no time and are not
//! reported.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::snapshot::{mtime, now, Snapshots, Turn};
use super::{words, work, Found, Source};
use crate::shape::Marked;
use crate::{prompt_shape, prompt_stats};

const MAX_FILE: u64 = 64 * 1024 * 1024;

pub fn default_root() -> PathBuf {
    std::env::var_os("FREEBUFF_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config/manicode")))
        .unwrap_or_default()
}

/// `user-<ms>` and `ai-<ms>-<hex>`.
fn id_secs(id: &str) -> Option<f64> {
    let ms: u64 = id.split('-').nth(1)?.parse().ok()?;
    (ms > 1_000_000_000_000).then_some(ms as f64 / 1000.0)
}

/// `45s`, `3m 12s`, `1h 5m`.
fn elapsed(s: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in s.split_whitespace() {
        let (n, unit) = part.split_at_checked(part.len().checked_sub(1)?)?;
        let n: f64 = n.parse().ok()?;
        total += n * match unit {
            "s" => 1.0,
            "m" => 60.0,
            "h" => 3600.0,
            _ => return None,
        };
    }
    Some(total)
}

fn command(text: &str) -> bool {
    text.split_whitespace().next().is_some_and(|w| w.len() > 1 && w.starts_with('/') && !w[1..].contains('/'))
}

fn prompt(m: &Value, ts: f64) -> Option<Turn> {
    let typed = m.get("content").and_then(Value::as_str).unwrap_or("");
    if command(typed) {
        return None;
    }
    let pastes: Vec<&str> =
        m.get("textAttachments").and_then(Value::as_array).into_iter().flatten().filter_map(|a| a.get("content")?.as_str()).collect();
    let pasted_words: usize = pastes.iter().map(|p| words(p)).sum();
    let (typed_words, looks_pasted) = prompt_stats(typed);
    if typed_words + pasted_words == 0 {
        return None;
    }
    let mut shape = prompt_shape(typed);
    if !pastes.is_empty() {
        let n = u32::try_from(pastes.len()).unwrap_or(u32::MAX);
        shape.marked = Some(Marked { pastes: n, words: u32::try_from(pasted_words).unwrap_or(u32::MAX) });
    }
    Some(Turn { ts, words: typed_words + pasted_words, pasted: looks_pasted || !pastes.is_empty(), shape: Some(shape), ..Turn::default() })
}

#[derive(Default)]
struct Reply {
    files: BTreeSet<String>,
    tools: usize,
    words: usize,
    /// A question is on screen with no answer yet.
    asking: bool,
}

// A sub-agent's tool calls count for the edits and commits they made, not as tools of this reply.
fn blocks(list: &[Value], sub: bool, ts: f64, cwd: Option<&Path>, session: &str, done: bool, r: &mut Reply, out: &mut Vec<Found>) {
    for b in list {
        match b.get("type").and_then(Value::as_str) {
            Some("text") if !sub && b.get("textType").and_then(Value::as_str) != Some("reasoning") => {
                r.words += b.get("content").and_then(Value::as_str).map_or(0, words);
            }
            Some("ask-user") if !sub => r.tools += 1,
            Some("agent") => {
                r.tools += usize::from(!sub);
                let inner = b.get("blocks").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
                blocks(inner, true, ts, cwd, session, done, r, out);
            }
            Some("tool") => {
                r.tools += usize::from(!sub);
                let name = b.get("toolName").and_then(Value::as_str).unwrap_or("");
                let output = b.get("output").and_then(Value::as_str);
                let Some(output) = output else {
                    r.asking |= !done && name == "ask_user";
                    continue;
                };
                if output.lines().any(|l| l.starts_with("errorMessage:")) {
                    continue;
                }
                let arg = |k: &str| b.pointer(&format!("/input/{k}")).and_then(Value::as_str);
                match name {
                    "str_replace" | "write_file" => {
                        let Some(path) = arg("path") else { continue };
                        let counts = if name == "write_file" {
                            (arg("content").map_or(0, work::line_count), 0)
                        } else {
                            let pairs = b.pointer("/input/replacements").and_then(Value::as_array).into_iter().flatten();
                            pairs.fold((0, 0), |(a, d), p| {
                                let text = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("");
                                let (x, y) = work::diff_counts(text("oldString"), text("newString")).unwrap_or((0, 0));
                                (a + x, d + y)
                            })
                        };
                        if counts != (0, 0) {
                            r.files.insert(path.to_string());
                            work::edit(ts, cwd, session, path, counts, out);
                        }
                    }
                    "run_terminal_command" => {
                        if let Some(cmd) = arg("command").filter(|c| c.contains("commit")) {
                            work::commits(ts, cwd, session, cmd, output, out);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn parse(messages: &[Value], session: &str, cwd: Option<&Path>, model: Option<&str>, written: f64, out: &mut Vec<Found>) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut files = BTreeSet::new();
    // True while the last turn still takes replies.
    let mut open = false;
    for (i, m) in messages.iter().enumerate() {
        let id = m.get("id").and_then(Value::as_str).unwrap_or("");
        let Some(ts) = id_secs(id) else { continue };
        match m.get("variant").and_then(Value::as_str) {
            Some("user") => {
                let Some(mut t) = prompt(m, ts) else { continue };
                if let Some(last) = turns.last_mut().filter(|t| t.done.is_none()) {
                    last.done = Some(ts);
                }
                t.model = model.map(str::to_string);
                t.seen = written;
                turns.push(t);
                files.clear();
                open = true;
            }
            Some("ai") if id.starts_with("ai-") && open => {
                let Some(t) = turns.last_mut() else { continue };
                let list = m.get("blocks").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
                let done = m.get("isComplete").and_then(Value::as_bool) == Some(true);
                let mut r = Reply::default();
                blocks(list, false, ts, cwd, session, done, &mut r, out);
                if !list.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("text")) {
                    r.words += m.get("content").and_then(Value::as_str).map_or(0, words);
                }
                if r.words + r.tools > 0 {
                    t.started.get_or_insert(ts);
                }
                t.reply_words += r.words;
                t.tools += r.tools;
                files.extend(r.files);
                t.files = files.len();
                t.waiting = r.asking;
                if done {
                    let took = m.get("completionTime").and_then(Value::as_str).and_then(elapsed);
                    // Without its own length, the reply ended at the last write, or before the next message.
                    let next = messages.get(i + 1).and_then(|m| id_secs(m.get("id")?.as_str()?));
                    t.done = Some(took.map_or_else(|| next.map_or(written, |n| n.min(written)), |d| ts + d).max(ts));
                }
            }
            _ => {}
        }
    }
    turns
}

// The folder the chat ran in, and its model where run-state.json names one.
fn run_state(chat: &Path) -> (Option<PathBuf>, Option<String>) {
    let path = chat.join("run-state.json");
    if fs::metadata(&path).map_or(true, |m| m.len() > MAX_FILE) {
        return (None, None);
    }
    let Some(v) = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return (None, None) };
    let text = |p: &str| v.pointer(p).and_then(Value::as_str).filter(|s| !s.is_empty());
    let cwd = text("/sessionState/fileContext/projectRoot").or_else(|| text("/sessionState/fileContext/cwd"));
    let model = text("/inference/model").or_else(|| text("/sessionState/mainAgentState/contextTokenBaseline/model"));
    (cwd.map(PathBuf::from), model.map(str::to_string))
}

fn dirs_in(p: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path())
}

pub struct Freebuff {
    root: PathBuf,
    snaps: Snapshots,
}

impl Freebuff {
    pub fn new(root: PathBuf) -> Freebuff {
        Freebuff { root, snaps: Snapshots::default() }
    }

    fn files(&self) -> Vec<PathBuf> {
        dirs_in(&self.root.join("projects"))
            .flat_map(|p| dirs_in(&p.join("chats")))
            .map(|c| c.join("chat-messages.json"))
            .filter(|p| p.is_file())
            .collect()
    }
}

impl Source for Freebuff {
    fn name(&self) -> &'static str {
        "freebuff"
    }

    fn poll(&mut self) -> Vec<Found> {
        let started = now();
        let mut out = Vec::new();
        for path in self.snaps.changed(self.files()) {
            let Ok(meta) = fs::metadata(&path) else { continue };
            if meta.len() > MAX_FILE {
                continue;
            }
            // Rewritten by rename, so a half-written file is never seen; a broken one is read again once it changes.
            let Some(messages) = fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()) else { continue };
            let Some(chat) = path.parent() else { continue };
            let session = chat.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (cwd, model) = run_state(chat);
            let mut done_work = Vec::new();
            let turns = parse(&messages, &session, cwd.as_deref(), model.as_deref(), mtime(&meta), &mut done_work);
            drop(messages);
            self.snaps.emit(&session, cwd.as_deref(), &turns, &mut out);
            done_work.sort_by(|a, b| a.ts.total_cmp(&b.ts));
            self.snaps.emit_work(&session, done_work, &mut out);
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

    // Made up, in the shape of CodebuffAI/codebuff 0c18c154 cli/src/types/chat.ts.
    const FIXTURE: &str = include_str!("../../tests/fixtures/freebuff/chat-messages.json");

    // Moves every id's time by `ms`, so the fixture lands inside the window the reader keeps.
    fn shifted(ms: u64) -> Vec<Value> {
        let mut messages: Vec<Value> = serde_json::from_str(FIXTURE).unwrap();
        for m in &mut messages {
            let id = m["id"].as_str().unwrap().to_string();
            let mut parts: Vec<String> = id.split('-').map(str::to_string).collect();
            if let Ok(at) = parts[1].parse::<u64>() {
                parts[1] = (at + ms).to_string();
                m["id"] = parts.join("-").into();
            }
        }
        messages
    }

    #[test]
    fn a_length_in_another_form_is_no_length() {
        assert_eq!(elapsed("1h 5m"), Some(3900.0));
        assert_eq!(elapsed("3µ"), None);
        assert_eq!(elapsed("soon"), None);
    }

    #[test]
    fn a_chat_becomes_prompts_replies_and_edits() {
        let dir = std::env::temp_dir().join(format!("parallax-freebuff-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let chat = dir.join("projects/p/chats/2026-11-19T10-00-00.000Z");
        fs::create_dir_all(&chat).unwrap();
        let mut src = Freebuff::new(dir.clone());
        assert!(src.poll().is_empty());

        fs::write(chat.join("run-state.json"), r#"{"sessionState":{"fileContext":{"projectRoot":"/w/p"}},"inference":{"model":"m1"}}"#).unwrap();
        let messages = shifted((now() as u64 + 1) * 1000 - 1_000_000_000_000);
        let text = Value::Array(messages.clone()).to_string();
        // The first prompt and its reply, still running.
        let mut running = messages[..3].to_vec();
        running[2].as_object_mut().unwrap().remove("isComplete");
        fs::write(chat.join("chat-messages.json"), Value::Array(running).to_string()).unwrap();
        let out = src.poll();
        let names: Vec<&str> = out.iter().map(|f| f.kind.name()).collect();
        assert_eq!(names, ["prompt", "agent_start", "agent_edit", "agent_edit"]);
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/w/p")));
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, pasted: false, model: Some(m), .. } if m == "m1"));
        assert!(matches!(&out[2].kind, Kind::AgentEdit { added: 2, removed: 1, path, .. } if path == "src/a.rs"));
        assert!(matches!(&out[3].kind, Kind::AgentEdit { added: 3, removed: 0, path, .. } if path == "src/b.rs"));

        let mut again = Freebuff::new(dir.clone());
        again.restore(&src.state());
        fs::write(chat.join("chat-messages.json"), &text).unwrap();
        let out = again.poll();
        let names: Vec<&str> = out.iter().map(|f| f.kind.name()).collect();
        assert_eq!(names, ["reply_done", "prompt"], "nothing twice after a restart, and no slash or shell command");
        assert!(matches!(&out[0].kind, Kind::ReplyDone { reply_words: 5, tools: 4, files_changed: 2, .. }), "{:?}", out[0].kind);
        assert_eq!(out[0].ts, out[1].ts - 100.0 + 45.0);
        match &out[1].kind {
            Kind::Prompt { words, pasted, shape: Some(s), .. } => {
                assert_eq!((*words, *pasted), (2 + 5, true));
                assert_eq!(s.marked, Some(Marked { pastes: 1, words: 5 }));
            }
            k => panic!("{k:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn times_and_commands() {
        assert_eq!(elapsed("1h 5m"), Some(3900.0));
        assert_eq!(elapsed("3m 12s"), Some(192.0));
        assert_eq!(elapsed("soon"), None);
        assert!(command("/clear"));
        assert!(!command("/w/p/a.rs is broken"));
        assert_eq!(id_secs("sys-12"), None);
    }
}
