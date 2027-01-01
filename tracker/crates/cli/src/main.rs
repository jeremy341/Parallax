mod account;
mod daemon;
mod doctor;
mod editors;
mod exclude;
mod figures;
mod hackatime;
#[cfg_attr(not(unix), allow(dead_code))]
#[cfg(any(unix, test))]
mod hook_io;
#[cfg(unix)]
mod hook;
mod install;
mod local_api;
mod notes;
mod pwsh;
mod report;
mod run;
mod update;
mod usage;
mod wakatime;

use std::path::PathBuf;
use std::process::ExitCode;

use parallax_core::{analyze, find_session_files, parse_file, Options, Report};
use anyhow::{bail, Context, Result};
use chrono::Local;

const USAGE: &str = "usage: parallax analyze [--days N] [--json] [--think-secs S] [DIR...]\n       parallax report [--date YYYY-MM-DD] [--rule v1|v3|v4|v5|v6|v7|v8|v9|v10|v11|parallax_1] [--json [--spans [--tune KEY=VALUE]...]]\n       parallax verify [--date YYYY-MM-DD]\n       parallax verify-claim FILE (--key ID:KEY | --keys KEYS.json)\n       parallax install [--no-login] [--keep-wakatime] [--server URL]\n       parallax uninstall\n       parallax wakatime [on|off]\n       parallax hackatime\n       parallax exclude [PATH | --list | --remove PATH]\n       parallax login [--server URL]\n       parallax logout\n       parallax status\n       parallax today [--json]\n       parallax week [--json]\n       parallax projects [--days N] [--json]\n       parallax statusline [--format \"{today} {project}\"]\n       parallax usage [--json]\n       parallax tracking on|off\n       parallax window-kinds on|off\n       parallax window-kinds rule add program|site NAME LABEL | list | remove NUMBER\n       parallax programs on|off|delete\n       parallax pause [30m|1h|2h|tomorrow]\n       parallax resume\n       parallax update [--check]\n       parallax doctor\n       parallax run [--] <command> [args...]\n       parallax note \"text\"\n       parallax notes [delete <number>]\n       parallax hook\n       parallax hooks print";

struct Args {
    opts: Options,
    json: bool,
    dirs: Vec<PathBuf>,
}

fn parse_args(args: Vec<String>) -> Result<Args> {
    let mut it = args.into_iter();
    match it.next().as_deref() {
        Some("analyze") => {}
        Some("-h" | "--help") | None => bail!("{USAGE}"),
        Some(other) => bail!("unknown command {other:?}\n{USAGE}"),
    }
    let mut opts = Options::default();
    let mut json = false;
    let mut dirs = Vec::new();
    while let Some(a) = it.next() {
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        let mut value = |name: &str| -> Result<String> {
            inline
                .clone()
                .or_else(|| it.next())
                .with_context(|| format!("{name} needs a value"))
        };
        match flag.as_str() {
            "--json" => json = true,
            "--days" => opts.days = value("--days")?.parse().context("--days must be a whole number")?,
            "--think-secs" => {
                opts.think_secs = value("--think-secs")?.parse().context("--think-secs must be a number")?
            }
            "-h" | "--help" => bail!("{USAGE}"),
            f if f.starts_with("--") => bail!("unknown option {f:?}\n{USAGE}"),
            _ => dirs.push(PathBuf::from(a)),
        }
    }
    if dirs.is_empty() {
        if let Some(home) = dirs::home_dir() {
            dirs.extend(
                [".claude/projects", ".claude-work/projects"]
                    .iter()
                    .map(|d| home.join(d))
                    .filter(|d| d.is_dir()),
            );
        }
    }
    Ok(Args { opts, json, dirs })
}

fn print_text(r: &Report, days: usize) {
    let t = &r.totals;
    println!("Human active time  {:>8.1} h", t.human_hours);
    println!("Agent runtime      {:>8.1} h", t.agent_hours);
    println!("Agent:human ratio  {:>8.1}x", t.agent_to_human_ratio);
    println!("Prompts            {:>8}", t.prompts);
    println!("Sessions           {:>8}", t.sessions);
    println!("Interrupts         {:>8}", t.interrupts);
    println!("\nLast {days} days");
    println!("{:<12} {:>8} {:>8} {:>8}", "date", "human h", "agent h", "prompts");
    for d in &r.days {
        println!("{:<12} {:>8.2} {:>8.2} {:>8}", d.date, d.human_hours, d.agent_hours, d.prompts);
    }
    println!("\nTop projects by human hours");
    for p in &r.projects {
        println!("{:>8.2}  {}", p.human_hours, p.project);
    }
    println!("\nModels (turns)");
    for m in &r.models {
        println!("{:>8}  {}", m.turns, m.model);
    }
}

fn hook_tracking_on() -> bool {
    parallax_core::tracking::TrackingState::load(&parallax_core::paths::data_dir())
        .is_ok_and(|s| s.off_since().is_none())
}

fn run() -> Result<ExitCode> {
    // Before the arguments are read as text: the command's own may not be.
    if std::env::args_os().nth(1).is_some_and(|a| a == "run") {
        match run::run(std::env::args_os().skip(2).collect())? {}
    }
    let raw: Vec<String> = std::env::args().skip(1).collect();
    match raw.first().map(String::as_str) {
        None | Some("-h" | "--help") => {
            println!("{USAGE}");
            return Ok(ExitCode::SUCCESS);
        }
        Some("amp-event") => {
            if !hook_tracking_on() {
                return Ok(ExitCode::SUCCESS);
            }
            let mut message = String::new();
            let _ = std::io::Read::read_to_string(&mut std::io::Read::take(std::io::stdin(), 16 * 1024 * 1024), &mut message);
            parallax_core::sources::amp::record(&message);
            return Ok(ExitCode::SUCCESS);
        }
        #[cfg(unix)]
        Some("hook") => {
            if hook_tracking_on() {
                hook::run();
            }
            return Ok(ExitCode::SUCCESS);
        }
        #[cfg(unix)]
        Some("hooks") if raw.get(1).map(String::as_str) == Some("print") => {
            hook::print_snippet();
            return Ok(ExitCode::SUCCESS);
        }
        Some("report") => {
            report::report(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("sources") => {
            let since: f64 = raw.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            for mut s in parallax_core::sources::all() {
                s.restore(&serde_json::json!({ "since": since }));
                for f in s.poll().into_iter().filter(|f| f.ts >= since) {
                    let project = f.cwd.as_deref().and_then(parallax_core::project::project_of).map(|p| p.id);
                    let mut e = parallax_core::event::Event::new(f.ts, project, f.kind);
                    e.harness = Some(s.harness().to_string());
                    println!("{}", serde_json::to_string(&e)?);
                }
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some("install") => {
            install::install(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("uninstall") => {
            install::uninstall(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("login") => {
            account::login(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("logout") => {
            account::logout()?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("status") => {
            daemon::print_status()?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("today") => {
            figures::today_command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("week") => {
            figures::week_command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("projects") => {
            figures::projects_command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("usage") => {
            usage::command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("statusline") => {
            figures::statusline_command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("tracking") => {
            daemon::tracking(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("window-kinds") => {
            daemon::window_kinds(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("programs") => {
            daemon::programs(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("pause") => {
            daemon::pause(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("resume") => {
            daemon::resume()?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("--version") => {
            println!("parallax {}", env!("CARGO_PKG_VERSION"));
            return Ok(ExitCode::SUCCESS);
        }
        Some("update") => {
            update::update(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("note") => {
            notes::note(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("notes") => {
            notes::notes(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("doctor") => {
            doctor::doctor()?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("wakatime") => {
            wakatime::command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("hackatime") => {
            hackatime::command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("exclude") => {
            exclude::command(&raw[1..])?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("uninstall-entry") => {
            install::refresh_entry(env!("CARGO_PKG_VERSION"))?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("verify") => {
            return Ok(if report::verify(&raw[1..])? { ExitCode::SUCCESS } else { ExitCode::from(1) });
        }
        Some("verify-claim") => {
            return Ok(if report::verify_claim(&raw[1..])? { ExitCode::SUCCESS } else { ExitCode::from(1) });
        }
        _ => {}
    }
    let args = parse_args(raw)?;
    let mut sessions = Vec::new();
    for f in find_session_files(&args.dirs) {
        match parse_file(&f) {
            Ok(s) => sessions.push(s),
            Err(e) => eprintln!("skipping {}: {e}", f.display()),
        }
    }
    let report = analyze(&sessions, &args.opts, Local::now().date_naive());
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_text(&report, args.opts.days);
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    // Rust ignores SIGPIPE, so `parallax status | head` would panic in println! once head exits.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
