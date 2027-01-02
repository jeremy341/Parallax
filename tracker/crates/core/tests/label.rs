use parallax_core::credit::{Credit, CreditClass};
use parallax_core::event::{App, Class, Event, Kind};
use parallax_core::label::{label, Labelled};

fn event(ts: f64, harness: Option<&str>, kind: Kind) -> Event {
    let mut e = Event::new(ts, Some("game".into()), kind);
    e.harness = harness.map(str::to_string);
    e
}

fn reply(ts: f64, harness: &str, session: &str) -> Event {
    let kind = Kind::ReplyDone { session: session.into(), reply_words: 1, tools: 0, files_changed: 0, model: None };
    event(ts, Some(harness), kind)
}

fn span(start: f64, end: f64, class: CreditClass) -> Credit {
    Credit { start, end, project: Some("game".into()), class }
}

fn shown(out: &[Labelled]) -> Vec<(f64, f64, Option<&str>, Option<&str>)> {
    out.iter().map(|l| (l.credit.start, l.credit.end, l.tool.as_deref(), l.language.as_deref())).collect()
}

#[test]
fn a_span_is_cut_where_the_app_changes_and_keeps_its_length() {
    let events = [reply(100.0, "codex", "a"), reply(300.0, "command-code", "b")];
    let out = label(&[span(0.0, 500.0, CreditClass::Reading)], &events);
    assert_eq!(shown(&out), [(0.0, 200.0, Some("codex"), None), (200.0, 500.0, Some("command-code"), None)]);
}

#[test]
fn a_session_t3_code_noted_is_named_for_it() {
    let events = [
        event(1000.5, Some("t3-code"), Kind::ReadingOffer {}),
        reply(1000.0, "claude-code", "in-t3"),
        reply(9000.0, "claude-code", "in-a-terminal"),
    ];
    let out = label(&[span(900.0, 1000.0, CreditClass::Reading), span(8900.0, 9000.0, CreditClass::Reading)], &events);
    assert_eq!(shown(&out), [(900.0, 1000.0, Some("t3-code"), None), (8900.0, 9000.0, Some("claude-code"), None)]);
}

#[test]
fn replies_from_while_nothing_listened_do_not_count_against_t3_code() {
    // The tracker was off for the first replies, so T3 Code's notes of them were never heard.
    let events = [
        reply(100.0, "claude-code", "in-t3"),
        reply(200.0, "claude-code", "in-t3"),
        reply(300.0, "claude-code", "in-t3"),
        event(20_000.5, Some("t3-code"), Kind::ReadingOffer {}),
        reply(20_000.0, "claude-code", "in-t3"),
        // T3 Code was being heard from here, and did not note this one.
        reply(21_000.0, "claude-code", "in-a-terminal"),
    ];
    let out = label(&[span(19_900.0, 20_000.0, CreditClass::Reading), span(20_900.0, 21_000.0, CreditClass::Reading)], &events);
    assert_eq!(shown(&out), [(19_900.0, 20_000.0, Some("t3-code"), None), (20_900.0, 21_000.0, Some("claude-code"), None)]);
}

#[test]
fn editing_is_the_editors_even_beside_an_agent() {
    let heartbeat = Kind::Heartbeat {
        at: 50.0,
        editor: Some("vscode".into()),
        language: Some("Rust".into()),
        category: None,
        path: None,
        write: true,
        ai_lines: None,
        human_lines: None,
    };
    let events = [reply(10.0, "claude-code", "a"), event(50.0, None, heartbeat)];
    let out = label(&[span(0.0, 60.0, CreditClass::Editing)], &events);
    assert_eq!(shown(&out), [(0.0, 60.0, Some("vscode"), Some("Rust"))]);
    // With no plugin it is still editing, in an editor nothing names.
    let out = label(&[span(0.0, 60.0, CreditClass::Editing)], &events[..1]);
    assert_eq!(shown(&out), [(0.0, 60.0, Some("editor"), None)]);
}

#[test]
fn the_agent_app_in_front_is_what_was_used() {
    let events = [
        event(0.0, None, Kind::Focus { class: Class::AgentApp, app: Some(App::ClaudeDesktop) }),
        reply(30.0, "claude-code", "a"),
        event(60.0, None, Kind::Focus { class: Class::Other, app: None }),
    ];
    let out = label(&[span(0.0, 90.0, CreditClass::Interaction)], &events);
    assert_eq!(shown(&out), [(0.0, 60.0, Some("claude-desktop"), None), (60.0, 90.0, Some("claude-code"), None)]);
}

#[test]
fn an_agents_edit_gives_the_language_and_nothing_far_away_speaks() {
    let edit = Kind::AgentEdit { session: "a".into(), path: "src/app.svelte".into(), added: 1, removed: 0 };
    let events = [event(100.0, Some("codex"), edit)];
    let out = label(&[span(90.0, 110.0, CreditClass::Reading), span(90_000.0, 90_060.0, CreditClass::Reading)], &events);
    assert_eq!(shown(&out), [(90.0, 110.0, Some("codex"), Some("Svelte")), (90_000.0, 90_060.0, None, None)]);
}
