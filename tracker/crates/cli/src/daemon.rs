
use std::time::Duration;

use anyhow::{bail, Context, Result};
use chrono::{Local, TimeZone};
use parallax_core::credit::{total_credit_secs, Rule};
use parallax_core::day;
use parallax_core::paths::{self, API_PORT};
use reqwest::blocking::{Client, Response};
use serde::Deserialize;
use serde_json::{json, Value};

const NOT_RUNNING: &str = "parallaxd is not running";

fn client() -> Result<Client> {
    // Localhost only, over plain HTTP: never go through a proxy from the environment, and don't load certificates.
    Client::builder().no_proxy().tls_built_in_root_certs(false).timeout(Duration::from_secs(3)).build().context("building the http client")
}

fn url(path: &str) -> String {
    format!("http://127.0.0.1:{API_PORT}{path}")
}

fn local_api_secret() -> Result<String> {
    let path = parallax_core::paths::data_dir().join("local-api.secret");
    let secret = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?
        .trim()
        .to_string();
    anyhow::ensure!(!secret.is_empty(), "local API secret is empty: {}", path.display());
    Ok(secret)
}

fn post(path: &str, body: &Value) -> Result<Response> {
    let secret = local_api_secret()?;
    client()?
        .post(url(path))
        .header("X-Parallax-Client", "cli")
        .header("X-Parallax-Secret", secret)
        .json(body)
        .send()
        .map_err(|_| anyhow::anyhow!("{NOT_RUNNING}, start it and try again"))
}

fn checked(res: Response) -> Result<Value> {
    let ok = res.status().is_success();
    let body: Value = res.json().unwrap_or(Value::Null);
    if ok {
        return Ok(body);
    }
    bail!("parallaxd refused: {}", body["error"].as_str().unwrap_or("unknown error"))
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

fn live() -> Option<Live> {
    let secret = local_api_secret().ok()?;
    client()
        .ok()?
        .get(url("/v1/status"))
        .header("X-Parallax-Secret", secret)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()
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
    update_notice(live()?)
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

pub fn print_status() -> Result<()> {
    match live() {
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
            if s.local_only {
                println!("mode     local");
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
    checked(post("/v1/resume", &json!({}))?)?;
    println!("Resumed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
