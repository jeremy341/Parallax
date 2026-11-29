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

fn document(at: f64, name: Option<&str>) -> Event {
    let key = name.and_then(|name| parallax_core::credit::markdown_document_key("app", name));
    Event::new(at, key.as_ref().map(|_| "app".into()), Kind::EditorDocument { key })
}

#[test]
fn native_markdown_requires_fresh_document_and_caps_credit() {
    let mut events = vec![focus(0.0, Class::Editor, "app"), edit(1.0, "docs/installation.md"),
        input_window(60.0, &[4.0]), input_window(120.0, &[100.0])];
    assert_eq!(seconds(&events), 2.0, "creation and an open editor alone are not evidence");
    events.push(document(5.0, Some("installation.md")));
    let (spans, flags) = credit_v10_with_reading_review(&events);
    assert_eq!(spans.iter().find(|s| s.class == CreditClass::Reading).map(|s| (s.start, s.end)), Some((5.0, 35.0)));
    assert_eq!(flags, vec![(35.0, 100.0)]);
    assert_eq!(seconds(&events), 32.0);
    events.push(document(20.0, None));
    assert_eq!(seconds(&events), 2.0, "an unknown document or foreground change breaks continuity");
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
fn stale_or_ambiguous_native_document_cannot_credit_reading() {
    let mut events = vec![
        focus(0.0, Class::Editor, "app"),
        edit(1.0, "docs/guide.md"),
        document(2.0, Some("guide.md")),
        input_window(120.0, &[80.0]),
        input_window(180.0, &[140.0]),
    ];
    assert_eq!(seconds(&events), 2.0, "a pinned title does not renew itself");
    events.push(document(82.0, Some("guide.md")));
    assert_eq!(seconds(&events), 32.0);
    events.push(edit(81.0, "different/guide.md"));
    assert_eq!(seconds(&events), 2.0, "two matching basenames are not proof");
    events.pop();
    events.push(document(110.0, Some("another.md")));
    assert_eq!(seconds(&events), 2.0, "a title change breaks continuity");
}

#[test]
fn native_document_does_not_guess_project_or_credit_without_input() {
    let mut events = vec![
        Event::new(0.0, None, Kind::Focus { class: Class::Editor, app: None }),
        edit(1.0, "docs/guide.md"), document(5.0, Some("guide.md")),
        input_window(60.0, &[4.0, 22.0]),
    ];
    assert_eq!(seconds(&events), 2.0);
    events[0].project = Some("app".into());
    events.pop();
    assert_eq!(seconds(&events), 0.0);
}

#[test]
fn the_same_observed_terminal_work_counts_with_or_without_a_named_harness() {
    let base = vec![focus(0.0, Class::Terminal, "repo"), input_window(60.0, &[4.0, 7.0, 8.0])];
    let mut unknown_harness = base.clone();
    let mut reply = Event::new(8.0, Some("repo".into()), Kind::ReplyDone {
        session: "other".into(), reply_words: 1000, tools: 0, files_changed: 0, model: None,
    });
    reply.harness = Some("unrecognized-fixture-harness".into());
    unknown_harness.push(reply);
    assert_eq!(seconds(&base), 3.0);
    assert_eq!(credit_v10(&base), credit_v10(&unknown_harness));
}

#[test]
fn restart_and_focus_backend_loss_invalidate_stale_foreground() {
    let mut e = vec![focus(0.0, Class::Editor, "previous"),
        Event::new(10.0, None, Kind::Start { version: "test".into(), os: "linux".into() }),
        input_window(60.0, &[5.0, 15.0, 30.0, 50.0]),
        focus(25.0, Class::Terminal, "current"),
        Event::new(40.0, None, Kind::Backends { focus: "none".into(), idle: "input".into() })];
    assert_eq!(seconds(&e), 1.0);
    assert!(credit_v10(&e).iter().all(|c| c.project.as_deref() == Some("current")));
    e.push(focus(45.0, Class::Editor, "recovered"));
    assert_eq!(seconds(&e), 2.0);
}

#[test]
fn a_missing_mask_breaks_reading_evidence_without_changing_direct_input() {
    let mut e = vec![focus(0.0, Class::AgentApp, "app"), input_window(60.0, &[4.0]),
        Event::new(10.0, Some("app".into()), Kind::ReadingOffer {}),
        Event::new(120.0, None, Kind::Present { input: Some("f".into()) }),
        input_window(180.0, &[150.0])];
    assert_eq!(seconds(&e), 2.0);
    assert_eq!(credit_v10_with_reading_review(&e).1, vec![(10.0, 150.0)]);
    e.push(input_window(120.0, &[]));
    assert_eq!(seconds(&e), 42.0);
}

#[test]
fn metadata_rule_comparison_distinguishes_active_work_from_agent_waiting() {
    // Twenty observed edit-seconds within a full minute: the legacy presence
    // rule sees the whole foreground minute, while V10 uses actual bits only.
    let inputs: Vec<_> = (0..20).map(f64::from).collect();
    let sample = vec![focus(0.0, Class::Editor, "app"), input_window(60.0, &inputs)];
    assert_eq!(seconds(&sample), 20.0);
    let legacy: f64 = Rule::V9.apply(&sample).iter().map(|c| c.end - c.start).sum();
    assert!(legacy >= 20.0, "legacy comparison remains replayable");
    let idle = vec![focus(0.0, Class::AgentApp, "app"),
        Event::new(0.0, Some("app".into()), Kind::AgentStart { session: "a".into() }),
        input_window(60.0, &[]),
        Event::new(60.0, Some("app".into()), Kind::ReplyDone { session: "a".into(), reply_words: 600, tools: 2, files_changed: 1, model: None })];
    assert_eq!(seconds(&idle), 0.0);
    assert!(!parallax_core::credit::agent_turns(&idle).is_empty());
}

#[test]
fn generic_foreground_only_counts_if_linked_to_the_project() {
    let work = vec![focus(0.0, Class::Other, "repo"), input_window(60.0, &[2.0, 4.0])];
    assert_eq!(seconds(&work), 2.0);
    let unknown = vec![Event::new(0.0, None, Kind::Focus { class: Class::BrowserUnknown, app: None }), input_window(60.0, &[2.0, 4.0])];
    assert_eq!(seconds(&unknown), 0.0);
}

#[test]
fn short_thinking_inside_active_work_counts_but_idle_or_switches_do_not() {
    let mut e = vec![focus(0.0, Class::Editor, "repo"), input_window(60.0, &[2.0, 3.0, 11.0, 12.0])];
    assert_eq!(seconds(&e), 11.0);
    assert!(credit_v10(&e).iter().any(|span| span.start == 4.0 && span.end == 11.0 && span.class == CreditClass::Bridge));
    e.push(focus(7.0, Class::Terminal, "repo"));
    assert_eq!(seconds(&e), 4.0, "a different work surface cannot bridge");
    let idle = vec![focus(0.0, Class::AgentApp, "repo"), input_window(60.0, &[2.0, 13.0])];
    assert_eq!(seconds(&idle), 2.0, "separate nudges are not work bursts");
    let longer = vec![focus(0.0, Class::Editor, "repo"), input_window(60.0, &[2.0, 3.0, 35.0, 36.0])];
    assert_eq!(seconds(&longer), 4.0, "a thirty-one-second gap isn't joined automatically");
}

fn heartbeat(at: f64, ai_lines: Option<i64>, human_lines: Option<i64>) -> Event {
    Event::new(at, Some("repo".into()), Kind::Heartbeat {
        at, editor: Some("editor".into()), language: None, category: None, path: Some("src/main.rs".into()),
        write: false, ai_lines, human_lines,
    })
}

#[test]
fn manual_heartbeats_copy_the_120_second_cap_without_doubling_native_input() {
    let mut e = vec![focus(0.0, Class::Editor, "repo"), heartbeat(10.0, None, None)];
    assert_eq!(seconds(&e), 0.0, "first heartbeat has no duration");
    e.push(heartbeat(55.0, None, None));
    assert_eq!(seconds(&e), 45.0);
    e.push(heartbeat(355.0, None, None));
    assert_eq!(seconds(&e), 165.0, "the five-minute gap contributes only 120 seconds");
    e.push(input_window(360.0, &[340.0, 341.0, 342.0]));
    assert_eq!(seconds(&e), 165.0, "native input overlapping a heartbeat is not added again");
}

#[test]
fn agent_only_or_stale_editor_heartbeats_do_not_earn_manual_credit() {
    let mut e = vec![heartbeat(10.0, None, None), heartbeat(110.0, Some(20), Some(0))];
    assert_eq!(seconds(&e), 0.0);
    let mut stale = heartbeat(120.0, None, None);
    stale.ts = 10_000.0;
    e.push(stale);
    assert_eq!(seconds(&e), 0.0);
    e.push(heartbeat(130.0, Some(20), Some(1)));
    e.push(Event::new(110.0, None, Kind::Pause { until: 125.0 }));
    assert_eq!(seconds(&e), 105.0, "manual evidence still respects pause");
}
