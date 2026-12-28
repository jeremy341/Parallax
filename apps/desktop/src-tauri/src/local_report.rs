//! What the tracker on this computer has counted, for the app's pages.
//!
//! The counting is the tracker's: this runs the installed `parallax report`, one day at a time, and counts nothing
//! itself. Beside that it reads the tracker's log for the commits it saw, how many prompts each agent app reported,
//! and when each agent app or editor last reported. It writes nothing and sends nothing.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};

/// How far back the pages read. A day takes the tracker a fraction of a second, so this bounds the first load.
pub const DAYS: u64 = 90;
/// Days reported at once. Each one is a short-lived process that reads three days of log.
const AT_ONCE: usize = 3;
const CLI_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_OUTPUT: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub start: f64,
    pub end: f64,
    pub project: Option<String>,
    pub class: String,
    /// The agent app or editor, and the language, as the tracker labels them. Missing when it can't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub date: String,
    pub agent_s: f64,
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Commit {
    pub at: f64,
    pub project: Option<String>,
    pub sha: String,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

/// How many prompts one agent app reported on one local date, and their words. Never what they said.
#[derive(Debug, PartialEq, Serialize)]
pub struct Prompted {
    pub date: String,
    /// Empty when the log does not say which app.
    pub agent: String,
    pub prompts: u64,
    pub words: u64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Heard {
    /// Agent app, as the tracker names it, to the unix time of its newest event.
    pub agents: BTreeMap<String, f64>,
    /// Editor, as its plugin names itself, to the unix time of its newest heartbeat.
    pub editors: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize)]
pub struct LocalReport {
    /// The counting rule the installed tracker used, e.g. "credit_v11".
    pub rule: String,
    /// Whether the installed tracker labels its spans. An older one doesn't.
    pub labels: bool,
    /// The first date that was asked about. Nothing older is in the report.
    pub since: String,
    /// Oldest first. A date with no log on or beside it is left out: nothing was counted.
    pub days: Vec<Day>,
    pub commits: Vec<Commit>,
    pub prompts: Vec<Prompted>,
    pub heard: Heard,
}

/// What the log itself says, beside what `parallax report` counts.
#[derive(Debug, Default, PartialEq)]
pub struct Logged {
    /// Newest first.
    pub commits: Vec<Commit>,
    /// Oldest first.
    pub prompts: Vec<Prompted>,
    pub heard: Heard,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Failure {
    NoTracker,
    TooOld,
    Failed,
    Slow,
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Failure::NoTracker => "The Parallax tracker isn't installed on this computer, so there is nothing to read yet.",
            Failure::TooOld => "The tracker on this computer is too old to report day by day. Run “parallax update”, then try again.",
            Failure::Failed => "The tracker couldn't report from its own log. Run “parallax doctor” to see why.",
            Failure::Slow => "The tracker took too long to answer. Try again.",
        }
    }
}

/// Size and time of each file a day's numbers come from. Equal prints mean an equal answer.
type Print = Vec<Option<(u64, SystemTime)>>;

#[derive(Clone)]
struct Cached {
    print: Print,
    rule: String,
    labels: bool,
    day: Day,
}

static CACHE: Mutex<BTreeMap<NaiveDate, Cached>> = Mutex::new(BTreeMap::new());

#[tauri::command]
pub async fn local_report() -> Result<LocalReport, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let cli = crate::bridge::cli_path().ok_or(Failure::NoTracker)?;
        build(&cli, &crate::bridge::data_dir(), Local::now().date_naive())
    })
    .await
    .map_err(|_| Failure::Failed.message().to_string())?
    .map_err(|failure| failure.message().to_string())
}

fn log_path(dir: &Path, date: NaiveDate) -> PathBuf {
    dir.join(format!("events-{date}.jsonl"))
}

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// The dates worth asking about: the tracker reads a day from its own log and the ones on both sides.
pub fn dates_with_logs(dir: &Path, today: NaiveDate) -> Vec<NaiveDate> {
    let first = today - Days::new(DAYS - 1);
    let logged: HashSet<NaiveDate> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let date = name
                .to_str()?
                .strip_prefix("events-")?
                .strip_suffix(".jsonl")?;
            NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
        })
        .collect();
    first
        .iter_days()
        .take_while(|date| *date <= today)
        .filter(|date| {
            [date.pred_opt(), Some(*date), date.succ_opt()]
                .into_iter()
                .flatten()
                .any(|d| logged.contains(&d))
        })
        .collect()
}

pub fn build(cli: &Path, dir: &Path, today: NaiveDate) -> Result<LocalReport, Failure> {
    if !cli.is_file() {
        return Err(Failure::NoTracker);
    }
    let dates = dates_with_logs(dir, today);
    let program = stamp(cli);
    let print_of = |date: NaiveDate| -> Print {
        [date.pred_opt(), Some(date), date.succ_opt()]
            .into_iter()
            .map(|d| d.and_then(|d| stamp(&log_path(dir, d))))
            .chain([program])
            .collect()
    };

    let next = AtomicUsize::new(0);
    let worker = || {
        let mut done = Vec::new();
        loop {
            let Some(&date) = dates.get(next.fetch_add(1, Ordering::Relaxed)) else {
                return Ok(done);
            };
            // Taken before reading, so an event written meanwhile makes the next load ask again.
            let print = print_of(date);
            let held = CACHE
                .lock()
                .ok()
                .and_then(|cache| cache.get(&date).filter(|c| c.print == print).cloned());
            let (rule, labels, day) = match held {
                Some(c) => (c.rule, c.labels, c.day),
                None => {
                    let (rule, labels, day) = report_day(cli, date)?;
                    if let Ok(mut cache) = CACHE.lock() {
                        let cached = Cached {
                            print,
                            rule: rule.clone(),
                            labels,
                            day: day.clone(),
                        };
                        cache.insert(date, cached);
                    }
                    (rule, labels, day)
                }
            };
            done.push((date, rule, labels, day));
        }
    };
    let mut reported = thread::scope(|scope| {
        let workers: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(worker)).collect();
        let mut all = Vec::new();
        for handle in workers {
            all.extend(handle.join().map_err(|_| Failure::Failed)??);
        }
        Ok::<_, Failure>(all)
    })?;
    reported.sort_by_key(|(date, ..)| *date);

    // The newest day names the rule. With no log at all, ask about today.
    let (rule, labels) = match reported.last() {
        Some((_, rule, labels, _)) => (rule.clone(), *labels),
        None => {
            let (rule, labels, _) = report_day(cli, today)?;
            (rule, labels)
        }
    };
    let Logged {
        commits,
        prompts,
        heard,
    } = read_logs(dir, &dates);
    Ok(LocalReport {
        rule,
        labels,
        since: (today - Days::new(DAYS - 1)).to_string(),
        days: reported.into_iter().map(|(.., day)| day).collect(),
        commits,
        prompts,
        heard,
    })
}

#[derive(Deserialize)]
struct Summary {
    rule: String,
    #[serde(default)]
    agent_runtime_secs: f64,
    #[serde(default)]
    labels: bool,
}

fn report_day(cli: &Path, date: NaiveDate) -> Result<(String, bool, Day), Failure> {
    let date = date.to_string();
    let spans = run(cli, &["report", "--date", &date, "--json", "--spans"])?;
    let spans: Vec<Span> = serde_json::from_slice(&spans).map_err(|_| Failure::TooOld)?;
    let summary = run(cli, &["report", "--date", &date, "--json"])?;
    let summary: Summary = serde_json::from_slice(&summary).map_err(|_| Failure::TooOld)?;
    let day = Day {
        date,
        agent_s: summary.agent_runtime_secs.max(0.0),
        spans,
    };
    Ok((summary.rule, summary.labels, day))
}

/// Reads a pipe to its end on its own thread, keeping at most `limit` bytes, so the child is never left blocked.
fn drain(pipe: impl Read + Send + 'static, limit: u64) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut pipe = pipe;
        let _ = (&mut pipe).take(limit).read_to_end(&mut kept);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        kept
    })
}

fn run(cli: &Path, args: &[&str]) -> Result<Vec<u8>, Failure> {
    let mut command = Command::new(cli);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|_| Failure::Failed)?;
    let out = child.stdout.take().map(|p| drain(p, MAX_OUTPUT));
    let err = child.stderr.take().map(|p| drain(p, 4096));
    let deadline = Instant::now() + CLI_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Slow);
            }
            Err(_) => return Err(Failure::Failed),
        }
    };
    let out = out.and_then(|h| h.join().ok()).unwrap_or_default();
    let err = err.and_then(|h| h.join().ok()).unwrap_or_default();
    if status.success() {
        Ok(out)
    } else if String::from_utf8_lossy(&err).contains("unknown argument") {
        Err(Failure::TooOld)
    } else {
        Err(Failure::Failed)
    }
}

/// The fields of a log line this needs. The rest of the line is not kept.
#[derive(Deserialize)]
struct Line {
    ts: f64,
    kind: String,
    project: Option<String>,
    harness: Option<String>,
    editor: Option<String>,
    sha: Option<String>,
    #[serde(default)]
    files: u32,
    #[serde(default)]
    added: u32,
    #[serde(default)]
    removed: u32,
    replaces: Option<String>,
    #[serde(default)]
    words: u64,
}

fn local_date(ts: f64) -> Option<String> {
    let at = DateTime::from_timestamp(ts as i64, 0)?;
    Some(at.with_timezone(&Local).date_naive().to_string())
}

pub fn read_logs(dir: &Path, dates: &[NaiveDate]) -> Logged {
    let mut commits: HashMap<String, Commit> = HashMap::new();
    let mut replaced: HashSet<String> = HashSet::new();
    let mut heard = Heard::default();
    let mut prompts: BTreeMap<(String, String), (u64, u64)> = BTreeMap::new();
    for &date in dates {
        let Ok(file) = File::open(log_path(dir, date)) else {
            continue;
        };
        for line in BufReader::new(file).split(b'\n').map_while(Result::ok) {
            let Ok(line) = std::str::from_utf8(&line) else {
                continue;
            };
            // Most of a log is none of these, and parsing it would take longer than reading it.
            let wanted = [
                "\"kind\":\"commit\"",
                "\"kind\":\"prompt\"",
                "\"harness\":",
                "\"editor\":",
            ];
            if !wanted.iter().any(|part| line.contains(part)) {
                continue;
            }
            let Ok(line) = serde_json::from_str::<Line>(line) else {
                continue;
            };
            let newest = |map: &mut BTreeMap<String, f64>, name: String| {
                let at = map.entry(name).or_insert(line.ts);
                *at = at.max(line.ts);
            };
            if let Some(harness) = line.harness.clone() {
                newest(&mut heard.agents, harness);
            }
            if line.kind == "prompt" {
                if let Some(date) = local_date(line.ts) {
                    let agent = line.harness.clone().unwrap_or_default();
                    let held = prompts.entry((date, agent)).or_default();
                    held.0 += 1;
                    held.1 += line.words;
                }
            }
            if line.kind == "heartbeat" {
                if let Some(editor) = line.editor.clone() {
                    newest(&mut heard.editors, editor);
                }
            }
            if line.kind == "commit" {
                if let Some(sha) = line.sha.clone() {
                    replaced.extend(line.replaces.clone());
                    commits.entry(sha.clone()).or_insert(Commit {
                        at: line.ts,
                        project: line.project.clone(),
                        sha,
                        files: line.files,
                        added: line.added,
                        removed: line.removed,
                    });
                }
            }
        }
    }
    let mut commits: Vec<Commit> = commits
        .into_values()
        .filter(|c| !replaced.contains(&c.sha))
        .collect();
    commits.sort_by(|a, b| b.at.total_cmp(&a.at).then_with(|| a.sha.cmp(&b.sha)));
    let prompts = prompts
        .into_iter()
        .map(|((date, agent), (prompts, words))| Prompted {
            date,
            agent,
            prompts,
            words,
        })
        .collect();
    Logged {
        commits,
        prompts,
        heard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "parallax-local-report-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn asks_only_about_days_with_a_log_on_or_beside_them() {
        let dir = folder("dates");
        for name in [
            "events-2026-12-10.jsonl",
            "events-2026-01-01.jsonl",
            "events-junk.jsonl",
            "notes.txt",
        ] {
            fs::write(dir.join(name), "").unwrap();
        }
        let dates = dates_with_logs(&dir, date("2026-12-27"));
        assert_eq!(
            dates,
            [date("2026-12-09"), date("2026-12-10"), date("2026-12-11")]
        );
        // Never a day that hasn't come.
        fs::write(dir.join("events-2026-12-27.jsonl"), "").unwrap();
        assert_eq!(
            dates_with_logs(&dir, date("2026-12-27")).last(),
            Some(&date("2026-12-27"))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_tracker_is_named_as_such() {
        let dir = folder("missing");
        let failure = build(&dir.join("parallax"), &dir, date("2026-12-27")).unwrap_err();
        assert_eq!(failure, Failure::NoTracker);
        assert!(failure.message().contains("isn't installed"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn commits_and_the_apps_heard_from_come_out_of_the_log() {
        let dir = folder("logs");
        let lines = [
            r#"{"v":1,"ts":100,"project":"a","harness":"codex","kind":"prompt","session":"s","words":3}"#,
            r#"{"v":1,"ts":300,"project":"a","harness":"codex","kind":"reply_done","session":"s"}"#,
            r#"{"v":1,"ts":200,"project":"a","kind":"heartbeat","at":200,"editor":"vscode"}"#,
            r#"{"v":1,"ts":210,"project":"a","kind":"commit","sha":"aaa","files":2,"added":5,"removed":1}"#,
            r#"{"v":1,"ts":220,"project":"a","kind":"commit","sha":"bbb","files":1,"added":1,"removed":0,"replaces":"aaa"}"#,
            r#"{"v":1,"ts":230,"project":"a","kind":"commit","sha":"bbb","files":1,"added":1,"removed":0}"#,
            "not json",
            r#"{"v":1,"ts":400,"kind":"ai_heartbeat","at":400,"agent":"other"}"#,
        ];
        fs::write(dir.join("events-2026-12-10.jsonl"), lines.join("\n")).unwrap();
        let Logged {
            commits,
            prompts,
            heard,
        } = read_logs(&dir, &[date("2026-12-09"), date("2026-12-10")]);
        assert_eq!(
            (
                prompts[0].agent.as_str(),
                prompts[0].prompts,
                prompts[0].words
            ),
            ("codex", 1, 3)
        );
        // The amended commit is gone and the one that replaced it is listed once.
        assert_eq!(
            commits.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>(),
            ["bbb"]
        );
        assert_eq!(commits[0].at, 220.0);
        assert_eq!(heard.agents, BTreeMap::from([("codex".to_string(), 300.0)]));
        assert_eq!(
            heard.editors,
            BTreeMap::from([("vscode".to_string(), 200.0)])
        );
        fs::remove_dir_all(dir).unwrap();
    }

    /// By hand, on a computer with the tracker installed: `cargo test -- --ignored installed`. It reads the log the
    /// tracker's own environment names (PARALLAX_DIR when set) and prints sizes only.
    #[test]
    #[ignore]
    fn reads_the_installed_tracker() {
        let cli = crate::bridge::cli_path().expect("an install folder");
        let started = Instant::now();
        let report = build(&cli, &crate::bridge::data_dir(), Local::now().date_naive()).unwrap();
        println!(
            "rule {} labels {} days {} spans {} commits {} prompt rows {} agents {} in {:?}",
            report.rule,
            report.labels,
            report.days.len(),
            report.days.iter().map(|d| d.spans.len()).sum::<usize>(),
            report.commits.len(),
            report.prompts.len(),
            report.heard.agents.len(),
            started.elapsed()
        );
        let again = Instant::now();
        build(&cli, &crate::bridge::data_dir(), Local::now().date_naive()).unwrap();
        println!("second read {:?}", again.elapsed());
    }
}
