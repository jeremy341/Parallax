//! `parallax usage`: the AI plan meter, from this computer's logs.

use std::io::IsTerminal;

use anyhow::{bail, Result};
use parallax_core::day;
use parallax_core::health::when;
use parallax_core::sources::codex;
use parallax_core::tokens::usage::{self, Limit, Limits, Tokens, Tool};

fn short(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

fn counts(t: Tokens) -> String {
    format!(
        "in {:>7}  out {:>7}  cache read {:>7}  cache write {:>7}",
        short(t.input),
        short(t.output),
        short(t.cache_read),
        short(t.cache_write)
    )
}

fn length(minutes: Option<i64>) -> String {
    match minutes {
        Some(m) if m % 1440 == 0 && m > 0 => format!("{}-day window", m / 1440),
        Some(m) if m % 60 == 0 && m > 0 => format!("{}-hour window", m / 60),
        Some(m) => format!("{m}-minute window"),
        None => "window".into(),
    }
}

fn limit(l: &Limit, now: f64) -> String {
    let reset = match l.resets_at {
        Some(at) if at <= now => ", which has reset since".to_string(),
        Some(at) => format!(", resets {}", when(at)),
        None => String::new(),
    };
    format!("{}: {:.0}% used{reset}", length(l.window_minutes), l.used_percent)
}

fn lines(tools: &[Tool], limits: Option<&Limits>, now: f64) -> Vec<String> {
    let mut out = Vec::new();
    for t in tools {
        out.push(t.tool.chars().filter(|c| !c.is_control()).collect());
        out.push(format!("  today         {}", counts(t.today)));
        match &t.window {
            Some(w) => {
                out.push(format!("  window        {} to {} (estimate)", when(w.start), when(w.end)));
                out.push(format!("  in window     {}", counts(w.tokens)));
                if let Some(pace) = w.at_this_pace {
                    out.push(format!("  at this pace  {} by its end (estimate)", counts(pace)));
                }
            }
            None => out.push("  window        none running (estimate)".into()),
        }
    }
    if tools.is_empty() {
        out.push("No AI replies in this computer's logs today or in the running window.".into());
    }
    match limits {
        Some(limits) => {
            out.push(format!("Codex's own limit figures, logged {}", when(limits.logged_at)));
            out.extend(limits.windows.iter().map(|l| format!("  {}", limit(l, now))));
        }
        None if tools.iter().any(|t| t.tool == "codex") => out.push("Codex logged no limit figures of its own.".into()),
        None => {}
    }
    out
}

pub fn command(args: &[String]) -> Result<()> {
    let json = match args {
        [] => false,
        [flag] if flag == "--json" => true,
        _ => bail!("usage: parallax usage [--json]"),
    };
    // Long logs take a while to read, and a silent command looks stuck.
    if !json && std::io::stderr().is_terminal() {
        eprintln!("Reading this computer's AI logs...");
    }
    let now = chrono::Utc::now().timestamp_millis() as f64 / 1000.0;
    let today_start = day::bounds(chrono::Local::now().date_naive()).0;
    let since = (now - usage::LOOK_BACK_SECS).min(today_start);
    let tools = usage::per_tool(usage::replies(since), now, today_start);
    let limits = usage::codex_limits(&codex::default_roots(), now);
    if json {
        let out = serde_json::json!({
            "source": "logs on this computer",
            "estimated": ["window", "at_this_pace"],
            "window_secs": usage::WINDOW_SECS,
            "tools": tools,
            "codex_limits": limits,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    for line in lines(&tools, limits.as_ref(), now) {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logged_limits_are_shown_as_logged_and_estimates_are_named() {
        let tool = Tool {
            tool: "codex".into(),
            today: Tokens { input: 1_500, output: 20, cache_read: 2_400_000, cache_write: 0 },
            window: None,
        };
        let limits = Limits {
            logged_at: 1_000.0,
            windows: vec![
                Limit { window_minutes: Some(300), used_percent: 41.6, resets_at: Some(1_500.0) },
                Limit { window_minutes: Some(10080), used_percent: 7.0, resets_at: None },
            ],
        };
        let said = lines(std::slice::from_ref(&tool), Some(&limits), 2_000.0).join("\n");
        assert!(said.contains("in    1.5k  out      20  cache read    2.4M"), "{said}");
        assert!(said.contains("none running (estimate)"));
        assert!(said.contains("5-hour window: 42% used, which has reset since"), "{said}");
        assert!(said.contains("7-day window: 7% used"), "{said}");
        assert!(lines(&[tool], None, 0.0).join("\n").contains("Codex logged no limit figures"));
        assert!(lines(&[], None, 0.0)[0].starts_with("No AI replies"));
    }
}
