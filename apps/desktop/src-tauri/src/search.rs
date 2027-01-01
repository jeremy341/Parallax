//! Search over everything this computer has: the projects and tools of every day in the tracker's log, the commits made
//! here, notes and snapshots. Reads only. A day's log is read once and held until the file changes.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Instant, SystemTime};

use chrono::{Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::{bridge, notes, repo, snapshots};

/// The most results sent to a page; the count says how many there were.
const MOST: usize = 200;
/// Commit subjects are asked of git again after this long.
const SUBJECTS_FOR: u64 = 60;

/// What one day's log names.
#[derive(Debug, Default, PartialEq)]
struct DayIndex {
    /// Project, or none, with the apps and editors heard in it.
    projects: BTreeMap<Option<String>, BTreeSet<String>>,
    commits: Vec<Commit>,
    replaced: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Commit {
    sha: String,
    project: Option<String>,
    at_ms: i64,
}

#[derive(Deserialize)]
struct CommitLine {
    ts: f64,
    kind: String,
    project: Option<String>,
    sha: Option<String>,
    via: Option<String>,
    replaces: Option<String>,
}

/// The value of a text field of a log line, without reading the whole line as JSON: a year of logs is large.
fn field(line: &str, key: &str) -> Option<String> {
    let start = line.find(key)? + key.len();
    let rest = &line[start..];
    let mut escaped = false;
    let mut plain = true;
    for (i, c) in rest.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => (escaped, plain) = (true, false),
            '"' if plain => return Some(rest[..i].to_string()),
            '"' => return serde_json::from_str(&format!("\"{}\"", &rest[..i])).ok(),
            _ => {}
        }
    }
    None
}

fn index(file: &Path) -> DayIndex {
    let mut day = DayIndex::default();
    let Ok(file) = File::open(file) else {
        return day;
    };
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            // A line that is not text is passed over.
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => continue,
            Err(_) => break,
        }
        if line.contains("\"kind\":\"commit\"") {
            let Ok(c) = serde_json::from_str::<CommitLine>(&line) else {
                continue;
            };
            // Pulled and merged commits were not made here.
            if c.kind != "commit" || c.via.as_deref() == Some("arrived") {
                continue;
            }
            if let Some(sha) = c.sha {
                day.replaced.extend(c.replaces);
                day.projects.entry(c.project.clone()).or_default();
                day.commits.push(Commit {
                    sha,
                    project: c.project,
                    at_ms: (c.ts * 1000.0) as i64,
                });
            }
            continue;
        }
        let project = field(&line, "\"project\":\"");
        let tool = field(&line, "\"harness\":\"").or_else(|| field(&line, "\"editor\":\""));
        if project.is_none() && tool.is_none() {
            continue;
        }
        let tools = day.projects.entry(project).or_default();
        if let Some(tool) = tool {
            tools.insert(tool);
        }
    }
    day
}

type Stamp = (u64, Option<SystemTime>);
type Cache = HashMap<PathBuf, (Stamp, Arc<DayIndex>)>;

/// Every day with a log, oldest first, reading only the files that changed.
fn days(data_dir: &Path, cache: &mut Cache) -> Vec<(NaiveDate, Arc<DayIndex>)> {
    let mut out: Vec<(NaiveDate, Arc<DayIndex>)> = fs::read_dir(data_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let date = name.strip_prefix("events-")?.strip_suffix(".jsonl")?;
            let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
            let meta = entry.metadata().ok()?;
            let stamp = (meta.len(), meta.modified().ok());
            let path = entry.path();
            let held = cache.get(&path).filter(|(s, _)| *s == stamp);
            let day = match held {
                Some((_, day)) => day.clone(),
                None => {
                    let day = Arc::new(index(&path));
                    cache.insert(path, (stamp, day.clone()));
                    day
                }
            };
            Some((date, day))
        })
        .collect();
    out.sort_by_key(|(date, _)| *date);
    out
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    /// "project", "tool", "commit", "note" or "snapshot"
    kind: &'static str,
    date: String,
    /// Unix milliseconds, for what happened at one moment.
    at_ms: Option<i64>,
    project: Option<String>,
    /// The project, the app or editor, the commit's subject or the words written.
    text: String,
    /// A commit's short id.
    detail: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub project: Option<String>,
    /// `YYYY-MM-DD`, both ends included
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Found {
    /// Newest first, at most 200
    hits: Vec<Hit>,
    total: usize,
    /// Every project in any day's log, for the filter.
    projects: Vec<String>,
    /// The oldest day there is a log for.
    first_day: Option<String>,
}

/// What is written down beside the log.
#[derive(Default)]
struct Beside {
    notes: Vec<notes::Note>,
    snapshots: Vec<snapshots::Snapshot>,
    /// Commit subjects by full id.
    subjects: HashMap<String, String>,
}

fn date_of(at_ms: i64) -> String {
    Local
        .timestamp_millis_opt(at_ms)
        .single()
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn find(days: &[(NaiveDate, Arc<DayIndex>)], beside: &Beside, query: &Query) -> Found {
    let words: Vec<String> = query
        .text
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let wanted_project = query.project.as_deref().filter(|p| !p.is_empty());
    let from = query.from.as_deref().filter(|d| !d.is_empty());
    let to = query.to.as_deref().filter(|d| !d.is_empty());
    let asked = !words.is_empty() || wanted_project.is_some() || from.is_some() || to.is_some();
    let within = |date: &str| from.is_none_or(|f| date >= f) && to.is_none_or(|t| date <= t);
    let of_project = |project: Option<&str>| wanted_project.is_none_or(|w| project == Some(w));
    let says = |parts: &[&str]| {
        let mut all = parts.join(" ").to_lowercase();
        // Also with the dashes of ids read as spaces, so "claude code" finds "claude-code".
        all = format!("{all}\n{}", all.replace('-', " "));
        words.iter().all(|word| all.contains(word.as_str()))
    };

    let mut hits = Vec::new();
    let mut projects = BTreeSet::new();
    let replaced: BTreeSet<&str> = days
        .iter()
        .flat_map(|(_, day)| day.replaced.iter().map(String::as_str))
        .collect();
    let mut seen_commits = BTreeSet::new();
    for (date, day) in days {
        let date = date.to_string();
        projects.extend(day.projects.keys().flatten().cloned());
        if !asked || !within(&date) {
            continue;
        }
        for (project, tools) in &day.projects {
            if !of_project(project.as_deref()) {
                continue;
            }
            let name = project.as_deref().unwrap_or_default();
            if project.is_some() && says(&[name]) {
                hits.push(Hit {
                    kind: "project",
                    date: date.clone(),
                    at_ms: None,
                    project: project.clone(),
                    text: name.to_string(),
                    detail: None,
                });
            }
            // Tools are only listed for words: with a filter alone they would bury the rest.
            if !words.is_empty() {
                for tool in tools.iter().filter(|tool| says(&[tool])) {
                    hits.push(Hit {
                        kind: "tool",
                        date: date.clone(),
                        at_ms: None,
                        project: project.clone(),
                        text: tool.clone(),
                        detail: None,
                    });
                }
            }
        }
        for commit in &day.commits {
            if replaced.contains(commit.sha.as_str())
                || !of_project(commit.project.as_deref())
                || !seen_commits.insert(commit.sha.as_str())
            {
                continue;
            }
            let short: String = commit.sha.chars().take(7).collect();
            let subject = beside.subjects.get(&commit.sha).map(String::as_str);
            let name = commit.project.as_deref().unwrap_or_default();
            // A commit is also found by the start of its id.
            let by_id = matches!(words.as_slice(), [w] if w.len() >= 4 && commit.sha.starts_with(w.as_str()));
            if by_id || says(&[subject.unwrap_or_default(), name]) {
                hits.push(Hit {
                    kind: "commit",
                    date: date.clone(),
                    at_ms: Some(commit.at_ms),
                    project: commit.project.clone(),
                    text: subject.unwrap_or("Commit").to_string(),
                    detail: Some(short),
                });
            }
        }
    }
    if asked {
        let written = beside
            .notes
            .iter()
            .map(|n| ("note", n.at_ms, &n.project, &n.text, None))
            .chain(beside.snapshots.iter().map(|s| {
                let extra = s.about.subject.as_ref().or(s.about.branch.as_ref());
                ("snapshot", s.at_ms, &s.project, &s.note, extra)
            }));
        for (kind, at_ms, project, text, extra) in written {
            let date = date_of(at_ms);
            let name = project.as_deref().unwrap_or_default();
            let extra = extra.map(String::as_str).unwrap_or_default();
            if within(&date) && of_project(project.as_deref()) && says(&[text, name, extra]) {
                hits.push(Hit {
                    kind,
                    date,
                    at_ms: Some(at_ms),
                    project: project.clone(),
                    text: text.clone(),
                    detail: None,
                });
            }
        }
    }
    hits.sort_by(|a, b| {
        (&b.date, b.at_ms, &a.kind, &a.text).cmp(&(&a.date, a.at_ms, &b.kind, &b.text))
    });
    let total = hits.len();
    hits.truncate(MOST);
    Found {
        hits,
        total,
        projects: projects.into_iter().collect(),
        first_day: days.first().map(|(date, _)| date.to_string()),
    }
}

/// The subjects of the commits in the projects whose folder is known. Asked of git, and held for a minute.
fn subjects(data_dir: &Path) -> HashMap<String, String> {
    static HELD: Mutex<Option<(Instant, Arc<HashMap<String, String>>)>> = Mutex::new(None);
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, subjects)) = held.as_ref() {
        if at.elapsed().as_secs() < SUBJECTS_FOR {
            return subjects.as_ref().clone();
        }
    }
    let mut all = HashMap::new();
    for root in repo::roots(data_dir).values() {
        let log = repo::git(
            root,
            &["log", "--all", "--max-count=20000", "--format=%H%x00%s"],
        );
        for line in log.as_deref().unwrap_or_default().lines() {
            if let Some((sha, subject)) = line.split_once('\0') {
                all.insert(sha.to_string(), subject.to_string());
            }
        }
    }
    *held = Some((Instant::now(), Arc::new(all.clone())));
    all
}

#[tauri::command(async)]
pub fn search(app: AppHandle, query: Query) -> Result<Found, String> {
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    let data_dir = bridge::data_dir();
    let days = {
        let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        days(&data_dir, cache.get_or_insert_with(Cache::new))
    };
    let beside = Beside {
        notes: notes::read(&data_dir),
        snapshots: snapshots::list(&snapshots::folder(&app)?),
        subjects: subjects(&data_dir),
    };
    Ok(find(&days, &beside, &query))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("parallax-search-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn query(text: &str) -> Query {
        Query {
            text: text.to_string(),
            ..Query::default()
        }
    }

    const LOG: &str = concat!(
        "{\"v\":1,\"ts\":1.0,\"project\":\"me/game\",\"kind\":\"file_save\",\"editor\":\"vscode\"}\n",
        "{\"v\":1,\"ts\":2.0,\"project\":\"me/site\",\"harness\":\"claude-code\",\"kind\":\"prompt\"}\n",
        "{\"v\":1,\"ts\":1798720000.0,\"project\":\"me/game\",\"kind\":\"commit\",\"sha\":\"abcdef0123\"}\n",
        "{\"v\":1,\"ts\":4.0,\"project\":\"me/game\",\"kind\":\"commit\",\"sha\":\"ffff\",\"via\":\"arrived\"}\n",
        "half a line",
    );

    #[test]
    fn a_field_is_read_with_its_escapes() {
        let line = r#"{"project":"a \"b\" c","x":1}"#;
        assert_eq!(field(line, "\"project\":\"").as_deref(), Some("a \"b\" c"));
        assert_eq!(field(line, "\"editor\":\""), None);
    }

    #[test]
    fn days_commits_notes_and_filters() {
        let dir = folder("find");
        fs::write(dir.join("events-2026-12-30.jsonl"), LOG).unwrap();
        fs::write(dir.join("events-junk.jsonl"), LOG).unwrap();
        let mut cache = Cache::new();
        let days = days(&dir, &mut cache);
        assert_eq!(days.len(), 1);
        let beside = Beside {
            notes: vec![notes::Note {
                id: 1,
                at_ms: 1_798_720_000_000,
                project: Some("me/site".into()),
                text: "Ship the jam build".into(),
            }],
            subjects: HashMap::from([("abcdef0123".into(), "Open doors with a key".into())]),
            ..Beside::default()
        };
        let kinds = |found: &Found| found.hits.iter().map(|h| h.kind).collect::<Vec<_>>();

        // Nothing is listed before something is asked, but the projects are there to pick from.
        let found = find(&days, &beside, &query(""));
        assert_eq!((found.total, found.projects.len()), (0, 2));

        let found = find(&days, &beside, &query("doors KEY"));
        assert_eq!(kinds(&found), ["commit"]);
        assert_eq!(found.hits[0].detail.as_deref(), Some("abcdef0"));
        assert_eq!(
            kinds(&find(&days, &beside, &query("claude code"))),
            ["tool"]
        );
        assert_eq!(kinds(&find(&days, &beside, &query("jam"))), ["note"]);
        assert_eq!(kinds(&find(&days, &beside, &query("abcd"))), ["commit"]);

        let site = Query {
            project: Some("me/site".into()),
            ..Query::default()
        };
        assert_eq!(find(&days, &beside, &site).total, 2);
        let later = Query {
            text: "game".into(),
            from: Some("2027-01-01".into()),
            ..Query::default()
        };
        assert_eq!(find(&days, &beside, &later).total, 0);
        let _ = fs::remove_dir_all(dir);
    }

    /// A year of days, each about as large as a busy one. Prints the times with `--nocapture`.
    #[test]
    fn a_year_of_logs_is_read_once_and_then_searched_quickly() {
        let dir = folder("year");
        let mut day = String::new();
        for i in 0..1500 {
            day.push_str(&format!(
                "{{\"v\":1,\"ts\":{i}.5,\"project\":\"me/project-{}\",\"kind\":\"present\",\"input\":\"0123456789abcde\",\"prev\":\"{:064x}\",\"hash\":\"{:064x}\"}}\n",
                i % 7,
                i,
                i + 1
            ));
        }
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        for i in 0..365 {
            let date = start + chrono::Days::new(i);
            let commit = format!("{{\"v\":1,\"ts\":{i}.0,\"project\":\"me/project-1\",\"kind\":\"commit\",\"sha\":\"{i:040x}\"}}\n");
            fs::write(
                dir.join(format!("events-{date}.jsonl")),
                format!("{day}{commit}"),
            )
            .unwrap();
        }
        let mut cache = Cache::new();
        let began = Instant::now();
        let read = days(&dir, &mut cache);
        let first = began.elapsed();
        let began = Instant::now();
        let again = days(&dir, &mut cache);
        let found = find(&again, &Beside::default(), &query("project-3"));
        let second = began.elapsed();
        println!("a year: first read {first:?}, then a search {second:?}");
        assert_eq!(read.len(), 365);
        assert_eq!((found.total, found.hits.len()), (365, MOST));
        // Wide bounds: this is an unoptimised build, on a machine that may be busy.
        assert!(first.as_secs() < 60, "{first:?}");
        assert!(second.as_secs() < 3, "{second:?}");
        let _ = fs::remove_dir_all(dir);
    }
}
