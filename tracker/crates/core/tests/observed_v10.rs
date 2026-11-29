//! V10 only counts observed foreground input seconds. V9 remains a replayable
//! historical estimate, not the baseline of these assertions.
use parallax_core::credit::{credit_v10, CreditClass, Rule};
use parallax_core::event::{input_bits, Class, Event, Kind};

fn focus(t: f64, class: Class, project: &str) -> Event {
    Event::new(t, Some(project.into()), Kind::Focus { class, app: None })
}

fn input_window(at: f64, times: &[f64]) -> Event {
    Event::new(at, None, Kind::Present { input: Some(input_bits(at, times)) })
}

fn seconds(events: &[Event]) -> f64 {
    credit_v10(events).iter().map(|c| c.end - c.start).sum()
}

#[test]
fn cjk_prompt_and_large_english_prompt_get_the_same_observed_time() {
    let input: Vec<_> = (0..60).map(f64::from).collect();
    let base = vec![focus(0.0, Class::AgentTerminal, "app"), input_window(60.0, &input)];
    let mut cjk = base.clone();
    cjk.push(Event::new(60.0, Some("app".into()), Kind::Prompt { words: 1, pasted: false, model: None, session: "a".into(), shape: None, version: None, via: None }));
    let mut english = base;
    english.push(Event::new(60.0, Some("app".into()), Kind::Prompt { words: 400, pasted: true, model: None, session: "a".into(), shape: None, version: None, via: None }));
    assert_eq!(seconds(&cjk), 60.0);
    assert_eq!(seconds(&english), 60.0);
    assert_eq!(Rule::V10.apply(&cjk), credit_v10(&cjk));
}

#[test]
fn pointer_nudges_cannot_redeem_a_whole_reading_budget() {
    let e = vec![
        focus(0.0, Class::AgentApp, "app"),
        input_window(60.0, &[0.0, 30.0]),
        Event::new(60.0, Some("app".into()), Kind::ReplyDone { session: "s".into(), reply_words: 20_000, tools: 0, files_changed: 0, model: None }),
    ];
    assert_eq!(seconds(&e), 2.0);
    assert!(credit_v10(&e).iter().all(|c| c.class == CreditClass::Interaction));
}

#[test]
fn a_missing_mask_never_becomes_a_full_minute_of_typing() {
    let e = vec![focus(0.0, Class::AgentTerminal, "app"), Event::new(60.0, None, Kind::Present { input: None })];
    assert_eq!(seconds(&e), 0.0);
}

#[test]
fn a_human_edit_during_an_agent_run_still_counts_once() {
    let input: Vec<_> = (0..60).map(f64::from).collect();
    let e = vec![
        focus(0.0, Class::Editor, "app"),
        Event::new(0.0, Some("app".into()), Kind::AgentStart { session: "s".into() }),
        input_window(60.0, &input),
        Event::new(60.0, Some("app".into()), Kind::ReplyDone { session: "s".into(), reply_words: 10, tools: 5, files_changed: 3, model: None }),
    ];
    assert_eq!(seconds(&e), 60.0);
    assert!(credit_v10(&e).iter().all(|c| c.class == CreditClass::Editing));
}

#[test]
fn silent_three_minute_gap_is_not_invented() {
    let e = vec![focus(0.0, Class::Terminal, "app"), input_window(60.0, &[0.0]), input_window(240.0, &[239.0])];
    assert_eq!(seconds(&e), 2.0);
}

#[test]
fn tracking_off_does_not_expire_after_twenty_five_hours() {
    let start = 0.0;
    let after = 48.0 * 3600.0;
    let e = vec![
        focus(start, Class::Terminal, "app"),
        input_window(60.0, &[0.0]),
        Event::new(60.0, None, Kind::Pause { until: 253_402_300_799.0 }),
        input_window(after + 60.0, &[after + 1.0]),
        Event::new(after + 120.0, None, Kind::Resume {}),
        input_window(after + 180.0, &[after + 121.0]),
    ];
    assert_eq!(seconds(&e), 2.0);
}

#[test]
fn repeated_presence_windows_do_not_double_count() {
    let e = vec![focus(0.0, Class::Terminal, "app"), input_window(60.0, &[1.0]), input_window(60.0, &[1.0])];
    assert_eq!(seconds(&e), 1.0);
}

#[test]
fn five_second_and_switching_project_sessions_retain_correct_boundaries() {
    let short = vec![focus(0.0, Class::Terminal, "a"), input_window(5.0, &[0.0, 1.0, 2.0, 3.0, 4.0])];
    assert_eq!(seconds(&short), 5.0);
    let input: Vec<_> = (0..60).map(f64::from).collect();
    let e = vec![focus(0.0, Class::Terminal, "a"), focus(30.0, Class::Editor, "b"), input_window(60.0, &input)];
    let c = credit_v10(&e);
    let by = |p: &str| c.iter().filter(|x| x.project.as_deref() == Some(p)).map(|x| x.end - x.start).sum::<f64>();
    assert_eq!(by("a"), 30.0);
    assert_eq!(by("b"), 30.0);
}
