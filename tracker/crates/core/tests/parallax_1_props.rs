//! parallax_1 over random logs split across computers: it never panics, never counts a second twice or in a pause, and
//! credit at a time needs only a bounded stretch of the log before it.

#[allow(dead_code)]
mod propgen;

use std::time::Instant;

use parallax_core::credit::{agent_turns, total_credit_secs, Credit, Rule, PAUSE_MAX_SECS, TRACKING_OFF_UNTIL, TURN_MAX_SECS};
use parallax_core::event::{decode_input_mask, App, Category, Class, Event, Kind, Place, TextBlock};
use parallax_core::parallax1::{parallax_1, TRIP_SECS};
use parallax_core::window_rules;
use parallax_core::window_time::{window_time, Computer, Counted};
use propgen::{cases, generate, meet, norm, seed, Iv, Profile, Rng};

type Logs = Vec<Vec<Event>>;

const FULL: Profile = Profile {
    events: 250,
    gaps_of_days: true,
    crashed_turns: true,
    long_turns: true,
    projectless_replies: true,
    queued_heartbeats: true,
    long_pauses: true,
    hostile: false,
    wild: false,
    parent_folder: false,
};

fn app_of(rng: &mut Rng) -> Option<App> {
    rng.chance(0.4).then(|| if rng.chance(0.7) { App::T3Code } else { App::CodexApp })
}

/// The generator's one journal shared out over up to three computers, each session's events staying together, with some
/// prompts typed in agent apps and some windows showing them.
fn computers(rng: &mut Rng, p: Profile) -> Logs {
    let events = generate(rng, p);
    let n = rng.below(3) + 1;
    let home: Vec<usize> = (0..4).map(|_| rng.below(n)).collect();
    let mut out: Logs = vec![Vec::new(); n];
    let mut front = 0;
    for mut e in events {
        let device = match e.kind.session() {
            Some(s) => home[s.bytes().last().map_or(0, usize::from) % home.len()],
            None => {
                if matches!(e.kind, Kind::Focus { .. }) {
                    front = rng.below(n);
                }
                if matches!(e.kind, Kind::Focus { .. } | Kind::Present { .. } | Kind::Idle {}) {
                    front
                } else {
                    rng.below(n)
                }
            }
        };
        // One session in four is a program's.
        let background = |s: &str| s.bytes().last().is_some_and(|b| b % 4 == 3);
        e.kind = match e.kind {
            Kind::AgentStart { session } if background(&session) => Kind::BackgroundStart { session },
            Kind::ReplyDone { session, .. } if background(&session) => Kind::BackgroundDone { session },
            kind => kind,
        };
        match &mut e.kind {
            Kind::Prompt { via, .. } => *via = app_of(rng),
            Kind::Focus { class: Class::AgentApp, app } => *app = app_of(rng),
            Kind::Focus { class: Class::AgentTerminal | Class::Terminal, .. } if rng.chance(0.4) => e.project = None,
            _ => {}
        }
        if matches!(e.kind, Kind::Focus { class: Class::AgentApp, app: Some(_) }) && rng.chance(0.5) {
            e.project = None;
        }
        out[device].push(e);
    }
    out
}

/// The same logs with what screen reading adds: text in editor and docs windows from a small set of parts, some of it
/// junk, and a `back` after most idle stretches. Drawn apart from the generator, so the logs stay what they were.
fn with_reading(rng: &mut Rng, mut logs: Logs) -> Logs {
    for log in &mut logs {
        log.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        let mut extra = Vec::new();
        let mut last_input = None;
        let mut idle = None;
        let mut place = Place::Editor;
        for e in log.iter_mut() {
            match &mut e.kind {
                // More windows that can show text, and more stretches with nothing touched.
                Kind::Focus { class, app } if rng.chance(0.2) => {
                    *class = if rng.chance(0.5) { Class::Editor } else { Class::Docs };
                    *app = None;
                }
                Kind::Present { input: Some(mask) } if rng.chance(0.5) => {
                    *mask = format!("{:015x}", decode_input_mask(mask).unwrap_or(0) & (1 << rng.below(60)));
                }
                _ => {}
            }
            let mut text = match &e.kind {
                Kind::Focus { class: Class::Editor, .. } => {
                    place = Place::Editor;
                    rng.chance(0.8)
                }
                Kind::Focus { class: Class::Docs, .. } => {
                    place = Place::Docs;
                    rng.chance(0.8)
                }
                Kind::Present { .. } => rng.chance(0.2),
                _ => false,
            };
            if let Kind::Present { input: Some(mask) } = &e.kind {
                let bits = decode_input_mask(mask).unwrap_or(0);
                if bits != 0 {
                    let at = e.ts - 60.0 + f64::from(63 - bits.leading_zeros());
                    if let Some(since) = idle.take().and(last_input) {
                        if rng.chance(0.8) {
                            extra.push(Event::new(at + 0.5, None, Kind::Back { since }));
                        }
                    }
                    last_input = Some(at + 0.5);
                    text |= rng.chance(0.2);
                }
            }
            if matches!(e.kind, Kind::Idle {}) {
                idle = Some(());
            }
            if text {
                let blocks = (0..rng.below(5))
                    .map(|_| {
                        let key = if rng.chance(0.05) { "not a key".to_string() } else { format!("{:016x}", rng.below(400)) };
                        TextBlock { key, words: if rng.chance(0.05) { u32::MAX } else { rng.below(400) as u32 } }
                    })
                    .collect();
                let at = e.ts + if rng.chance(0.5) { 0.0 } else { rng.range(-4.0, 4.0) };
                extra.push(Event::new(at, None, Kind::ScreenText { place, blocks }));
            }
        }
        log.extend(extra);
        log.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    }
    logs
}

fn run(logs: &Logs) -> Vec<(usize, Credit)> {
    let slices: Vec<&[Event]> = logs.iter().map(Vec::as_slice).collect();
    parallax_1(&slices)
}

fn check_shape(out: &[(usize, Credit)], devices: usize) -> Result<(), String> {
    for (d, c) in out {
        if *d >= devices || !c.start.is_finite() || !c.end.is_finite() || c.end <= c.start || c.project.is_none() {
            return Err(format!("bad credit {d} {c:?}"));
        }
    }
    match out.windows(2).find(|w| w[0].1.end > w[1].1.start + 1e-6) {
        Some(w) => Err(format!("overlap or out of order: {w:?}")),
        None => Ok(()),
    }
}

fn property(name: &str, profile: Profile, n: usize, mut check: impl FnMut(&mut Rng, Logs) -> Result<(), String>) {
    let base = seed();
    for i in 0..cases(n) {
        let s = base.wrapping_add(i as u64);
        let mut rng = Rng::new(s);
        let logs = computers(&mut rng, profile);
        let logs = with_reading(&mut Rng::new(s ^ 0x5EED), logs);
        if let Err(m) = check(&mut rng, logs) {
            panic!("{name}, seed {s}: {m}");
        }
    }
}

#[test]
fn nothing_hostile_panics_or_counts_twice() {
    for (name, p) in [("full", FULL), ("hostile", Profile { hostile: true, ..FULL }), ("wild", Profile { hostile: true, wild: true, ..FULL })] {
        property(name, p, 120, |_, logs| check_shape(&run(&logs), logs.len()));
    }
    let absurd = |ts: f64, kind: Kind| Event::new(ts, Some("a".into()), kind);
    let log = vec![
        absurd(f64::NAN, Kind::Present { input: None }),
        absurd(1e300, Kind::Present { input: None }),
        absurd(100.0, Kind::Pause { until: f64::NAN }),
        absurd(100.0, Kind::Heartbeat { at: f64::INFINITY, editor: None, language: None, category: None, path: None, write: true, ai_lines: None, human_lines: None }),
        absurd(100.0, Kind::Prompt { words: usize::MAX, pasted: false, model: None, session: "s".into(), shape: None, version: None, via: Some(App::Unknown) }),
        absurd(101.0, Kind::Answered { session: "s".into(), asked: f64::NEG_INFINITY, why: parallax_core::event::Ask::Plan, shown_words: usize::MAX, answer_words: usize::MAX }),
        absurd(102.0, Kind::ReplyDone { session: "s".into(), reply_words: usize::MAX, tools: 0, files_changed: 0, model: None }),
        absurd(103.0, Kind::Present { input: Some("zz".into()) }),
    ];
    check_shape(&run(&vec![log]), 1).unwrap();
}

/// Every timed pause's window, paired in the journal's order and ended early by a resume asked for on another computer,
/// holds nothing on any computer. The resume after a tracking-off pause is tracking switched on, not one asked for.
#[test]
fn nothing_counts_in_a_pause() {
    property("pause", FULL, 200, |_, logs| {
        let marks: Vec<Vec<&Event>> = logs
            .iter()
            .map(|log| log.iter().filter(|e| matches!(e.kind, Kind::Pause { .. } | Kind::Resume {})).collect())
            .collect();
        let off = |e: &Event| matches!(e.kind, Kind::Pause { until } if until >= TRACKING_OFF_UNTIL);
        let mut asked: Vec<(usize, f64)> = Vec::new();
        for (d, marks) in marks.iter().enumerate() {
            for (i, e) in marks.iter().enumerate() {
                if matches!(e.kind, Kind::Resume {}) && !(i > 0 && off(marks[i - 1])) {
                    asked.push((d, e.ts));
                }
            }
        }
        let mut paused: Vec<Iv> = Vec::new();
        for (d, marks) in marks.iter().enumerate() {
            for (i, e) in marks.iter().enumerate() {
                let Kind::Pause { until } = e.kind else { continue };
                if until < TRACKING_OFF_UNTIL && until > e.ts {
                    let mut end = until.min(e.ts + PAUSE_MAX_SECS).min(marks.get(i + 1).map_or(f64::INFINITY, |n| n.ts));
                    for &(other, t) in &asked {
                        if other != d && t > e.ts {
                            end = end.min(t);
                        }
                    }
                    paused.push((e.ts, end));
                }
            }
        }
        let paused = norm(paused);
        let counted = norm(run(&logs).iter().map(|(_, c)| (c.start, c.end)).collect());
        match meet(&paused, &counted).iter().find(|iv| iv.1 - iv.0 > 1e-3) {
            Some(iv) => Err(format!("counted in a pause: {iv:?}")),
            None => Ok(()),
        }
    });
}

/// With two projects it may, by a trip: a second two computers claim goes to the one added first, which moves the gaps
/// in each project's time.
#[test]
fn the_order_of_computers_does_not_change_the_total() {
    property("order", FULL, 200, |rng, mut logs| {
        for e in logs.iter_mut().flatten() {
            if e.project.is_some() {
                e.project = Some("ada/site".into());
            }
        }
        let total = |out: &[(usize, Credit)]| out.iter().map(|(_, c)| c.end - c.start).sum::<f64>();
        let a = total(&run(&logs));
        let mut shuffled = logs.clone();
        rng.shuffle(&mut shuffled);
        let b = total(&run(&shuffled));
        if (a - b).abs() > 1e-3 {
            return Err(format!("{a} s, shuffled {b} s"));
        }
        Ok(())
    });
}

/// The credit from `from` to `to`, joined where one kind of work goes on.
fn between(out: &[(usize, Credit)], from: f64, to: f64) -> Vec<(usize, i64, i64, String, &'static str)> {
    let mut list: Vec<(usize, i64, i64, String, &'static str)> = Vec::new();
    for (d, c) in out {
        let (s, e) = (c.start.max(from), c.end.min(to));
        if e - s <= 1e-3 {
            continue;
        }
        let next = (*d, (s * 100.0).round() as i64, (e * 100.0).round() as i64, c.project.clone().unwrap_or_default(), c.class.as_str());
        match list.last_mut() {
            Some(l) if (l.0, &l.3, l.4) == (next.0, &next.3, next.4) && next.1 - l.2 <= 1 => l.2 = next.2,
            _ => list.push(next),
        }
    }
    list
}

/// What a server would have to load to count from `t`: everything from TURN_MAX back, a day of the agents' events and of
/// the pauses and resumes, and the last focus, idle, daemon and pause state before that.
fn context(log: &[Event], t: f64) -> Vec<Event> {
    let near = t - TURN_MAX_SECS;
    let last = |wanted: fn(&Kind) -> bool| log.iter().rposition(|e| e.ts < near && wanted(&e.kind));
    let seeds = [
        last(|k| matches!(k, Kind::Focus { .. })),
        last(|k| matches!(k, Kind::Idle {})),
        last(|k| matches!(k, Kind::Start { .. } | Kind::Backends { .. })),
        log.iter().rposition(|e| e.ts < near - 24.0 * 3600.0 && matches!(e.kind, Kind::Pause { .. } | Kind::Resume {})),
    ];
    log.iter()
        .enumerate()
        .filter(|(i, e)| {
            let text = matches!(e.kind, Kind::ScreenText { .. }) && e.ts >= near - 24.0 * 3600.0;
            // A resume that ended another computer's pause is still needed when this one paused again since.
            let mark = matches!(e.kind, Kind::Pause { .. } | Kind::Resume {}) && e.ts >= near - 24.0 * 3600.0;
            e.ts >= near || mark || text || seeds.contains(&Some(*i)) || (e.kind.session().is_some() && e.ts >= t - 24.0 * 3600.0)
        })
        .map(|(_, e)| e.clone())
        .collect()
}

fn span(logs: &Logs) -> Option<Iv> {
    let times = logs.iter().flatten().map(|e| e.ts);
    let lo = times.clone().fold(f64::INFINITY, f64::min);
    // The generator's last replies come long after everything else.
    let hi = times.filter(|t| *t < lo + 5e8).fold(f64::NEG_INFINITY, f64::max);
    (hi > lo).then_some((lo, hi))
}

#[test]
fn a_bounded_stretch_of_the_log_counts_the_same() {
    let mut compared = 0.0;
    property("context", FULL, 400, |rng, logs| {
        let Some((lo, hi)) = span(&logs) else { return Ok(()) };
        let t = rng.range(lo, hi);
        let cut: Logs = logs.iter().map(|l| context(l, t)).collect();
        let (full, part) = (between(&run(&logs), t, f64::MAX), between(&run(&cut), t, f64::MAX));
        compared += full.iter().map(|x| (x.2 - x.1) as f64 / 100.0).sum::<f64>();
        if full != part {
            let odd = full.iter().zip(&part).find(|(a, b)| a != b).map(|(a, b)| format!("{a:?} vs {b:?}"));
            return Err(format!("from {t}: {} and {} spans, {odd:?}", full.len(), part.len()));
        }
        Ok(())
    });
    assert!(compared > 10_000.0, "the property compared only {compared} s");
}

/// An event changes credit at most TURN_MAX before it (and the length of a trip): a turn runs as far as its computer's
/// log goes.
/// Edits are left out, since they relabel a session's earlier events.
#[test]
fn later_events_leave_earlier_credit_alone() {
    let mut compared = 0.0;
    property("prefix", FULL, 400, |rng, mut logs| {
        logs.iter_mut().for_each(|l| l.retain(|e| !matches!(e.kind, Kind::AgentEdit { .. })));
        let Some((lo, hi)) = span(&logs) else { return Ok(()) };
        let t = rng.range(lo, hi);
        let cut: Logs = logs.iter().map(|l| l.iter().filter(|e| e.ts <= t).cloned().collect()).collect();
        let to = t - TURN_MAX_SECS - TRIP_SECS;
        let (full, part) = (between(&run(&logs), f64::MIN, to), between(&run(&cut), f64::MIN, to));
        compared += full.iter().map(|x| (x.2 - x.1) as f64 / 100.0).sum::<f64>();
        if full != part {
            let odd = full.iter().zip(&part).find(|(a, b)| a != b).map(|(a, b)| format!("{a:?} vs {b:?}"));
            return Err(format!("up to {to}: {} and {} spans, {odd:?}", full.len(), part.len()));
        }
        Ok(())
    });
    assert!(compared > 10_000.0, "the property compared only {compared} s");
}

#[test]
fn one_computer_through_the_rule_name_is_the_same() {
    property("name", FULL, 50, |_, logs| {
        let one: Vec<Credit> = run(&vec![logs[0].clone()]).into_iter().map(|(_, c)| c).collect();
        (Rule::Parallax1.apply(&logs[0]) == one).then_some(()).ok_or_else(|| "differs".to_string())
    });
}

/// Three computers for thirty days of twelve busy hours each: `cargo test --release -p parallax-core --test
/// parallax_1_props -- --ignored --nocapture`.
#[test]
#[ignore = "timing, run in release"]
fn thirty_days_on_three_computers_take_about_a_second() {
    let mut rng = Rng::new(1);
    let mut logs: Logs = vec![Vec::new(); 3];
    for (d, log) in logs.iter_mut().enumerate() {
        for day in 0..30 {
            let start = 1_800_000_000.0 + f64::from(day) * 86_400.0;
            for minute in 1..=720u32 {
                let t = start + f64::from(minute) * 60.0;
                let project = ["a", "b", "c", "d"][rng.below(4)];
                for k in 0..2 {
                    let class = [Class::Editor, Class::AgentApp, Class::Terminal, Class::BrowserUnknown, Class::Docs, Class::AgentTerminal][rng.below(6)];
                    let app = (class == Class::AgentApp).then_some(App::T3Code);
                    let shown = rng.chance(0.6).then(|| project.to_string());
                    log.push(Event::new(t - 55.0 + 25.0 * f64::from(k), shown, Kind::Focus { class, app }));
                }
                let bits = rng.next() & rng.next() & ((1 << 60) - 1);
                log.push(Event::new(t, None, Kind::Present { input: Some(format!("{bits:015x}")) }));
                let session = format!("{d}-{}", rng.below(4));
                if minute % 7 == 0 {
                    let via = rng.chance(0.5).then_some(App::T3Code);
                    log.push(Event::new(t + 1.0, Some(project.into()), Kind::Prompt { words: 80, pasted: false, model: None, session: session.clone(), shape: None, version: None, via }));
                }
                if minute % 7 == 3 {
                    log.push(Event::new(t + 1.0, Some(project.into()), Kind::ReplyDone { session, reply_words: 300, tools: 4, files_changed: 1, model: None }));
                }
                if minute % 5 == 0 {
                    log.push(Event::new(t + 2.0, Some(project.into()), Kind::Heartbeat { at: t + 2.0, editor: None, language: None, category: None, path: Some("a.rs".into()), write: true, ai_lines: None, human_lines: None }));
                }
            }
        }
        log.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    }
    let logs = with_reading(&mut Rng::new(2), logs);
    let events: usize = logs.iter().map(Vec::len).sum();
    let started = Instant::now();
    let out = run(&logs);
    let took = started.elapsed();
    println!("{events} events, {} credits, {took:?}", out.len());
    check_shape(&out, 3).unwrap();
    assert!(cfg!(debug_assertions) || took.as_secs_f64() < 5.0, "{took:?}");
}

/// Logs with neither `screen_text` nor `back` count exactly as they did before the rule read those kinds: the digest was
/// taken from the rule as it was then. Fixed seeds, whatever the environment says.
/// `window_kind` is for hints and labels: no total and no agent turn may come out differently with it in the log.
#[test]
fn window_kinds_change_no_total_and_no_agent_turn() {
    const CATEGORIES: [Option<Category>; 5] = [None, Some(Category::Video), Some(Category::Chat), Some(Category::CodeReview), Some(Category::Unknown)];
    property("window kinds", FULL, 200, |rng, logs| {
        let mut with = logs.clone();
        for log in &mut with {
            let Some(span) = span(&vec![log.clone()]) else { continue };
            let mut extra = Vec::new();
            for e in log.iter() {
                // Right after what ends one, where the tracker writes it, and at any other time, before and after the log too.
                if matches!(e.kind, Kind::Focus { .. } | Kind::Idle {}) && rng.chance(0.7) || rng.chance(0.1) {
                    let at = if rng.chance(0.5) { e.ts } else { rng.range(span.0 - 7200.0, span.1 + 7200.0) };
                    let category = CATEGORIES[rng.below(CATEGORIES.len())];
                    extra.push(Event::new(at, None, Kind::WindowKind { category }));
                }
            }
            log.extend(extra);
            log.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        }
        if run(&logs) != run(&with) {
            return Err("parallax_1 differs".into());
        }
        for (plain, noted) in logs.iter().zip(&with) {
            if agent_turns(plain) != agent_turns(noted) {
                return Err("agent turns differ".into());
            }
            for name in ["v1", "v3", "v4", "v5", "v6", "v7", "v8", "v9", "v10", "v11", "parallax_1"] {
                let rule = Rule::parse(name).expect("a rule");
                let total = |log: &[Event]| total_credit_secs(&rule.apply(log));
                if total(plain) != total(noted) {
                    return Err(format!("{name} totals {} without and {} with", total(plain), total(noted)));
                }
            }
        }
        Ok(())
    });
}

#[test]
fn logs_without_screen_reading_count_as_before() {
    let mut all = blake3::Hasher::new();
    for (p, n) in [(FULL, 300u64), (Profile { hostile: true, ..FULL }, 100), (Profile { hostile: true, wild: true, ..FULL }, 100), (Profile::CLEAN, 100)] {
        for s in 0..n {
            let mut rng = Rng::new(0xA5_0000 + s);
            all.update(format!("{:?}", run(&computers(&mut rng, p))).as_bytes());
        }
    }
    assert_eq!(all.finalize().to_hex().to_string(), "ed1e82dee6425159a91e68d4eb3acf6c797217e1ed001317a3520416302cbf6c");
}

/// What the properties above would miss: that the added events count for something at all, that taking them out again
/// gives the old count, and that text nobody can read changes nothing.
#[test]
fn screen_reading_adds_to_the_logs_it_is_in() {
    let total = |out: &[(usize, Credit)]| out.iter().map(|(_, c)| c.end - c.start).sum::<f64>();
    let (mut added, mut stretches) = (0.0, 0);
    for seed in 0..cases(200) as u64 {
        let logs = computers(&mut Rng::new(seed), FULL);
        let read = with_reading(&mut Rng::new(seed ^ 0x5EED), logs.clone());
        let plain: Logs = read
            .iter()
            .map(|l| l.iter().filter(|e| !matches!(e.kind, Kind::ScreenText { .. } | Kind::Back { .. })).cloned().collect())
            .collect();
        let empty: Logs = read
            .iter()
            .map(|l| {
                let mut l = l.clone();
                l.retain(|e| !matches!(e.kind, Kind::Back { .. }));
                l.iter_mut().for_each(|e| {
                    if let Kind::ScreenText { blocks, .. } = &mut e.kind {
                        blocks.clear();
                    }
                });
                l
            })
            .collect();
        assert_eq!(run(&empty), run(&plain), "seed {seed}");
        let gain = total(&run(&read)) - total(&run(&plain));
        added += gain.max(0.0);
        stretches += usize::from(gain > 1.0);
    }
    assert!(added > 2_000.0 && stretches > 20, "only {added} s added in {stretches} logs");
}

/// `window_kind` events, wherever they fall and whatever project they name, change no credit. What `window_time` then
/// reads from that credit never exceeds it.
#[test]
fn window_kinds_change_no_total() {
    use Category::*;
    let kinds = [Some(Video), Some(Social), Some(Game), Some(Chat), Some(Design), Some(Mail), Some(Unknown), None];
    let mut seen = 0.0;
    // And the labels the person's own rules choose, for made-up programs of any name.
    let all = ["video", "social", "game", "chat", "debugging", "code_review", "deploying", "planning", "design", "meeting", "mail"];
    let rules: Vec<_> = all
        .iter()
        .map(|label| window_rules::Rule {
            kind: window_rules::Match::Program,
            name: format!("app-{label}"),
            label: window_rules::label(label).expect("a label"),
        })
        .collect();
    property("window kinds", FULL, 200, |rng, logs| {
        let by_rule = |rng: &mut Rng| window_rules::for_program(&rules, &format!("app-{}", rng.pick(&all)), "");
        let with: Logs = logs
            .iter()
            .map(|log| {
                let mut out = Vec::new();
                for e in log {
                    if rng.chance(0.3) {
                        let at = if rng.chance(0.5) { e.ts } else { e.ts + rng.range(-90.0, 90.0) };
                        let project = if rng.chance(0.2) { Some("only-here".to_string()) } else { e.project.clone() };
                        let category = if rng.chance(0.5) { by_rule(rng) } else { rng.pick(&kinds) };
                        out.push(Event::new(at, project, Kind::WindowKind { category }));
                    }
                    out.push(e.clone());
                }
                out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
                out
            })
            .collect();
        let (plain, credit) = (run(&logs), run(&with));
        if plain != credit {
            return Err("window kinds changed the credit".into());
        }
        let counted: Vec<Vec<Counted>> = (0..with.len())
            .map(|d| {
                let of = credit.iter().filter(|(i, _)| *i == d);
                of.map(|(_, c)| Counted { start: c.start, end: c.end, project: c.project.clone() }).collect()
            })
            .collect();
        let computers: Vec<Computer> = with.iter().zip(&counted).map(|(events, counted)| Computer { events, counted }).collect();
        let time = window_time(&computers, (f64::MIN, f64::MAX));
        let total: f64 = credit.iter().map(|(_, c)| c.end - c.start).sum();
        let by: f64 = time.by.values().sum();
        seen += by;
        if (time.counted - total).abs() > 1e-3 || time.known > time.counted + 1e-3 || by > time.known + 1e-3 {
            return Err(format!("{time:?} of {total}"));
        }
        Ok(())
    });
    assert!(seen > 10_000.0, "only {seen} s had a category");
}
