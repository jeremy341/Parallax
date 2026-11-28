//! What the current rule (credit_v8) counts, scenario by scenario. These pin today's behaviour, good and bad,
//! so that every change to the rule shows up as a changed number here.
//!
//! The events are built the way parallaxd writes them (agent/src/recorder.rs): while the person is active, one
//! `present` a minute carrying a bit for each second with input; after 60 s without input, one `idle`.

use std::collections::BTreeMap;

use parallax_core::credit::{credit_v8, CreditClass};
use parallax_core::event::{input_bits, Class, Event, Kind};

const T0: f64 = 1_790_000_000.0;
const IDLE_AFTER: u32 = 60;

#[derive(Default)]
struct Day {
    events: Vec<Event>,
    inputs: Vec<u32>, // seconds after T0 with keyboard or mouse input
}

impl Day {
    fn add(&mut self, at: u32, kind: Kind) {
        let mut e = Event::new(T0 + f64::from(at), Some("me/project".into()), kind);
        e.harness = Some("claude-code".into());
        self.events.push(e);
    }
    fn window(&mut self, at: u32, class: Class) {
        self.add(at, Kind::Focus { class, app: None });
    }
    /// Input in every `every`-th second of from..to.
    fn input(&mut self, from: u32, to: u32, every: usize) {
        self.inputs.extend((from..to).step_by(every));
    }
    fn prompt(&mut self, at: u32, words: usize, pasted: bool) {
        self.add(at, Kind::Prompt { words, pasted, model: None, session: "s".into(), shape: None, version: None, via: None });
        self.add(at, Kind::AgentStart { session: "s".into() });
    }
    fn reply(&mut self, at: u32, words: usize) {
        self.add(at, Kind::ReplyDone { session: "s".into(), reply_words: words, tools: 0, files_changed: 0, model: None });
    }

    /// Adds the presence and idle records the app would have written for the input.
    fn recorded(&self) -> Vec<Event> {
        let mut out = self.events.clone();
        let mut inputs = self.inputs.clone();
        inputs.sort_unstable();
        inputs.dedup();
        let mut i = 0;
        while i < inputs.len() {
            let start = inputs[i];
            let mut last = start;
            while i + 1 < inputs.len() && inputs[i + 1] - last < IDLE_AFTER {
                i += 1;
                last = inputs[i];
            }
            i += 1;
            let idle_at = last + IDLE_AFTER;
            let mut tick = start + 60;
            // The timer stops at idle, so the unfinished last minute is never written (recorder.rs, Msg::Idled).
            while tick < idle_at {
                let seen: Vec<f64> = inputs.iter().map(|&s| T0 + f64::from(s)).filter(|&t| t >= T0 + f64::from(tick) - 60.0 && t < T0 + f64::from(tick)).collect();
                out.push(Event::new(T0 + f64::from(tick), None, Kind::Present { input: Some(input_bits(T0 + f64::from(tick), &seen)) }));
                tick += 60;
            }
            out.push(Event::new(T0 + f64::from(idle_at), None, Kind::Idle {}));
        }
        out.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        out
    }

    /// Counted seconds in total and per class, and the latest counted second.
    fn counted(&self) -> (i64, BTreeMap<String, i64>, i64) {
        let credits = credit_v8(&self.recorded());
        let mut by_class: BTreeMap<String, f64> = BTreeMap::new();
        let mut last = T0;
        for c in &credits {
            let name = match c.class {
                CreditClass::Typing => "typing",
                CreditClass::Reading => "reading",
                CreditClass::Editing => "editing",
                CreditClass::Terminal => "terminal",
                CreditClass::Testing => "testing",
                CreditClass::Bridge => "bridge",
                CreditClass::Trip => "trip",
                _ => "other",
            };
            *by_class.entry(name.to_string()).or_default() += c.end - c.start;
            last = last.max(c.end);
        }
        let total: f64 = by_class.values().sum();
        (total.round() as i64, by_class.into_iter().map(|(k, v)| (k, v.round() as i64)).collect(), (last - T0).round() as i64)
    }
}

fn show(name: &str, day: &Day) -> (i64, BTreeMap<String, i64>, i64) {
    let r = day.counted();
    println!("{name:<44} total {:>5}s  last counted at {:>5}s  {:?}", r.0, r.2, r.1);
    r
}

/// Two minutes writing a 60-word prompt in the agent's terminal, sent at 120 s.
fn wrote_a_prompt() -> Day {
    let mut d = Day::default();
    d.window(0, Class::AgentTerminal);
    d.input(0, 120, 1);
    d.prompt(120, 60, false);
    d
}

#[test]
fn what_counts_today() {
    println!();

    // A. Walk away while the agent works for an hour.
    let mut away = wrote_a_prompt();
    away.reply(3720, 500);
    let a = show("A  walk away, agent works 1 h, replies", &away);

    // B. The agent never replies (crash, closed terminal). Person comes back 3 h later for a minute.
    let mut crashed = wrote_a_prompt();
    crashed.input(10_800, 10_860, 1);
    let b = show("B  no reply ever, back after 3 h for 1 min", &crashed);

    // Control for A and B: the prompt alone.
    let c0 = show("   (just the prompt)", &wrote_a_prompt());

    // C. A long reply arrives; for 20 minutes the person only nudges the mouse every 30 s.
    let mut nudge = wrote_a_prompt();
    nudge.reply(150, 2000);
    nudge.input(150, 1350, 30);
    let c = show("C  2000-word reply, mouse nudge every 30 s", &nudge);

    // D. Same, but another app is in front while they nudge.
    let mut elsewhere = wrote_a_prompt();
    elsewhere.reply(150, 2000);
    elsewhere.window(150, Class::Other);
    elsewhere.input(150, 1350, 30);
    let d = show("D  same, but a non-work window in front", &elsewhere);

    // E. Reading carefully for 5 minutes without touching mouse or keyboard.
    let mut still = wrote_a_prompt();
    still.reply(130, 2000);
    still.input(430, 431, 1);
    let e = show("E  reads 5 min, hands off", &still);

    // E2. The same reading, but touching the mouse once every 50 s, or once every 70 s.
    let scroll = |every: usize| {
        let mut d = wrote_a_prompt();
        d.reply(130, 2000);
        d.input(150, 750, every);
        d
    };
    let e50 = show("E2 reads 10 min, one scroll every 50 s", &scroll(50));
    let e70 = show("E3 reads 10 min, one scroll every 70 s", &scroll(70));

    // F. No agent running: work, 170 s with no input at all (same window), work again.
    let mut gap = Day::default();
    gap.window(0, Class::Terminal);
    gap.input(0, 120, 1);
    gap.input(290, 410, 1);
    let f = show("F  terminal, 170 s silent gap, no agent", &gap);

    // F2. The same silent gap while an agent turn is running in the project.
    let mut busy = Day::default();
    busy.window(0, Class::Terminal);
    busy.input(0, 120, 1);
    busy.add(119, Kind::AgentStart { session: "other".into() });
    busy.input(290, 410, 1);
    let f2 = show("F2 same gap while an agent runs", &busy);

    // G. A 17-word prompt in English, and the same request in a language written without spaces (counted as 1 word).
    let words = |n: usize| {
        let mut d = Day::default();
        d.window(0, Class::AgentTerminal);
        d.input(0, 60, 1);
        d.prompt(60, n, false);
        d
    };
    let english = show("G1 17-word prompt", &words(17));
    let no_spaces = show("G2 same request, counted as 1 word", &words(1));

    // H. Twelve minutes of real typing that ends in a 400-word prompt, which the reader marks as pasted.
    let mut long = Day::default();
    long.window(0, Class::AgentTerminal);
    long.input(0, 720, 1);
    long.prompt(720, 400, true);
    let h = show("H  12 min typing a 400-word prompt", &long);

    // I. Ten minutes of hand coding in an editor, no agent at all.
    let mut hand = Day::default();
    hand.window(0, Class::Editor);
    hand.input(0, 600, 1);
    let i = show("I  10 min hand coding, no agent", &hand);

    // J. The same ten minutes while an agent turn runs in the project, with no editor plugin to show hand edits.
    let mut beside = Day::default();
    beside.window(0, Class::AgentTerminal);
    beside.input(0, 5, 1);
    beside.prompt(5, 3, false);
    beside.window(6, Class::Editor);
    beside.input(6, 600, 1);
    let j = show("J  same, while an agent runs, no plugin", &beside);

    // Counted seconds today. A change to the rule should change a number here, on purpose.
    let expect = |name: &str, got: i64, want: i64| assert_eq!(got, want, "{name}");
    // An agent working alone adds nothing, with or without a reply.
    expect("A", a.0, c0.0);
    expect("B", b.0, c0.0);
    expect("prompt only", c0.0, 103);
    // A mouse nudge earns the whole reading budget; reading with still hands earns nothing.
    expect("C", c.0, 775);
    expect("D", d.0, 103);
    expect("E", e.0, 103);
    expect("E2", e50.0, 693);
    expect("E3", e70.0, 153);
    // A silent gap under 3 minutes is counted, unless an agent is running.
    expect("F", f.0, 410);
    expect("F2", f2.0, 270);
    // Known faults.
    expect("G1", english.0, 29);
    expect("G2", no_spaces.0, 0);
    expect("H", h.0, 103);
    // Hand coding counts alone, and vanishes beside a running agent without an editor plugin.
    expect("I", i.0, 600);
    expect("J", j.0, 5);
}
