//! Which agent app or editor each counted span was in, and in which language. Labels only: a span may be cut where the
//! answer changes, and its pieces add up to the span, so no time is added or taken away.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::credit::{Credit, CreditClass};
use crate::event::{App, Event, Kind};

/// How far from a counted moment an event can be and still say what it was.
const REACH_SECS: f64 = 30.0 * 60.0;
/// T3 Code notes a reply it shows within this long of the agent's own log saying the reply ended.
const T3_SECS: f64 = 2.0;
const T3: &str = "t3-code";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Labelled {
    #[serde(flatten)]
    pub credit: Credit,
    /// An agent app as the logs name it (`claude-code`), an editor as its plugin names itself (`vscode`), or one of
    /// `claude-desktop`, `editor`, `terminal`, `web-agent` and `docs`. None when nothing near says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

struct Mark<'a> {
    ts: f64,
    project: Option<&'a str>,
    name: &'a str,
}

struct Marks<'a> {
    agents: Vec<Mark<'a>>,
    editors: Vec<Mark<'a>>,
    languages: Vec<Mark<'a>>,
    /// Each change of the window in front, with the agent app it was, if it was one.
    windows: Vec<(f64, Option<&'static str>)>,
}

/// The sessions T3 Code ran: it noted at least half of the replies it could have noted. One with no note of any
/// project within reach came while nothing was listening to T3 Code (the tracker was off, and read the agent's log
/// afterwards), so it says nothing either way.
fn t3_sessions(events: &[Event]) -> HashSet<&str> {
    let mut offers: HashMap<Option<&str>, Vec<f64>> = HashMap::new();
    let mut heard: Vec<f64> = Vec::new();
    for e in events {
        if matches!(e.kind, Kind::ReadingOffer {}) && e.harness.as_deref() == Some(T3) {
            offers.entry(e.project.as_deref()).or_default().push(e.ts);
            heard.push(e.ts);
        }
    }
    offers.values_mut().for_each(|at| at.sort_by(f64::total_cmp));
    heard.sort_by(f64::total_cmp);
    let mut replies: HashMap<&str, (usize, usize)> = HashMap::new();
    for e in events {
        let Kind::ReplyDone { session, .. } = &e.kind else { continue };
        if !heard.get(heard.partition_point(|&t| t < e.ts - REACH_SECS)).is_some_and(|&t| t <= e.ts + REACH_SECS) {
            continue;
        }
        let noted = offers.get(&e.project.as_deref()).is_some_and(|at| {
            let i = at.partition_point(|&t| t < e.ts - T3_SECS);
            at.get(i).is_some_and(|&t| t <= e.ts + T3_SECS)
        });
        let count = replies.entry(session).or_default();
        count.0 += 1;
        count.1 += usize::from(noted);
    }
    replies.into_iter().filter(|(_, (all, noted))| noted * 2 >= *all).map(|(session, _)| session).collect()
}

fn language_of(path: &str) -> Option<&'static str> {
    let name = path.rsplit(['/', '\\']).next()?;
    let (_, extension) = name.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "rs" => "Rust",
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "svelte" => "Svelte",
        "astro" => "Astro",
        "vue" => "Vue",
        "html" => "HTML",
        "css" => "CSS",
        "scss" => "SCSS",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" => "C++",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "lua" => "Lua",
        "dart" => "Dart",
        "zig" => "Zig",
        "gd" => "GDScript",
        "sh" | "bash" => "Shell",
        "ps1" => "PowerShell",
        "sql" => "SQL",
        "md" | "mdx" => "Markdown",
        "json" => "JSON",
        "toml" => "TOML",
        "yml" | "yaml" => "YAML",
        _ => return None,
    })
}

fn marks(events: &[Event]) -> Marks<'_> {
    let t3 = t3_sessions(events);
    let mut out = Marks { agents: Vec::new(), editors: Vec::new(), languages: Vec::new(), windows: Vec::new() };
    for e in events {
        let project = e.project.as_deref();
        let mark = |ts, name| Mark { ts, project, name };
        if let (Some(session), Some(harness)) = (e.kind.session(), e.harness.as_deref()) {
            out.agents.push(mark(e.ts, if t3.contains(session) { T3 } else { harness }));
        }
        match &e.kind {
            Kind::Heartbeat { at, editor, language, .. } => {
                out.editors.extend(editor.as_deref().map(|name| mark(*at, name)));
                out.languages.extend(language.as_deref().map(|name| mark(*at, name)));
            }
            // One that names no file is about the agent itself, whatever language it gives.
            Kind::AiHeartbeat { at, language, path: Some(_), .. } => {
                out.languages.extend(language.as_deref().map(|name| mark(*at, name)));
            }
            Kind::AgentEdit { path, .. } => {
                out.languages.extend(language_of(path).map(|name| mark(e.ts, name)));
            }
            Kind::FileSave { paths, .. } => {
                out.languages.extend(paths.iter().filter_map(|p| language_of(p)).map(|name| mark(e.ts, name)));
            }
            Kind::Focus { app, .. } => {
                let app = match app {
                    Some(App::ClaudeDesktop) => Some("claude-desktop"),
                    Some(App::CodexApp) => Some("codex"),
                    Some(App::OpencodeDesktop) => Some("opencode"),
                    Some(App::T3Code) => Some(T3),
                    Some(App::Unknown) | None => None,
                };
                out.windows.push((e.ts, app));
            }
            _ => {}
        }
    }
    for list in [&mut out.agents, &mut out.editors, &mut out.languages] {
        list.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    }
    out.windows.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The marks close enough to speak for `c`, from its project or from none.
fn near<'m, 'a>(marks: &'m [Mark<'a>], c: &Credit) -> Vec<&'m Mark<'a>> {
    let from = marks.partition_point(|m| m.ts < c.start - REACH_SECS);
    marks[from..]
        .iter()
        .take_while(|m| m.ts <= c.end + REACH_SECS)
        .filter(|m| m.project.is_none() || c.project.is_none() || m.project == c.project.as_deref())
        .collect()
}

/// The closest mark to `t` within reach: how far it is, and what it says.
fn nearest<'a>(marks: &[&Mark<'a>], t: f64) -> Option<(f64, &'a str)> {
    let i = marks.partition_point(|m| m.ts < t);
    [i.checked_sub(1), Some(i)]
        .into_iter()
        .flatten()
        .filter_map(|i| marks.get(i))
        .map(|m| ((m.ts - t).abs(), m.name))
        .filter(|(away, _)| *away <= REACH_SECS)
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The times at which `nearest` can change its answer.
fn cuts(marks: &[&Mark], out: &mut Vec<f64>) {
    let (Some(first), Some(last)) = (marks.first(), marks.last()) else { return };
    out.extend([first.ts - REACH_SECS, last.ts + REACH_SECS]);
    for pair in marks.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.ts - a.ts > 2.0 * REACH_SECS {
            out.extend([a.ts + REACH_SECS, b.ts - REACH_SECS]);
        } else if a.name != b.name {
            out.push((a.ts + b.ts) / 2.0);
        }
    }
}

fn tool_at<'a>(class: CreditClass, t: f64, window: Option<&'a str>, agents: &[&Mark<'a>], editors: &[&Mark<'a>]) -> Option<&'a str> {
    let agent = || nearest(agents, t);
    let editor = || nearest(editors, t);
    match class {
        CreditClass::Editing => Some(editor().map_or("editor", |m| m.1)),
        CreditClass::Terminal | CreditClass::Testing => Some("terminal"),
        CreditClass::WebAgent => Some("web-agent"),
        CreditClass::Docs => Some("docs"),
        // A gap between two pieces of work belongs to whichever was closer.
        CreditClass::Bridge | CreditClass::Trip => {
            window.or_else(|| [agent(), editor()].into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0)).map(|m| m.1))
        }
        CreditClass::Interaction | CreditClass::Typing | CreditClass::Reading => {
            window.or_else(|| agent().map(|m| m.1)).or_else(|| editor().map(|m| m.1))
        }
    }
}

/// `credits`, each cut where the app, editor or language changes and named for them.
pub fn label(credits: &[Credit], events: &[Event]) -> Vec<Labelled> {
    let marks = marks(events);
    let mut out: Vec<Labelled> = Vec::with_capacity(credits.len());
    for c in credits {
        let agents = near(&marks.agents, c);
        let editors = near(&marks.editors, c);
        let languages = near(&marks.languages, c);
        let window_from = marks.windows.partition_point(|w| w.0 <= c.start).saturating_sub(1);
        let windows = &marks.windows[window_from..marks.windows.partition_point(|w| w.0 < c.end).max(window_from)];

        let mut at = vec![c.start, c.end];
        for list in [&agents, &editors, &languages] {
            cuts(list, &mut at);
        }
        at.extend(windows.iter().map(|w| w.0));
        at.retain(|&t| t >= c.start && t <= c.end);
        at.sort_by(f64::total_cmp);
        at.dedup();

        let first = out.len();
        for piece in at.windows(2) {
            let (start, end) = (piece[0], piece[1]);
            let t = (start + end) / 2.0;
            let window = windows.iter().take_while(|w| w.0 <= t).last().and_then(|w| w.1);
            let tool = tool_at(c.class, t, window, &agents, &editors);
            // What was read in a browser has no language.
            let language = (!matches!(c.class, CreditClass::Docs | CreditClass::WebAgent)).then(|| nearest(&languages, t)).flatten().map(|m| m.1);
            match out[first..].last_mut() {
                Some(last) if last.tool.as_deref() == tool && last.language.as_deref() == language => last.credit.end = end,
                _ => out.push(Labelled {
                    credit: Credit { start, end, project: c.project.clone(), class: c.class },
                    tool: tool.map(str::to_string),
                    language: language.map(str::to_string),
                }),
            }
        }
    }
    out
}
