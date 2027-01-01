//! `parallax_1`, Parallax's own counting rule (docs/parallax-1.md): your hands count first, and words only add what your
//! hands cannot show. It reads all of one person's computers together and no second counts twice.
//!
//! Each kind of evidence makes claims on seconds; a claim says who gets them and how strong it is. The strongest claim
//! wins each second, and short looks elsewhere are filled in last.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use crate::credit::{
    editor_marks, fills, latest, meet, minus, outside, refocus, within, Credit, CreditClass, HEARTBEAT_LAG_SECS,
    IN_EDITOR, PAUSE_MAX_SECS, TRACKING_OFF_UNTIL, TURN_MAX_SECS,
};
use crate::event::{
    decode_input_mask, App, Class, Event, Kind, Place, INPUT_WINDOW_SECS, TEXT_BLOCKS_MAX, TEXT_BLOCK_WORDS_MAX, TEXT_KEY_LEN,
};
use crate::{union, Interval, MIN_PROMPT_WORDS, PASTE_TYPED_WORDS_CAP, READ_WPM, TYPE_WPM};

/// Input counts this long after it, while its window stays in front.
pub const AFTER_INPUT_SECS: f64 = 30.0;
/// The same while an agent runs in the window's project.
pub const AFTER_INPUT_RUNNING_SECS: f64 = 5.0;
pub const TYPING_WPM: f64 = TYPE_WPM;
pub const READING_WPM: f64 = READ_WPM;
/// Once for each prompt, on top of reading its reply.
pub const DECIDE_SECS: f64 = 60.0;
pub const REPLY_MAX_SECS: f64 = 900.0;
pub const REPLY_READABLE_SECS: f64 = 7200.0;
/// A reply counts only in a session written to at most this long before it.
pub const WRITTEN_TO_SECS: f64 = 4.0 * 3600.0;
pub const CHOOSE_SECS: f64 = 15.0;
pub const ANSWER_MAX_SECS: f64 = 600.0;
/// An answer takes no second further back than this, however early the question came.
pub const ANSWER_REACH_SECS: f64 = 3600.0;
/// The longest one prompt took to write, and how far back its input is looked for.
pub const WRITING_MAX_SECS: f64 = 600.0;
/// A turn is not running while it waited this long at most on a question then answered.
pub const ASKED_WAIT_SECS: f64 = 600.0;
/// A window with no project takes it from a prompt at most this far ahead.
pub const NEXT_PROMPT_SECS: f64 = 600.0;
/// Or from the last one at most this far back,
pub const LAST_PROMPT_SECS: f64 = 7200.0;
/// sent no earlier than this before the window came to the front, unless the same computer logged it and the window is an
/// agent's: going back to your agent finds the prompt you sent it.
pub const BEFORE_FRONT_SECS: f64 = 60.0;
pub const DOCS_SECS: f64 = 300.0;
/// What your own change earns each side of it.
pub const OWN_CHANGE_SECS: f64 = 30.0;
/// An agent's edit of the same file this close to a save explains it, and so does an agent running this long before it.
pub const AGENT_EDIT_SECS: f64 = 120.0;
pub const TRIP_SECS: f64 = 30.0;
/// The seconds after input go past the computer's last event only when its log goes on within this long of the input,
/// so an event never changes what was counted long before it.
pub const LOG_REACH_SECS: f64 = 3600.0;
/// A part of a file or page pays only when the computer showed it nowhere this long before.
pub const TEXT_FRESH_SECS: f64 = 24.0 * 3600.0;
/// And only this long after it first did.
pub const TEXT_PAYS_SECS: f64 = 900.0;
/// The person showed it when they had input from this long before it appeared
pub const SHOWN_BEFORE_SECS: f64 = 5.0;
/// to this long after.
pub const SHOWN_AFTER_SECS: f64 = 1.0;
/// The window that shows text can be reported this long after the text.
pub const FOCUS_LAG_SECS: f64 = 5.0;
/// A quiet stretch may outlast the reading time that was left by this much.
pub const QUIET_SLACK_SECS: f64 = 30.0;
/// A docs window showing page text keeps a borrowed project at most this long after the work it came from.
pub const DOCS_READING_SECS: f64 = 3600.0;

/// Times further from 1970 than this are not times.
const TS_LIMIT: f64 = 1e11;
const EPS: f64 = 1e-6;

// The order two claims on one second are settled in.
const HANDS: u8 = 0;
const AGENT_HANDS: u8 = 1;
const AFTER: u8 = 2;
const OWN: u8 = 3;
const TYPED: u8 = 4;
const ANSWERED: u8 = 5;
const READ: u8 = 6;
const SCREEN: u8 = 7;
const TRIP: u8 = 8;

#[derive(Clone, Copy)]
struct Claim {
    lo: f64,
    hi: f64,
    rank: u8,
    device: u32,
    project: u32,
    class: CreditClass,
}

/// A stretch of one front window with one project.
#[derive(Clone, Copy)]
struct Piece {
    lo: f64,
    hi: f64,
    /// Which window it is part of, when that window came to the front and when it left.
    window: usize,
    front: f64,
    left: f64,
    class: Class,
    /// False from a daemon start until the next focus: what is in front is unknown.
    known: bool,
    app: Option<App>,
    /// What the window itself or its editor plugin says.
    shown: Option<u32>,
    /// The project it counts for.
    project: Option<u32>,
}

struct Computer<'a> {
    /// In time order, the journal's order kept between equal times.
    ev: Vec<&'a Event>,
    /// When its log goes on: every event but those of `Kind::is_aside`.
    log: Vec<f64>,
    labels: Vec<Option<u32>>,
    presence: Vec<Interval>,
    /// Input seconds the computer reported one by one, and whole minutes from one that can't.
    masked: Vec<Interval>,
    blanket: Vec<Interval>,
    input: Vec<Interval>,
    /// Idle and daemon starts.
    cuts: Vec<f64>,
    /// Timed pauses, which pause every computer, and tracking switched off, which stops this one.
    paused: Vec<Interval>,
    off: Vec<Interval>,
    /// When a resume was asked for here: it ends another computer's timed pause too. The one tracking writes when it is
    /// switched on again is not one of them.
    resumes: Vec<f64>,
    pieces: Vec<Piece>,
}

impl Computer<'_> {
    /// How far the log goes, looking no later than `t`.
    fn reach(&self, t: f64) -> f64 {
        self.log[..self.log.partition_point(|&at| at <= t)].last().copied().unwrap_or(f64::MIN)
    }
}

fn sane(t: f64) -> bool {
    t.is_finite() && t.abs() <= TS_LIMIT
}

fn is_agent_window(class: Class) -> bool {
    matches!(class, Class::AgentTerminal | Class::AgentApp | Class::WebAgent)
}

/// Where prompts are written and replies read.
fn is_talking(class: Class) -> bool {
    is_agent_window(class) || matches!(class, Class::Editor | Class::Terminal)
}

fn hands_class(class: Class) -> Option<CreditClass> {
    match class {
        Class::Editor => Some(CreditClass::Editing),
        Class::Terminal => Some(CreditClass::Terminal),
        Class::Testing => Some(CreditClass::Testing),
        Class::Docs => Some(CreditClass::Docs),
        Class::AgentTerminal | Class::AgentApp | Class::WebAgent => Some(CreditClass::Interaction),
        Class::BrowserUnknown | Class::Other | Class::Unknown => None,
    }
}

fn known_app(app: Option<App>) -> Option<App> {
    app.filter(|a| *a != App::Unknown)
}

/// The first `budget` seconds of a sorted, disjoint list.
fn earliest(list: &[Interval], budget: f64) -> Vec<Interval> {
    let mut left = budget;
    let mut out = Vec::new();
    for &(s, e) in list {
        if left <= EPS {
            break;
        }
        let take = (e - s).min(left);
        out.push((s, s + take));
        left -= take;
    }
    out
}

fn measure(list: &[Interval]) -> f64 {
    list.iter().map(|&(s, e)| e - s).sum()
}

fn typing_secs(words: usize, pasted: bool) -> f64 {
    let words = if pasted { words.min(PASTE_TYPED_WORDS_CAP) } else { words };
    (60.0 * words as f64 / TYPING_WPM).min(WRITING_MAX_SECS)
}

/// Project names, numbered in name order so nothing depends on the order the computers came in.
struct Names<'a> {
    list: Vec<&'a str>,
    ids: HashMap<&'a str, u32>,
}

impl<'a> Names<'a> {
    fn of(devices: &[&'a [Event]]) -> Names<'a> {
        let all: BTreeSet<&'a str> = devices.iter().flat_map(|d| d.iter()).filter_map(|e| e.project.as_deref()).collect();
        let list: Vec<&'a str> = all.into_iter().collect();
        let ids = list.iter().enumerate().map(|(i, &n)| (n, i as u32)).collect();
        Names { list, ids }
    }

    fn id(&self, name: Option<&str>) -> Option<u32> {
        self.ids.get(name?).copied()
    }
}

/// When agents run, by project. One whose project nothing shows runs in all of them.
#[derive(Default)]
struct Running {
    unnamed: Vec<Interval>,
    named: HashMap<u32, Vec<Interval>>,
}

impl Running {
    fn new(turns: impl Iterator<Item = (Option<u32>, Interval)>) -> Running {
        let mut unnamed = Vec::new();
        let mut named: HashMap<u32, Vec<Interval>> = HashMap::new();
        for (project, iv) in turns {
            match project {
                Some(p) => named.entry(p).or_default().push(iv),
                None => unnamed.push(iv),
            }
        }
        let unnamed = union(unnamed);
        for list in named.values_mut() {
            list.extend_from_slice(&unnamed);
            *list = union(std::mem::take(list));
        }
        Running { unnamed, named }
    }

    fn of(&self, project: Option<u32>) -> &[Interval] {
        project.and_then(|p| self.named.get(&p)).unwrap_or(&self.unnamed)
    }

    /// The first moment at or after `t` an agent runs.
    fn next(&self, project: Option<u32>, t: f64) -> f64 {
        let list = self.of(project);
        list.get(list.partition_point(|iv| iv.1 <= t)).map_or(f64::INFINITY, |iv| iv.0.max(t))
    }

    /// Whether one ran at any moment from `lo` to `hi`, both included.
    fn during(&self, project: Option<u32>, lo: f64, hi: f64) -> bool {
        let list = self.of(project);
        list.get(list.partition_point(|iv| iv.1 <= lo)).is_some_and(|iv| iv.0 <= hi)
    }
}

/// The turns of one computer's sessions, in pieces: each prompt or agent start runs until the session's next one or its
/// reply, at most TURN_MAX later. One nothing ends in that time runs as far as the computer's log goes within it. The
/// second list is those of agents that write through the editor.
fn turns(c: &Computer, names: &Names) -> (Vec<(Option<u32>, Interval)>, Vec<(Option<u32>, Interval)>) {
    #[derive(Clone, Copy)]
    struct Open<'a> {
        from: f64,
        project: Option<(u32, f64)>,
        harness: Option<(&'a str, f64)>,
    }
    let mut open: HashMap<&str, Open> = HashMap::new();
    let mut done: HashMap<&str, Vec<(Open, Option<f64>)>> = HashMap::new();
    let mut answered: HashMap<&str, Vec<Interval>> = HashMap::new();
    for (e, label) in c.ev.iter().zip(&c.labels) {
        match &e.kind {
            // A background turn earns nothing but is an agent running all the same.
            Kind::Prompt { session, .. } | Kind::AgentStart { session } | Kind::BackgroundStart { session } => {
                let last = open.remove(session.as_str());
                if let Some(o) = last {
                    done.entry(session).or_default().push((o, Some(e.ts)));
                }
                let fresh = |at: f64| e.ts < at + TURN_MAX_SECS;
                let project = label.or(names.id(e.project.as_deref())).map(|p| (p, e.ts));
                let harness = e.harness.as_deref().map(|h| (h, e.ts));
                open.insert(session, Open {
                    from: e.ts,
                    project: project.or(last.and_then(|o| o.project).filter(|p| fresh(p.1))),
                    harness: harness.or(last.and_then(|o| o.harness).filter(|h| fresh(h.1))),
                });
            }
            Kind::ReplyDone { session, .. } | Kind::BackgroundDone { session } => {
                if let Some(o) = open.remove(session.as_str()) {
                    done.entry(session).or_default().push((o, Some(e.ts)));
                }
            }
            Kind::Answered { session, asked, .. } if sane(*asked) && *asked < e.ts => {
                answered.entry(session).or_default().push((asked.max(e.ts - ASKED_WAIT_SECS), e.ts));
            }
            _ => {}
        }
    }
    for (session, o) in open {
        done.entry(session).or_default().push((o, None));
    }
    let (mut all, mut in_editor) = (Vec::new(), Vec::new());
    for (session, list) in done {
        let holes = union(answered.remove(session).unwrap_or_default());
        for (o, ended) in list {
            let cap = o.from + TURN_MAX_SECS;
            let until = ended.filter(|&t| t <= cap).unwrap_or_else(|| c.reach(cap));
            if until <= o.from {
                continue;
            }
            let project = o.project.map(|p| p.0);
            let editor = o.harness.is_some_and(|h| IN_EDITOR.contains(&h.0));
            for iv in outside(&within(&holes, o.from, until), o.from, until) {
                all.push((project, iv));
                if editor {
                    in_editor.push((project, iv));
                }
            }
        }
    }
    (all, in_editor)
}

/// One computer's log before any project is worked out.
fn computer<'a>(events: &'a [Event], names: &Names) -> Computer<'a> {
    let mut ev: Vec<&Event> = events.iter().filter(|e| sane(e.ts)).collect();
    // Pauses pair in the order written, so a clock set back between a pause and its resume doesn't part them.
    let marks: Vec<(f64, Option<f64>, bool)> = ev
        .iter()
        .filter_map(|e| match e.kind {
            Kind::Pause { until } if until >= TRACKING_OFF_UNTIL => Some((e.ts, Some(until), true)),
            Kind::Pause { until } if until > e.ts => Some((e.ts, Some(until.min(e.ts + PAUSE_MAX_SECS)), false)),
            Kind::Resume {} => Some((e.ts, None, false)),
            _ => None,
        })
        .collect();
    let windows_of = |tracking_off: bool| {
        let list = marks.iter().enumerate().filter(|(_, m)| m.2 == tracking_off).filter_map(|(i, &(from, until, _))| {
            let end = until?.min(marks.get(i + 1).map_or(f64::INFINITY, |next| next.0));
            (end > from).then_some((from, end))
        });
        list.collect::<Vec<Interval>>()
    };
    let (paused, off) = (windows_of(false), union(windows_of(true)));
    let resumes = marks
        .iter()
        .enumerate()
        .filter(|&(i, m)| m.1.is_none() && !i.checked_sub(1).is_some_and(|before| marks[before].2))
        .map(|(_, m)| m.0)
        .collect();
    ev.sort_by(|a, b| a.ts.total_cmp(&b.ts));
    let labels = fills(&ev).into_iter().map(|p| names.id(p)).collect();
    let cuts: Vec<f64> = ev.iter().filter(|e| matches!(e.kind, Kind::Idle {} | Kind::Start { .. })).map(|e| e.ts).collect();
    let (mut presence, mut masked, mut blanket) = (Vec::new(), Vec::new(), Vec::new());
    for e in &ev {
        let Kind::Present { input } = &e.kind else { continue };
        let cut = cuts[..cuts.partition_point(|&t| t <= e.ts)].last().copied().unwrap_or(f64::MIN);
        let start = e.ts - INPUT_WINDOW_SECS;
        let lo = start.max(cut);
        if e.ts <= lo {
            continue;
        }
        presence.push((lo, e.ts));
        let Some(mask) = input else {
            blanket.push((lo, e.ts));
            continue;
        };
        let bits = decode_input_mask(mask).unwrap_or(0);
        for i in (0..60).filter(|i| bits >> i & 1 == 1) {
            let (s, t) = ((start + f64::from(i)).max(lo), (start + f64::from(i) + 1.0).min(e.ts));
            if t > s {
                masked.push((s, t));
            }
        }
    }
    let on = |list: Vec<Interval>| minus(&union(list), &off);
    let (presence, masked, blanket) = (on(presence), on(masked), on(blanket));
    let pieces = windows(&ev, names);
    let log = ev.iter().filter(|e| !e.kind.is_aside()).map(|e| e.ts).collect();
    Computer { ev, log, labels, presence, masked, blanket, input: Vec::new(), cuts, paused, off, resumes, pieces }
}

/// The front windows, editor ones split by the projects their plugin names.
fn windows(ev: &[&Event], names: &Names) -> Vec<Piece> {
    let mut fronts: Vec<(f64, Class, bool, Option<u32>, Option<App>)> = Vec::new();
    for e in ev {
        let next = match &e.kind {
            Kind::Focus { class, app } => (e.ts, *class, true, names.id(e.project.as_deref()), known_app(*app)),
            Kind::Start { .. } => (e.ts, Class::Unknown, false, None, None),
            Kind::Backends { focus, .. } if focus.is_empty() || focus == "none" => (e.ts, Class::Unknown, false, None, None),
            _ => continue,
        };
        // The same window reported again did not come to the front again.
        if fronts.last().is_some_and(|l| (l.1, l.2, l.3, l.4) == (next.1, next.2, next.3, next.4)) {
            continue;
        }
        fronts.push(next);
    }
    let marks: Vec<(f64, u32)> = editor_marks(ev.iter().map(|e| (e.ts, e.project.as_deref(), &e.kind)))
        .into_iter()
        .filter_map(|(t, p)| Some((t, names.id(Some(p))?)))
        .collect();
    let split = refocus(&fronts.iter().map(|f| (f.0, f.1, f.3)).collect::<Vec<_>>(), &marks);
    let mut out: Vec<Piece> = Vec::with_capacity(split.len());
    for (i, &(lo, _, project)) in split.iter().enumerate() {
        let window = fronts.partition_point(|f| f.0 <= lo) - 1;
        let (front, class, known, _, app) = fronts[window];
        let left = fronts.get(window + 1).map_or(f64::MAX, |f| f.0);
        let hi = split.get(i + 1).map_or(f64::MAX, |s| s.0);
        out.push(Piece { lo, hi, window, front, left, class, known, app, shown: project, project });
    }
    out
}

/// The pieces of `pieces` that overlap [lo, hi).
fn pieces_in(pieces: &[Piece], lo: f64, hi: f64) -> impl Iterator<Item = &Piece> {
    let first = pieces.partition_point(|p| p.hi <= lo);
    pieces[first..].iter().take_while(move |p| p.lo < hi)
}

/// A prompt: when, its project and the computer that logged it.
type Sent = (f64, u32, usize);

/// An agent or terminal window with no project, cut by the project each moment takes from `prompts` (those that fit it,
/// sorted): the next one at most NEXT_PROMPT_SECS ahead and after the window left, else the last one at most
/// LAST_PROMPT_SECS back, and one this computer (`d`) didn't log or in a plain terminal no earlier than BEFORE_FRONT_SECS
/// before the window came to the front.
fn by_prompt(d: usize, piece: Piece, prompts: &[Sent], out: &mut Vec<Piece>) {
    let first = prompts.partition_point(|p| p.0 < piece.lo - LAST_PROMPT_SECS);
    let near: Vec<Sent> = prompts[first..]
        .iter()
        .take_while(|p| p.0 <= piece.left + NEXT_PROMPT_SECS)
        .filter(|p| p.0 >= piece.front - BEFORE_FRONT_SECS || (p.2 == d && is_agent_window(piece.class)))
        .copied()
        .collect();
    let mut cuts = vec![piece.lo, piece.hi];
    for &(t, ..) in &near {
        cuts.extend([t, t - NEXT_PROMPT_SECS, t + LAST_PROMPT_SECS].into_iter().filter(|&c| c > piece.lo && c < piece.hi));
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let start = out.len();
    for pair in cuts.windows(2) {
        let (lo, hi) = (pair[0], pair[1]);
        // Nothing changes inside a cut, so one moment of it stands for all.
        let m = if hi < f64::MAX { lo + (hi - lo) / 2.0 } else { lo + 0.5 };
        let i = near.partition_point(|p| p.0 < m);
        let next = near.get(i).filter(|p| p.0 - m <= NEXT_PROMPT_SECS);
        let last = near[..i].last().filter(|p| m - p.0 <= LAST_PROMPT_SECS);
        let project = next.or(last).map(|p| p.1);
        match out[start..].last_mut() {
            Some(l) if l.project == project => l.hi = hi,
            _ => out.push(Piece { lo, hi, project, ..piece }),
        }
    }
}

/// Names the agent and terminal windows that show no project.
fn name_windows(computers: &mut [Computer]) {
    let mut by_app: HashMap<App, Vec<Sent>> = HashMap::new();
    let mut local: Vec<Vec<Sent>> = vec![Vec::new(); computers.len()];
    for (d, c) in computers.iter().enumerate() {
        for (e, label) in c.ev.iter().zip(&c.labels) {
            let (Kind::Prompt { via, .. }, Some(project)) = (&e.kind, label) else { continue };
            match known_app(*via) {
                Some(app) => by_app.entry(app).or_default().push((e.ts, *project, d)),
                None => local[d].push((e.ts, *project, d)),
            }
        }
    }
    let order = |a: &Sent, b: &Sent| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    by_app.values_mut().for_each(|l| l.sort_by(order));
    local.iter_mut().for_each(|l| l.sort_by(order));
    for (d, (c, local)) in computers.iter_mut().zip(&local).enumerate() {
        let mut out = Vec::with_capacity(c.pieces.len());
        for piece in std::mem::take(&mut c.pieces) {
            let prompts = match piece.class {
                _ if piece.project.is_some() => None,
                Class::AgentTerminal | Class::Terminal => Some(local.as_slice()),
                Class::AgentApp | Class::WebAgent => piece.app.and_then(|a| by_app.get(&a)).map(Vec::as_slice),
                _ => None,
            };
            match prompts {
                Some(prompts) => by_prompt(d, piece, prompts, &mut out),
                None => out.push(piece),
            }
        }
        c.pieces = out;
    }
}

/// Input of a computer that reports whole minutes: none of it while an agent runs in the front window's project.
fn whole_minutes(c: &Computer, running: &Running, docs: bool) -> Vec<Interval> {
    let mut holes = Vec::new();
    if !c.blanket.is_empty() {
        for p in c.pieces.iter().filter(|p| hands_class(p.class).is_some() && (docs || p.class != Class::Docs)) {
            holes.extend(within(running.of(p.project), p.lo, p.hi));
        }
    }
    minus(&c.blanket, &union(holes))
}

fn input_of(c: &Computer, running: &Running, docs: bool) -> Vec<Interval> {
    union([c.masked.clone(), whole_minutes(c, running, docs)].concat())
}

/// Names the docs windows that show no project after the latest work, on any computer, in the DOCS_SECS before each moment:
/// input in a work window that is not docs, or a prompt. A window that shows page text keeps that project while it does.
fn name_docs(computers: &mut [Computer], shown: &[Vec<Shown>]) {
    let unnamed = |p: &Piece| p.class == Class::Docs && p.project.is_none();
    if !computers.iter().any(|c| c.pieces.iter().any(unnamed)) {
        return;
    }
    let mut work: Vec<Vec<(Interval, u32)>> = Vec::new();
    let mut prompts: Vec<(f64, u32)> = Vec::new();
    for c in computers.iter() {
        let mut list = Vec::new();
        for &(s, e) in &c.input {
            for p in pieces_in(&c.pieces, s, e).filter(|p| p.class != Class::Docs && hands_class(p.class).is_some()) {
                if let Some(project) = p.project {
                    list.push(((s.max(p.lo), e.min(p.hi)), project));
                }
            }
        }
        work.push(list);
        for (e, label) in c.ev.iter().zip(&c.labels) {
            if let (Kind::Prompt { .. }, Some(project)) = (&e.kind, label) {
                prompts.push((e.ts, *project));
            }
        }
    }
    prompts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (c, shown) in computers.iter_mut().zip(shown) {
        let pages = in_front(shown, Place::Docs);
        let mut out = Vec::with_capacity(c.pieces.len());
        for piece in std::mem::take(&mut c.pieces) {
            if !unnamed(&piece) {
                out.push(piece);
                continue;
            }
            // Past the computer's last event nothing is credited anyway.
            let end = piece.hi.min(c.reach(f64::INFINITY).max(piece.lo) + INPUT_WINDOW_SECS);
            let from = piece.lo - DOCS_SECS;
            let mut near: Vec<Claim> = Vec::new();
            let mut add = |lo: f64, hi: f64, project: u32| {
                near.push(Claim { lo, hi, rank: 0, device: 0, project, class: CreditClass::Docs })
            };
            for list in &work {
                let first = list.partition_point(|w| w.0 .1 <= from);
                for &((s, e), p) in list[first..].iter().take_while(|w| w.0 .0 < end) {
                    add(s, e, p);
                }
            }
            let first = prompts.partition_point(|p| p.0 < from);
            for &(t, p) in prompts[first..].iter().take_while(|p| p.0 < end) {
                add(t, t + 1e-3, p);
            }
            let seen = strongest(near);
            let mut at = piece.lo;
            for (i, s) in seen.iter().enumerate() {
                let next = seen.get(i + 1).map_or(f64::INFINITY, |n| n.lo);
                let (lo, mut hi) = (s.lo.max(at), next.min(s.hi + DOCS_SECS).min(piece.hi));
                if hi > lo {
                    let cap = next.min(s.hi + DOCS_READING_SECS).min(piece.hi);
                    if cap > hi {
                        hi = showing(&pages, piece.window, hi).min(cap);
                    }
                    if lo > at {
                        out.push(Piece { lo: at, hi: lo, ..piece });
                    }
                    out.push(Piece { lo, hi, project: Some(s.project), ..piece });
                    at = hi;
                }
            }
            if piece.hi > at {
                out.push(Piece { lo: at, ..piece });
            }
        }
        c.pieces = out;
    }
}

/// Where a window showed some text: from when to when that window was in front with it.
#[derive(Clone, Copy)]
struct Front {
    lo: f64,
    hi: f64,
    window: usize,
}

/// One `screen_text` event.
struct Shown {
    ts: f64,
    place: Place,
    /// Each part's key and words; none when the text went away.
    blocks: Vec<(u64, u32)>,
    front: Option<Front>,
}

fn text_key(key: &str) -> Option<u64> {
    (key.len() == TEXT_KEY_LEN && key.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u64::from_str_radix(key, 16).ok()).flatten()
}

/// The text a computer had in front, in the order written. It lasts until the next event of its place or until the
/// window that shows it leaves, and never longer than DOCS_READING_SECS, so nothing hangs on an event older than that.
fn shown(c: &Computer) -> Vec<Shown> {
    let mut out: Vec<Shown> = Vec::new();
    let mut last: HashMap<u8, usize> = HashMap::new();
    for e in &c.ev {
        let Kind::ScreenText { place, blocks } = &e.kind else { continue };
        if let Some(front) = last.insert(*place as u8, out.len()).and_then(|i| out[i].front.as_mut()) {
            front.hi = front.hi.min(e.ts);
        }
        let mut parts: Vec<(u64, u32)> = Vec::new();
        for b in blocks.iter().take(TEXT_BLOCKS_MAX) {
            if let Some(key) = text_key(&b.key).filter(|k| parts.iter().all(|p| p.0 != *k)) {
                parts.push((key, b.words.min(TEXT_BLOCK_WORDS_MAX)));
            }
        }
        let fits = |p: &&Piece| {
            p.known && match place {
                Place::Editor => p.class == Class::Editor,
                Place::Docs => p.class == Class::Docs,
                Place::Unknown => false,
            }
        };
        let front = (!parts.is_empty())
            .then(|| pieces_in(&c.pieces, e.ts, e.ts + FOCUS_LAG_SECS + EPS).filter(fits).last())
            .flatten()
            .map(|p| Front { lo: e.ts.max(p.front), hi: p.left.min(e.ts + DOCS_READING_SECS), window: p.window });
        out.push(Shown { ts: e.ts, place: *place, blocks: parts, front });
    }
    out
}

/// The stretches one place's text was in front, with their windows.
fn in_front(shown: &[Shown], place: Place) -> Vec<Front> {
    shown.iter().filter(|s| s.place == place).filter_map(|s| s.front).filter(|f| f.hi > f.lo).collect()
}

/// How long from `t` on the window goes on showing some text.
fn showing(list: &[Front], window: usize, t: f64) -> f64 {
    let mut end = t;
    for f in &list[list.partition_point(|f| f.hi <= t)..] {
        if f.window != window || f.lo > end + EPS {
            break;
        }
        end = end.max(f.hi);
    }
    end
}

/// A part that can still pay.
struct Block {
    shown: f64,
    left: f64,
}

/// What the parts `ids`, newest shown first, pay from `lo` to `hi`, one after another.
fn spend(blocks: &[Block], ids: &[usize], lo: f64, hi: f64) -> Vec<(usize, f64)> {
    let mut at = lo;
    let mut out = Vec::new();
    for &i in ids {
        let take = blocks[i].left.min(blocks[i].shown + TEXT_PAYS_SECS - at).min(hi - at);
        if take > EPS {
            out.push((i, take));
            at += take;
        }
    }
    out
}

/// Reading a file or a page without touching anything: a quiet stretch between two inputs, with the same text in front
/// all through, as long as the parts on screen had reading time left when it began.
fn screen(d: usize, c: &Computer, shown: &[Shown], running: &Running, holes: &[Interval], out: &mut Vec<Claim>) {
    if shown.is_empty() {
        return;
    }
    let inputs = minus(&c.masked, holes);
    let mut blocks: Vec<Block> = Vec::new();
    // Each key's last mention, and the part it pays for if it does.
    let mut keys: HashMap<u64, (f64, Option<usize>)> = HashMap::new();
    let mut ids: Vec<Vec<usize>> = Vec::with_capacity(shown.len());
    for s in shown {
        let by_hand = s.front.is_some_and(|f| {
            let project = pieces_in(&c.pieces, f.lo, f.lo + EPS).next().and_then(|p| p.project);
            !within(&inputs, s.ts - SHOWN_BEFORE_SECS, s.ts + SHOWN_AFTER_SECS).is_empty() && !running.during(project, s.ts, s.ts)
        });
        let mut live = Vec::new();
        for &(key, words) in &s.blocks {
            let entry = keys.entry(key).or_insert((f64::NEG_INFINITY, None));
            if s.ts - entry.0 > TEXT_FRESH_SECS {
                entry.1 = by_hand.then(|| {
                    blocks.push(Block { shown: s.ts, left: 60.0 * f64::from(words) / READING_WPM });
                    blocks.len() - 1
                });
            }
            entry.0 = s.ts;
            live.extend(entry.1);
        }
        live.sort_by(|&a, &b| blocks[b].shown.total_cmp(&blocks[a].shown).then(a.cmp(&b)));
        ids.push(live);
    }
    let mut spans: Vec<(Front, usize)> =
        shown.iter().enumerate().filter_map(|(i, s)| Some((s.front.filter(|f| f.hi > f.lo)?, i))).collect();
    spans.sort_by(|a, b| a.0.lo.total_cmp(&b.0.lo));
    // Every second a part is in front uses it up, whatever else claims the second.
    let (mut next, mut done) = (0, f64::NEG_INFINITY);
    let mut drain = |blocks: &mut Vec<Block>, to: f64| {
        while let Some(&(front, i)) = spans.get(next) {
            let (lo, hi) = (front.lo.max(done), front.hi.min(to));
            if hi > lo {
                for (block, used) in spend(blocks, &ids[i], lo, hi) {
                    blocks[block].left -= used;
                }
                done = hi;
            }
            if front.hi > to {
                break;
            }
            next += 1;
        }
    };
    for pair in inputs.windows(2) {
        let (a, b) = (pair[0].1, pair[1].0);
        if b - a <= AFTER_INPUT_SECS + EPS {
            continue;
        }
        // The text that last input brought up may be written a little after it.
        let at = (a + SHOWN_BEFORE_SECS).min(b - EPS);
        let first = spans.partition_point(|s| s.0.hi <= at);
        let Some(&(front, i)) = spans.get(first).filter(|s| s.0.lo <= at) else { continue };
        let from = a.max(front.lo);
        let mut until = front.hi;
        for &(f, j) in &spans[first + 1..] {
            if until >= b - EPS || f.window != front.window || f.lo > until + EPS || shown[j].blocks != shown[i].blocks {
                break;
            }
            until = f.hi;
        }
        if until < b - EPS {
            continue;
        }
        // Past idle only a `back` says the screen stayed on and unlocked.
        let went_idle = c.cuts.get(c.cuts.partition_point(|&t| t < a - EPS)).is_some_and(|&t| t < b);
        if went_idle && !returned(c, a, b) {
            continue;
        }
        drain(&mut blocks, from);
        let left: f64 = spend(&blocks, &ids[i], from, f64::INFINITY).iter().map(|p| p.1).sum();
        if left <= EPS || b - a > left + QUIET_SLACK_SECS + EPS {
            continue;
        }
        let hole = holes.get(holes.partition_point(|h| h.1 <= from)).map_or(f64::INFINITY, |h| h.0.max(from));
        let end = b.min(hole);
        for p in pieces_in(&c.pieces, from, end) {
            let (lo, hi) = (p.lo.max(from), p.hi.min(end));
            let stop = running.next(p.project, lo);
            if let Some(project) = p.project {
                claim(out, (lo, hi.min(stop)), SCREEN, d, project, CreditClass::Reading);
            }
            if stop < hi {
                break;
            }
        }
    }
}

/// Whether a `back` says input returned at `b` after the idle stretch that began with the input ending at `a`.
fn returned(c: &Computer, a: f64, b: f64) -> bool {
    let first = c.ev.partition_point(|e| e.ts < b - 2.0);
    c.ev[first..]
        .iter()
        .take_while(|e| e.ts <= b + 10.0)
        .any(|e| matches!(e.kind, Kind::Back { since } if since >= a - 2.0 && since <= a + 1.0))
}

/// A quiet time a `back` ends, on a computer whose front window stayed the same all through it.
struct Away {
    since: f64,
    end: f64,
    /// What that window showed: the project of a window prompts are written in, and an agent window's app.
    showed: Vec<(Option<u32>, Option<App>)>,
}

impl Away {
    /// Every computer's, by when they began.
    fn all(computers: &[Computer], holes: &[Vec<Interval>]) -> Vec<Away> {
        let mut out = Vec::new();
        for (c, holes) in computers.iter().zip(holes) {
            for e in &c.ev {
                let Kind::Back { since } = e.kind else { continue };
                // No reply has more reading time than this left.
                if !sane(since) || since >= e.ts || e.ts - since > REPLY_MAX_SECS + QUIET_SLACK_SECS {
                    continue;
                }
                let idle = c.cuts.get(c.cuts.partition_point(|&t| t < since)).is_some_and(|&t| t <= e.ts);
                if !idle || !within(holes, since, e.ts).is_empty() {
                    continue;
                }
                let pieces: Vec<&Piece> = pieces_in(&c.pieces, since, e.ts).collect();
                let Some(front) = pieces.first().filter(|p| p.lo <= since) else { continue };
                if pieces.iter().any(|p| p.window != front.window) {
                    continue;
                }
                let showed = pieces
                    .iter()
                    .map(|p| (p.project.filter(|_| is_talking(p.class)), p.app.filter(|_| is_agent_window(p.class))))
                    .collect();
                out.push(Away { since, end: e.ts, showed });
            }
        }
        out.sort_by(|a, b| a.since.total_cmp(&b.since).then(a.end.total_cmp(&b.end)));
        out
    }

    /// Whether a reply of `project`, prompted in `app`, could be read there.
    fn shows(&self, project: u32, app: Option<App>) -> bool {
        self.showed.iter().all(|&(p, a)| p == Some(project) || (app.is_some() && a == app))
    }
}

fn claim(out: &mut Vec<Claim>, (lo, hi): Interval, rank: u8, device: usize, project: u32, class: CreditClass) {
    if hi - lo > EPS {
        out.push(Claim { lo, hi, rank, device: device as u32, project, class });
    }
}

/// Input in a work window, and the AFTER_INPUT_SECS after it in that window.
fn hands(d: usize, c: &Computer, running: &Running, paused: &[Interval], out: &mut Vec<Claim>) {
    for &(s, e) in &c.input {
        for p in pieces_in(&c.pieces, s, e) {
            let (Some(class), Some(project)) = (hands_class(p.class), p.project) else { continue };
            let iv = (s.max(p.lo), e.min(p.hi));
            if is_agent_window(p.class) {
                // In the agent's own window, input while it works is watching.
                for part in outside(&within(running.of(p.project), iv.0, iv.1), iv.0, iv.1) {
                    claim(out, part, AGENT_HANDS, d, project, class);
                }
            } else {
                claim(out, iv, HANDS, d, project, class);
            }
        }
        // The seconds after this run of input.
        let first = c.pieces.partition_point(|p| p.lo < e);
        let Some(at) = first.checked_sub(1) else { continue };
        let front = c.pieces[at];
        let idle = c.cuts.get(c.cuts.partition_point(|&t| t < e)).copied().unwrap_or(f64::INFINITY);
        // A pause ends them too, and input inside one has none.
        let pause = paused.get(paused.partition_point(|h| h.1 < e)).map_or(f64::INFINITY, |h| h.0);
        let end = (e + AFTER_INPUT_SECS).min(front.left).min(idle).min(pause).min(c.reach(e + LOG_REACH_SECS));
        let whole_minute = c.masked.get(c.masked.partition_point(|iv| iv.1 < e - EPS)).map_or(true, |iv| iv.0 >= e - EPS);
        for p in c.pieces[at..].iter().take_while(|p| p.lo < end && p.window == front.window) {
            let (Some(class), Some(project)) = (hands_class(p.class), p.project) else { continue };
            let grace = if is_agent_window(p.class) || whole_minute { 0.0 } else { AFTER_INPUT_RUNNING_SECS };
            let stop = running.next(p.project, e + grace);
            claim(out, (p.lo.max(e), p.hi.min(end).min(stop)), AFTER, d, project, class);
        }
    }
}

/// Changes the person made: saves their editor plugin vouches for, and saved files nothing else explains.
fn own_changes(computers: &[Computer], names: &Names, running: &Running, in_editor: &Running, out: &mut Vec<Claim>) {
    let present = union(computers.iter().flat_map(|c| c.presence.iter().copied()).collect());
    let mut edits: HashMap<(u32, &str), Vec<f64>> = HashMap::new();
    for e in computers.iter().flat_map(|c| c.ev.iter()) {
        if let (Kind::AgentEdit { path, .. }, Some(p)) = (&e.kind, names.id(e.project.as_deref())) {
            edits.entry((p, path)).or_default().push(e.ts);
        }
    }
    edits.values_mut().for_each(|l| l.sort_by(f64::total_cmp));
    let near = |map: &HashMap<(u32, &str), Vec<f64>>, key: (u32, &str), at: f64| {
        map.get(&key).is_some_and(|l| l.get(l.partition_point(|&t| t < at - AGENT_EDIT_SECS)).is_some_and(|&t| t <= at + AGENT_EDIT_SECS))
    };
    for (d, c) in computers.iter().enumerate() {
        let mut saved: HashMap<(u32, &str), Vec<f64>> = HashMap::new();
        let mut changed = |at: f64, project: u32| {
            for part in within(&present, at - OWN_CHANGE_SECS, at + OWN_CHANGE_SECS) {
                claim(out, part, OWN, d, project, CreditClass::Editing);
            }
        };
        for e in &c.ev {
            let Kind::Heartbeat { at, write: true, path, ai_lines, human_lines, .. } = &e.kind else { continue };
            if !sane(*at) || (e.ts - at).abs() > HEARTBEAT_LAG_SECS {
                continue;
            }
            let Some(project) = names.id(e.project.as_deref()) else { continue };
            if let Some(path) = path {
                saved.entry((project, path)).or_default().push(*at);
            }
            let typed = human_lines.is_some_and(|n| n > 0);
            if (!typed && ai_lines.is_some_and(|n| n > 0))
                || path.as_deref().is_some_and(|p| near(&edits, (project, p), *at))
                || (!typed && in_editor.during(Some(project), *at, *at))
            {
                continue;
            }
            changed(*at, project);
        }
        saved.values_mut().for_each(|l| l.sort_by(f64::total_cmp));
        for e in &c.ev {
            let Kind::FileSave { paths, .. } = &e.kind else { continue };
            let Some(project) = names.id(e.project.as_deref()) else { continue };
            // A plugin saw these saves, so its word decided.
            if !paths.is_empty() && paths.iter().all(|p| near(&saved, (project, p), e.ts)) {
                continue;
            }
            let typed = !within(&c.input, e.ts - OWN_CHANGE_SECS, e.ts).is_empty();
            let front = c.pieces[..c.pieces.partition_point(|p| p.lo <= e.ts)].last();
            let browser = |p: &Piece| !p.known || matches!(p.class, Class::BrowserUnknown | Class::WebAgent | Class::Docs);
            if !typed || front.map_or(true, browser) || running.during(Some(project), e.ts - AGENT_EDIT_SECS, e.ts) {
                continue;
            }
            changed(e.ts, project);
        }
    }
}

/// Where a reply or a question can be seen, on any computer: by the project the window shows, and by its agent app.
struct Seen {
    project: HashMap<u32, Vec<Interval>>,
    app: HashMap<App, Vec<Interval>>,
}

impl Seen {
    fn new(computers: &[Computer]) -> Seen {
        let mut seen = Seen { project: HashMap::new(), app: HashMap::new() };
        for c in computers {
            for &(s, e) in &c.presence {
                for p in pieces_in(&c.pieces, s, e) {
                    let iv = (s.max(p.lo), e.min(p.hi));
                    if let Some(project) = p.project.filter(|_| is_talking(p.class)) {
                        seen.project.entry(project).or_default().push(iv);
                    }
                    if let Some(app) = p.app.filter(|_| is_agent_window(p.class)) {
                        seen.app.entry(app).or_default().push(iv);
                    }
                }
            }
        }
        seen.project.values_mut().for_each(|l| *l = union(std::mem::take(l)));
        seen.app.values_mut().for_each(|l| *l = union(std::mem::take(l)));
        seen
    }

    fn between(&self, project: u32, app: Option<App>, lo: f64, hi: f64) -> Vec<Interval> {
        let mut out = self.project.get(&project).map_or_else(Vec::new, |l| within(l, lo, hi));
        if let Some(l) = app.and_then(|a| self.app.get(&a)) {
            out.extend(within(l, lo, hi));
            out = union(out);
        }
        out
    }
}

/// Time a prompt took to write: before it when the app says a person typed it there, else on the input of the computer
/// that logged it, in a window that shows its project or none.
fn typing(d: usize, c: &Computer, out: &mut Vec<Claim>) {
    let mut previous: HashMap<&str, f64> = HashMap::new();
    for (e, label) in c.ev.iter().zip(&c.labels) {
        let Kind::Prompt { session, words, pasted, via, .. } = &e.kind else { continue };
        let before = previous.insert(session, e.ts);
        let (Some(project), true) = (*label, *words >= MIN_PROMPT_WORDS) else { continue };
        let budget = typing_secs(*words, *pasted);
        if known_app(*via).is_some() {
            claim(out, (e.ts - budget, e.ts), TYPED, d, project, CreditClass::Typing);
            continue;
        }
        let lo = (e.ts - WRITING_MAX_SECS).max(before.unwrap_or(f64::MIN));
        let fits: Vec<Interval> = pieces_in(&c.pieces, lo, e.ts)
            .filter(|p| is_talking(p.class) && (p.shown.is_none() || p.shown == Some(project)))
            .map(|p| (p.lo.max(lo), p.hi.min(e.ts)))
            .collect();
        for iv in latest(&meet(&within(&c.input, lo, e.ts), &union(fits)), budget) {
            claim(out, iv, TYPED, d, project, CreditClass::Typing);
        }
    }
}

/// Reading replies, and answering questions.
fn reading(d: usize, c: &Computer, seen: &Seen, aways: &[Away], out: &mut Vec<Claim>) {
    // Each session's prompts so far: when, the app it was typed in, and whether a reply has had the minute for it.
    let mut prompted: HashMap<&str, (f64, Option<App>, bool)> = HashMap::new();
    let mut following: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in c.ev.iter().enumerate() {
        if let Kind::Prompt { session, .. } = &e.kind {
            following.entry(session).or_default().push(i);
        }
    }
    for (i, (e, label)) in c.ev.iter().zip(&c.labels).enumerate() {
        match &e.kind {
            Kind::Prompt { session, via, .. } => {
                prompted.insert(session, (e.ts, known_app(*via), false));
            }
            Kind::ReplyDone { session, reply_words, .. } if *reply_words > 0 => {
                let Some(last) = prompted.get_mut(session.as_str()) else { continue };
                let decide = if std::mem::replace(&mut last.2, true) { 0.0 } else { DECIDE_SECS };
                let (at, app) = (last.0, last.1);
                let (Some(project), true) = (*label, e.ts - at <= WRITTEN_TO_SECS) else { continue };
                let words = (60.0 * *reply_words as f64 / READING_WPM).min(REPLY_MAX_SECS);
                let next = following.get(session.as_str()).and_then(|l| l.get(l.partition_point(|&p| p < i))).map(|&p| c.ev[p]);
                let until = next.map_or(f64::INFINITY, |n| n.ts).min(e.ts + REPLY_READABLE_SECS);
                let budget = (words + decide).min(REPLY_MAX_SECS);
                let mut readable = seen.between(project, app, e.ts, until);
                // Read without touching anything, past idle: the whole of a quiet time the reply has the reading time
                // left for, or nothing of it.
                let first = aways.partition_point(|a| a.since < e.ts - REPLY_MAX_SECS - QUIET_SLACK_SECS);
                for away in aways[first..].iter().take_while(|a| a.since < until) {
                    let (from, to) = (away.since.max(e.ts), away.end.min(until));
                    if to <= from || !away.shows(project, app) {
                        continue;
                    }
                    let left = budget - measure(&within(&earliest(&readable, budget), e.ts, from));
                    if away.end - away.since <= left + QUIET_SLACK_SECS + EPS {
                        readable.push((from, to));
                        readable = union(readable);
                    }
                }
                let placed = earliest(&readable, budget);
                for &iv in &placed {
                    claim(out, iv, READ, d, project, CreditClass::Reading);
                }
                // Answered from the app: what no computer showed was read just before writing the answer.
                let Some(next) = next.filter(|n| n.ts - e.ts <= REPLY_READABLE_SECS) else { continue };
                let Kind::Prompt { words: typed, pasted, via, .. } = &next.kind else { continue };
                let short = words - measure(&placed);
                if known_app(*via).is_none() || short <= EPS {
                    continue;
                }
                let start = next.ts - typing_secs(*typed, *pasted);
                if start > e.ts {
                    for iv in latest(&minus(&[(e.ts, start)], &placed), short) {
                        claim(out, iv, READ, d, project, CreditClass::Reading);
                    }
                }
            }
            Kind::Answered { session, asked, shown_words, answer_words, .. } if sane(*asked) && *asked < e.ts => {
                let Some(project) = *label else { continue };
                let app = prompted.get(session.as_str()).filter(|p| e.ts - p.0 <= TURN_MAX_SECS).and_then(|p| p.1);
                let words = *shown_words as f64 / READING_WPM + *answer_words as f64 / TYPING_WPM;
                let budget = (60.0 * words + CHOOSE_SECS).min(ANSWER_MAX_SECS);
                let lo = asked.max(e.ts - ANSWER_REACH_SECS);
                let placed = union(latest(&seen.between(project, app, lo, e.ts), budget));
                for &iv in &placed {
                    claim(out, iv, ANSWERED, d, project, CreditClass::Reading);
                }
                if app.is_some() {
                    for iv in latest(&minus(&[(lo, e.ts)], &placed), budget - measure(&placed)) {
                        claim(out, iv, ANSWERED, d, project, CreditClass::Reading);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Each second to the strongest claim on it: by rank, then the computer added first, then the project's name.
fn strongest(mut claims: Vec<Claim>) -> Vec<Claim> {
    claims.retain(|c| c.hi - c.lo > EPS);
    claims.sort_by(|a, b| a.lo.total_cmp(&b.lo));
    let mut live = BinaryHeap::new();
    let mut out: Vec<Claim> = Vec::new();
    let (mut i, mut t) = (0, f64::NEG_INFINITY);
    loop {
        if live.is_empty() {
            let Some(next) = claims.get(i) else { break };
            t = t.max(next.lo);
        }
        while let Some(c) = claims.get(i).filter(|c| c.lo <= t) {
            live.push(Reverse((c.rank, c.device, c.project, c.class, i)));
            i += 1;
        }
        let Some(&Reverse((.., top))) = live.peek() else { continue };
        let c = claims[top];
        if c.hi <= t {
            live.pop();
            continue;
        }
        let end = c.hi.min(claims.get(i).map_or(f64::INFINITY, |n| n.lo));
        match out.last_mut() {
            Some(l) if t - l.hi < EPS && (l.rank, l.device, l.project, l.class) == (c.rank, c.device, c.project, c.class) => l.hi = end,
            _ => out.push(Claim { lo: t, hi: end, ..c }),
        }
        t = end;
    }
    out
}

/// Input in an agent window that a prompt, answer or reply of the same project explains is shown as that.
fn worded(counted: Vec<Claim>, typed: &HashMap<u32, Vec<Interval>>, read: &HashMap<u32, Vec<Interval>>) -> Vec<Claim> {
    let mut out = Vec::with_capacity(counted.len());
    for c in counted {
        if c.class != CreditClass::Interaction {
            out.push(c);
            continue;
        }
        let mut left = vec![(c.lo, c.hi)];
        let mut parts: Vec<(Interval, CreditClass)> = Vec::new();
        for (by, class) in [(typed, CreditClass::Typing), (read, CreditClass::Reading)] {
            let Some(list) = by.get(&c.project) else { continue };
            let covered = meet(&left, &within(list, c.lo, c.hi));
            left = minus(&left, &covered);
            parts.extend(covered.into_iter().map(|iv| (iv, class)));
        }
        parts.extend(left.into_iter().map(|iv| (iv, c.class)));
        parts.sort_by(|a, b| a.0 .0.total_cmp(&b.0 .0));
        out.extend(parts.into_iter().filter(|p| p.0 .1 - p.0 .0 > EPS).map(|((lo, hi), class)| Claim { lo, hi, class, ..c }));
    }
    out
}

/// Each computer's own claims of input, the seconds after it and own changes, by project.
type ByHand = HashMap<(u32, u32), Vec<Interval>>;

/// A short look elsewhere: a gap of at most TRIP_SECS in a project's counted time, with a window that isn't the project's
/// in front in between on a computer whose hands (or own change) are beside the gap, whichever of them got the second. Only seconds nothing else has, never while the project's own agent
/// window was in front with a turn running, and an earlier trip before a later one.
fn trips(computers: &[Computer], running: &Running, holes: &[Vec<Interval>], by_hand: &ByHand, counted: &[Claim]) -> Vec<Claim> {
    let mut last: HashMap<u32, Claim> = HashMap::new();
    let mut gaps: Vec<(f64, f64, u32, u32)> = Vec::new();
    for c in counted {
        let Some(before) = last.insert(c.project, *c) else { continue };
        let (lo, hi) = (before.hi, c.lo);
        if hi - lo <= EPS || hi - lo > TRIP_SECS + EPS {
            continue;
        }
        let looked_away = |d: u32| {
            let computer = &computers[d as usize];
            let stopped = computer.cuts.get(computer.cuts.partition_point(|&t| t <= lo)).is_some_and(|&t| t < hi);
            let away = pieces_in(&computer.pieces, lo, hi).any(|p| p.known && p.project != Some(c.project));
            away && !stopped && within(&holes[d as usize], lo, hi).is_empty()
        };
        // Words alone, say from a phone, put nobody at a computer.
        let at = |list: &[Interval], t: f64| list.get(list.partition_point(|iv| iv.1 <= t)).is_some_and(|iv| iv.0 <= t);
        let beside = (0..computers.len() as u32).filter(|&d| {
            by_hand.get(&(c.project, d)).is_some_and(|l| at(l, lo - 1e-3) || at(l, hi + 1e-3))
        });
        if let Some(d) = beside.into_iter().find(|&d| looked_away(d)) {
            gaps.push((lo, hi, c.project, d));
        }
    }
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    let taken = union(counted.iter().map(|c| (c.lo, c.hi)).collect());
    // Where each project's own agent window was in front while it ran.
    let mut watched: HashMap<u32, Vec<Interval>> = HashMap::new();
    for p in computers.iter().flat_map(|c| c.pieces.iter()).filter(|p| is_agent_window(p.class)) {
        if let Some(project) = p.project {
            watched.entry(project).or_default().push((p.lo, p.hi));
        }
    }
    for (&project, list) in watched.iter_mut() {
        *list = meet(&union(std::mem::take(list)), running.of(Some(project)));
    }
    let mut out: Vec<Claim> = Vec::new();
    for (lo, hi, project, device) in gaps {
        let watching = watched.get(&project).map_or(&[][..], Vec::as_slice);
        let mut free = minus(&minus(&[(lo, hi)], &taken), watching);
        let earlier: Vec<Interval> = out.iter().rev().take_while(|t| t.hi > lo - TRIP_SECS).map(|t| (t.lo, t.hi)).collect();
        free = minus(&free, &union(earlier));
        for iv in free {
            claim(&mut out, iv, TRIP, device as usize, project, CreditClass::Trip);
        }
    }
    out
}

/// Every computer's timed pauses as one. Each ends at the first resume asked for on another computer after it began; its
/// own computer's marks have already ended it in the order written.
fn shared_pauses(computers: &[Computer]) -> Vec<Interval> {
    let mut resumes: Vec<(f64, usize)> = computers.iter().enumerate().flat_map(|(d, c)| c.resumes.iter().map(move |&t| (t, d))).collect();
    resumes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    for (d, c) in computers.iter().enumerate() {
        for &(from, end) in &c.paused {
            let after = resumes.partition_point(|r| r.0 <= from);
            let lifted = resumes[after..].iter().take_while(|r| r.0 < end).find(|r| r.1 != d);
            out.push((from, lifted.map_or(end, |r| r.0)));
        }
    }
    union(out)
}

/// What a person did across their computers, one journal each, as sorted credits none of which overlaps another. The
/// number is the computer a credit belongs to: the one with the input, or for words the one that logged them.
pub fn parallax_1(devices: &[&[Event]]) -> Vec<(usize, Credit)> {
    let names = Names::of(devices);
    let mut computers: Vec<Computer> = devices.iter().map(|d| computer(d, &names)).collect();
    let (mut all_turns, mut editor_turns) = (Vec::new(), Vec::new());
    for c in &computers {
        let (all, in_editor) = turns(c, &names);
        all_turns.extend(all);
        editor_turns.extend(in_editor);
    }
    let running = Running::new(all_turns.into_iter());
    let in_editor = Running::new(editor_turns.into_iter());

    name_windows(&mut computers);
    for c in &mut computers {
        c.input = input_of(c, &running, false);
    }
    let shown: Vec<Vec<Shown>> = computers.iter().map(shown).collect();
    name_docs(&mut computers, &shown);
    for c in &mut computers {
        c.input = input_of(c, &running, true);
    }

    // A timed pause on any computer pauses all of them until a resume on any of them; tracking switched off stops only
    // that one.
    let timed = shared_pauses(&computers);
    let holes: Vec<Vec<Interval>> = computers.iter().map(|c| union([timed.clone(), c.off.clone()].concat())).collect();
    // Nothing is seen in a pause, so words aren't placed there.
    for c in &mut computers {
        c.presence = minus(&c.presence, &timed);
        c.input = minus(&c.input, &timed);
    }

    let seen = Seen::new(&computers);
    let aways = Away::all(&computers, &holes);
    let mut claims = Vec::new();
    for (d, c) in computers.iter().enumerate() {
        hands(d, c, &running, &holes[d], &mut claims);
        typing(d, c, &mut claims);
        reading(d, c, &seen, &aways, &mut claims);
        screen(d, c, &shown[d], &running, &holes[d], &mut claims);
    }
    own_changes(&computers, &names, &running, &in_editor, &mut claims);

    let mut unpaused = Vec::with_capacity(claims.len());
    for c in claims {
        let holes = &holes[c.device as usize];
        for (lo, hi) in outside(&within(holes, c.lo, c.hi), c.lo, c.hi) {
            unpaused.push(Claim { lo, hi, ..c });
        }
    }

    let mut typed: HashMap<u32, Vec<Interval>> = HashMap::new();
    let mut read: HashMap<u32, Vec<Interval>> = HashMap::new();
    let mut by_hand = ByHand::new();
    for c in &unpaused {
        if c.rank <= OWN {
            by_hand.entry((c.project, c.device)).or_default().push((c.lo, c.hi));
        }
        match c.rank {
            TYPED => typed.entry(c.project).or_default().push((c.lo, c.hi)),
            ANSWERED | READ => read.entry(c.project).or_default().push((c.lo, c.hi)),
            _ => {}
        }
    }
    typed.values_mut().for_each(|l| *l = union(std::mem::take(l)));
    read.values_mut().for_each(|l| *l = union(std::mem::take(l)));
    by_hand.values_mut().for_each(|l| *l = union(std::mem::take(l)));

    let mut counted = worded(strongest(unpaused), &typed, &read);
    let away = trips(&computers, &running, &holes, &by_hand, &counted);
    counted.extend(away);
    counted.sort_by(|a, b| a.lo.total_cmp(&b.lo));

    let mut out: Vec<(usize, Credit)> = Vec::with_capacity(counted.len());
    for c in counted {
        let (device, project) = (c.device as usize, names.list[c.project as usize]);
        match out.last_mut() {
            Some((d, l)) if *d == device && l.class == c.class && c.lo - l.end < EPS && l.project.as_deref() == Some(project) => l.end = c.hi,
            _ => out.push((device, Credit { start: c.lo, end: c.hi, project: Some(project.to_string()), class: c.class })),
        }
    }
    out
}
