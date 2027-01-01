//! parallax_1 (docs/parallax-1.md). The first tests are the scenario table, each with credit_v11's value beside it.

use parallax_core::credit::{credit_v11, total_credit_secs, Credit, CreditClass, Rule};
use parallax_core::event::{App, Ask, Class, Event, Kind};
use parallax_core::parallax1::parallax_1;
use parallax_core::union;

const T0: f64 = 1_800_000_000.0;
const ALL: &str = "fffffffffffffff";

fn ev(t: f64, project: Option<&str>, kind: Kind) -> Event {
    Event::new(T0 + t, project.map(str::to_string), kind)
}

fn mask(t: f64, bits: &str) -> Event {
    ev(t, None, Kind::Present { input: Some(bits.into()) })
}

/// Input every second of each minute that ends in (from, to].
fn present(from: u32, to: u32) -> Vec<Event> {
    (from / 60 + 1..=to / 60).map(|m| mask((m * 60) as f64, ALL)).collect()
}

/// The person is there without any input.
fn idle_hands(from: u32, to: u32) -> Vec<Event> {
    (from / 60 + 1..=to / 60).map(|m| mask((m * 60) as f64, "000000000000000")).collect()
}

/// Input in [from, to) of one minute that ends at `end`.
fn seconds(end: u32, from: u32, to: u32) -> Event {
    let start = end - 60;
    let mut bits = 0u64;
    for i in 0..60 {
        if start + i >= from && start + i < to {
            bits |= 1 << i;
        }
    }
    mask(end as f64, &format!("{bits:015x}"))
}

fn window(t: f64, class: Class, project: Option<&str>) -> Event {
    ev(t, project, Kind::Focus { class, app: None })
}

fn app_window(t: f64, project: Option<&str>, app: App) -> Event {
    ev(t, project, Kind::Focus { class: Class::AgentApp, app: Some(app) })
}

fn prompt_of(t: f64, project: Option<&str>, session: &str, words: usize, pasted: bool, via: Option<App>) -> Event {
    ev(t, project, Kind::Prompt { words, pasted, model: None, session: session.into(), shape: None, version: None, via })
}

/// 150 words typed in a command line agent: 4m17.
fn prompt(t: f64, p: &str, s: &str) -> Event {
    prompt_of(t, Some(p), s, 150, false, None)
}

/// 150 words the T3 Code log says a person typed there.
fn t3_prompt(t: f64, p: &str, s: &str) -> Event {
    prompt_of(t, Some(p), s, 150, false, Some(App::T3Code))
}

/// 400 words: 1m44 of reading.
fn reply(t: f64, p: &str, s: &str) -> Event {
    ev(t, Some(p), Kind::ReplyDone { session: s.into(), reply_words: 400, tools: 20, files_changed: 3, model: None })
}

fn start(t: f64, p: Option<&str>, s: &str) -> Event {
    ev(t, p, Kind::AgentStart { session: s.into() })
}

fn idle(t: f64) -> Event {
    ev(t, None, Kind::Idle {})
}

fn sorted(mut e: Vec<Event>) -> Vec<Event> {
    e.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    e
}

fn p1(devices: &[Vec<Event>]) -> Vec<(usize, Credit)> {
    let devices: Vec<Vec<Event>> = devices.iter().map(|d| sorted(d.clone())).collect();
    let slices: Vec<&[Event]> = devices.iter().map(Vec::as_slice).collect();
    let out = parallax_1(&slices);
    for pair in out.windows(2) {
        assert!(pair[0].1.end <= pair[1].1.start + 1e-6, "overlap or out of order: {pair:?}");
    }
    assert!(out.iter().all(|(d, c)| *d < slices.len() && c.end > c.start && c.project.is_some()), "{out:?}");
    out
}

fn secs(credits: &[(usize, Credit)]) -> f64 {
    credits.iter().map(|(_, c)| c.end - c.start).sum()
}

/// Seconds of one project, class or computer.
fn of(out: &[(usize, Credit)], project: &str) -> f64 {
    out.iter().filter(|(_, c)| c.project.as_deref() == Some(project)).map(|(_, c)| c.end - c.start).sum()
}

fn class(out: &[(usize, Credit)], class: CreditClass) -> f64 {
    out.iter().filter(|(_, c)| c.class == class).map(|(_, c)| c.end - c.start).sum()
}

fn on(out: &[(usize, Credit)], device: usize) -> f64 {
    out.iter().filter(|(d, _)| *d == device).map(|(_, c)| c.end - c.start).sum()
}

/// What the server stores: each computer's credit_v11, joined.
fn v11(devices: &[Vec<Event>]) -> f64 {
    let spans = devices.iter().flat_map(|d| credit_v11(&sorted(d.clone()))).map(|c| (c.start, c.end));
    total_credit_secs(&union(spans.collect()).into_iter().map(|(start, end)| Credit { start, end, project: None, class: CreditClass::Bridge }).collect::<Vec<_>>())
}

#[track_caller]
fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 0.75, "got {got:.2} s, want {want:.2} s");
}

#[track_caller]
fn scenario(devices: &[Vec<Event>], v11_secs: f64, p1_secs: f64) {
    close(v11(devices), v11_secs);
    close(secs(&p1(devices)), p1_secs);
}

const TYPED: f64 = 60.0 * 150.0 / 35.0;
const READ: f64 = 60.0 * 400.0 / 230.0;

// The scenario table.

/// 150 words sent at 5 min, the reply 20 min later.
fn turn(p: &str, s: &str) -> Vec<Event> {
    vec![prompt(300.0, p, s), start(301.0, Some(p), s), reply(1500.0, p, s)]
}

fn watched(window_event: Event, seen: Vec<Event>, turns: Vec<Event>) -> Vec<Event> {
    let mut e = vec![window_event];
    e.extend(seen);
    e.extend(turns);
    e
}

fn walked_away() -> Vec<Event> {
    let mut seen = present(0, 300);
    seen.push(idle(330.0));
    seen.extend(present(1500, 1800));
    seen
}

#[test]
fn a_send_walk_away_and_come_back() {
    let log = watched(window(0.0, Class::AgentApp, Some("app")), walked_away(), turn("app", "a"));
    scenario(&[log], 481.0, 600.0);
}

#[test]
fn b_watching_adds_nothing() {
    let log = watched(window(0.0, Class::AgentApp, Some("app")), present(0, 1800), turn("app", "a"));
    scenario(&[log], 481.0, 600.0);
}

#[test]
fn c_two_agents_on_one_turn_count_once() {
    let mut turns = turn("app", "a");
    turns.extend(turn("app", "b"));
    let log = watched(window(0.0, Class::AgentApp, Some("app")), present(0, 1800), turns);
    scenario(&[log], 557.0, 600.0);
}

fn laptop(app: App) -> Vec<Event> {
    let mut e = vec![app_window(0.0, None, app)];
    e.extend(present(0, 1800));
    e
}

fn server() -> Vec<Event> {
    vec![t3_prompt(300.0, "app", "a"), start(301.0, Some("app"), "a"), reply(1500.0, "app", "a")]
}

#[test]
fn d_t3_code_on_a_laptop_and_an_agent_on_a_server() {
    let devices = [laptop(App::T3Code), server()];
    scenario(&devices, 0.0, 600.0);
    let out = p1(&devices);
    assert_eq!(on(&out, 0), secs(&out), "the laptop has the hands, and they cover the server's words: {out:?}");
    close(class(&out, CreditClass::Typing), TYPED);
}

#[test]
fn d1_the_servers_log_alone() {
    scenario(&[server()], 0.0, TYPED);
}

#[test]
fn d0_the_laptops_log_alone() {
    scenario(&[laptop(App::T3Code)], 0.0, 0.0);
}

#[test]
fn d3_a_different_app_is_not_joined() {
    scenario(&[laptop(App::ClaudeDesktop), server()], 0.0, TYPED);
}

fn hand_edit(project: &str) -> Vec<Event> {
    let mut e = vec![window(0.0, Class::Editor, Some(project))];
    e.extend(present(0, 600));
    e
}

#[test]
fn e_ten_minutes_of_editing_by_hand() {
    scenario(&[hand_edit("app")], 600.0, 600.0);
}

#[test]
fn f_one_prompt_from_the_phone() {
    scenario(&[vec![t3_prompt(300.0, "app", "a")]], 0.0, TYPED);
}

#[test]
fn f2_phone_prompt_reply_phone_prompt() {
    let log = vec![t3_prompt(300.0, "app", "a"), reply(400.0, "app", "a"), t3_prompt(900.0, "app", "a")];
    scenario(&[log], 0.0, 2.0 * TYPED + READ);
}

#[test]
fn g_one_mouse_nudge_a_minute() {
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.extend((1..=10).map(|m| mask((m * 60) as f64, "000000000000001")));
    scenario(&[log], 600.0, 310.0);
}

#[test]
fn h_nudging_while_watching_an_agent() {
    let mut log = vec![window(0.0, Class::AgentApp, Some("app")), start(0.0, Some("app"), "a")];
    log.extend((1..=20).map(|m| mask((m * 60) as f64, "000000040000001")));
    scenario(&[log], 0.0, 0.0);
}

#[test]
fn i_typing_in_the_editor_beside_an_agent() {
    let mut log = hand_edit("app");
    log.push(start(0.0, Some("app"), "a"));
    scenario(&[log], 0.0, 600.0);
}

#[test]
fn j_an_unknown_browser_tab() {
    let mut log = vec![window(0.0, Class::BrowserUnknown, None)];
    log.extend(present(0, 600));
    scenario(&[log], 0.0, 0.0);
}

#[test]
fn k_paused() {
    let mut log = hand_edit("app");
    log.push(ev(0.0, None, Kind::Pause { until: T0 + 600.0 }));
    scenario(&[log], 0.0, 0.0);
}

#[test]
fn l_two_computers_at_the_same_time_count_once() {
    let devices = [hand_edit("app"), hand_edit("app")];
    scenario(&devices, 600.0, 600.0);
    close(on(&p1(&devices), 0), 600.0);
}

// Hands.

#[test]
fn thirty_seconds_follow_input_in_the_same_window() {
    let mut log = vec![window(0.0, Class::Terminal, Some("app")), seconds(60, 0, 10), idle_hands(60, 120).remove(0)];
    let out = p1(&[log.clone()]);
    close(secs(&out), 40.0);
    close(class(&out, CreditClass::Terminal), 40.0);
    // Switching to another window ends it.
    log.push(window(20.0, Class::BrowserUnknown, None));
    close(secs(&p1(&[log])), 20.0);
}

#[test]
fn idle_and_the_end_of_the_log_end_it() {
    let log = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 50), idle(65.0), mask(120.0, "000000000000000")];
    close(secs(&p1(&[log])), 65.0);
    let log = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 50)];
    close(secs(&p1(&[log])), 60.0);
}

#[test]
fn a_daemon_start_leaves_the_front_window_unknown_until_the_next_focus() {
    let mut log = hand_edit("app");
    log.push(ev(330.0, None, Kind::Start { version: "1".into(), os: "linux".into() }));
    close(secs(&p1(&[log.clone()])), 330.0);
    log.push(window(420.0, Class::Editor, Some("app")));
    close(secs(&p1(&[log])), 510.0);
}

#[test]
fn an_event_much_later_changes_nothing_before_it() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 60)];
    close(secs(&p1(&[log.clone()])), 60.0);
    // Within the hour the log went on, so the 30 s count.
    log.push(mask(3600.0, "000000000000000"));
    close(secs(&p1(&[log.clone()])), 90.0);
    log.pop();
    log.push(mask(90_000.0, "000000000000000"));
    close(secs(&p1(&[log])), 60.0);
    // A reply more than four hours on doesn't stretch its turn back either.
    // The server's log shows nothing in those four hours, so watching it counts.
    let server = vec![start(0.0, Some("app"), "a"), reply(20_000.0, "app", "a")];
    let mut edits = vec![window(0.0, Class::AgentApp, Some("app"))];
    edits.extend(present(0, 600));
    close(secs(&p1(&[edits, server])), 600.0);
}

#[test]
fn a_turn_starting_inside_the_thirty_seconds_cuts_them() {
    let base = |at: f64| {
        vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 10), mask(120.0, "000000000000000"), start(at, Some("app"), "a")]
    };
    close(secs(&p1(&[base(12.0)])), 15.0);
    close(secs(&p1(&[base(25.0)])), 25.0);
    close(secs(&p1(&[base(45.0)])), 40.0);
    // Another project's agent changes nothing.
    let other = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 10), mask(120.0, "000000000000000"), start(12.0, Some("lib"), "a")];
    close(secs(&p1(&[other])), 40.0);
}

#[test]
fn a_turn_on_a_server_counts_as_working_alongside() {
    let mut here = vec![window(0.0, Class::AgentApp, Some("app"))];
    here.extend(present(0, 600));
    close(secs(&p1(&[here.clone()])), 600.0);
    let server = vec![start(0.0, Some("app"), "a"), reply(600.0, "app", "a")];
    close(secs(&p1(&[here, server])), 0.0);
}

#[test]
fn a_turn_whose_project_nothing_shows_runs_in_all() {
    let mut log = vec![window(0.0, Class::AgentTerminal, Some("app")), start(0.0, None, "a")];
    log.extend(present(0, 600));
    close(secs(&p1(&[log])), 0.0);
}

#[test]
fn a_turn_with_no_reply_stops_after_four_hours() {
    let mut log = vec![window(0.0, Class::AgentApp, Some("app")), start(0.0, Some("app"), "a")];
    log.extend(present(14_340, 14_520));
    // The turn ran to 4 h after its start, 14400 s.
    close(secs(&p1(&[log])), 120.0);
}

#[test]
fn a_question_answered_stops_the_turn_for_ten_minutes_at_most() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), window(1200.0, Class::AgentApp, Some("app")), start(0.0, Some("app"), "a")];
    log.extend(present(1200, 1800));
    log.push(ev(1800.0, Some("app"), Kind::Answered { session: "a".into(), asked: T0 + 100.0, why: Ask::Question, shown_words: 0, answer_words: 0 }));
    // Not running over [1200, 1800): input there counts although it is the agent's window.
    close(secs(&p1(&[log])), 600.0);
}

#[test]
fn without_a_mask_the_minute_is_input_but_not_while_an_agent_runs() {
    let plain = |t: f64| ev(t, None, Kind::Present { input: None });
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.extend((1..=10).map(|m| plain((m * 60) as f64)));
    close(secs(&p1(&[log.clone()])), 600.0);
    log.extend([start(130.0, Some("app"), "a"), reply(250.0, "app", "a")]);
    let out = p1(&[log]);
    // Nothing from 130 to 250, not even the 5 s.
    close(secs(&out), 480.0);
}

#[test]
fn nothing_without_a_project_counts() {
    let mut log = vec![window(0.0, Class::Terminal, None)];
    log.extend(present(0, 600));
    close(secs(&p1(&[log])), 0.0);
}

// Which project.

/// A laptop's unnamed T3 window in front over [from, to) with input, and one prompt on a server.
fn joined(from: f64, to: f64, prompt_at: f64) -> f64 {
    let mut here = vec![window(0.0, Class::BrowserUnknown, None), app_window(from, None, App::T3Code), window(to, Class::BrowserUnknown, None)];
    here.extend(present(0, 3000));
    let server = vec![prompt_of(prompt_at, Some("app"), "a", 2, false, Some(App::T3Code))];
    secs(&p1(&[here, server]))
}

#[test]
fn another_computers_prompt_names_a_window_from_a_minute_before_to_ten_after() {
    close(joined(1200.0, 1800.0, 1141.0), 600.0);
    close(joined(1200.0, 1800.0, 1139.0), 0.0);
    // The next prompt, at most 10 minutes ahead of the moment.
    close(joined(1200.0, 1800.0, 1800.0), 600.0);
    close(joined(1200.0, 1800.0, 2100.0), 300.0);
    close(joined(1200.0, 1800.0, 2401.0), 0.0);
}

#[test]
fn a_command_line_prompt_names_only_its_own_computers_terminal() {
    let mut here = vec![window(0.0, Class::AgentTerminal, None)];
    here.extend(present(0, 300));
    let asked = prompt_of(300.0, Some("app"), "a", 2, false, None);
    let mut same = here.clone();
    same.push(asked.clone());
    close(secs(&p1(&[same])), 300.0);
    close(secs(&p1(&[here.clone(), vec![asked]])), 0.0);
    // A via prompt names the app's window, not a terminal.
    close(secs(&p1(&[here, vec![t3_prompt(300.0, "app", "a")]])) - TYPED, 0.0);
}

/// A terminal that came to the front more than 60 s after the prompt takes no project from it, unless an agent runs there.
#[test]
fn going_back_to_your_agent_finds_the_earlier_prompt_and_a_plain_terminal_does_not() {
    let back_to = |class: Class| {
        let mut log = vec![window(0.0, Class::AgentTerminal, None), window(300.0, Class::Editor, Some("app")), window(600.0, class, None)];
        log.push(prompt_of(290.0, Some("app"), "a", 2, false, None));
        // Answered at once, so no turn is left running.
        log.push(ev(290.0, Some("app"), Kind::ReplyDone { session: "a".into(), reply_words: 0, tools: 0, files_changed: 0, model: None }));
        log.extend(present(0, 900));
        secs(&p1(&[log]))
    };
    close(back_to(Class::AgentTerminal), 900.0);
    close(back_to(Class::Terminal), 600.0);
}

/// H, D-style: a turn a program began still means its window is only watched, and earns nothing.
#[test]
fn a_background_turn_is_an_agent_running() {
    let begun = |s: &str| ev(0.0, Some("app"), Kind::BackgroundStart { session: s.into() });
    let mut log = vec![window(0.0, Class::AgentApp, Some("app")), begun("b")];
    log.extend(present(0, 1200));
    close(secs(&p1(&[log.clone()])), 0.0);
    // From its end the window counts again.
    log.push(ev(600.0, Some("app"), Kind::BackgroundDone { session: "b".into() }));
    close(secs(&p1(&[log])), 600.0);
    // On a server, watched from a laptop; and beside it the editor counts.
    let there = vec![begun("b"), ev(1200.0, Some("app"), Kind::BackgroundDone { session: "b".into() })];
    let here = |class: Class| {
        let mut e = vec![window(0.0, class, Some("app"))];
        e.extend(present(0, 1200));
        e
    };
    close(secs(&p1(&[here(Class::AgentApp), there.clone()])), 0.0);
    close(secs(&p1(&[here(Class::Editor), there.clone()])), 1200.0);
    close(secs(&p1(&[there])), 0.0);
}

#[test]
fn a_docs_tab_takes_the_project_of_the_last_five_minutes() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), window(120.0, Class::Docs, None)];
    log.extend(present(0, 600));
    let out = p1(&[log]);
    // The input on the editor ends at 120, so the docs have a project until 420.
    close(secs(&out), 420.0);
    close(class(&out, CreditClass::Docs), 300.0);
}

#[test]
fn an_editor_takes_the_project_its_plugin_names() {
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.extend(present(0, 120));
    log.push(ev(60.0, Some("lib"), Kind::Heartbeat { at: T0 + 60.0, editor: None, language: None, category: None, path: None, write: false, ai_lines: None, human_lines: None }));
    close(of(&p1(&[log]), "lib"), 120.0);
}

#[test]
fn a_session_started_outside_a_project_takes_the_one_it_edited() {
    let log = vec![
        prompt_of(300.0, None, "a", 150, false, Some(App::T3Code)),
        ev(400.0, Some("app"), Kind::AgentEdit { session: "a".into(), path: "a.rs".into(), added: 1, removed: 0 }),
    ];
    close(of(&p1(&[log]), "app"), TYPED);
}

// Several computers, several projects.

#[test]
fn hands_win_over_words_also_across_projects() {
    let server = vec![t3_prompt(300.0, "lib", "a")];
    let out = p1(&[hand_edit("app"), server]);
    close(of(&out, "app"), 600.0);
    close(of(&out, "lib"), 0.0);
}

#[test]
fn input_beats_the_seconds_after_input_and_a_tie_goes_to_the_first_computer() {
    let a = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 30), mask(120.0, "000000000000000")];
    let b = vec![window(0.0, Class::Editor, Some("lib")), seconds(60, 30, 60)];
    let out = p1(&[a, b]);
    close(of(&out, "app"), 30.0);
    close(of(&out, "lib"), 30.0);
    let devices = [hand_edit("app"), hand_edit("lib")];
    let out = p1(&devices);
    close(of(&out, "app"), 600.0);
    let flipped = p1(&[devices[1].clone(), devices[0].clone()]);
    close(of(&flipped, "lib"), 600.0);
    close(secs(&flipped), secs(&out));
}

#[test]
fn an_editor_beats_an_agent_window() {
    let mut chat = vec![window(0.0, Class::AgentApp, Some("lib"))];
    chat.extend(present(0, 600));
    let out = p1(&[chat, hand_edit("app")]);
    close(of(&out, "app"), 600.0);
}

#[test]
fn a_timed_pause_stops_every_computer_and_tracking_off_only_its_own() {
    let pause = |until: f64| {
        let mut log = vec![window(0.0, Class::Terminal, Some("lib")), ev(0.0, None, Kind::Pause { until })];
        log.extend(present(0, 120));
        log
    };
    let out = p1(&[hand_edit("app"), pause(T0 + 300.0)]);
    close(secs(&out), 300.0);
    let out = p1(&[hand_edit("app"), pause(253_402_300_799.0)]);
    close(of(&out, "app"), 600.0);
    close(of(&out, "lib"), 0.0);
    // Tracking on again ends it.
    let mut back = pause(253_402_300_799.0);
    back.push(ev(60.0, None, Kind::Resume {}));
    close(of(&p1(&[back]), "lib"), 60.0);
}

/// Ten minutes of "app" by hand on one computer, beside the logs of the others, in either order.
fn beside_editing(others: &[Vec<Event>]) -> f64 {
    let mut logs = vec![hand_edit("app")];
    logs.extend_from_slice(others);
    let total = secs(&p1(&logs));
    logs.reverse();
    close(secs(&p1(&logs)), total);
    total
}

#[test]
fn a_resume_on_any_computer_ends_a_shared_timed_pause() {
    let pause = |at: f64, until: f64| ev(at, None, Kind::Pause { until: T0 + until });
    let resume = |at: f64| ev(at, None, Kind::Resume {});
    let off = |at: f64| ev(at, None, Kind::Pause { until: 253_402_300_799.0 });
    let paused = vec![pause(0.0, 300.0)];
    close(beside_editing(std::slice::from_ref(&paused)), 300.0);
    close(beside_editing(&[paused.clone(), vec![resume(60.0)]]), 540.0);
    // The first one lifts it, and the computer that paused has its own time back too.
    close(beside_editing(&[paused.clone(), vec![resume(200.0)], vec![resume(60.0)]]), 540.0);
    let mut lib = vec![window(0.0, Class::Terminal, Some("lib")), pause(0.0, 300.0)];
    lib.extend(present(0, 120));
    close(of(&p1(&[lib.clone()]), "lib"), 0.0);
    close(of(&p1(&[lib.clone(), vec![resume(60.0)]]), "lib"), 60.0);
    close(of(&p1(&[vec![resume(60.0)], lib]), "lib"), 60.0);
    // One before the pause, or at the moment it began, does nothing.
    close(beside_editing(&[paused.clone(), vec![resume(-10.0)]]), 300.0);
    close(beside_editing(&[paused.clone(), vec![resume(0.0)]]), 300.0);
    // Tracking turned on elsewhere writes a resume too, which only ends that computer's off stretch.
    close(beside_editing(&[paused.clone(), vec![off(-100.0), resume(60.0)]]), 300.0);
    // A later resume there is a real one.
    close(beside_editing(&[paused.clone(), vec![off(-100.0), resume(-50.0), resume(60.0)]]), 540.0);
    // It lifts the other computer's pause even when a new one follows, which stops everything again.
    close(beside_editing(&[paused.clone(), vec![resume(60.0), pause(100.0, 200.0)]]), 440.0);
    // Another computer's new pause doesn't shorten the first.
    close(beside_editing(&[paused, vec![pause(100.0, 200.0)]]), 300.0);
}

#[test]
fn another_computers_resume_leaves_tracking_off_alone() {
    let mut log = vec![window(0.0, Class::Terminal, Some("lib")), ev(0.0, None, Kind::Pause { until: 253_402_300_799.0 })];
    log.extend(present(0, 120));
    close(of(&p1(&[log, vec![ev(60.0, None, Kind::Resume {})]]), "lib"), 0.0);
}

#[test]
fn input_inside_a_pause_earns_nothing_after_it() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 60)];
    log.extend([ev(0.0, None, Kind::Pause { until: T0 + 60.0 }), mask(120.0, "000000000000000")]);
    close(secs(&p1(&[log])), 0.0);
}

#[test]
fn words_on_a_computer_with_tracking_off_are_dropped() {
    let log = vec![ev(0.0, None, Kind::Pause { until: 253_402_300_799.0 }), t3_prompt(300.0, "app", "a")];
    close(secs(&p1(&[log])), 0.0);
}

// Never counted.

#[test]
fn agent_runtime_idle_time_and_unasked_turns_count_nothing() {
    // An agent running with nobody there, and a session no prompt started (an agent woke it).
    let log = vec![window(0.0, Class::AgentApp, Some("app")), start(0.0, Some("app"), "a"), reply(3600.0, "app", "a")];
    close(secs(&p1(&[log.clone()])), 0.0);
    let mut seen = log;
    seen.extend(idle_hands(3600, 3900));
    close(secs(&p1(&[seen])), 0.0);
    let log = vec![window(0.0, Class::Editor, Some("app")), idle(1.0), mask(120.0, "000000000000000")];
    close(secs(&p1(&[log])), 0.0);
    close(secs(&p1(&[])), 0.0);
    close(secs(&p1(&[vec![], vec![]])), 0.0);
}

// Words.

#[test]
fn a_pasted_prompt_counts_sixty_words_and_two_words_count_nothing() {
    let out = p1(&[vec![prompt_of(900.0, Some("app"), "a", 5000, true, Some(App::T3Code))]]);
    close(secs(&out), 60.0 * 60.0 / 35.0);
    let out = p1(&[vec![prompt_of(900.0, Some("app"), "a", 2, false, Some(App::T3Code))]]);
    close(secs(&out), 0.0);
    // At most 10 minutes of writing.
    let out = p1(&[vec![prompt_of(900.0, Some("app"), "a", 5000, false, Some(App::T3Code))]]);
    close(secs(&out), 600.0);
}

#[test]
fn a_command_line_prompt_needs_input_before_it() {
    // Input for 60 s in the terminal, then quiet until the prompt.
    let mut log = vec![window(0.0, Class::Terminal, None), seconds(60, 0, 60)];
    log.extend(idle_hands(60, 300));
    log.push(prompt(300.0, "app", "a"));
    let out = p1(&[log]);
    // The window shows no project and takes the prompt's: the 60 s of input and 30 after it, the words on the input.
    close(secs(&out), 90.0);
    close(class(&out, CreditClass::Terminal), 90.0);
    // Without input, nothing.
    let mut quiet = vec![window(0.0, Class::Terminal, Some("app"))];
    quiet.extend(idle_hands(0, 300));
    quiet.push(prompt(300.0, "app", "a"));
    close(secs(&p1(&[quiet])), 0.0);
}

/// A computer where the person is there, without input, in a window of the project from 0 to `to`.
fn looking(to: u32) -> Vec<Event> {
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.extend(idle_hands(0, to));
    log
}

fn asked_and_answered(replies: &[(f64, &str)]) -> Vec<Event> {
    let mut log = Vec::new();
    for &(at, s) in replies {
        log.push(prompt_of(1.0, Some("app"), s, 2, false, None));
        log.push(reply(at, "app", s));
    }
    log
}

#[test]
fn a_reply_is_read_once_with_a_minute_to_decide() {
    let mut log = looking(1800);
    log.extend(asked_and_answered(&[(100.0, "a")]));
    let out = p1(&[log]);
    close(secs(&out), READ + 60.0);
    assert_eq!(out[0].1.start, T0 + 100.0);
    assert_eq!(out[0].1.class, CreditClass::Reading);
}

#[test]
fn two_replies_read_at_once_share_the_time_and_a_woken_reply_has_no_minute() {
    let mut log = looking(1800);
    log.extend(asked_and_answered(&[(100.0, "a"), (100.0, "b")]));
    close(secs(&p1(&[log])), READ + 60.0);
    let mut log = looking(1800);
    log.extend(asked_and_answered(&[(100.0, "a")]));
    log.push(reply(900.0, "app", "a"));
    close(secs(&p1(&[log])), 2.0 * READ + 60.0);
}

#[test]
fn reading_needs_a_prompt_in_the_session_and_ends_at_the_next_one() {
    let mut log = looking(1800);
    log.extend([start(10.0, Some("app"), "a"), reply(100.0, "app", "a")]);
    close(secs(&p1(&[log])), 0.0);
    let mut log = looking(1800);
    log.extend(asked_and_answered(&[(100.0, "a")]));
    log.push(prompt_of(130.0, Some("app"), "a", 2, false, None));
    close(secs(&p1(&[log])), 30.0);
    // Written to 4 hours before, no more.
    let mut log = looking(16_200);
    log.extend([prompt_of(1.0, Some("app"), "a", 2, false, None), reply(14_500.0, "app", "a")]);
    close(secs(&p1(&[log])), 0.0);
    // Stays readable 2 hours.
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.extend(asked_and_answered(&[(100.0, "a")]));
    log.extend(idle_hands(7320, 7800));
    close(secs(&p1(&[log])), 0.0);
}

#[test]
fn a_pause_does_not_use_up_the_reading_time() {
    let mut log = looking(1800);
    log.extend(asked_and_answered(&[(100.0, "a")]));
    log.push(ev(100.0, None, Kind::Pause { until: T0 + 400.0 }));
    let out = p1(&[log]);
    close(secs(&out), READ + 60.0);
    assert_eq!(out[0].1.start, T0 + 400.0);
}

#[test]
fn a_long_reply_is_read_for_fifteen_minutes_at_most() {
    let mut log = looking(3600);
    log.extend([prompt_of(1.0, Some("app"), "a", 2, false, None)]);
    log.push(ev(100.0, Some("app"), Kind::ReplyDone { session: "a".into(), reply_words: 100_000, tools: 0, files_changed: 0, model: None }));
    close(secs(&p1(&[log])), 900.0);
}

#[test]
fn a_reply_is_read_only_in_a_fitting_window() {
    let base = |w: Event| {
        let mut log = vec![w];
        log.extend(idle_hands(0, 900));
        log.extend(asked_and_answered(&[(100.0, "a")]));
        secs(&p1(&[log]))
    };
    close(base(window(0.0, Class::Terminal, Some("app"))), READ + 60.0);
    close(base(window(0.0, Class::Terminal, Some("lib"))), 0.0);
    close(base(window(0.0, Class::Testing, Some("app"))), 0.0);
    close(base(window(0.0, Class::BrowserUnknown, None)), 0.0);
    // The app its prompt was typed in fits, whatever it shows.
    let mut log = vec![app_window(0.0, Some("lib"), App::T3Code)];
    log.extend(idle_hands(0, 900));
    log.extend([prompt_of(1.0, Some("app"), "a", 2, false, Some(App::T3Code)), reply(100.0, "app", "a")]);
    close(of(&p1(&[log]), "app"), READ + 60.0);
}

#[test]
fn a_reply_answered_from_the_phone_is_read_just_before_writing() {
    // 40 s of it were read at the computer; the rest goes before the prompt, without the minute.
    let mut here = vec![window(0.0, Class::Editor, Some("app"))];
    here.extend(idle_hands(60, 120));
    here.push(idle(120.0));
    let server = vec![prompt_of(1.0, Some("app"), "a", 2, false, None), reply(80.0, "app", "a"), t3_prompt(2000.0, "app", "a")];
    let out = p1(&[here, server]);
    close(secs(&out), TYPED + READ);
    close(on(&out, 1), TYPED + READ);
    // Without the app's word for the prompt, only what was seen.
    let server = vec![prompt_of(1.0, Some("app"), "a", 2, false, None), reply(400.0, "app", "a"), prompt(2000.0, "app", "a")];
    close(secs(&p1(&[server])), 0.0);
}

fn answered(t: f64, asked: f64, shown: usize, words: usize) -> Event {
    ev(t, Some("app"), Kind::Answered { session: "a".into(), asked: T0 + asked, why: Ask::Question, shown_words: shown, answer_words: words })
}

#[test]
fn an_answer_takes_the_time_before_it() {
    let budget = 60.0 * (230.0 / 230.0 + 35.0 / 35.0) + 15.0;
    let mut log = looking(1800);
    log.push(answered(1000.0, 100.0, 230, 35));
    let out = p1(&[log]);
    close(secs(&out), budget);
    close(out.last().unwrap().1.end - T0, 1000.0);
    // Not before the question, and never more than 10 minutes.
    let mut log = looking(1800);
    log.push(answered(1000.0, 980.0, 230, 35));
    close(secs(&p1(&[log])), 20.0);
    let mut log = looking(1800);
    log.push(answered(1000.0, 0.0, usize::MAX, usize::MAX));
    close(secs(&p1(&[log])), 600.0);
    // With nobody there, only where the prompts are typed in an app.
    let log = vec![prompt_of(1.0, Some("app"), "a", 2, false, Some(App::T3Code)), answered(1000.0, 100.0, 230, 35)];
    close(secs(&p1(&[log])), budget);
    let log = vec![prompt_of(1.0, Some("app"), "a", 2, false, None), answered(1000.0, 100.0, 230, 35)];
    close(secs(&p1(&[log])), 0.0);
}

// Own changes.

fn save(t: f64, path: &str, ai: Option<i64>, human: Option<i64>) -> Event {
    ev(t, Some("app"), Kind::Heartbeat { at: T0 + t, editor: Some("vscode".into()), language: None, category: None, path: Some(path.into()), write: true, ai_lines: ai, human_lines: human })
}

/// Someone there, no input, in an unrelated window.
fn there() -> Vec<Event> {
    let mut log = vec![window(0.0, Class::Other, None)];
    log.extend(idle_hands(0, 900));
    log
}

fn with(mut log: Vec<Event>, more: Vec<Event>) -> f64 {
    log.extend(more);
    secs(&p1(&[log]))
}

#[test]
fn a_plugins_save_counts_thirty_seconds_each_side() {
    close(with(there(), vec![save(300.0, "a.rs", None, None)]), 60.0);
    let mut log = there();
    log.push(save(300.0, "a.rs", None, None));
    assert_eq!(class(&p1(&[log]), CreditClass::Editing), 60.0);
    close(with(there(), vec![save(300.0, "a.rs", Some(5), None)]), 0.0);
    close(with(there(), vec![save(300.0, "a.rs", Some(5), Some(2))]), 60.0);
    // Nobody there.
    close(secs(&p1(&[vec![save(300.0, "a.rs", None, None)]])), 0.0);
    // There on another computer.
    close(secs(&p1(&[vec![save(300.0, "a.rs", None, None)], there()])), 60.0);
    // A heartbeat replayed long after its time.
    let mut late = save(300.0, "a.rs", None, None);
    late.ts += 601.0;
    close(with(there(), vec![late]), 0.0);
}

#[test]
fn a_save_an_agent_explains_does_not_count() {
    let edit = |t: f64, path: &str| ev(t, Some("app"), Kind::AgentEdit { session: "a".into(), path: path.into(), added: 1, removed: 0 });
    close(with(there(), vec![save(300.0, "a.rs", None, None), edit(419.0, "a.rs")]), 0.0);
    close(with(there(), vec![save(300.0, "a.rs", None, None), edit(421.0, "a.rs")]), 60.0);
    close(with(there(), vec![save(300.0, "a.rs", None, None), edit(300.0, "b.rs")]), 60.0);
    // An agent that writes through the editor: the plugin must have seen typing.
    let mut cursor = start(200.0, Some("app"), "c");
    cursor.harness = Some("cursor".into());
    close(with(there(), vec![save(300.0, "a.rs", None, None), cursor.clone()]), 0.0);
    close(with(there(), vec![save(300.0, "a.rs", None, Some(1)), cursor]), 60.0);
    let mut claude = start(200.0, Some("app"), "c");
    claude.harness = Some("claude-code".into());
    close(with(there(), vec![save(300.0, "a.rs", None, None), claude]), 60.0);
}

#[test]
fn a_file_saved_without_a_plugin_needs_input_and_no_agent() {
    let file = |t: f64| ev(t, Some("app"), Kind::FileSave { count: 1, paths: vec!["a.rs".into()] });
    let log = |class: Class, input: bool| {
        let mut log = vec![window(0.0, class, None)];
        log.extend(idle_hands(0, 240));
        log.push(if input { seconds(300, 280, 290) } else { mask(300.0, "000000000000000") });
        log.extend(idle_hands(300, 900));
        log
    };
    close(with(log(Class::Other, true), vec![file(300.0)]), 60.0);
    close(with(log(Class::Other, false), vec![file(300.0)]), 0.0);
    close(with(log(Class::BrowserUnknown, true), vec![file(300.0)]), 0.0);
    close(with(log(Class::Other, true), vec![file(300.0), start(100.0, Some("app"), "c"), reply(181.0, "app", "c")]), 0.0);
    close(with(log(Class::Other, true), vec![file(300.0), start(100.0, Some("app"), "c"), reply(179.0, "app", "c")]), 60.0);
    // A plugin that saw the save and refused it is not overruled.
    close(with(log(Class::Other, true), vec![file(300.0), save(300.0, "a.rs", Some(9), None)]), 0.0);
}

// Trips.

fn glance(away_from: u32, back: u32) -> Vec<Event> {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), window(away_from as f64, Class::BrowserUnknown, None), window(back as f64, Class::Editor, Some("app"))];
    log.extend(present(0, 60));
    log.push(seconds(120, 60, away_from));
    let rest: Vec<u32> = (back..180).collect();
    let bits = rest.iter().fold(0u64, |b, &s| b | 1 << (s - 120));
    log.push(mask(180.0, &format!("{bits:015x}")));
    log
}

#[test]
fn a_short_look_elsewhere_counts() {
    let out = p1(&[glance(100, 125)]);
    close(secs(&out), 180.0);
    close(class(&out, CreditClass::Trip), 25.0);
    let out = p1(&[glance(100, 130)]);
    close(secs(&out), 180.0);
    let out = p1(&[glance(100, 131)]);
    close(secs(&out), 149.0);
}

#[test]
fn a_trip_needs_a_window_elsewhere_and_no_pause() {
    // Quiet in the editor itself for longer than the 30 s after input: not a trip.
    let log = vec![window(0.0, Class::Editor, Some("app")), seconds(60, 0, 10), seconds(120, 65, 120)];
    close(class(&p1(&[log]), CreditClass::Trip), 0.0);
    let mut log = glance(100, 125);
    log.extend([ev(105.0, None, Kind::Pause { until: T0 + 110.0 })]);
    close(class(&p1(&[log]), CreditClass::Trip), 0.0);
}

#[test]
fn a_look_away_before_your_own_change_is_a_trip_too() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), window(100.0, Class::BrowserUnknown, None), window(120.0, Class::Editor, Some("app"))];
    log.extend([mask(60.0, ALL), seconds(120, 60, 100), mask(180.0, "000000000000000"), save(150.0, "a.rs", None, None)]);
    let out = p1(&[log]);
    close(secs(&out), 180.0);
    close(class(&out, CreditClass::Trip), 20.0);
}

#[test]
fn a_look_at_the_working_agent_is_not_a_trip() {
    let mut log = glance(100, 125);
    for e in log.iter_mut() {
        if let Kind::Focus { class: class @ Class::BrowserUnknown, .. } = &mut e.kind {
            *class = Class::AgentApp;
            e.project = Some("app".into());
        }
    }
    log.push(start(90.0, Some("app"), "a"));
    let out = p1(&[log]);
    close(class(&out, CreditClass::Trip), 0.0);
}

#[test]
fn the_rule_is_replayable_by_name() {
    assert_eq!(Rule::parse("parallax_1"), Some(Rule::Parallax1));
    assert_eq!(Rule::parse("parallax1"), Some(Rule::Parallax1));
    assert_eq!(Rule::Parallax1.name(), "parallax_1");
    assert_eq!(Rule::parse(Rule::Parallax1.name()), Some(Rule::Parallax1));
    assert_eq!(Rule::parse("credit_parallax_1"), None);
    assert_eq!(Rule::CURRENT, Rule::Parallax1);
    let log = sorted(hand_edit("app"));
    assert_eq!(Rule::Parallax1.apply(&log), p1(&[log.clone()]).into_iter().map(|(_, c)| c).collect::<Vec<_>>());
}

/// An event for review only, late in a log with a turn still open and input just before the end.
#[test]
fn a_kind_the_rule_does_not_know_does_not_make_the_log_go_further() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), start(30.0, Some("app"), "a")];
    log.extend(present(0, 540));
    let counted = p1(&[log.clone()]);
    log.push(ev(3000.0, Some("app"), Kind::Unknown));
    assert_eq!(p1(&[log]), counted);
}

// Reading that is completely still (docs/screen-reading.md).

/// A reply of `words` shown in the agent app at 1 min and read without touching anything: the computer goes idle at 2 min
/// and input returns at `back`.
fn still_reply(words: usize, back: u32) -> Vec<Event> {
    let done = ev(60.0, Some("app"), Kind::ReplyDone { session: "a".into(), reply_words: words, tools: 0, files_changed: 0, model: None });
    let end = (back / 60 + 1) * 60;
    vec![
        app_window(0.0, Some("app"), App::T3Code), t3_prompt(5.0, "app", "a"), done, seconds(60, 59, 60),
        idle_minute(120), idle(121.0), seconds(end, back, back + 1),
    ]
}

fn idle_minute(end: u32) -> Event {
    mask(end as f64, "000000000000000")
}

#[test]
fn a_reply_is_cut_at_idle_without_a_back() {
    // From the reply to idle, and the minute the present written after the return covers.
    close(class(&p1(&[still_reply(2000, 400)]), CreditClass::Reading), 60.0 + 60.0);
}

use parallax_core::event::{Place, TextBlock};

/// Text of `words` in parts of at most 230 words, so each part is 60 s at most, keys counting from `first`.
fn blocks(first: u64, words: u32) -> Vec<TextBlock> {
    (0..words.div_ceil(230)).map(|i| TextBlock { key: format!("{:016x}", first + u64::from(i)), words: (words - 230 * i).min(230) }).collect()
}

fn text(t: f64, place: Place, list: Vec<TextBlock>) -> Event {
    ev(t, None, Kind::ScreenText { place, blocks: list })
}

/// The editor in front with `words` on screen from 10 s, input in [0, 20) and then nothing until `back`.
fn still(words: u32, back: u32) -> Vec<Event> {
    let mut e = vec![window(0.0, Class::Editor, Some("app")), text(10.0, Place::Editor, blocks(1, words)), seconds(60, 0, 20)];
    e.extend((2..back / 60 + 1).map(|m| idle_minute(m * 60)));
    e.push(seconds((back / 60 + 1) * 60, back, back + 1));
    e
}

/// The same, but the computer went idle at `idle_at`, writing its last present then, and says it came back.
fn away(words: u32, idle_at: u32, back: u32, say_back: bool) -> Vec<Event> {
    let mut e = vec![window(0.0, Class::Editor, Some("app")), text(10.0, Place::Editor, blocks(1, words))];
    e.extend([seconds(60, 0, 20), idle(f64::from(idle_at)), seconds((back / 60 + 1) * 60, back, back + 1)]);
    if say_back {
        e.push(ev(f64::from(back), None, Kind::Back { since: T0 + 19.5 }));
    }
    e
}

fn reading(log: Vec<Event>) -> f64 {
    secs(&p1(&[log]))
}

#[test]
fn still_reading_then_scrolling_counts_the_whole_stretch() {
    // Two minutes of text, quiet for 100 s of them: 20 s of input, the quiet, and the second input came back with
    // plus the 30 s after it.
    close(reading(still(460, 120)), 121.0 + 30.0);
    close(class(&p1(&[still(460, 120)]), CreditClass::Reading), 120.0 - 50.0);
    // The same text without the event: the input and the 30 s after it.
    let mut bare = still(460, 120);
    bare.retain(|e| !matches!(e.kind, Kind::ScreenText { .. }));
    close(reading(bare), 50.0 + 31.0);
}

#[test]
fn coming_back_too_late_keeps_only_the_thirty_seconds() {
    // 30 min away with two minutes of text.
    let log = away(460, 300, 1800, true);
    close(reading(log), 20.0 + 30.0 + 31.0);
}

#[test]
fn past_idle_only_a_back_counts_it() {
    // 90 s quiet, two minutes of text left, idle at 70 s.
    close(reading(away(460, 70, 110, true)), 120.0);
    close(reading(away(460, 70, 110, false)), 50.0 + 10.0);
}

#[test]
fn a_quiet_stretch_needs_the_text_to_have_been_shown_by_hand() {
    let mut log = still(460, 120);
    // Scrolled by something else: no input from 5 s before it to 1 s after.
    log[1] = text(40.0, Place::Editor, blocks(1, 460));
    close(reading(log), 50.0 + 31.0);
    // Shown in a window of another kind.
    let mut log = still(460, 120);
    log[1] = text(10.0, Place::Docs, blocks(1, 460));
    close(reading(log), 81.0);
    // The window's event a little late still finds it.
    let mut log = still(460, 120);
    log[0] = window(13.0, Class::Editor, Some("app"));
    close(reading(log), 151.0 - 13.0);
}

#[test]
fn a_nudge_on_one_screen_pays_the_words_once() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), text(0.5, Place::Editor, blocks(1, 230))];
    // One second of input every 40 s for 10 min.
    for m in 0..10u32 {
        let t = m * 60;
        let bits: u64 = (0..60).filter(|i| (t + i) % 40 == 0).map(|i| 1 << i).sum();
        log.push(mask(f64::from(t + 60), &format!("{bits:015x}")));
    }
    let with = reading(log.clone());
    log.retain(|e| !matches!(e.kind, Kind::ScreenText { .. }));
    let without = reading(log);
    assert!(with > without + 1.0 && with <= without + 60.0, "{with} vs {without}");
}

#[test]
fn scrolling_up_and_down_pays_each_part_once() {
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.push(seconds(60, 0, 1));
    log.push(text(0.5, Place::Editor, blocks(1, 230)));
    // Back and forth between two screens, one second of input at each.
    for i in 1..8u32 {
        let at = i * 100;
        log.push(seconds((at / 60 + 1) * 60, at, at + 1));
        log.push(text(f64::from(at) + 0.5, Place::Editor, blocks(1 + u64::from(i % 2), 230)));
    }
    // 60 s of text in each of two parts, each gap 99 s: longer than any one has left, plus 30.
    // The computer's log ends 20 s after the last input.
    close(reading(log), 7.0 * 31.0 + 20.0);
}

#[test]
fn switching_away_and_back_keeps_what_was_left() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), text(5.0, Place::Editor, blocks(1, 920)), seconds(60, 0, 10)];
    log.push(window(10.5, Class::Other, None));
    log.push(window(12.0, Class::Editor, Some("app")));
    log.push(text(12.5, Place::Editor, blocks(1, 920)));
    log.push(seconds(60, 11, 14));
    log.push(seconds(180, 150, 151));
    let out = p1(&[log]);
    // 4 min of text, about 13 s used: the 136 s quiet stretch counts.
    close(secs(&out), 151.0 - 0.5 + 29.0);
}

#[test]
fn an_agent_in_the_project_stops_it_and_one_elsewhere_does_not() {
    let mut log = still(460, 120);
    log.push(start(0.0, Some("app"), "a"));
    close(reading(log), 20.0 + 5.0 + 1.0 + 5.0);
    let mut log = still(460, 120);
    log.push(start(0.0, Some("other"), "a"));
    close(reading(log), 151.0);
    // One that starts in the middle cuts the stretch there.
    let mut log = still(460, 120);
    log.push(start(70.0, Some("app"), "a"));
    close(reading(log), 70.0 + 6.0);
}

#[test]
fn a_new_view_or_window_keeps_only_the_thirty_seconds() {
    let mut log = still(460, 120);
    log.push(text(60.0, Place::Editor, vec![]));
    close(reading(log), 81.0);
    let mut log = still(460, 120);
    log.push(window(60.0, Class::Editor, Some("other")));
    close(of(&p1(&[log]), "app"), 50.0);
}

#[test]
fn a_pause_ends_the_stretch() {
    let mut log = still(460, 120);
    log.push(ev(70.0, None, Kind::Pause { until: T0 + 80.0 }));
    close(reading(log), 70.0 + 31.0 - 0.0);
}

#[test]
fn a_computer_of_whole_minutes_has_no_screen_reading() {
    let mut log = vec![window(0.0, Class::Editor, Some("app")), text(10.0, Place::Editor, blocks(1, 460))];
    log.push(ev(60.0, None, Kind::Present { input: None }));
    log.push(ev(180.0, None, Kind::Present { input: None }));
    close(class(&p1(&[log]), CreditClass::Reading), 0.0);
}

#[test]
fn a_part_shown_within_a_day_pays_nothing_again() {
    let day = 86_400;
    let shown_before = |ago: u32| {
        let at = 2 * day;
        let mut log = vec![text(f64::from(at - ago), Place::Editor, blocks(1, 460))];
        log.extend([window(f64::from(at), Class::Editor, Some("app")), text(f64::from(at) + 10.0, Place::Editor, blocks(1, 460))]);
        log.push(seconds(at + 60, at, at + 20));
        log.push(seconds(at + 180, at + 120, at + 121));
        secs(&p1(&[log]))
    };
    close(shown_before(23 * 3600), 81.0);
    close(shown_before(25 * 3600), 151.0);
}

#[test]
fn junk_in_text_events_counts_nothing_and_does_not_panic() {
    let mut log = still(460, 120);
    let junk: Vec<TextBlock> = (0..1000)
        .map(|i| TextBlock { key: ["", "xyz", "+000000000000001", "0000000000000001"][i % 4].into(), words: u32::MAX })
        .collect();
    log[1] = text(10.0, Place::Editor, junk);
    // The one good key: 400 words at most, 104 s, so the 99 s quiet stretch fits.
    close(reading(log), 151.0);
    let mut log = still(0, 120);
    log[1] = text(10.0, Place::Editor, vec![TextBlock { key: "0000000000000001".into(), words: 0 }]);
    log.push(text(f64::NAN, Place::Unknown, vec![]));
    log.push(ev(30.0, None, Kind::Back { since: f64::NAN }));
    log.push(ev(30.0, None, Kind::Back { since: T0 + 1e12 }));
    close(reading(log), 81.0);
}

// A docs page read in parts.

#[test]
fn a_long_page_read_in_parts_keeps_its_project() {
    let mut log = vec![window(0.0, Class::Editor, Some("app"))];
    log.push(seconds(60, 0, 30));
    log.push(window(30.0, Class::Docs, None));
    // Four screens of 3 min of text each, one scroll of 2 s between them.
    for i in 0..4u32 {
        let at = 30 + i * 180;
        log.push(seconds((at / 60 + 1) * 60, at % 60 + at / 60 * 60, at % 60 + at / 60 * 60 + 2));
        log.push(text(f64::from(at) + 0.5, Place::Docs, blocks(10 * u64::from(i) + 1, 920)));
    }
    log.extend((1..=13).map(|m| idle_minute(m * 60)));
    log.push(seconds(780, 750, 751));
    let out = p1(&[log.clone()]);
    // All but each scroll and the 30 s after it.
    close(class(&out, CreditClass::Reading), 4.0 * (180.0 - 32.0));
    assert!(of(&out, "app") > 750.0, "{out:?}");
    log.retain(|e| !matches!(e.kind, Kind::ScreenText { .. }));
    assert!(secs(&p1(&[log])) < 200.0);
}

// Replies.

#[test]
fn a_reply_read_fully_still_counts_up_to_the_return() {
    // 400 words and the minute to decide are 164 s. 140 s quiet since the last input, and idle after one minute.
    let log = |back: u32, say: bool| {
        let mut e = still_reply(400, back);
        if say {
            e.push(ev(f64::from(back), None, Kind::Back { since: T0 + 59.5 }));
        }
        class(&p1(&[e]), CreditClass::Reading)
    };
    // Today: to idle, and the minute the present after the return covers.
    close(log(200, false), 120.0);
    // The whole reading time.
    close(log(200, true), 60.0 * 400.0 / 230.0 + 60.0);
    // Longer than what is left and 30 s: nothing of it.
    close(log(400, true), 120.0);
}

#[test]
fn a_reply_is_not_counted_across_a_pause_or_a_window_change() {
    let base = || {
        let mut e = still_reply(400, 200);
        e.push(ev(200.0, None, Kind::Back { since: T0 + 59.5 }));
        e
    };
    let mut log = base();
    log.push(ev(150.0, None, Kind::Pause { until: T0 + 155.0 }));
    close(class(&p1(&[log]), CreditClass::Reading), 120.0);
    let mut log = base();
    log.push(window(150.0, Class::Other, None));
    close(class(&p1(&[log]), CreditClass::Reading), 60.0);
}
