use std::collections::BTreeMap;
use std::fs;

use parallax_core::attest::PublicKey;
use parallax_core::claim::{self, Signed};
use parallax_core::credit::{agent_alone, agent_runtime,credit_v6_with, credit_v7_with, credit_v8_with, credit_v9_with, credit_v11_with, total_credit_secs, unattributed_ai_secs, CreditClass, Rule, V6Params};
use parallax_core::event::{load_events, log_files, verify_chain, Event, GENESIS};
use parallax_core::{day, label, paths};
use anyhow::{bail, Context, Result};
use chrono::{Local, NaiveDate};
use serde::Serialize;

struct Opts {
    date: Option<NaiveDate>,
    json: bool,
    spans: bool,
    rule: Rule,
    tune: V6Params,
}

fn tune(params: &mut V6Params, pair: &str) -> Result<()> {
    let (key, value) = pair.split_once('=').context("--tune needs key=value")?;
    let value: f64 = value.parse().ok().filter(|v: &f64| v.is_finite() && *v >= 0.0).context("--tune values must be numbers, 0 or more")?;
    match key {
        "think_secs" => params.think_secs = value,
        "lookback_secs" => params.lookback_secs = value,
        "answer_think_secs" => params.answer_think_secs = value,
        "answer_max_secs" => params.answer_max_secs = value,
        "answer_window_secs" => params.answer_window_secs = value,
        "read_expiry_secs" => params.read_expiry_secs = value,
        "edit_evidence_secs" => params.edit_evidence_secs = value,
        "turn_max_secs" => params.turn_max_secs = value,
        "type_wpm" if value > 0.0 => params.type_wpm = value,
        "type_wpm" => bail!("type_wpm must be more than 0"),
        _ => bail!("unknown --tune key {key:?} (think_secs, lookback_secs, answer_think_secs, answer_max_secs, answer_window_secs, read_expiry_secs, type_wpm, edit_evidence_secs, turn_max_secs)"),
    }
    Ok(())
}

fn parse(args: &[String], allow_json: bool) -> Result<Opts> {
    let mut o = Opts { date: None, json: false, spans: false, rule: Rule::CURRENT, tune: V6Params::default() };
    let mut tuned = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        match flag {
            "--json" if allow_json => o.json = true,
            "--spans" if allow_json => o.spans = true,
            "--rule" if allow_json => {
                let v = inline.or_else(|| it.next().cloned()).context("--rule needs a value")?;
                o.rule = Rule::parse(&v).context("--rule must be v1, v3, v4, v5, v6, v7, v8, v9, v10, v11 or parallax_1")?;
            }
            "--tune" if allow_json => {
                let v = inline.or_else(|| it.next().cloned()).context("--tune needs key=value")?;
                tune(&mut o.tune, &v)?;
                tuned = true;
            }
            "--date" => {
                let v = inline.or_else(|| it.next().cloned()).context("--date needs a value")?;
                o.date = Some(NaiveDate::parse_from_str(&v, "%Y-%m-%d").context("--date must be YYYY-MM-DD")?);
            }
            other => bail!("unknown argument {other:?}\nusage: parallax report [--date YYYY-MM-DD] [--rule v1|v3|v4|v5|v6|v7|v8|v9|v10|v11|parallax_1] [--json [--spans [--tune KEY=VALUE]...]] | parallax verify [--date YYYY-MM-DD]"),
        }
    }
    if tuned && !(o.spans && matches!(o.rule, Rule::V6 | Rule::V7 | Rule::V8 | Rule::V9 | Rule::V11)) {
        bail!("--tune needs --spans and the v6, v7, v8, v9 or v11 rule");
    }
    Ok(o)
}

#[derive(Serialize, Default, Clone, Copy)]
struct ClassSecs {
    interaction: f64,
    typing: f64,
    reading_thinking: f64,
    editing: f64,
    terminal: f64,
    testing: f64,
    docs: f64,
    web_agent: f64,
    bridging: f64,
    trips: f64,
}

impl ClassSecs {
    fn add(&mut self, class: CreditClass, secs: f64) {
        match class {
            CreditClass::Interaction => self.interaction += secs,
            CreditClass::Typing => self.typing += secs,
            CreditClass::Reading => self.reading_thinking += secs,
            CreditClass::Editing => self.editing += secs,
            CreditClass::Terminal => self.terminal += secs,
            CreditClass::Testing => self.testing += secs,
            CreditClass::WebAgent => self.web_agent += secs,
            CreditClass::Docs => self.docs += secs,
            CreditClass::Bridge => self.bridging += secs,
            CreditClass::Trip => self.trips += secs,
        }
    }
}

#[derive(Serialize)]
struct ProjectSecs {
    project: String,
    active_secs: f64,
    by_class: ClassSecs,
}

#[derive(Serialize)]
struct Summary {
    date: String,
    rule: &'static str,
    active_secs: f64,
    by_class: ClassSecs,
    by_project: Vec<ProjectSecs>,
    unattributed_ai_secs: Option<f64>,
    agent_runtime_secs: f64,
    /// Per project, how long its agent ran while none of the user's time was counted. Never added to counted time.
    agent_alone_secs: BTreeMap<String, f64>,
    event_counts: BTreeMap<String, usize>,
    /// `--spans` names the app or editor and the language of each span.
    labels: bool,
}

fn summarize(date: NaiveDate, events: &[Event], rule: Rule) -> Summary {
    let all = rule.apply(events);
    let (start, end) = day::bounds(date);
    let on_day = |&(s, e): &(f64, f64)| (e.min(end) - s.max(start)).max(0.0);
    let agent_alone_secs: BTreeMap<String, f64> = agent_alone(events, &all)
        .into_iter()
        .map(|(project, ran)| (project, ran.iter().map(on_day).sum::<f64>()))
        .filter(|&(_, secs)| secs > 0.0)
        .collect();
    let credits = day::clip(all, date);
    let mut by_class = ClassSecs::default();
    let mut projects: BTreeMap<String, ClassSecs> = BTreeMap::new();
    for c in &credits {
        let secs = c.end - c.start;
        by_class.add(c.class, secs);
        projects.entry(c.project.clone().unwrap_or_else(|| "Other".into())).or_default().add(c.class, secs);
    }
    let mut by_project: Vec<ProjectSecs> = projects
        .into_iter()
        .map(|(project, by_class)| ProjectSecs {
            project,
            active_secs: by_class.interaction
                + by_class.typing
                + by_class.reading_thinking
                + by_class.editing
                + by_class.terminal
                + by_class.testing
                + by_class.docs
                + by_class.web_agent
                + by_class.bridging
                + by_class.trips,
            by_class,
        })
        .collect();
    by_project.sort_by(|a, b| b.active_secs.total_cmp(&a.active_secs).then_with(|| a.project.cmp(&b.project)));
    let mut event_counts = BTreeMap::new();
    let on_the_day: Vec<Event> = events.iter().filter(|e| e.ts >= start && e.ts < end).cloned().collect();
    for e in &on_the_day {
        *event_counts.entry(e.kind.name().to_string()).or_default() += 1;
    }
    Summary {
        date: date.to_string(),
        rule: rule.name(),
        active_secs: total_credit_secs(&credits),
        by_class,
        by_project,
        unattributed_ai_secs: (rule == Rule::V3).then(|| unattributed_ai_secs(&on_the_day)),
        agent_runtime_secs: agent_runtime(events).iter().map(on_day).sum(),
        agent_alone_secs,
        event_counts,
        labels: true,
    }
}

fn dur(secs: f64) -> String {
    let s = secs.round() as u64;
    format!("{}h {:02}m {:02}s", s / 3600, s % 3600 / 60, s % 60)
}

fn hours(secs: f64) -> String {
    format!("{:.2}", secs / 3600.0)
}

fn print_spans(o: &Opts) -> Result<()> {
    let mut events = Vec::new();
    match o.date {
        Some(d) => events = day::load(&paths::data_dir(), d).context("reading the event logs")?,
        None => {
            for f in log_files(&paths::data_dir()) {
                events.extend(load_events(&f).with_context(|| format!("reading {}", f.display()))?);
            }
        }
    }
    events.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    let credits = match o.rule {
        Rule::V6 => credit_v6_with(&events, &o.tune),
        Rule::V7 => credit_v7_with(&events, &o.tune),
        Rule::V8 => credit_v8_with(&events, &o.tune),
        Rule::V9 => credit_v9_with(&events, &o.tune),
        Rule::V11 => credit_v11_with(&events, &o.tune),
        rule => rule.apply(&events),
    };
    let credits = match o.date {
        Some(d) => day::clip(credits, d),
        None => credits,
    };
    println!("{}", serde_json::to_string(&label::label(&credits, &events))?);
    Ok(())
}

pub fn report(args: &[String]) -> Result<()> {
    let o = parse(args, true)?;
    if o.spans {
        return print_spans(&o);
    }
    let date = o.date.unwrap_or_else(|| Local::now().date_naive());
    let events = day::load(&paths::data_dir(), date).context("reading the event logs")?;
    let s = summarize(date, &events, o.rule);
    if o.json {
        println!("{}", serde_json::to_string_pretty(&s)?);
        return Ok(());
    }
    println!("Parallax report for {} (rule {})", s.date, s.rule);
    println!("Observed/rule time {}", dur(s.active_secs));
    if o.rule.joins() {
        println!("  (this computer's log only: the server counts all your computers together, so its total can differ)");
    }
    println!("  interaction      {}", dur(s.by_class.interaction));
    println!("  typing           {}", dur(s.by_class.typing));
    println!("  reading/thinking {}", dur(s.by_class.reading_thinking));
    println!("  editing          {}", dur(s.by_class.editing));
    println!("  terminal         {}", dur(s.by_class.terminal));
    println!("  testing          {}", dur(s.by_class.testing));
    println!("  docs             {}", dur(s.by_class.docs));
    println!("  web agent        {}", dur(s.by_class.web_agent));
    println!("  bridging time    {}", dur(s.by_class.bridging));
    println!("  trips            {}", dur(s.by_class.trips));
    if let Some(u) = s.unattributed_ai_secs {
        println!("Unattributed AI chat {}  (not credited)", dur(u));
    }
    println!("Agent runtime      {}", dur(s.agent_runtime_secs));
    println!("\nBy project (hours)");
    println!(
        "  {:>6} {:>6} {:>6} {:>7} {:>7} {:>8} {:>7} {:>5} {:>9} {:>8} {:>5}  project",
        "total", "input", "typing", "reading", "editing", "terminal", "testing", "docs", "web_agent", "bridging", "trips"
    );
    for p in &s.by_project {
        let c = &p.by_class;
        println!(
            "  {:>6} {:>6} {:>6} {:>7} {:>7} {:>8} {:>7} {:>5} {:>9} {:>8} {:>5}  {}",
            hours(p.active_secs),
            hours(c.interaction),
            hours(c.typing),
            hours(c.reading_thinking),
            hours(c.editing),
            hours(c.terminal),
            hours(c.testing),
            hours(c.docs),
            hours(c.web_agent),
            hours(c.bridging),
            hours(c.trips),
            p.project
        );
    }
    println!("\nEvents");
    for (k, n) in &s.event_counts {
        println!("  {n:>6}  {k}");
    }
    Ok(())
}

pub fn verify(args: &[String]) -> Result<bool> {
    let o = parse(args, false)?;
    let dir = paths::data_dir();
    let files = match o.date {
        Some(d) => vec![paths::log_path(&d.to_string())],
        None => log_files(&dir),
    };
    if files.is_empty() {
        println!("{}", no_logs_message());
        return Ok(true);
    }
    let mut anchor: Option<String> = (o.date.is_none()).then(|| GENESIS.to_string());
    let mut total = 0;
    for f in &files {
        let text = fs::read_to_string(f).with_context(|| format!("reading {}", f.display()))?;
        match verify_chain(text.lines(), anchor.as_deref()) {
            Ok(v) => {
                total += v.events;
                anchor = Some(v.last_hash);
            }
            Err(b) => {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                println!("BROKEN at {name} line {}: {}", b.line, b.reason);
                return Ok(false);
            }
        }
    }
    println!("ok: {total} events in {} file(s), chain intact", files.len());
    Ok(true)
}

const CLAIM_USAGE: &str = "usage: parallax verify-claim FILE (--key ID:KEY | --keys KEYS.json)\n\
KEYS.json is the server's /api/v1/keys, saved. The keys must come from the server, never from whoever gave you the claim.";

/// Offline: the claim file and the server's public keys, nothing else.
pub fn verify_claim(args: &[String]) -> Result<bool> {
    let (mut file, mut keys) = (None, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--key" => {
                let text = it.next().context(CLAIM_USAGE)?;
                keys.push(PublicKey::parse(text).context("--key must be ID:KEY, the key in base64")?);
            }
            "--keys" => {
                let path = it.next().context(CLAIM_USAGE)?;
                let text = fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
                let mut saved: serde_json::Value = serde_json::from_str(&text).with_context(|| format!("{path} is not JSON"))?;
                let list: Vec<PublicKey> = serde_json::from_value(saved["keys"].take()).with_context(|| format!("{path} lists no keys"))?;
                keys.extend(list);
            }
            other if !other.starts_with('-') && file.is_none() => file = Some(other),
            _ => bail!("{CLAIM_USAGE}"),
        }
    }
    let (Some(file), false) = (file, keys.is_empty()) else { bail!("{CLAIM_USAGE}") };
    let text = fs::read_to_string(file).with_context(|| format!("reading {file}"))?;
    let signed: Signed = serde_json::from_str(&text).with_context(|| format!("{file} is not a claim file"))?;
    let claim = match claim::verify(&signed, &keys) {
        Ok(claim) => claim,
        Err(e) => {
            println!("NOT VERIFIED: {e}");
            return Ok(false);
        }
    };
    let s = |v: &serde_json::Value| v.as_str().unwrap_or("?").to_string();
    let hours = |v: &serde_json::Value| format!("{:.2} h", v.as_f64().unwrap_or(0.0) / 3600.0);
    println!("ok: signed by {} with key {}", s(&claim["server"]), signed.key_id.as_deref().unwrap_or("?"));
    let who = s(&claim["participant"]["username"]);
    match claim["submission"].is_null() {
        true => println!("claim {} for {}, by {who}", s(&claim["external_ref"]), s(&claim["program"])),
        false => println!("submission {} to {}, round {}, by {who}", claim["submission"], s(&claim["program"]), claim["round"]),
    }
    let claimed = match claim["claimed_secs"].is_null() {
        true => "nothing stated".to_string(),
        false => hours(&claim["claimed_secs"]),
    };
    println!("{} to {} ({}): counted {}, claimed {claimed}", s(&claim["from"]), s(&claim["to"]), s(&claim["timezone"]),
        hours(&claim["counted_secs"]));
    println!("uploaded more than 48 hours late {}, of that with no receipt from around then {}",
        hours(&claim["written"]["uploaded_late_secs"]), hours(&claim["written"]["late_without_receipt_secs"]));
    println!("chain records: {}", match signed.chains {
        Some(_) => "in the file, and the ones the claim commits to",
        None => "not in the file; the claim holds only their hash",
    });
    Ok(true)
}

fn no_logs_message() -> &'static str {
    "No Parallax event logs found. Run parallax doctor to check tracker setup."
}

#[cfg(test)]
mod tests {
    use parallax_core::event::Kind;

    use super::*;

    #[test]
    fn a_claim_file_is_checked_against_the_saved_keys() {
        let key = parallax_core::attest::ServerKey::parse("k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=").unwrap();
        let signed = claim::freeze(&serde_json::json!({ "type": claim::TYPE, "counted_secs": 3600 }), Some(&key));
        let dir = std::env::temp_dir().join(format!("parallax-claim-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (file, keys) = (dir.join("claim.json"), dir.join("keys.json"));
        fs::write(&keys, serde_json::json!({ "keys": [key.public()], "signing": true }).to_string()).unwrap();
        let check = || verify_claim(&[file.display().to_string(), "--keys".into(), keys.display().to_string()]).unwrap();
        fs::write(&file, serde_json::to_string(&signed).unwrap()).unwrap();
        assert!(check());
        fs::write(&file, serde_json::to_string(&signed).unwrap().replace("3600", "9600")).unwrap();
        assert!(!check());
        assert!(verify_claim(&[file.display().to_string()]).is_err(), "no key, no check");
        let _ = fs::remove_dir_all(&dir);
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn spans_flag_parses_where_json_is_allowed() {
        let o = parse(&args(&["--rule", "v4", "--json", "--spans", "--date=2026-11-20"]), true).unwrap();
        assert!(o.spans && o.json && o.rule == Rule::V4);
        assert_eq!(o.date, NaiveDate::from_ymd_opt(2026, 11, 20));
        assert!(!parse(&args(&[]), true).unwrap().spans);
        assert!(parse(&args(&["--spans"]), false).is_err());
    }

    #[test]
    fn tune_sets_v6_numbers_and_needs_spans_and_v6() {
        let o = parse(&args(&["--tune", "think_secs=90", "--json", "--spans", "--tune=type_wpm=50", "--rule", "v6"]), true).unwrap();
        assert_eq!((o.tune.think_secs, o.tune.type_wpm), (90.0, 50.0));
        assert_eq!(o.tune.lookback_secs, V6Params::default().lookback_secs);
        assert!(parse(&args(&["--tune", "nope=1", "--spans", "--rule", "v6"]), true).is_err());
        assert!(parse(&args(&["--tune", "think_secs=x", "--spans", "--rule", "v6"]), true).is_err());
        assert!(parse(&args(&["--tune", "type_wpm=0", "--spans", "--rule", "v6"]), true).is_err());
        assert!(parse(&args(&["--tune", "think_secs=90", "--rule", "v6"]), true).is_err());
        assert!(parse(&args(&["--tune", "think_secs=90", "--spans", "--rule", "v10"]), true).is_err(), "V10 has no unobserved speed knobs");
        assert_eq!(parse(&args(&["--tune", "think_secs=90", "--spans", "--rule", "v9"]), true).unwrap().tune.think_secs, 90.0);
        assert_eq!(parse(&args(&["--tune", "think_secs=90", "--spans", "--rule", "v11"]), true).unwrap().rule, Rule::V11);
        let o = parse(&args(&["--tune", "answer_window_secs=900", "--tune", "read_expiry_secs=3600", "--spans", "--rule", "v9"]), true).unwrap();
        assert_eq!((o.tune.answer_window_secs, o.tune.read_expiry_secs), (900.0, 3600.0));
        assert!(parse(&args(&["--tune", "think_secs=90", "--spans", "--rule", "v5"]), true).is_err());
        assert!(parse(&args(&["--tune", "think_secs=90"]), false).is_err());
    }

    #[test]
    fn a_day_is_counted_across_midnight_and_nothing_outside_it() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        let start = parallax_core::day::bounds(today).0;
        let focus = Kind::Focus { class: parallax_core::event::Class::Editor, app: None };
        let mut events = vec![Event::new(start - 600.0, Some("demo/project".into()), focus)];
        // Typing without a break from five minutes before midnight to five minutes after it.
        events.extend((-4..=5).map(|i| Event::new(start + 60.0 * f64::from(i), None, Kind::Present { input: Some("fffffffffffffff".into()) })));
        // The present stamped at midnight holds the last minute before it, but is an event of the new day.
        for (date, presents) in [(today, 6), (today.pred_opt().unwrap(), 4)] {
            let s = summarize(date, &events, Rule::CURRENT);
            assert!((s.active_secs - 300.0).abs() < 1.0, "{date}: {}", s.active_secs);
            assert_eq!(s.event_counts["present"], presents, "{date}");
        }
    }

    #[test]
    fn the_time_an_agent_ran_alone_is_named_by_project_and_not_counted() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        let noon = parallax_core::day::bounds(today).0 + 12.0 * 3600.0;
        let project = || Some("demo/project".to_string());
        // The agent works for ten minutes with nobody at the computer.
        let events = vec![
            Event::new(noon, project(), Kind::AgentStart { session: "s".into() }),
            Event::new(noon + 600.0, project(), Kind::ReplyDone { session: "s".into(), reply_words: 100, tools: 1, files_changed: 1, model: None }),
        ];
        let s = summarize(today, &events, Rule::CURRENT);
        assert_eq!(s.active_secs, 0.0);
        assert!((s.agent_alone_secs["demo/project"] - 600.0).abs() < 1.0, "{:?}", s.agent_alone_secs);
        assert!(summarize(today.succ_opt().unwrap(), &events, Rule::CURRENT).agent_alone_secs.is_empty());
    }

    #[test]
    fn no_logs_message_does_not_disclose_the_data_directory() {
        assert_eq!(no_logs_message(), "No Parallax event logs found. Run parallax doctor to check tracker setup.");
    }
}
