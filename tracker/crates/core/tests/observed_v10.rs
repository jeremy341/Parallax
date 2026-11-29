//! V10 counts observed foreground input plus bounded reading evidence. V9 remains a replayable
//! historical estimate, not the baseline of these assertions.
use parallax_core::credit::{credit_v10, credit_v10_with_reading_review, CreditClass, Rule};
use parallax_core::event::{input_bits, Ask, Class, Event, Kind};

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

fn edit(at: f64, file: &str) -> Event {
    Event::new(at, Some("app".into()), Kind::AgentEdit { session: "s".into(), path: file.into(), added: 10, removed: 0 })
}

fn pane(at: f64, file: Option<&str>) -> Event {
    Event::new(at, file.map(|_| "app".into()), Kind::EditorPane { path: file.map(str::to_string) })
}

#[test]
fn markdown_needs_same_pane_interaction_on_both_sides_and_caps_credit() {
    let mut events = vec![focus(0.0, Class::Editor, "app"), edit(1.0, "docs/installation.md"),
        input_window(60.0, &[4.0]), input_window(120.0, &[100.0])];
    assert_eq!(seconds(&events), 2.0, "creation and an open editor alone are not evidence");
    events.push(pane(5.0, Some("docs/installation.md")));
    assert_eq!(seconds(&events), 2.0, "one-sided interaction is not evidence");
    events.push(pane(100.0, Some("docs/installation.md")));
    let (spans, flags) = credit_v10_with_reading_review(&events);
    assert_eq!(spans.iter().find(|s| s.class == CreditClass::Reading).map(|s| (s.start, s.end)), Some((5.0, 50.0)));
    assert_eq!(flags, vec![(50.0, 100.0)]);
    assert_eq!(seconds(&events), 47.0);
    events.push(pane(20.0, None));
    assert_eq!(seconds(&events), 2.0, "switching panes or losing focus inside the gap invalidates it");
}

#[test]
fn reading_caps_vary_by_reply_length_not_time_per_word() {
    let sample = |words| vec![
        focus(0.0, Class::AgentApp, "app"), input_window(60.0, &[4.0]),
        Event::new(10.0, Some("app".into()), Kind::ReplyDone { session: "s".into(), reply_words: words, tools: 0, files_changed: 0, model: None }),
        input_window(120.0, &[100.0]),
    ];
    let short = sample(5);
    let long = sample(400);
    assert_eq!(seconds(&short), 22.0);
    assert_eq!(seconds(&long), 62.0);
    assert_eq!(credit_v10_with_reading_review(&short).1, vec![(30.0, 100.0)]);
    assert_eq!(credit_v10_with_reading_review(&long).1, vec![(70.0, 100.0)]);
    let mut switched = long.clone();
    switched.push(focus(40.0, Class::Editor, "app"));
    assert_eq!(seconds(&switched), 2.0);
    let mut paused = long;
    paused.push(Event::new(45.0, None, Kind::Pause { until: 80.0 }));
    assert_eq!(seconds(&paused), 2.0);
}

#[test]
fn a_reading_offer_has_no_runtime_and_duplicates_share_one_budget() {
    let events = vec![focus(0.0, Class::AgentApp, "app"), input_window(60.0, &[4.0]),
        Event::new(10.0, Some("app".into()), Kind::ReadingOffer {}),
        Event::new(12.0, Some("app".into()), Kind::ReadingOffer {}),
        input_window(120.0, &[80.0]), input_window(180.0, &[140.0]), input_window(240.0, &[200.0])];
    assert_eq!(seconds(&events), 84.0);
    assert!(parallax_core::credit::agent_turns(&events).is_empty());
}

#[test]
fn a_recorded_answer_corroborates_quiet_thinking_without_scrolling() {
    let events = vec![focus(0.0, Class::AgentApp, "app"), input_window(60.0, &[4.0]),
        Event::new(60.0, Some("app".into()), Kind::Answered { session: "s".into(), asked: 15.0, why: Ask::Plan, shown_words: 10, answer_words: 0 }),
        input_window(120.0, &[60.0])];
    assert_eq!(seconds(&events), 47.0);
    assert!(credit_v10_with_reading_review(&events).1.is_empty());
}

#[test]
fn pinned_markdown_does_not_credit_later_gaps_or_a_different_pane() {
    let mut events = vec![
        focus(0.0, Class::Editor, "app"),
        edit(1.0, "docs/guide.md"),
        pane(2.0, Some("docs/guide.md")),
        Event::new(80.0, Some("app".into()), Kind::Heartbeat {
            at: 80.0, editor: None, language: None, category: None, path: Some("docs/guide.md".into()),
            write: false, ai_lines: None, human_lines: None,
        }),
        input_window(120.0, &[80.0]),
        input_window(180.0, &[140.0]),
    ];
    assert_eq!(seconds(&events), 2.0, "an old pane report and a heartbeat do not renew evidence");
    events.push(pane(82.0, Some("docs/guide.md")));
    events.push(pane(140.0, Some("docs/other.md")));
    assert_eq!(seconds(&events), 2.0, "another pane cannot end this reading gap");
    assert!(credit_v10_with_reading_review(&events).1.is_empty());
    events.pop();
    events.push(pane(140.0, Some("docs/guide.md")));
    assert_eq!(seconds(&events), 47.0);
    events.push(Event::new(110.0, None, Kind::Pause { until: 130.0 }));
    assert_eq!(seconds(&events), 2.0);
}

#[test]
fn matching_panes_can_identify_project_when_editor_window_has_no_project() {
    let mut events = vec![
        Event::new(0.0, None, Kind::Focus { class: Class::Editor, app: None }),
        edit(1.0, "docs/guide.md"), pane(5.0, Some("docs/guide.md")), pane(22.0, Some("docs/guide.md")),
        input_window(60.0, &[4.0, 22.0]),
    ];
    let spans = credit_v10(&events);
    assert!(spans.iter().any(|s| s.class == CreditClass::Reading && s.project.as_deref() == Some("app")));
    events[0].project = Some("wrong-project".into());
    assert_eq!(seconds(&events), 2.0, "not when the OS names a different project");
}
