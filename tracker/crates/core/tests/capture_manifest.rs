//! From the log the desktop recorder writes to a packet, and the claim checked second by second on made-up sessions.
use parallax_core::capture::*;
use parallax_core::evidence::{normalize, subtract, SourceRange};
use parallax_core::submission::*;
use serde_json::json;

const BASE: i64 = 1_800_000_000_000;
const FIXTURE: &str = include_str!("fixtures/submission_v2.json");

fn range(from: i64, to: i64) -> SourceRange {
    SourceRange::new(BASE + from * 1000, BASE + to * 1000).unwrap()
}

/// Whole seconds since the session began
fn seconds(r: SourceRange) -> (i64, i64) {
    ((r.start_ms - BASE) / 1000, (r.end_ms - BASE) / 1000)
}

fn entry(json: serde_json::Value) -> LogEntry {
    serde_json::from_value(json).unwrap()
}

/// As `footage::Entry` in the desktop app encodes them, with what a packet must not hold.
fn open(t: i64) -> LogEntry {
    entry(json!({"event": "open", "t": t * 1000, "version": 1, "started_at": BASE,
        "surface": {"kind": "window", "name": "secret-plan.md - Editor", "app": "editor.exe"}}))
}

fn frame(t: i64) -> LogEntry {
    entry(json!({"event": "frame", "t": t * 1000, "n": t + 1, "width": 1280, "height": 720, "bytes": 90_000}))
}

fn miss(t: i64, reason: &str) -> LogEntry {
    entry(json!({"event": "miss", "t": t * 1000, "reason": reason}))
}

fn pause(t: i64) -> LogEntry {
    entry(json!({"event": "pause", "t": t * 1000}))
}

fn resume(t: i64) -> LogEntry {
    entry(json!({"event": "resume", "t": t * 1000}))
}

fn stop(t: i64) -> LogEntry {
    entry(json!({"event": "stop", "t": t * 1000, "reason": "user"}))
}

fn segment(seq: u32, entries: Vec<LogEntry>) -> LogSegment {
    LogSegment { seq, entries }
}

fn read(segments: &[LogSegment]) -> Capture {
    read_log(segments, 10_000).unwrap()
}

fn covered(capture: &Capture) -> Vec<(i64, i64)> {
    let ends = capture.stretches.iter().map(|s| SourceRange { start_ms: s[0].at_ms, end_ms: s[s.len() - 1].at_ms });
    ends.map(seconds).collect()
}

fn gaps(capture: &Capture) -> Vec<(i64, i64, GapReason)> {
    capture.gaps.iter().map(|(r, reason)| (seconds(*r).0, seconds(*r).1, *reason)).collect()
}

fn source() -> CaptureSource {
    CaptureSource { capture_session_id: "session".into(), device_id: "device".into(), surface_id: "surface".into() }
}

/// The synthetic packet with this session as its only footage and all of `selection` as human project work.
fn packet(capture: &Capture, selection: SourceRange, cuts: Vec<SourceRange>) -> Packet {
    let mut p = parse_packet(FIXTURE).unwrap();
    p.selection = vec![selection];
    p.supported_human = vec![selection];
    p.project_time = vec![selection];
    p.pending_human.clear();
    p.edits.cuts = cuts;
    (p.media, p.capture_gaps) = capture.manifest(&source(), &p.selection, |_| None);
    let sent: Vec<Vec<bool>> = p.media.iter().map(|m| sent_pictures(m, &p.edits)).collect();
    for (picture, sent) in p.media.iter_mut().flat_map(|m| &mut m.pictures).zip(sent.into_iter().flatten()) {
        picture.derivative_digest = sent.then(|| format!("sha256:{}", "b".repeat(64)));
    }
    p
}

#[test]
fn steps_are_covered_only_between_pictures_taken_on_time() {
    let capture = read(&[
        segment(1, vec![open(0), frame(0), frame(2), frame(4), frame(14), pause(20), resume(50), frame(50)]),
        // A new segment goes on where the last one ended.
        segment(2, vec![open(60), frame(60), miss(70, "locked"), frame(100), frame(110)]),
        segment(3, vec![open(120), frame(120), frame(136), frame(146), stop(149)]),
    ]);
    assert_eq!(covered(&capture), [(0, 14), (50, 60), (100, 120), (136, 146)]);
    assert_eq!(
        gaps(&capture),
        [
            (14, 20, GapReason::Edge),
            (20, 50, GapReason::Paused),
            (60, 100, GapReason::Locked),
            (120, 136, GapReason::Stalled),
            (146, 149, GapReason::Edge),
        ]
    );
}

#[test]
fn a_lone_picture_covers_nothing() {
    let capture = read(&[segment(1, vec![open(0), frame(0), stop(9)])]);
    assert!(capture.stretches.is_empty());
    assert_eq!(gaps(&capture), [(0, 9, GapReason::Edge)]);
}

#[test]
fn lost_pictures_and_missing_segments_are_gaps() {
    let capture = read(&[
        segment(1, vec![open(0), frame(0), frame(10), miss(20, "lost"), frame(30), frame(40)]),
        segment(2, vec![]),
        segment(3, vec![open(50), frame(50), frame(60)]),
    ]);
    assert_eq!(covered(&capture), [(0, 10), (30, 40), (50, 60)]);
    assert_eq!(gaps(&capture), [(10, 30, GapReason::Lost), (40, 50, GapReason::Dropped)]);
}

/// Keeping footage can begin a segment while a picture is being taken. The picture is then dated before the segment.
#[test]
fn a_picture_dated_before_its_segment_does_not_make_a_gap_overlap_footage() {
    let capture = read(&[segment(4, vec![open(12), miss(12, "locked"), frame(10), frame(20)])]);
    assert_eq!(covered(&capture), [(10, 20)]);
    assert!(gaps(&capture).is_empty());

    let two_at_once = read(&[segment(1, vec![open(0), frame(0), frame(10), frame(10), frame(20)])]);
    assert_eq!(two_at_once.stretches[0].len(), 3);
}

#[test]
fn a_log_that_makes_no_sense_is_refused() {
    let read = |segments: &[LogSegment]| read_log(segments, 10_000).unwrap_err();
    assert_eq!(read(&[]), "empty log");
    assert_eq!(read(&[segment(1, vec![frame(0)])]), "log segment has no beginning");
    assert_eq!(read(&[segment(2, vec![open(0)]), segment(1, vec![open(60)])]), "log segments out of order");
    let version = entry(json!({"event": "open", "t": 0, "version": 2, "started_at": BASE, "surface": {"kind": "screen"}}));
    assert_eq!(read(&[segment(1, vec![version])]), "unknown log version");
    let other = entry(json!({"event": "open", "t": 60_000, "version": 1, "started_at": 5, "surface": {"kind": "window"}}));
    assert_eq!(read(&[segment(1, vec![open(0)]), segment(2, vec![other])]), "log segments of different capture sessions");
    let far = entry(json!({"event": "frame", "t": u64::MAX, "n": 1, "width": 1, "height": 1, "bytes": 1}));
    assert_eq!(read(&[segment(1, vec![open(0), far])]), "invalid log time");
    assert_eq!(read_log(&[segment(1, vec![open(0)])], 60_000), Err("unsupported picture interval"));
}

#[test]
fn a_recorded_session_becomes_a_packet_without_its_private_names() {
    let mut frames: Vec<LogEntry> = (0..=30).map(|i| frame(i * 10)).collect();
    frames.insert(0, open(0));
    frames.push(stop(306));
    let capture = read(&[segment(1, frames)]);
    let p = packet(&capture, range(0, 306), vec![range(100, 130)]);
    let claim = replay(&p).unwrap();
    // 30 s cut, the step before the cut without its picture, and the edge after the last picture.
    assert_eq!((claim.cut_ms, claim.unshown_ms, claim.uncovered_ms), (30_000, 10_000, 6_000));
    assert_eq!(claim.submitted, vec![range(0, 90), range(130, 300)]);

    let sent = canonical_json(&p).unwrap();
    assert!(!sent.contains("secret") && !sent.contains("editor.exe"));
    assert!(sent.contains("\"surface_kind\":\"window\""));
}

#[test]
fn only_pictures_inside_the_selection_go_along() {
    let mut entries: Vec<LogEntry> = (0..=12).map(|i| frame(i * 10)).collect();
    entries.insert(0, open(0));
    let capture = read(&[segment(1, entries)]);
    let p = packet(&capture, range(15, 60), vec![]);
    let times: Vec<i64> = p.media[0].pictures.iter().map(|p| (p.at_ms - BASE) / 1000).collect();
    assert_eq!(times, [20, 30, 40, 50, 60]);
    let claim = replay(&p).unwrap();
    assert_eq!((claim.uncovered, claim.submitted), (vec![range(15, 20)], vec![range(20, 60)]));
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as i64
    }
}

/// A session with pictures, late pictures, misses, pauses and segments that are gone.
fn session(dice: &mut Dice) -> Vec<LogSegment> {
    let mut segments = Vec::new();
    let (mut t, mut paused) = (0, false);
    for seq in 1..=8 {
        let mut entries = vec![open(t)];
        for _ in 0..dice.roll(8) {
            entries.push(match dice.roll(12) {
                _ if paused => {
                    paused = false;
                    resume(t)
                }
                0 => {
                    paused = true;
                    pause(t)
                }
                1 => miss(t, "hidden"),
                _ => frame(t),
            });
            t += [2, 10, 10, 10, 10, 15, 16, 25][dice.roll(8) as usize];
        }
        if dice.roll(6) > 0 {
            segments.push(segment(seq, entries));
        }
    }
    segments
}

#[test]
fn made_up_sessions_agree_with_a_count_second_by_second() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut with_cuts = 0;
    for _ in 0..400 {
        let segments = session(&mut dice);
        let Ok(capture) = read_log(&segments, 10_000) else {
            continue;
        };
        let from = dice.roll(60);
        let selection = range(from, from + 100 + dice.roll(400));
        let cuts: Vec<SourceRange> = (0..dice.roll(4))
            .filter_map(|_| {
                let start = from + dice.roll(400);
                let cut = SourceRange { start_ms: BASE + start * 1000, end_ms: BASE + (start + 1 + dice.roll(40)) * 1000 };
                SourceRange::new(cut.start_ms, cut.end_ms.min(selection.end_ms))
            })
            .collect();
        let p = packet(&capture, selection, cuts.clone());
        let claim = replay(&p).unwrap();
        assert_eq!(claim.eligible_ms, claim.uncovered_ms + claim.cut_ms + claim.unshown_ms + claim.submitted_ms);

        // What a reviewer holds: the pictures that were sent, and where the recorder says there is a gap.
        let in_any = |ranges: &[SourceRange], at: i64| ranges.iter().any(|r| (r.start_ms..r.end_ms).contains(&at));
        let pictures = p.media.iter().flat_map(|m| m.pictures.iter().map(move |p| (&m.fragment_id, p)));
        let sent: Vec<(&String, i64)> =
            pictures.filter(|(_, p)| p.derivative_digest.is_some()).map(|(id, p)| (id, p.at_ms)).collect();
        assert!(sent.iter().all(|(_, at)| !in_any(&cuts, *at)));
        let mut by_hand = Vec::new();
        let mut at = selection.start_ms;
        while at < selection.end_ms {
            let before = sent.iter().filter(|(_, t)| *t <= at).max_by_key(|(_, t)| *t);
            let after = sent.iter().filter(|(_, t)| *t > at).min_by_key(|(_, t)| *t);
            let vouched = before.zip(after).is_some_and(|(a, b)| a.0 == b.0 && b.1 - a.1 <= 15_000);
            if vouched && !in_any(&cuts, at) {
                by_hand.extend(SourceRange::new(at, at + 1000));
            }
            at += 1000;
        }
        assert_eq!(claim.submitted, normalize(&by_hand));

        // Cutting more never brings time back.
        if !cuts.is_empty() {
            with_cuts += 1;
            let fewer = replay(&packet(&capture, selection, cuts[1..].to_vec())).unwrap();
            assert!(subtract(&claim.submitted, &fewer.submitted).is_empty());
        }
    }
    assert!(with_cuts > 100);
}
