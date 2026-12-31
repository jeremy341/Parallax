//! Kimi Code. Format: MoonshotAI/kimi-code at fc88f7dc, packages/testkit/corpus/released-2.10.2 (what that release wrote),
//! packages/agent-core-v2/src/agent/contextMemory/types.ts and apps/kimi-code/src/{cli/v2/run-v2-print.ts,utils/paths.ts}.
//! Untested with a real session.
//!
//! sessions/<workdir>/<session>/agents/<agent>/wire.jsonl, one record a line, only added to. `main` is the agent a person
//! talks to; the others are subagents and count only for edits and commits. A person's message has origin `user`; cron,
//! background tasks, hooks, skills and subagent orders each say what they are. A `-p` run says `user` too. It always runs in
//! permission mode `auto` and, unlike the terminal UI, keeps no input history, so in an `auto` session only a prompt found
//! in the history counts.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::snapshot::now;
use super::{string_words, work, words, Found, Source, Tail};
use crate::event::{Ask, Kind};
use crate::stat;
use crate::{prompt_shape, prompt_stats};

// A session quiet for this long is not kept in the saved state.
const KEEP: f64 = 14.0 * 86400.0;

pub fn default_root() -> PathBuf {
    std::env::var_os("KIMI_CODE_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".kimi-code")))
        .unwrap_or_default()
}

fn skip(p: &Path) -> bool {
    p.file_name().is_none_or(|n| n != "wire.jsonl")
}

enum Call {
    /// Path and the lines it changes, worked out from the arguments; counted once the result says it worked.
    Edit(String, (u32, u32)),
    Shell(String),
    Ask { asked: f64, shown: usize },
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Turn {
    session: String,
    cwd: Option<PathBuf>,
    /// When the session was made. A fork starts with its parent's records, which are older.
    created: f64,
    sub: bool,
    auto: bool,
    /// The time of the last record read, so a rewritten journal is not counted again.
    seen: f64,
    open: bool,
    armed: bool,
    last_ts: f64,
    reply_words: usize,
    tools: usize,
    files: BTreeSet<String>,
    model: Option<String>,
    #[serde(skip)]
    calls: HashMap<String, Call>,
}

impl Turn {
    // `<session>/agents/<agent>/wire.jsonl`, with the folder and start in `<session>/state.json`.
    fn new(wire: &Path) -> Turn {
        let agent = wire.parent();
        let dir = agent.and_then(Path::parent).and_then(Path::parent);
        let meta = dir
            .and_then(|d| std::fs::read_to_string(d.join("state.json")).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or_default();
        Turn {
            session: dir.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            cwd: meta.get("cwd").and_then(Value::as_str).map(PathBuf::from),
            created: meta.get("createdAt").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0,
            sub: agent.and_then(Path::file_name).is_none_or(|n| n != "main"),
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
}

fn text_of(content: Option<&Value>) -> String {
    let parts = content.and_then(Value::as_array).into_iter().flatten();
    parts.filter(|p| p.get("type").and_then(Value::as_str) == Some("text")).filter_map(|p| p.get("text")?.as_str()).collect::<Vec<_>>().join("\n")
}

// The terminal UI's own history of what was typed, a file for each folder.
fn typed(history: &Path, prompt: &str) -> bool {
    std::fs::read_dir(history).into_iter().flatten().flatten().any(|f| {
        std::fs::read_to_string(f.path()).is_ok_and(|t| {
            t.lines().any(|l| serde_json::from_str::<Value>(l).is_ok_and(|v| v.get("content").and_then(Value::as_str) == Some(prompt.trim())))
        })
    })
}

fn call(t: &mut Turn, ev: &Value, ts: f64) {
    let (Some(id), Some(name)) = (ev.get("toolCallId").and_then(Value::as_str), ev.get("name").and_then(Value::as_str)) else { return };
    let arg = |k: &str| ev.pointer(&format!("/args/{k}")).and_then(Value::as_str);
    let call = match name {
        "Write" | "Edit" => {
            let Some(path) = arg("path") else { return };
            let counts = if name == "Write" {
                (arg("content").map_or(0, work::line_count), 0)
            } else {
                work::diff_counts(arg("old_string").unwrap_or(""), arg("new_string").unwrap_or("")).unwrap_or((0, 0))
            };
            Call::Edit(path.to_string(), counts)
        }
        "Bash" => {
            let Some(cmd) = arg("command").filter(|c| c.contains("commit")) else { return };
            Call::Shell(cmd.to_string())
        }
        "AskUserQuestion" => Call::Ask { asked: ts, shown: ev.pointer("/args/questions").map_or(0, |q| string_words(q, usize::MAX)) },
        _ => return,
    };
    work::remember(&mut t.calls, id.to_string(), call);
}

fn result(t: &mut Turn, ev: &Value, ts: f64, out: &mut Vec<Found>) {
    let Some(call) = ev.get("toolCallId").and_then(Value::as_str).and_then(|id| t.calls.remove(id)) else { return };
    if ev.pointer("/result/isError").and_then(Value::as_bool) == Some(true) {
        return;
    }
    let output = ev.pointer("/result/output");
    let output = output.and_then(Value::as_str).map_or_else(|| text_of(output), str::to_string);
    match call {
        Call::Edit(path, counts) => {
            work::edit(ts, t.cwd.as_deref(), &t.session, &path, counts, out);
            if t.open {
                t.files.insert(path);
            }
        }
        Call::Shell(cmd) => work::commits(ts, t.cwd.as_deref(), &t.session, &cmd, &output, out),
        Call::Ask { asked, shown } => {
            let Some(answers) = serde_json::from_str::<Value>(&output).ok().and_then(|v| v.get("answers").cloned()) else { return };
            if !t.sub && asked >= t.created - 5.0 {
                let kind = Kind::Answered {
                    session: t.session.clone(),
                    asked,
                    why: Ask::Question,
                    shown_words: shown,
                    answer_words: string_words(&answers, usize::MAX),
                };
                out.push(t.found(ts, kind));
            }
        }
    }
}

fn feed(t: &mut Turn, e: &Value, history: &Path, out: &mut Vec<Found>) {
    let kind = e.get("type").and_then(Value::as_str).unwrap_or("");
    let Some(ts) = e.get("time").and_then(Value::as_f64).map(|ms| ms / 1000.0) else { return };
    if ts < t.created - 5.0 || ts < t.seen {
        return;
    }
    t.seen = ts;
    match kind {
        "permission.set_mode" => t.auto = e.get("mode").and_then(Value::as_str) == Some("auto"),
        "context.append_message" if !t.sub => {
            let Some(m) = e.get("message").filter(|m| m.get("role").and_then(Value::as_str) == Some("user")) else { return };
            // Everything else in the user's role says what it is; a task's or a cron job's ends the turn it follows.
            if m.pointer("/origin/kind").and_then(Value::as_str) != Some("user") {
                if matches!(m.pointer("/origin/kind").and_then(Value::as_str), Some("task" | "cron_job" | "cron_missed")) {
                    let last = t.last_ts;
                    t.close(last.min(ts), out);
                }
                return;
            }
            let text = text_of(m.get("content"));
            let (w, pasted) = prompt_stats(&text);
            let last = t.last_ts;
            t.close(last.min(ts), out);
            if w == 0 || (t.auto && !typed(history, &text)) {
                return;
            }
            t.open = true;
            t.armed = true;
            t.last_ts = ts;
            t.reply_words = 0;
            t.tools = 0;
            t.files.clear();
            let kind = Kind::Prompt {
                words: w,
                pasted,
                model: t.model.clone(),
                session: t.session.clone(),
                shape: Some(prompt_shape(&text)),
                version: None,
                via: None,
            };
            out.push(t.found(ts, kind));
        }
        "context.append_loop_event" => {
            let Some(ev) = e.get("event") else { return };
            let kind = ev.get("type").and_then(Value::as_str).unwrap_or("");
            if t.open {
                t.last_ts = ts;
                if t.armed && kind != "tool.result" {
                    t.armed = false;
                    out.push(t.found(ts, Kind::AgentStart { session: t.session.clone() }));
                }
            }
            match kind {
                "content.part" if t.open && ev.pointer("/part/type").and_then(Value::as_str) == Some("text") => {
                    t.reply_words += ev.pointer("/part/text").and_then(Value::as_str).map_or(0, words);
                }
                "tool.call" => {
                    t.tools += usize::from(t.open);
                    call(t, ev, ts);
                }
                "tool.result" => result(t, ev, ts, out),
                _ => {}
            }
        }
        "usage.record" => t.model = e.get("model").and_then(Value::as_str).map(str::to_string).or(t.model.take()),
        "turn.ended" if !t.sub => {
            if let Some(m) = e.pointer("/replyModel/model").and_then(Value::as_str) {
                t.model = Some(m.to_string());
            }
            t.close(ts, out);
        }
        _ => {}
    }
}

pub struct Kimi {
    history: PathBuf,
    tail: Tail,
    turns: HashMap<PathBuf, Turn>,
}

impl Kimi {
    pub fn new(root: PathBuf) -> Kimi {
        Kimi { history: root.join("user-history"), tail: Tail::new(vec![root.join("sessions")], "jsonl", skip), turns: HashMap::new() }
    }
}

impl Source for Kimi {
    fn name(&self) -> &'static str {
        "kimi_code"
    }

    fn harness(&self) -> &'static str {
        "kimi-code"
    }

    fn poll(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        let (turns, history) = (&mut self.turns, &self.history);
        self.tail.poll(|path, line| {
            if let Ok(e) = serde_json::from_str::<Value>(line) {
                feed(turns.entry(path.to_path_buf()).or_insert_with(|| Turn::new(path)), &e, history, &mut out);
            }
        });
        self.turns.retain(|p, _| self.tail.lists(p) || stat::exists(p));
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }

    fn state(&self) -> Value {
        let mut state = self.tail.state();
        let cutoff = now() - KEEP;
        let kept: HashMap<_, _> = self.turns.iter().filter(|(_, t)| t.open || t.auto || t.seen > cutoff).map(|(p, t)| (p.to_string_lossy(), t)).collect();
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

    // Made up, in the shape of the released-2.10.2 corpus in MoonshotAI/kimi-code fc88f7dc.
    const FIXTURE: &str = include_str!("../../tests/fixtures/kimi/wire.jsonl");

    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("parallax-kimi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = dir.join("sessions/wd_p_0/session_s1");
        std::fs::create_dir_all(session.join("agents/main")).unwrap();
        std::fs::write(session.join("state.json"), r#"{"cwd":"/w/p","createdAt":1798000000000}"#).unwrap();
        (dir, session.join("agents/main/wire.jsonl"))
    }

    fn names(out: &[Found]) -> Vec<&'static str> {
        out.iter().map(|f| f.kind.name()).collect()
    }

    #[test]
    fn a_turn_with_an_edit_a_question_and_a_task_wake() {
        let (dir, wire) = setup("turn");
        let mut src = Kimi::new(dir.clone());
        assert!(src.poll().is_empty());
        let lines: Vec<&str> = FIXTURE.lines().collect();
        std::fs::write(&wire, format!("{}\n{}", lines[..4].join("\n"), &lines[4][..30])).unwrap();
        let mut out = src.poll();
        assert_eq!(names(&out), ["prompt", "agent_start"]);
        let mut again = Kimi::new(dir.clone());
        again.restore(&src.state());
        std::fs::write(&wire, lines.join("\n") + "\n").unwrap();
        out.extend(again.poll());
        // The edit's call was before the restart here, so its arguments are gone and it is not counted.
        assert_eq!(names(&out), ["prompt", "agent_start", "answered", "reply_done"]);
        assert!(matches!(&out[0].kind, Kind::Prompt { words: 7, session, .. } if session == "session_s1"));
        assert_eq!(out[0].cwd.as_deref(), Some(Path::new("/w/p")));
        assert!(matches!(&out[2].kind, Kind::Answered { answer_words: 1, .. }), "{:?}", out[2].kind);
        assert!(matches!(&out[3].kind, Kind::ReplyDone { reply_words: 4, tools: 2, model: Some(m), .. } if m == "kimi-x"));

        let (dir2, wire) = setup("whole");
        let mut src = Kimi::new(dir2.clone());
        assert!(src.poll().is_empty());
        std::fs::write(&wire, FIXTURE).unwrap();
        let out = src.poll();
        assert_eq!(names(&out), ["prompt", "agent_start", "agent_edit", "answered", "reply_done"]);
        assert!(matches!(&out[2].kind, Kind::AgentEdit { added: 1, removed: 1, path, .. } if path == "a.rs"));
        assert!(matches!(&out[4].kind, Kind::ReplyDone { files_changed: 1, .. }));
        for d in [dir, dir2] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_print_run_is_not_a_prompt_and_a_typed_auto_prompt_is() {
        let (dir, wire) = setup("print");
        let mut src = Kimi::new(dir.clone());
        assert!(src.poll().is_empty());
        let auto = r#"{"type":"permission.set_mode","agentId":"main","mode":"auto","time":1798000000500}"#;
        let prompt = FIXTURE.lines().nth(1).unwrap();
        std::fs::write(&wire, format!("{auto}\n{prompt}\n")).unwrap();
        assert!(src.poll().is_empty());
        std::fs::create_dir_all(dir.join("user-history")).unwrap();
        std::fs::write(dir.join("user-history/h.jsonl"), "{\"content\":\"please fix the failing parser test now\"}\n").unwrap();
        std::fs::write(&wire, format!("{auto}\n{prompt}\n{prompt}\n")).unwrap();
        assert_eq!(names(&src.poll()), ["prompt"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
