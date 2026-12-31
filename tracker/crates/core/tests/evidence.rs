//! The kinds that are evidence only: older readers take them, the chain holds, and nothing is counted for them.

use parallax_core::credit::Rule;
use parallax_core::event::{verify_chain, Class, Event, Exit, Kind, Tool, GENESIS};

fn evidence() -> Vec<Kind> {
    vec![
        Kind::DiffReview { seconds: 90, lines: 12 },
        Kind::ToolRun { tool: Tool::Test, exit: Exit::Failed, seconds: 7, editor: None },
        Kind::Note {},
    ]
}

fn work() -> Vec<Event> {
    let at = |ts: f64, kind| Event::new(1_700_000_000.0 + ts, Some("o/app".into()), kind);
    let mut log = vec![at(0.0, Kind::Focus { class: Class::Editor, app: None })];
    for minute in 1..10 {
        log.push(at(f64::from(minute) * 60.0, Kind::Present { input: Some(format!("{:015x}", (1u64 << 60) - 1)) }));
    }
    log
}

#[test]
fn the_chain_holds_and_a_reader_that_does_not_know_a_kind_keeps_reading() {
    let mut prev = GENESIS.to_string();
    let lines: Vec<String> = evidence()
        .into_iter()
        .map(|kind| {
            let mut e = Event::new(1_700_000_000.5, Some("o/app".into()), kind);
            e.seal(&prev);
            prev = e.hash.clone();
            serde_json::to_string(&e).unwrap()
        })
        .collect();
    assert!(verify_chain(lines.iter().map(String::as_str), Some(GENESIS)).is_ok());
    // What a tracker or server from before a kind makes of it.
    for line in &lines {
        let older = line.replace("\"kind\":\"", "\"kind\":\"not_yet_");
        assert_eq!(serde_json::from_str::<Event>(&older).unwrap().kind, Kind::Unknown);
    }
}

#[test]
fn evidence_is_never_counted() {
    let mut with = work();
    for (i, kind) in evidence().into_iter().enumerate() {
        assert!(!kind.is_activity());
        with.push(Event::new(1_700_000_100.0 + i as f64, Some("o/app".into()), kind));
    }
    with.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    for rule in [Rule::V10, Rule::CURRENT] {
        let counted = rule.apply(&work());
        assert!(!counted.is_empty());
        assert_eq!(format!("{:?}", rule.apply(&with)), format!("{counted:?}"));
    }
}
