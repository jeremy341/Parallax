//! The plan meter behind `parallax usage`: tokens today and in the running five-hour window for each tool, worked out
//! from the replies in this computer's logs, and the limit figures Codex writes into its own. Nothing here knows any
//! plan's limit.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::{claude, opencode, others, unix, Use};
use crate::sources;

pub const WINDOW_SECS: f64 = 5.0 * 3600.0;
/// How far back replies are read, to find where the running window began: a night's break is within it.
pub const LOOK_BACK_SECS: f64 = 30.0 * 3600.0;
/// Too little of a window has passed before this for its pace to mean anything.
const PACE_AFTER_SECS: f64 = 15.0 * 60.0;
/// Codex logs older than this say nothing about a window that is still running.
const LIMITS_BACK_SECS: f64 = 8.0 * 24.0 * 3600.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Tokens {
    fn add(&mut self, u: &Use) {
        self.input += u.n.input;
        self.output += u.n.output;
        self.cache_read += u.n.cache_read;
        self.cache_write += u.n.cache_write;
    }

    fn times(self, factor: f64) -> Tokens {
        let n = |v: u64| (v as f64 * factor).round() as u64;
        Tokens { input: n(self.input), output: n(self.output), cache_read: n(self.cache_read), cache_write: n(self.cache_write) }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Window {
    pub start: f64,
    pub end: f64,
    pub tokens: Tokens,
    /// What the window would end at if it went on as it has. None in its first quarter hour.
    pub at_this_pace: Option<Tokens>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tool {
    pub tool: String,
    pub today: Tokens,
    /// None when no window is running.
    pub window: Option<Window>,
}

/// One figure of the limits a tool logged itself.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Limit {
    pub window_minutes: Option<i64>,
    pub used_percent: f64,
    pub resets_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Limits {
    pub logged_at: f64,
    pub windows: Vec<Limit>,
}

/// Every reply since `since`, each once. The tools' logs are read side by side, and of the two large stores only what
/// can hold such a reply.
pub fn replies(since: f64) -> Vec<Use> {
    let read = std::thread::scope(|scope| {
        let mut readers = vec![
            scope.spawn(move || claude::recent(&sources::claude::default_roots(), since)),
            scope.spawn(move || opencode::recent(&sources::opencode::default_db(), since)),
        ];
        readers.extend(others().into_iter().map(|mut reader| {
            scope.spawn(move || {
                // A file is read a part at a time: read until nothing is new.
                let mut seen: HashMap<String, Use> = HashMap::new();
                loop {
                    let mut changed = false;
                    for u in reader.read(since) {
                        changed |= seen.get(&u.key) != Some(&u);
                        seen.insert(u.key.clone(), u);
                    }
                    if !changed {
                        break seen.into_values().collect();
                    }
                }
            })
        }));
        readers.into_iter().filter_map(|r| r.join().ok()).collect::<Vec<Vec<Use>>>()
    });
    // A reply is in its log more than once: the last copy is the one kept.
    let seen: HashMap<String, Use> = read.into_iter().flatten().map(|u| (u.key.clone(), u)).collect();
    seen.into_values().collect()
}

/// A window starts with the first reply after the one before it ended, and lasts five hours.
pub fn per_tool(mut replies: Vec<Use>, now: f64, today_start: f64) -> Vec<Tool> {
    replies.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    let mut tools: BTreeMap<String, (Tokens, Option<(f64, Tokens)>)> = BTreeMap::new();
    for u in replies.iter().filter(|u| u.ts <= now) {
        let (today, window) = tools.entry(u.harness.to_string()).or_default();
        if u.ts >= today_start {
            today.add(u);
        }
        match window {
            Some((start, tokens)) if u.ts < *start + WINDOW_SECS => tokens.add(u),
            _ => {
                let mut tokens = Tokens::default();
                tokens.add(u);
                *window = Some((u.ts, tokens));
            }
        }
    }
    tools
        .into_iter()
        .map(|(tool, (today, window))| {
            let window = window.filter(|(start, _)| now < start + WINDOW_SECS).map(|(start, tokens)| Window {
                start,
                end: start + WINDOW_SECS,
                tokens,
                at_this_pace: (now - start >= PACE_AFTER_SECS).then(|| tokens.times(WINDOW_SECS / (now - start))),
            });
            Tool { tool, today, window }
        })
        .filter(|t| t.window.is_some() || t.today != Tokens::default())
        .collect()
}

/// The limit figures in one line of a Codex rollout, when it has any.
fn limits_in(line: &str) -> Option<Limits> {
    let e: Value = serde_json::from_str(line).ok()?;
    let logged_at = unix(e.get("timestamp").and_then(Value::as_str))?;
    let said = e.get("payload").filter(|p| p.get("type").and_then(Value::as_str) == Some("token_count"))?.get("rate_limits")?;
    let windows: Vec<Limit> = ["primary", "secondary"]
        .iter()
        .filter_map(|name| {
            let w = said.get(name)?;
            // Older versions said how long was left instead of when.
            let resets_at = w
                .get("resets_at")
                .and_then(Value::as_f64)
                .or_else(|| Some(logged_at + w.get("resets_in_seconds").and_then(Value::as_f64)?));
            Some(Limit { window_minutes: w.get("window_minutes").and_then(Value::as_i64), used_percent: w.get("used_percent")?.as_f64()?, resets_at })
        })
        .collect();
    (!windows.is_empty()).then_some(Limits { logged_at, windows })
}

/// The latest limit figures Codex logged under `roots`.
pub fn codex_limits(roots: &[PathBuf], now: f64) -> Option<Limits> {
    let mut files: Vec<(f64, PathBuf)> = roots
        .iter()
        .flat_map(|root| walkdir::WalkDir::new(root).into_iter().flatten())
        .filter(|f| f.path().extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|f| {
            let written = f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
            (written >= now - LIMITS_BACK_SECS).then(|| (written, f.into_path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut latest: Option<Limits> = None;
    for (written, path) in files {
        // A file written before the best line so far cannot hold a later one.
        if latest.as_ref().is_some_and(|l| written < l.logged_at) {
            break;
        }
        if let Some(found) = last_limits(&path) {
            if latest.as_ref().is_none_or(|l| found.logged_at > l.logged_at) {
                latest = Some(found);
            }
        }
    }
    latest
}

fn last_limits(path: &Path) -> Option<Limits> {
    let lines = BufReader::new(File::open(path).ok()?).lines().map_while(Result::ok);
    lines.filter(|l| l.contains("\"used_percent\"")).filter_map(|l| limits_in(&l)).last()
}

#[cfg(test)]
mod tests {
    use super::super::Counts;
    use super::*;

    fn reply(tool: &'static str, ts: f64, output: u64) -> Use {
        let n = Counts { input: 1, output, cache_read: 10, cache_write: 0 };
        Use { ts, harness: tool.into(), model: "m".into(), cwd: None, key: format!("{tool}{ts}"), n }
    }

    #[test]
    fn a_window_starts_with_the_first_reply_after_the_last_one_ended() {
        let hour = 3600.0;
        let replies = vec![
            reply("claude-code", 10.0 * hour, 100),
            reply("claude-code", 1.0 * hour, 5),
            reply("claude-code", 5.0 * hour, 7),
            reply("claude-code", 12.0 * hour, 50),
            reply("codex", 2.0 * hour, 9),
        ];
        let got = per_tool(replies, 12.5 * hour, 4.0 * hour);
        assert_eq!(got.len(), 1, "codex was not used today and has no window running");
        let claude = &got[0];
        assert_eq!(claude.today.output, 157);
        let window = claude.window.as_ref().unwrap();
        assert_eq!((window.start, window.end, window.tokens.output), (10.0 * hour, 15.0 * hour, 150));
        assert_eq!(window.at_this_pace.unwrap().output, 300);
        let early = per_tool(vec![reply("codex", 100.0, 9)], 160.0, 0.0);
        assert_eq!(early[0].window.as_ref().unwrap().at_this_pace, None);
    }

    #[test]
    fn codex_limits_are_the_latest_it_logged() {
        let root = super::super::testing::dir("usage-limits");
        let line = |ts: &str, rest: &str| format!(r#"{{"timestamp":"{ts}","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{rest}}}}}"#);
        let old = line("2026-11-19T10:00:00Z", r#"{"primary":{"used_percent":12.5,"window_minutes":300,"resets_in_seconds":60},"secondary":null}"#);
        let new = line("2026-11-19T11:00:00Z", r#"{"primary":{"used_percent":40,"window_minutes":300,"resets_at":1795100000},"secondary":{"used_percent":7,"window_minutes":10080,"resets_at":1795600000}}"#);
        let none = line("2026-11-19T12:00:00Z", r#"{"primary":null,"secondary":null}"#);
        super::super::testing::write(&root.join("a/one.jsonl"), &format!("{old}\n"));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
        let first = codex_limits(std::slice::from_ref(&root), now).unwrap();
        assert_eq!(first.windows, [Limit { window_minutes: Some(300), used_percent: 12.5, resets_at: Some(first.logged_at + 60.0) }]);
        super::super::testing::write(&root.join("a/two.jsonl"), &format!("{new}\n{none}\n"));
        let latest = codex_limits(std::slice::from_ref(&root), now).unwrap();
        assert_eq!(latest.windows.len(), 2);
        assert_eq!((latest.windows[0].used_percent, latest.windows[1].window_minutes), (40.0, Some(10080)));
        assert_eq!(codex_limits(&[root.join("nothing")], now), None);
        std::fs::remove_dir_all(root).ok();
    }
}
