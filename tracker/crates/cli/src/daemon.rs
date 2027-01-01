
use anyhow::{bail, Result};
use chrono::{Local, TimeZone};
use parallax_core::credit::{total_credit_secs, Rule};
use parallax_core::day;
use parallax_core::health;
use parallax_core::paths;
use parallax_core::window_rules::{self, Match, Rule as WindowRule};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::local_api::{self, Failed, Reply};

fn post(path: &str, body: &Value) -> Result<Reply> {
    local_api::call(Method::POST, path, Some(body))
}

fn checked(reply: Reply) -> Result<Value> {
    if reply.ok {
        return Ok(reply.body);
    }
    bail!("parallaxd refused: {}", reply.body["error"].as_str().unwrap_or("unknown error"))
}

#[derive(Deserialize)]
struct Live {
    version: String,
    #[serde(default)]
    local_only: bool,
    #[serde(default)]
    focus: String,
    #[serde(default)]
    idle: String,
    #[serde(default)]
    today_secs: f64,
    paused_until: Option<f64>,
    #[serde(default)]
    tracking_off: bool,
    #[serde(default)]
    tracking_error: bool,
    #[serde(default)]
    window_kinds: bool,
    #[serde(default)]
    programs: bool,
    #[serde(default)]
    save_error: Option<String>,
    #[serde(default)]
    exclusions_error: Option<String>,
    extension_seen_secs_ago: Option<u64>,
    upload_error: Option<String>,
    update: Option<String>,
    #[serde(default)]
    update_required: bool,
    #[serde(default)]
    update_min_version: Option<String>,
    #[serde(default)]
    update_latest_version: Option<String>,
}

/// The tracker's status, or nothing when none answered; an error when what answered can't be talked to.
fn live() -> Result<Option<Live>, Failed> {
    match local_api::call(Method::GET, "/v1/status", None) {
        Ok(reply) if reply.ok => Ok(serde_json::from_value(reply.body).ok()),
        Ok(_) => Ok(None),
        Err(e) => match e.downcast::<Failed>() {
            Ok(Failed::NotRunning) | Err(_) => Ok(None),
            Ok(other) => Err(other),
        },
    }
}

fn update_notice(s: Live) -> Option<String> {
    if !s.update_required {
        return None;
    }
    let versions = match (s.update_min_version, s.update_latest_version) {
        (Some(minimum), Some(latest)) => format!(" (server minimum {minimum}, latest {latest})"),
        (Some(minimum), None) => format!(" (server minimum {minimum})"),
        _ => String::new(),
    };
    Some(format!("Update required{versions}. When automatic updates are enabled, parallaxd downloads and verifies a signed release, restarts, then resumes queued uploads; run parallax update if it is not updating."))
}

pub(crate) fn update_required_notice() -> Option<String> {
    update_notice(live().ok()??)
}

pub fn focus_time(secs: f64) -> String {
    let minutes = (secs.max(0.0) / 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}

fn clock(ts: f64) -> String {
    let Some(at) = Local.timestamp_opt(ts as i64, 0).single() else { return "later".into() };
    let format = if at.date_naive() == Local::now().date_naive() { "%H:%M" } else { "%a %H:%M" };
    at.format(format).to_string()
}

fn offline_today_secs() -> f64 {
    let today = Local::now().date_naive();
    let Ok(events) = day::load(&paths::data_dir(), today) else { return 0.0 };
    total_credit_secs(&day::clip(Rule::CURRENT.apply(&events), today))
}

/// What can keep time from being counted: from the tracker when it answers, else from the files on this computer.
/// `skew` is this computer's clock minus the server's, for when the tracker can't say.
pub(crate) fn health(skew: Option<f64>) -> health::Facts {
    let reply = local_api::call(Method::GET, "/v1/health", None).ok().filter(|r| r.ok);
    // A tracker from before this has no such call.
    if let Some(facts) = reply.and_then(|r| serde_json::from_value::<health::Facts>(r.body["facts"].clone()).ok()) {
        return health::Facts { clock_skew_secs: facts.clock_skew_secs.or(skew), ..facts };
    }
    let mut facts = health::from_log(&paths::data_dir(), chrono::Utc::now().timestamp() as f64);
    facts.clock_skew_secs = skew;
    facts
}

fn print_problems() {
    for problem in health::problems(&health(None)) {
        println!("check    {}", problem.what);
        println!("         {}", problem.fix);
    }
}

pub fn print_status() -> Result<()> {
    let live = live();
    if let Err(why) = &live {
        println!("parallaxd  {why}");
        println!("today    {} of focus time (from the local log)", focus_time(offline_today_secs()));
        print_problems();
        return crate::account::status();
    }
    match live.ok().flatten() {
        Some(s) => {
            println!("parallaxd  running {}", s.version);
            println!("today    {} of focus time", focus_time(s.today_secs));
            if let Some(why) = &s.save_error {
                println!("saving   Can't save, {why}");
                println!("         activity is held in memory and written once saving works again");
            }
            if let Some(why) = &s.exclusions_error {
                println!("excluded {why}: nothing is recorded until it can");
            }
            if s.tracking_off {
                println!("tracking off on this computer");
            } else if let Some(until) = s.paused_until {
                println!("paused   until {}", clock(until));
            }
            if s.tracking_error {
                println!("tracking could not read or save the local setting");
            }
            if !s.tracking_off {
                println!("watching focus {}, presence {}", s.focus, s.idle);
            }
            if s.programs {
                println!("programs which programs are in front is kept on this computer only (parallax programs off stops it)");
            }
            if s.window_kinds {
                println!("windows  what a known window is for is noted (parallax window-kinds off stops it)");
            }
            if s.local_only {
                println!("mode     local");
                print_problems();
                return Ok(());
            }
            match s.extension_seen_secs_ago {
                Some(secs) => println!("browser  extension seen {secs}s ago"),
                None => println!("browser  extension not connected"),
            }
            if let Some(e) = s.upload_error {
                println!("upload   {e}");
            }
            if s.update_required {
                let minimum = s.update_min_version.as_deref().unwrap_or("unknown");
                let latest = s.update_latest_version.as_deref().unwrap_or("unknown");
                println!("update   required by server (minimum {minimum}, latest {latest})");
                println!("         when automatic updates are enabled, parallaxd installs a signed release and resumes queued uploads after restart");
                println!("         run parallax update if the daemon is not updating");
            }
            if let Some(u) = s.update {
                println!("update   {u}");
            }
        }
        None => {
            println!("parallaxd  not running");
            match parallax_core::tracking::TrackingState::load(&paths::data_dir()) {
                Ok(s) if s.off_since().is_some() => println!("tracking off on this computer"),
                Err(_) => println!("tracking could not read the local setting"),
                _ => {}
            }
            println!("today    {} of focus time (from the local log)", focus_time(offline_today_secs()));
        }
    }
    print_problems();
    crate::account::status()
}

fn parse_duration(arg: &str) -> Result<Value> {
    let bad = || anyhow::anyhow!("pause takes 30m, 1h, 2h or tomorrow, not {arg:?}");
    if arg == "tomorrow" {
        return Ok(json!({ "until": "tomorrow" }));
    }
    let unit = arg.chars().last().ok_or_else(bad)?;
    let n: u32 = arg[..arg.len() - unit.len_utf8()].parse().map_err(|_| bad())?;
    let minutes = match unit {
        'm' => n,
        'h' => n.checked_mul(60).ok_or_else(bad)?,
        _ => return Err(bad()),
    };
    Ok(json!({ "minutes": minutes }))
}

pub fn tracking(args: &[String]) -> Result<()> {
    let enabled = match args {
        [state] if state == "on" => true,
        [state] if state == "off" => false,
        _ => bail!("usage: parallax tracking on|off"),
    };
    let reply = checked(post("/v1/tracking", &json!({ "enabled": enabled }))?)?;
    anyhow::ensure!(reply["enabled"].as_bool() == Some(enabled), "the daemon did not confirm the change");
    if enabled {
        println!("Parallax tracking is on for this computer");
    } else {
        println!("Parallax tracking is off for this computer until you turn it back on");
    }
    Ok(())
}

const RULE_USAGE: &str = "usage: parallax window-kinds rule add program|site NAME LABEL\n       parallax window-kinds rule list\n       parallax window-kinds rule remove NUMBER";

/// The person's own labels for a program or a site, kept in a file on this computer. The tracker reads it as it changes.
fn window_rule(dir: &std::path::Path, args: &[String]) -> Result<Vec<String>> {
    let line = |r: &WindowRule| {
        let kind = match r.kind {
            Match::Program => "program",
            Match::Site => "site",
        };
        let label = serde_json::to_value(r.label).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        format!("{kind:<8}{}  {label}", r.name)
    };
    Ok(match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["add", kind, name, label] => {
            let kind = match *kind {
                "program" => Match::Program,
                "site" => Match::Site,
                _ => bail!(RULE_USAGE),
            };
            let rule = window_rules::add(dir, kind, name, label)?;
            let mut said = vec![format!("Added: {}", line(&rule))];
            if kind == Match::Site {
                said.push("Site rules are applied by the Parallax browser extension; the site's name stays in the browser.".into());
            }
            said
        }
        ["list"] => {
            let rules = window_rules::load(dir)?;
            match rules.is_empty() {
                true => vec!["No rules of your own.".into()],
                false => rules.iter().enumerate().map(|(i, r)| format!("{:>3}  {}", i + 1, line(r))).collect(),
            }
        }
        ["remove", number] => {
            let rule = window_rules::remove(dir, number.parse().map_err(|_| anyhow::anyhow!(RULE_USAGE))?)?;
            vec![format!("Removed: {}", line(&rule))]
        }
        _ => bail!(RULE_USAGE),
    })
}

pub fn window_kinds(args: &[String]) -> Result<()> {
    if args.first().is_some_and(|a| a == "rule") {
        let dir = paths::data_dir();
        for said in window_rule(&dir, &args[1..])? {
            println!("{said}");
        }
        let on = std::fs::read(dir.join("window-kinds.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .is_some_and(|v| v["on"] == true);
        if !on {
            println!("Window kinds is off, so no rule does anything until you run parallax window-kinds on.");
        }
        return Ok(());
    }
    let enabled = match args {
        [state] if state == "on" => true,
        [state] if state == "off" => false,
        _ => bail!("usage: parallax window-kinds on|off\n{RULE_USAGE}"),
    };
    let reply = post("/v1/window-kinds", &json!({ "enabled": enabled }))?;
    // A tracker from before this setting has no such call, and doesn't sign its refusal.
    anyhow::ensure!(reply.ok, "parallaxd did not take it; if it is older than this command, run parallax update");
    anyhow::ensure!(reply.body["enabled"].as_bool() == Some(enabled), "the daemon did not confirm the change");
    if enabled {
        println!("Parallax now notes what a known window is for (video, chat, code review and so on).");
        println!("Only that word is logged and uploaded, never the title, address or program name. It changes no time.");
    } else {
        println!("Parallax no longer notes what windows are for. What it noted before stays.");
    }
    Ok(())
}

pub fn programs(args: &[String]) -> Result<()> {
    let (path, body) = match args {
        [state] if state == "on" => ("/v1/programs/setting", json!({ "enabled": true })),
        [state] if state == "off" => ("/v1/programs/setting", json!({ "enabled": false })),
        [what] if what == "delete" => ("/v1/programs/delete", json!({})),
        _ => bail!("usage: parallax programs on|off|delete"),
    };
    let reply = post(path, &body)?;
    // A tracker from before this setting has no such call, and doesn't sign its refusal.
    anyhow::ensure!(reply.ok, "parallaxd did not take it; if it is older than this command, run parallax update");
    match args[0].as_str() {
        "on" => println!("Parallax now keeps which programs are in front, on this computer only: names and time, never window titles. It is kept 90 days and never uploaded."),
        "off" => println!("Parallax no longer keeps which programs are in front. What it kept stays until you run parallax programs delete."),
        _ => println!("Deleted the programs kept on this computer."),
    }
    Ok(())
}

pub fn pause(args: &[String]) -> Result<()> {
    let arg = match args {
        [] => "30m",
        [one] => one.as_str(),
        _ => bail!("usage: parallax pause [30m|1h|2h|tomorrow]"),
    };
    let body = parse_duration(arg)?;
    let reply = checked(post("/v1/pause", &body)?)?;
    match reply["paused_until"].as_f64() {
        Some(until) => println!("Paused until {}", clock(until)),
        None => println!("Paused"),
    }
    Ok(())
}

pub fn resume() -> Result<()> {
    let reply = checked(post("/v1/resume", &json!({}))?)?;
    println!("{}", resumed(&reply));
    Ok(())
}

/// An older parallaxd says nothing about a pause of its own.
fn resumed(reply: &serde_json::Value) -> &'static str {
    match reply["local_pause"].as_bool() {
        Some(false) => "Resumed. This also ends a timed pause from another of your computers.",
        _ => "Resumed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_rules_are_added_listed_and_removed() {
        let dir = std::env::temp_dir().join(format!("parallax-cli-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let run = |a: &[&str]| window_rule(&dir, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(run(&["list"]).unwrap(), ["No rules of your own."]);
        assert_eq!(run(&["add", "program", "OBS64.exe", "video"]).unwrap(), ["Added: program obs64  video"]);
        assert!(run(&["add", "site", "example.com", "planning"]).unwrap()[1].contains("browser extension"));
        assert_eq!(run(&["list"]).unwrap(), ["  1  program obs64  video", "  2  site    example.com  planning"]);
        assert_eq!(run(&["remove", "1"]).unwrap(), ["Removed: program obs64  video"]);
        for bad in [&["add", "window", "x", "video"][..], &["add", "program", "x", "work"], &["remove", "x"], &["remove", "9"], &[]] {
            assert!(run(bad).is_err(), "{bad:?}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_resume_with_no_pause_here_says_what_it_still_does() {
        assert!(resumed(&json!({ "local_pause": false })).contains("another of your computers"));
        assert_eq!(resumed(&json!({ "local_pause": true })), "Resumed");
        assert_eq!(resumed(&json!({})), "Resumed");
    }

    #[test]
    fn durations_become_minutes_or_tomorrow() {
        assert_eq!(parse_duration("30m").unwrap(), json!({ "minutes": 30 }));
        assert_eq!(parse_duration("1h").unwrap(), json!({ "minutes": 60 }));
        assert_eq!(parse_duration("2h").unwrap(), json!({ "minutes": 120 }));
        assert_eq!(parse_duration("tomorrow").unwrap(), json!({ "until": "tomorrow" }));
        for bad in ["", "m", "h", "30", "1.5h", "-5m", "5d", "soon", "99999999999h"] {
            assert!(parse_duration(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn focus_time_reads_like_the_tray() {
        assert_eq!(focus_time(0.0), "0m");
        assert_eq!(focus_time(29.0), "0m");
        assert_eq!(focus_time(45.0 * 60.0), "45m");
        assert_eq!(focus_time(3600.0), "1h 00m");
        assert_eq!(focus_time(5000.0), "1h 23m");
        assert_eq!(focus_time(-3.0), "0m");
    }

    #[test]
    fn status_json_from_the_daemon_parses() {
        let text = r#"{"version":"0.1.0","focus":"hyprland","idle":"none","today_secs":61.5,"paused_until":null,
            "username":null,"server":null,"last_upload":null,"upload_error":null,"update":null,"extension_seen_secs_ago":4,
            "update_required":true,"update_min_version":"0.1.1","update_latest_version":"0.1.2"}"#;
        let s: Live = serde_json::from_str(text).unwrap();
        assert_eq!((s.version.as_str(), s.extension_seen_secs_ago), ("0.1.0", Some(4)));
        assert!(s.update_required);
        assert_eq!(s.save_error, None, "an older parallaxd sends none");
        assert_eq!(s.update_min_version.as_deref(), Some("0.1.1"));
        assert_eq!(s.update_latest_version.as_deref(), Some("0.1.2"));
        let notice = update_notice(s).unwrap();
        assert!(notice.contains("server minimum 0.1.1, latest 0.1.2"));
        assert!(notice.contains("queued uploads"));
    }
}
