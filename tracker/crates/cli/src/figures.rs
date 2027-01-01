//! `parallax today`, `week`, `projects` and `statusline`: this computer's own figures, without the tracker or a server.

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use chrono::{Days, Local, NaiveDate};
use parallax_core::credit::Rule;
use parallax_core::paths;
use parallax_core::summary::{self, Day, StatusLine};
use serde_json::{json, Value};

use crate::daemon::focus_time;

const SOURCE: &str = "From this computer's log. Your account counts all computers together, so its total can differ.";
const MAX_DAYS: u64 = 366;
const STATUSLINE_USAGE: &str = "usage: parallax statusline [--format \"{today} {project} {project_time} {state}\"]";

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn load(from: NaiveDate, to: NaiveDate) -> Result<Vec<Day>> {
    summary::days(&paths::data_dir(), from, to).context("reading the event logs")
}

/// `args` is nothing or `--json`.
fn wants_json(args: &[String], usage: &str) -> Result<bool> {
    match args {
        [] => Ok(false),
        [flag] if flag == "--json" => Ok(true),
        _ => bail!("usage: {usage}"),
    }
}

/// A project's time, and time with no project, most first.
fn by_project(days: &[Day]) -> Vec<(Option<String>, f64)> {
    let mut sum: BTreeMap<Option<String>, f64> = BTreeMap::new();
    for (project, secs) in days.iter().flat_map(|d| &d.projects) {
        *sum.entry(project.clone()).or_default() += secs;
    }
    let mut out: Vec<_> = sum.into_iter().collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

fn total(days: &[Day]) -> f64 {
    days.iter().map(|d| d.secs).sum()
}

fn report_json(from: NaiveDate, to: NaiveDate, days: &[Day]) -> Value {
    json!({
        "from": from.to_string(),
        "to": to.to_string(),
        "source": "local log on this computer",
        "rule": Rule::CURRENT.name(),
        "secs": total(days),
        "projects": by_project(days).iter().map(|(project, secs)| json!({ "project": project, "secs": secs })).collect::<Vec<_>>(),
        "days": days.iter().map(|d| json!({ "date": d.date.to_string(), "secs": d.secs })).collect::<Vec<_>>(),
    })
}

/// A folder name can hold control characters, which a terminal would act on.
fn printable(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect()
}

fn print_projects(days: &[Day]) {
    for (project, secs) in by_project(days) {
        println!("  {:>8}  {}", focus_time(secs), project.map_or_else(|| "Other".into(), |p| printable(&p)));
    }
}

pub fn today_command(args: &[String]) -> Result<()> {
    let json = wants_json(args, "parallax today [--json]")?;
    let date = today();
    let days = load(date, date)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report_json(date, date, &days))?);
        return Ok(());
    }
    println!("Today  {}", focus_time(total(&days)));
    print_projects(&days);
    println!("{SOURCE}");
    Ok(())
}

pub fn week_command(args: &[String]) -> Result<()> {
    let json = wants_json(args, "parallax week [--json]")?;
    let (from, to) = (summary::monday_of(today()), today());
    let days = load(from, to)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report_json(from, to, &days))?);
        return Ok(());
    }
    println!("This week  {}", focus_time(total(&days)));
    for d in &days {
        println!("  {}  {:>8}", d.date.format("%a %d %b"), focus_time(d.secs));
    }
    if total(&days) > 0.0 {
        println!("By project");
        print_projects(&days);
    }
    println!("{SOURCE}");
    Ok(())
}

fn projects_args(args: &[String]) -> Result<(u64, bool)> {
    let usage = || anyhow::anyhow!("usage: parallax projects [--days N] [--json], N from 1 to {MAX_DAYS}");
    let (mut days, mut json) = (7, false);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--days" => days = it.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?,
            other => days = other.strip_prefix("--days=").and_then(|n| n.parse().ok()).ok_or_else(usage)?,
        }
    }
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(usage());
    }
    Ok((days, json))
}

pub fn projects_command(args: &[String]) -> Result<()> {
    let (count, json) = projects_args(args)?;
    let to = today();
    let from = to - Days::new(count - 1);
    let days = load(from, to)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report_json(from, to, &days))?);
        return Ok(());
    }
    let what = if count == 1 { "Today".to_string() } else { format!("Last {count} days") };
    println!("{what}  {}", focus_time(total(&days)));
    print_projects(&days);
    println!("{SOURCE}");
    Ok(())
}

/// The line, or empty when the file is not from a running tracker or tracking is off.
fn line(status: &StatusLine, format: &str, now: f64, date: NaiveDate) -> String {
    if now - status.written_at > summary::STATUSLINE_FRESH_SECS || status.tracking_off || status.date != date.to_string() {
        return String::new();
    }
    let project = status.project.as_deref().map(|p| printable(p.rsplit('/').next().unwrap_or(p)));
    let project_time = project.as_ref().map(|_| focus_time(status.project_secs)).unwrap_or_default();
    let state = if status.paused_until.is_some_and(|until| until > now) { "paused" } else { "" };
    let text = format
        .replace("{today}", &focus_time(status.today_secs))
        .replace("{project_time}", &project_time)
        .replace("{state}", state)
        // Last, so a project's name is never read as another placeholder.
        .replace("{project}", project.as_deref().unwrap_or(""));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads one file the tracker keeps. It starts nothing, asks nothing and never fails a status bar: with nothing to say,
/// it prints nothing.
pub fn statusline_command(args: &[String]) -> Result<()> {
    let format = match args {
        [] => "{today} {project}",
        [flag, format] if flag == "--format" => format,
        [one] => one.strip_prefix("--format=").context(STATUSLINE_USAGE)?,
        _ => bail!(STATUSLINE_USAGE),
    };
    let Ok(bytes) = std::fs::read(paths::data_dir().join(summary::STATUSLINE_FILE)) else { return Ok(()) };
    let Ok(status) = serde_json::from_slice::<StatusLine>(&bytes) else { return Ok(()) };
    let now = chrono::Utc::now().timestamp_millis() as f64 / 1000.0;
    let text = line(&status, format, now, today());
    if !text.is_empty() {
        println!("{text}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> StatusLine {
        StatusLine {
            written_at: 1000.0,
            date: "2027-01-01".into(),
            today_secs: 2.0 * 3600.0 + 14.0 * 60.0,
            project: Some("ada/game".into()),
            project_secs: 3600.0,
            paused_until: None,
            tracking_off: false,
        }
    }

    #[test]
    fn the_line_fills_in_and_says_nothing_for_a_stopped_or_off_tracker() {
        let date = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let say = |s: &StatusLine, format: &str| line(s, format, 1010.0, date);
        assert_eq!(say(&status(), "{today} {project}"), "2h 14m game");
        assert_eq!(say(&status(), "{project}: {project_time} of {today} {state}"), "game: 1h 00m of 2h 14m");
        assert_eq!(say(&StatusLine { project: None, ..status() }, "{today} {project}"), "2h 14m");
        assert_eq!(say(&StatusLine { paused_until: Some(2000.0), ..status() }, "{today} {state}"), "2h 14m paused");
        assert_eq!(say(&StatusLine { tracking_off: true, ..status() }, "{today}"), "");
        assert_eq!(say(&StatusLine { project: Some("{today}\u{1b}[31m".into()), ..status() }, "{project}"), "{today}[31m");
        assert_eq!(line(&status(), "{today}", 1000.0 + summary::STATUSLINE_FRESH_SECS + 1.0, date), "");
        assert_eq!(line(&status(), "{today}", 1010.0, date.succ_opt().unwrap()), "");
    }

    #[test]
    fn projects_takes_a_number_of_days() {
        let args = |a: &[&str]| projects_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(args(&[]).unwrap(), (7, false));
        assert_eq!(args(&["--days", "30", "--json"]).unwrap(), (30, true));
        assert_eq!(args(&["--days=1"]).unwrap(), (1, false));
        for bad in [&["--days"][..], &["--days", "0"], &["--days", "x"], &["--days", "999"], &["--week"]] {
            assert!(args(bad).is_err(), "{bad:?}");
        }
    }
}
