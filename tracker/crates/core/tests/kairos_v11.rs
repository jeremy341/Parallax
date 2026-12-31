//! credit_v11: what it takes from Kairos's current rule and what it keeps of Parallax's own.
//! The cases marked "Kairos" are adapted from crates/core/tests/credit.rs in
//! https://github.com/hackclub/kairos at 7c5c88797e601d613f35d4344474afab9f846c59 (0.1.63), AGPL-3.0; see NOTICE.md.
#[allow(dead_code)]
mod propgen;

use parallax_core::credit::{credit_v10, credit_v11, credit_v11_with, credit_v9, unsettled_labels, Credit, CreditClass, Rule, V6Params, FILL_SECS, HERE_CARRY_SECS, PAUSE_MAX_SECS, TURN_MAX_SECS};
use parallax_core::event::{input_bits, App, Ask, Class, Event, Kind};
use propgen::{measure, meet, norm, run_cases, Iv, Profile};

const H: f64 = 3600.0;
const TRACKING_OFF: f64 = 253_402_300_799.0;

fn ev(ts: f64, project: Option<&str>, kind: Kind) -> Event {
    Event::new(ts, project.map(str::to_string), kind)
}

fn focus(ts: f64, class: Class, project: Option<&str>) -> Event {
    ev(ts, project, Kind::Focus { class, app: None })
}

fn present_with(ts: f64, bits: &str) -> Event {
    ev(ts, None, Kind::Present { input: Some(bits.into()) })
}

fn busy(ts: f64) -> Event {
    present_with(ts, &"f".repeat(15))
}

fn minutes(from: f64, n: u32) -> impl Iterator<Item = Event> {
    (1..=n).map(move |m| busy(from + 60.0 * f64::from(m)))
}

fn active(from: f64, n: u32) -> Vec<f64> {
    (0..n).map(|i| from + f64::from(i) + 0.5).collect()
}

fn prompt(ts: f64, session: &str, project: Option<&str>, words: usize, via: Option<App>) -> Event {
    ev(ts, project, Kind::Prompt { words, pasted: false, model: None, session: session.into(), shape: None, version: None, via })
}

fn prompt_in(ts: f64, session: &str, project: Option<&str>) -> Event {
    prompt(ts, session, project, 20, None)
}

fn start_in(ts: f64, session: &str, project: Option<&str>) -> Event {
    ev(ts, project, Kind::AgentStart { session: session.into() })
}

fn edit_in(ts: f64, session: &str, project: Option<&str>) -> Event {
    ev(ts, project, Kind::AgentEdit { session: session.into(), path: "src/main.rs".into(), added: 3, removed: 1 })
}

fn reply_of(ts: f64, session: &str, project: Option<&str>, reply_words: usize) -> Event {
    ev(ts, project, Kind::ReplyDone { session: session.into(), reply_words, tools: 0, files_changed: 0, model: None })
}

fn pause(ts: f64, until: f64) -> Event {
    ev(ts, None, Kind::Pause { until })
}

fn resume(ts: f64) -> Event {
    ev(ts, None, Kind::Resume {})
}

fn in_order(mut events: Vec<Event>) -> Vec<Event> {
    events.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    events
}

fn total(c: &[Credit]) -> f64 {
    c.iter().map(|c| c.end - c.start).sum()
}

fn secs_by(c: &[Credit], class: CreditClass, project: Option<&str>) -> f64 {
    c.iter().filter(|c| c.class == class && c.project.as_deref() == project).map(|c| c.end - c.start).sum()
}

fn secs_in(c: &[Credit], class: CreditClass, lo: f64, hi: f64) -> f64 {
    c.iter().filter(|c| c.class == class).map(|c| (c.end.min(hi) - c.start.max(lo)).max(0.0)).sum()
}

fn between(c: &[Credit], lo: f64, hi: f64) -> f64 {
    c.iter().map(|c| (c.end.min(hi) - c.start.max(lo)).max(0.0)).sum()
}

#[test]
fn v11_is_selectable_by_name() {
    assert_eq!((Rule::parse("v11"), Rule::parse("credit_v11"), Rule::V11.name()), (Some(Rule::V11), Some(Rule::V11), "credit_v11"));
    let events = in_an_agent_terminal(0.0, None, 100);
    assert_eq!(Rule::V11.apply(&events), credit_v11(&events));
    assert_eq!(credit_v11_with(&events, &V6Params::default()), credit_v11(&events));
}

// --- Kairos: agent windows and waiting ---

// Kairos credit_v10. A terminal in front, half a minute of typing, then the agent works while the person stays present
// without touching anything.
#[test]
fn watching_the_agent_from_a_terminal_earns_only_the_wait() {
    let quiet = "0".repeat(15);
    for project in [Some("o/r"), None] {
        let events = vec![
            focus(0.0, Class::Terminal, Some("o/r")),
            present_with(60.0, &input_bits(60.0, &active(0.0, 30))),
            prompt_in(30.0, "s", project),
            present_with(120.0, &quiet),
            present_with(180.0, &quiet),
            reply_of(600.0, "s", project, 0),
        ];
        let events = in_order(events);
        assert_eq!(secs_by(&credit_v9(&events), CreditClass::Terminal, Some("o/r")), 180.0);
        assert_eq!(secs_by(&credit_v11(&events), CreditClass::Terminal, Some("o/r")), 60.0);
        let mut later = events.clone();
        later.push(present_with(240.0, &input_bits(240.0, &active(200.0, 2))));
        assert_eq!(secs_by(&credit_v11(&in_order(later)), CreditClass::Terminal, Some("o/r")), 92.0, "and half a minute after a key press during the turn");
    }
}

// Kairos credit_v10.
#[test]
fn one_reply_is_read_for_at_most_twenty_minutes() {
    let mut events = vec![focus(0.0, Class::AgentTerminal, Some("o/r")), prompt_in(50.0, "s", Some("o/r")), reply_of(60.0, "s", Some("o/r"), 10_000)];
    events.extend(minutes(0.0, 50));
    let events = in_order(events);
    assert!(secs_by(&credit_v9(&events), CreditClass::Reading, Some("o/r")) > 2600.0);
    assert_eq!(secs_by(&credit_v11(&events), CreditClass::Reading, Some("o/r")), 1200.0);
}

// Kairos credit_v12. An agent started in the home folder runs while the person scrolls o/r in their editor.
#[test]
fn an_agent_started_outside_the_project_gates_its_editor_time() {
    let mut events = vec![focus(0.0, Class::Editor, Some("o/r")), prompt_in(30.0, "home", None), reply_of(600.0, "home", None, 0)];
    events.extend(minutes(0.0, 10));
    let events = in_order(events);
    assert_eq!(secs_in(&credit_v9(&events), CreditClass::Editing, 30.0, 600.0), 570.0);
    assert_eq!(secs_in(&credit_v11(&events), CreditClass::Editing, 30.0, 600.0), 0.0, "scrolling while it works is watching");
    let mut saved = events.clone();
    let save = Kind::Heartbeat { at: 200.0, editor: Some("vscode".into()), language: None, category: None, path: Some("a.rs".into()), write: true, ai_lines: None, human_lines: None };
    saved.push(ev(200.0, Some("o/r"), save));
    assert_eq!(secs_in(&credit_v11(&in_order(saved)), CreditClass::Editing, 30.0, 600.0), 240.0, "a save of their own vouches for two minutes either side");
}

#[test]
fn an_agent_working_alone_earns_nothing() {
    let agent = [prompt_in(0.0, "s", Some("o/r")), start_in(1.0, "s", Some("o/r")), edit_in(300.0, "s", Some("o/r")), reply_of(3600.0, "s", Some("o/r"), 5000)];
    assert!(credit_v11(&agent).is_empty(), "no one present");
    // Someone present for the hour with the agent's window in front and no input after the prompt.
    let mut watched = agent.to_vec();
    watched.push(focus(-60.0, Class::AgentTerminal, Some("o/r")));
    watched.extend((0..60).map(|m| present_with(60.0 * f64::from(m), &"0".repeat(15))));
    assert_eq!(total(&credit_v11(&in_order(watched))), 0.0);
}

// Input in an agent window past what was typed and read is what credit_v10 counts and credit_v11 doesn't.
#[test]
fn input_in_an_agent_window_earns_the_prompt_and_the_reply_only() {
    let mut events = vec![focus(0.0, Class::AgentTerminal, Some("o/r")), prompt(1200.0, "s", Some("o/r"), 35, None)];
    events.extend(minutes(0.0, 20));
    let events = in_order(events);
    assert_eq!(total(&credit_v10(&events)), 1200.0);
    assert_eq!((total(&credit_v11(&events)), secs_by(&credit_v11(&events), CreditClass::Typing, Some("o/r"))), (60.0, 60.0), "35 words at 35 wpm");
}

// --- Kairos: a reply that follows another ---

// Kairos credit_v14. A prompt at 100, the reply to it at 200, then the agent's answer to a background command at 400.
fn woken_again(words: usize) -> Vec<Event> {
    let mut events = vec![focus(0.0, Class::AgentTerminal, Some("o/r"))];
    events.extend((1..=20).map(|m| ev(60.0 * f64::from(m), None, Kind::Present { input: None })));
    events.extend([prompt_in(100.0, "w", Some("o/r")), start_in(105.0, "w", Some("o/r")), reply_of(200.0, "w", Some("o/r"), 20)]);
    events.extend([start_in(390.0, "w", Some("o/r")), reply_of(400.0, "w", Some("o/r"), words)]);
    in_order(events)
}

#[test]
fn a_reply_after_a_wake_up_earns_its_words_and_no_think_budget() {
    let events = woken_again(230);
    let reading = |c: &[Credit], lo: f64, hi: f64| secs_in(c, CreditClass::Reading, lo, hi);
    let (old, new) = (credit_v9(&events), credit_v11(&events));
    assert_eq!((reading(&old, 400.0, 1e9), reading(&new, 400.0, 1e9)), (180.0, 60.0));
    assert_eq!(reading(&new, 0.0, 400.0), reading(&old, 0.0, 400.0), "the reply to the prompt keeps its budget");

    let mut again = woken_again(0);
    again.extend([reply_of(500.0, "w", Some("o/r"), 0), prompt_in(700.0, "w", Some("o/r")), reply_of(800.0, "w", Some("o/r"), 0)]);
    let again = in_order(again);
    let (old, new) = (credit_v9(&again), credit_v11(&again));
    assert_eq!(reading(&new, 400.0, 700.0), 0.0);
    assert_eq!(reading(&new, 800.0, 1e9), reading(&old, 800.0, 1e9), "the reply to the next prompt has its budget again");
}

#[test]
fn a_reply_long_after_the_last_one_keeps_its_think_budget() {
    let late = 20.0 + TURN_MAX_SECS + 100.0;
    let mut events = vec![focus(0.0, Class::AgentTerminal, Some("o/r")), prompt_in(10.0, "w", Some("o/r")), reply_of(20.0, "w", Some("o/r"), 0), reply_of(late, "w", Some("o/r"), 0)];
    events.extend(minutes(0.0, (late / 60.0) as u32 + 5));
    let events = in_order(events);
    assert_eq!(secs_in(&credit_v11(&events), CreditClass::Reading, late, 1e9), 120.0);
}

// --- Kairos: labels from the agent's edits ---

// Kairos credit_v11. An agent terminal in front for ten minutes and a prompt and its reply from a folder that is no project.
fn from_a_parent_folder(edits: &[(f64, &str)]) -> Vec<Event> {
    let mut events = vec![focus(0.0, Class::AgentTerminal, None), prompt_in(100.0, "s", None), start_in(105.0, "s", None), reply_of(200.0, "s", None, 100)];
    events.extend(minutes(0.0, 10));
    events.extend(edits.iter().map(|&(ts, project)| edit_in(ts, "s", Some(project))));
    in_order(events)
}

#[test]
fn an_agent_started_in_a_parent_folder_gets_the_repo_it_edits() {
    let events = from_a_parent_folder(&[(150.0, "ada/snake"), (160.0, "ada/snake")]);
    let (old, new) = (credit_v9(&events), credit_v11(&events));
    let of = |c: &[Credit], p: Option<&str>| (secs_by(c, CreditClass::Typing, p), secs_by(c, CreditClass::Reading, p));
    assert!(of(&old, None).0 > 0.0 && of(&old, None).1 > 0.0, "{old:?}");
    assert_eq!((of(&new, Some("ada/snake")), of(&new, None)), (of(&old, None), (0.0, 0.0)), "{new:?}");
    assert_eq!(total(&old), total(&new), "a label moves time, it adds none");
}

#[test]
fn a_turn_that_edits_two_repos_stays_blank_and_a_named_event_keeps_its_project() {
    let two = from_a_parent_folder(&[(150.0, "ada/snake"), (160.0, "ada/pong")]);
    assert_eq!(credit_v11(&two), credit_v9(&two));
    let mut named = from_a_parent_folder(&[(150.0, "ada/snake")]);
    for e in named.iter_mut().filter(|e| matches!(e.kind, Kind::Prompt { .. } | Kind::AgentStart { .. } | Kind::ReplyDone { .. })) {
        e.project = Some("ada/other".into());
    }
    named[0].project = Some("ada/other".into());
    assert!(credit_v11(&named).iter().all(|c| c.project.as_deref() == Some("ada/other")));
}

#[test]
fn edits_further_away_than_fill_secs_do_not_label_a_turn() {
    // The labeled turn ends at the session's next prompt and holds no edit of its own.
    let label = |edit: f64| {
        let t = 10.0 * H;
        let mut events = vec![focus(t - 100.0, Class::AgentTerminal, None), prompt_in(t, "s", None), prompt_in(t + 100.0, "s", Some("ada/named")), edit_in(edit, "s", Some("ada/snake"))];
        events.extend(minutes(t - 100.0, 3));
        secs_by(&credit_v11(&in_order(events)), CreditClass::Typing, Some("ada/snake")) > 0.0
    };
    assert!(label(10.0 * H - FILL_SECS + 60.0) && label(10.0 * H + FILL_SECS - 60.0));
    assert!(!label(10.0 * H - FILL_SECS - 60.0) && !label(10.0 * H + FILL_SECS + 60.0));
}

// The server goes back to the earliest label a late event can change.
#[test]
fn says_which_labels_a_late_event_can_change() {
    let events = [
        prompt_in(0.0, "s", None),
        prompt_in(H, "s", None),
        start_in(H + 5.0, "s", None),
        prompt_in(9.0 * H, "s", Some("ada/named")),
        prompt_in(20.0 * H, "t", None),
        prompt_in(20.5 * H, "t", None),
    ];
    let reach = 1800.0;
    assert_eq!(unsettled_labels(&events, 5.0 * H), H - reach, "an edit at 5h is within FILL_SECS of the prompt at 1h, not of the one at 0, whose turn ended at 1h");
    assert_eq!(unsettled_labels(&events, 6.0 * H), f64::INFINITY, "everything before is settled, and the named prompt has a project");
    assert_eq!(unsettled_labels(&events, 20.25 * H), 20.0 * H - reach, "a turn open at the new events");
}

// --- Kairos: a prompt typed in an agent terminal that shows no project ---

// Kairos credit_v16. An agent terminal in front from `t0` showing `shows`, input every second for `typing` seconds, then a
// 35 word prompt for o/r whose log names no app, and a 230 word reply 100 s later.
fn in_an_agent_terminal(t0: f64, shows: Option<&str>, typing: u32) -> Vec<Event> {
    let mut events = vec![focus(t0, Class::AgentTerminal, shows)];
    let inputs = active(t0, typing);
    events.extend((1..=10).map(|m| t0 + 60.0 * f64::from(m)).map(|t| present_with(t, &input_bits(t, &inputs))));
    events.push(prompt(t0 + 100.0, "cli", Some("o/r"), 35, None));
    events.push(reply_of(t0 + 200.0, "cli", Some("o/r"), 230));
    in_order(events)
}

fn typed_and_read(c: &[Credit]) -> (f64, f64) {
    (secs_by(c, CreditClass::Typing, Some("o/r")), secs_by(c, CreditClass::Reading, Some("o/r")))
}

#[test]
fn a_prompt_typed_in_an_agent_terminal_that_shows_no_project_fits_it() {
    let events = in_an_agent_terminal(0.0, None, 100);
    assert_eq!(typed_and_read(&credit_v9(&events)), (0.0, 0.0));
    assert_eq!(typed_and_read(&credit_v11(&events)), (60.0, 180.0), "35 words at 35 wpm; 230 words at 230 wpm and 120 s to think");
}

#[test]
fn it_needs_that_terminal_in_front_with_input_just_before_the_prompt() {
    let nothing = |events: &[Event], why: &str| assert_eq!(typed_and_read(&credit_v11(events)), (0.0, 0.0), "{why}");
    nothing(&in_an_agent_terminal(0.0, Some("x/y"), 100), "the terminal shows another project");
    nothing(&in_an_agent_terminal(0.0, None, 90), "no input in the 5 s before: sent from elsewhere");
    let mut plain = in_an_agent_terminal(0.0, None, 100);
    plain[0] = focus(0.0, Class::Terminal, None);
    nothing(&plain, "not an agent terminal");
    let mut app = in_an_agent_terminal(0.0, None, 100);
    for e in &mut app {
        if let Kind::Prompt { via, .. } = &mut e.kind {
            *via = Some(App::CodexApp);
        }
    }
    nothing(&app, "its log says it was typed in an app");
}

#[test]
fn a_reply_and_an_answer_fit_that_terminal_for_an_hour_after_the_prompt() {
    let mut events = in_an_agent_terminal(0.0, None, 100);
    events.push(ev(530.0, Some("o/r"), Kind::Answered { session: "cli".into(), asked: 500.0, why: Ask::Question, shown_words: 46, answer_words: 0 }));
    assert_eq!(secs_in(&credit_v11(&events), CreditClass::Reading, 500.0, 530.0), 30.0);

    let late = |reply: f64| {
        let mut events = in_an_agent_terminal(0.0, None, 100);
        events.retain(|e| !matches!(e.kind, Kind::ReplyDone { .. }));
        events.extend((11..=80).map(|m| ev(60.0 * f64::from(m), None, Kind::Present { input: None })));
        events.push(reply_of(reply, "cli", Some("o/r"), 230));
        secs_by(&credit_v11(&in_order(events)), CreditClass::Reading, Some("o/r"))
    };
    assert_eq!((late(100.0 + HERE_CARRY_SECS), late(101.0 + HERE_CARRY_SECS)), (180.0, 0.0));
}

#[test]
fn a_reply_whose_project_the_terminal_fits_is_read_first() {
    let mut events = in_an_agent_terminal(0.0, None, 100);
    events.push(reply_of(200.0, "home", None, 230));
    let c = credit_v11(&in_order(events));
    assert_eq!(secs_in(&c, CreditClass::Reading, 200.0, 380.0), 180.0);
    assert!(c.iter().filter(|c| c.class == CreditClass::Reading && c.start < 380.0).all(|c| c.project.is_none()));
    assert_eq!(secs_by(&c, CreditClass::Reading, Some("o/r")), 180.0, "then the one typed there");
}

// --- Parallax: pauses and tracking off ---

// A plain terminal in front with input every second for `mins` minutes from 0.
fn at_work(mins: u32, marks: Vec<Event>) -> Vec<Event> {
    let mut events = vec![focus(0.0, Class::Terminal, Some("o/r"))];
    events.extend(minutes(0.0, mins));
    events.extend(marks);
    in_order(events)
}

#[test]
fn shortening_a_pause_gives_back_the_time_after_its_new_deadline() {
    // Paused for two hours, then changed at ten minutes to half an hour.
    let events = at_work(120, vec![pause(300.0, 300.0 + 2.0 * H), pause(600.0, 2400.0)]);
    let v11 = credit_v11(&events);
    assert_eq!(between(&v11, 300.0, 2400.0), 0.0, "still paused until the new deadline");
    assert_eq!(between(&v11, 2400.0, 7200.0), 4800.0);
    assert_eq!(total(&v11), 300.0 + 4800.0);
    for old in [Rule::V9, Rule::V10] {
        assert_eq!(total(&old.apply(&events)), 300.0, "{}: discarded until the old deadline", old.name());
    }
}

#[test]
fn lengthening_and_resuming_a_pause_hold() {
    let longer = at_work(120, vec![pause(300.0, 600.0), pause(400.0, 3600.0)]);
    assert_eq!((between(&credit_v11(&longer), 300.0, 3600.0), total(&credit_v11(&longer))), (0.0, 300.0 + 3600.0));
    let resumed = at_work(120, vec![pause(300.0, 7200.0), pause(600.0, 5000.0), resume(900.0)]);
    assert_eq!((between(&credit_v11(&resumed), 300.0, 900.0), total(&credit_v11(&resumed))), (0.0, 300.0 + 6300.0), "a resume ends every pause before it");
    let gone = at_work(120, vec![pause(300.0, 600.0), pause(1200.0, 1800.0)]);
    assert_eq!(total(&credit_v11(&gone)), 7200.0 - 300.0 - 600.0, "a pause that ended stays ended");
}

#[test]
fn a_pause_that_was_already_over_when_written_changes_nothing() {
    for until in [700.0, 100.0, f64::NAN, f64::NEG_INFINITY] {
        let events = at_work(60, vec![pause(300.0, 1800.0), pause(700.0, until)]);
        assert_eq!(total(&credit_v11(&events)), 3600.0 - 1500.0, "{until}");
    }
}

#[test]
fn tracking_off_holds_until_it_is_on_again() {
    let on = 48.0 * H;
    let mut events = vec![focus(0.0, Class::Terminal, Some("o/r")), pause(60.0, TRACKING_OFF), resume(on)];
    events.extend(minutes(0.0, 49 * 60));
    let events = in_order(events);
    let v11 = credit_v11(&events);
    assert_eq!((between(&v11, 60.0, on), total(&v11)), (0.0, 60.0 + H));
    // Any other pause ends a day and an hour after it began even with no resume.
    let mut lost = vec![focus(0.0, Class::Terminal, Some("o/r")), pause(60.0, 10.0 * 86400.0)];
    lost.extend(minutes(0.0, 27 * 60));
    let lost = credit_v11(&in_order(lost));
    assert_eq!((between(&lost, 60.0, 60.0 + PAUSE_MAX_SECS), total(&lost)), (0.0, 60.0 + 2.0 * H - 60.0));
}

#[test]
fn a_clock_set_back_does_not_part_a_pause_from_its_resume() {
    let mut events = vec![focus(0.0, Class::Terminal, Some("o/r")), pause(10_000.0, TRACKING_OFF), resume(100.0)];
    events.extend(minutes(120.0, 300));
    assert_eq!(total(&credit_v11(&events)), 300.0 * 60.0);
}

const PAUSED: Profile = Profile {
    events: 150,
    gaps_of_days: true,
    crashed_turns: true,
    long_turns: true,
    projectless_replies: true,
    queued_heartbeats: true,
    long_pauses: true,
    hostile: false,
    wild: false,
    parent_folder: true,
};

// On random logs credit stays inside presence and outside every pause, and no second is credited twice.
#[test]
fn nothing_is_credited_while_paused_away_or_twice() {
    let checked = run_cases("v11_pauses", 400, 400, PAUSED, |events, _| {
        let ev = in_order(events.to_vec());
        let mut paused: Vec<Iv> = Vec::new();
        for (i, e) in ev.iter().enumerate() {
            let Kind::Pause { until } = e.kind else { continue };
            let next = ev[i + 1..].iter().find(|n| matches!(n.kind, Kind::Resume {}) || matches!(n.kind, Kind::Pause { until } if until > n.ts)).map_or(f64::INFINITY, |n| n.ts);
            let end = until.min(e.ts + PAUSE_MAX_SECS).min(next);
            if end > e.ts {
                paused.push((e.ts, end));
            }
        }
        let present = norm(ev.iter().filter(|e| matches!(e.kind, Kind::Present { .. })).map(|e| (e.ts - 60.0, e.ts)).collect());
        let c = credit_v11(&ev);
        let all = norm(c.iter().map(|c| (c.start, c.end)).collect());
        let direct = norm(c.iter().filter(|c| !matches!(c.class, CreditClass::Bridge | CreditClass::Trip)).map(|c| (c.start, c.end)).collect());
        if measure(&meet(&all, &norm(paused))) > 1e-3 {
            return Err("credit while paused".into());
        }
        if measure(&direct) - measure(&meet(&direct, &present)) > 1e-3 {
            return Err("credit away from the computer".into());
        }
        if (total(&c) - measure(&all)).abs() > 1e-3 {
            return Err("a second credited twice".into());
        }
        Ok(())
    });
    checked.unwrap_or_else(|why| panic!("{why}"));
}

// --- T3 Code named on prompts and windows ---

// Input for 100 s in a `class` window showing `shows`, then a 35 word prompt for o/r and a 230 word reply read there.
// `named` is how a build that knows T3 Code writes it down: the window's app and the prompt's `via`.
fn around_t3(class: Class, shows: Option<&str>, named: bool) -> Vec<Event> {
    let app = (named && class == Class::AgentApp).then_some(App::T3Code);
    let mut events = vec![ev(0.0, shows, Kind::Focus { class, app })];
    let inputs = active(0.0, 100);
    events.extend((1..=10).map(|m| 60.0 * f64::from(m)).map(|t| present_with(t, &input_bits(t, &inputs))));
    events.push(prompt(100.0, "t3", Some("o/r"), 35, named.then_some(App::T3Code)));
    events.push(reply_of(200.0, "t3", Some("o/r"), 230));
    events.push(ev(530.0, Some("o/r"), Kind::Answered { session: "t3".into(), asked: 500.0, why: Ask::Question, shown_words: 46, answer_words: 0 }));
    in_order(events)
}

#[test]
fn a_t3_window_that_shows_the_prompts_project_counts_as_before() {
    let (before, after) = (around_t3(Class::AgentApp, Some("o/r"), false), around_t3(Class::AgentApp, Some("o/r"), true));
    assert_eq!(credit_v11(&after), credit_v11(&before));
    assert_eq!(credit_v9(&after), credit_v9(&before));
    assert_eq!(typed_and_read(&credit_v11(&after)).0, 60.0);
}

#[test]
fn a_t3_window_showing_another_project_or_none_now_fits_what_was_typed_in_it() {
    for shows in [None, Some("x/y")] {
        assert_eq!(typed_and_read(&credit_v11(&around_t3(Class::AgentApp, shows, false))), (0.0, 0.0), "{shows:?}");
        assert_eq!(typed_and_read(&credit_v11(&around_t3(Class::AgentApp, shows, true))), (60.0, 210.0), "{shows:?}");
    }
}

#[test]
fn a_t3_prompt_no_longer_fits_an_agent_terminal_that_shows_no_project() {
    assert_eq!(typed_and_read(&credit_v11(&around_t3(Class::AgentTerminal, None, false))), (60.0, 210.0));
    assert_eq!(typed_and_read(&credit_v11(&around_t3(Class::AgentTerminal, None, true))), (0.0, 0.0));
}

// The T3 window shows x/y, whose reply came from a command line, while a reply to a prompt typed in T3 Code waits too.
#[test]
fn a_reply_typed_in_t3_code_is_now_read_before_the_one_the_window_shows() {
    let events = |named: bool| {
        let mut events = around_t3(Class::AgentApp, Some("x/y"), named);
        events.retain(|e| !matches!(e.kind, Kind::Answered { .. }));
        events.push(prompt(150.0, "other", Some("x/y"), 1, None));
        events.push(reply_of(199.0, "other", Some("x/y"), 230));
        in_order(events)
    };
    let first = |named: bool| credit_v11(&events(named)).into_iter().filter(|c| c.class == CreditClass::Reading && c.start <= 200.5 && c.end > 200.5).next().and_then(|c| c.project);
    assert_eq!(first(false).as_deref(), Some("x/y"));
    assert_eq!(first(true).as_deref(), Some("o/r"));
}
