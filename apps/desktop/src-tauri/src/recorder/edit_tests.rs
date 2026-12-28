use std::sync::atomic::{AtomicU32, Ordering};

use super::super::footage::{Clock, Cover, End, Miss, Surface, SurfaceKind};
use super::super::kept::KeptKind;
use super::super::proof;
use super::super::replay::{Grab, Seen, LIMIT_BYTES};
use super::*;

/// The tracker's own cut math, so that both sides cannot drift apart unnoticed.
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../../../tracker/crates/core/src/evidence.rs"]
mod evidence;

const STEP: i64 = 10_000;
const SIZE: (u32, u32) = (160, 96);

/// Not encryption: it only checks that everything is opened as what it was sealed as.
const LABELLED: Seal = Seal {
    close: |bytes, context| Ok([context.as_bytes(), b"\0", bytes].concat()),
    open: |bytes, context| {
        let rest = bytes.strip_prefix(context.as_bytes());
        let rest = rest.and_then(|rest| rest.strip_prefix(b"\0"));
        rest.map(<[u8]>::to_vec)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    },
};

struct Bench {
    rec: Recorder,
    now: Clock,
    wall: i64,
    root: PathBuf,
    size: (u32, u32),
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Says which one it is, so that it can be found again anywhere it leaks to.
fn marked(n: u32) -> Vec<u8> {
    format!("<picture {n}>").into_bytes()
}

impl Bench {
    /// `pictures` of them, ten seconds apart, kept as one clip.
    fn new(pictures: u32) -> (Self, String, i64) {
        let mut b = Self::empty();
        let start = b.wall;
        b.shoot(pictures, marked);
        let id = b.keep();
        (b, id, start)
    }

    fn empty() -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "parallax-edit-test-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let now = Clock {
            total_ms: 5_000_000,
            awake_ms: 5_000_000,
        };
        let mut rec = Recorder::new(root.clone(), LABELLED, LIMIT_BYTES, 30 * 60_000);
        let surface = Surface {
            kind: SurfaceKind::Window,
            name: "Letter to my doctor".to_string(),
            app: Some("Secretwriter".to_string()),
        };
        rec.start(surface, "window:1:2", now, 1_800_000_000_000)
            .unwrap();
        Self {
            rec,
            now,
            wall: 1_800_000_000_000,
            root,
            size: SIZE,
        }
    }

    fn pass(&mut self, ms: i64) {
        self.now.total_ms += ms as u64;
        self.now.awake_ms += ms as u64;
        self.wall += ms;
    }

    fn tick(&mut self, grab: Grab) {
        let tick = self.rec.begin_tick(self.now, self.wall).unwrap();
        let saved = tick.save(&grab);
        self.rec.end_tick(tick, grab, saved);
        self.rec.disk.run_pending();
    }

    fn shoot(&mut self, pictures: u32, draw: impl Fn(u32) -> Vec<u8>) {
        for i in 0..pictures {
            if i > 0 {
                self.pass(STEP);
            }
            let n = self.rec.active(self.now).unwrap().frames + 1;
            let (width, height) = self.size;
            self.tick(Grab::Frame {
                file: draw(n),
                width,
                height,
                seen: Seen::default(),
            });
        }
    }

    fn keep(&mut self) -> String {
        self.rec.save(30 * 60_000, self.now, self.wall).unwrap();
        let clips = self.rec.list(self.now);
        clips.iter().map(|r| r.id.clone()).max().unwrap()
    }

    fn restart(&mut self) {
        self.rec.disk.run_pending();
        self.rec = Recorder::new(self.root.clone(), LABELLED, LIMIT_BYTES, 30 * 60_000);
        self.rec.load(self.now, self.wall);
    }

    fn cut(&mut self, id: &str, start_ms: i64, end_ms: i64) -> Edited {
        let range = Range { start_ms, end_ms };
        self.rec.edit(id, Change::Cut { range }).unwrap()
    }

    /// Every picture a reviewer can get, as bytes.
    fn sent(&self, id: &str) -> Vec<Vec<u8>> {
        let review = self.rec.edited(id).unwrap().review;
        let pictures = review.pictures.iter();
        pictures
            .map(|p| {
                self.rec
                    .review_picture(id, p.at_ms)
                    .unwrap()
                    .open()
                    .unwrap()
            })
            .collect()
    }

    fn picture_files(&self) -> usize {
        self.rec.disk.run_pending();
        let runs = children(&self.root.join("footage"));
        let files = runs.iter().flat_map(|(_, dir)| children(dir));
        files.filter(|(name, _)| name.ends_with(".pic")).count()
    }

    fn edit_files(&self) -> usize {
        self.rec.disk.run_pending();
        children(&self.root.join(EDITS)).len()
    }
}

fn secs(start: i64, ranges: &[Range]) -> Vec<(i64, i64)> {
    let relative = |at: i64| (at - start) / 1000;
    let ranges = ranges.iter();
    ranges
        .map(|r| (relative(r.start_ms), relative(r.end_ms)))
        .collect()
}

#[test]
fn without_edits_a_reviewer_gets_all_that_was_captured() {
    let (b, id, start) = Bench::new(7);
    let edited = b.rec.edited(&id).unwrap();
    assert_eq!(edited.review.covered_ms, 60_000);
    assert_eq!(edited.captured_ms, 60_000);
    assert_eq!(secs(start, &edited.review.covered), [(0, 60)]);
    assert_eq!(b.sent(&id), (1..=7).map(marked).collect::<Vec<_>>());
    assert!(edited.left_out.is_empty() && edited.review.cuts.is_empty());
    assert_eq!(b.edit_files(), 0);
}

#[test]
fn a_cut_reaches_to_the_pictures_that_stay_and_takes_only_that_time() {
    let (mut b, id, start) = Bench::new(7);
    // From just before the picture at 20 s until just after the one at 30 s.
    let edited = b.cut(&id, start + 19_000, start + 31_000);
    assert_eq!(secs(start, &edited.review.cuts), [(10, 40)]);
    assert_eq!(secs(start, &edited.review.covered), [(0, 10), (40, 60)]);
    assert_eq!(edited.review.covered_ms, 30_000);
    assert_eq!(edited.cut_pictures, 2);
    let kept: Vec<_> = [1, 2, 5, 6, 7].map(marked).to_vec();
    assert_eq!(b.sent(&id), kept);
    for gone in [start + 20_000, start + 30_000, start + 25_000, 0] {
        assert!(b.rec.review_picture(&id, gone).is_err());
    }
    // The user's own view still has everything.
    assert_eq!(b.rec.playback(&id, b.now).unwrap().frames.len(), 7);
}

#[test]
fn a_cut_between_two_pictures_takes_the_time_between_them_and_neither_picture() {
    let (mut b, id, start) = Bench::new(4);
    let edited = b.cut(&id, start + 12_000, start + 13_000);
    assert_eq!(secs(start, &edited.review.covered), [(0, 10), (20, 30)]);
    assert_eq!(edited.cut_pictures, 0);
    assert_eq!(b.sent(&id).len(), 4);
}

#[test]
fn overlapping_and_repeated_cuts_take_time_once_and_can_be_undone() {
    let (mut b, id, start) = Bench::new(13);
    b.cut(&id, start + 20_000, start + 50_000);
    b.cut(&id, start + 40_000, start + 70_000);
    let edited = b.cut(&id, start + 40_000, start + 70_000);
    assert_eq!(edited.cuts.len(), 2);
    assert_eq!(secs(start, &edited.review.cuts), [(10, 70)]);
    assert_eq!(edited.review.covered_ms, 60_000);

    let range = edited.cuts[0].range;
    let edited = b.rec.edit(&id, Change::Uncut { range }).unwrap();
    assert_eq!(secs(start, &edited.review.cuts), [(30, 70)]);
    let range = edited.cuts[0].range;
    let edited = b.rec.edit(&id, Change::Uncut { range }).unwrap();
    assert_eq!(edited.review.covered_ms, edited.captured_ms);
    assert_eq!(b.edit_files(), 0, "nothing is left to say what was private");
}

#[test]
fn a_picture_with_no_time_left_beside_it_is_not_sent() {
    let (mut b, id, start) = Bench::new(6);
    b.cut(&id, start + 10_000, start + 11_000);
    let edited = b.cut(&id, start + 30_000, start + 31_000);
    // 20 s lies between two cuts. 0 s has none after it.
    assert_eq!(secs(start, &edited.review.covered), [(40, 50)]);
    let alone = |l: &&LeftOut| l.why == Why::Alone;
    assert_eq!(edited.left_out.iter().filter(alone).count(), 2);
    assert_eq!(b.sent(&id), [marked(5), marked(6)]);
}

#[test]
fn the_first_and_the_last_picture_can_be_cut() {
    let (mut b, id, start) = Bench::new(4);
    b.cut(&id, start - 5_000, start + 1);
    let edited = b.cut(&id, start + 30_000, start + 99_000);
    assert_eq!(secs(start, &edited.review.covered), [(10, 20)]);
    assert_eq!(b.sent(&id), [marked(2), marked(3)]);
    assert!(edited.cuts.iter().all(|c| c.range.start_ms >= start));

    let outside = Range::new(start + 40_000, start + 50_000).unwrap();
    assert!(b.rec.edit(&id, Change::Cut { range: outside }).is_err());
    let backwards = Range {
        start_ms: start + 20_000,
        end_ms: start,
    };
    assert!(b.rec.edit(&id, Change::Cut { range: backwards }).is_err());
}

#[test]
fn gaps_are_told_with_their_reason_except_inside_a_cut() {
    let mut b = Bench::empty();
    let start = b.wall;
    b.shoot(3, marked);
    b.pass(4_000);
    b.rec.pause(b.now);
    b.pass(60_000);
    b.rec.resume(b.now);
    b.shoot(3, marked);
    b.pass(STEP);
    b.tick(Grab::Miss(Miss::Blocked));
    b.pass(STEP);
    b.shoot(2, marked);
    let id = b.keep();
    let reasons = |edited: &Edited| -> Vec<Cover> {
        let gaps = edited.review.gaps.iter();
        gaps.map(|gap| gap.reason).collect()
    };
    let before = b.rec.edited(&id).unwrap();
    assert!(reasons(&before).contains(&Cover::Missing(Miss::Blocked)));
    assert!(reasons(&before).contains(&Cover::Paused));

    // From the last picture before the refused one until the first after it.
    let edited = b.cut(&id, start + 104_000, start + 125_000);
    assert!(!reasons(&edited).contains(&Cover::Missing(Miss::Blocked)));
    assert!(reasons(&edited).contains(&Cover::Paused));
}

#[test]
fn a_review_names_no_window_app_project_file_or_picture_number() {
    let (mut b, id, start) = Bench::new(7);
    b.rec.work("hidden-project", b.wall, b.now, b.wall);
    b.cut(&id, start + 20_000, start + 21_000);
    let run = b.rec.runs[0].id.clone();
    let review = serde_json::to_value(b.rec.edited(&id).unwrap().review).unwrap();
    let text = review.to_string();
    for private in ["Letter", "Secretwriter", "hidden-project", &id, &run] {
        assert!(!text.contains(private), "{private} is in {text}");
    }
    let mut names: Vec<&String> = review.as_object().unwrap().keys().collect();
    names.sort();
    let known = [
        "covered",
        "covered_ms",
        "cuts",
        "gaps",
        "masks",
        "pictures",
        "span",
    ];
    assert_eq!(names, known);
    let picture = review["pictures"][0].as_object().unwrap();
    assert_eq!(
        picture.keys().collect::<Vec<_>>(),
        ["at_ms", "height", "width"]
    );
}

#[test]
fn edits_belong_to_the_footage_so_every_recording_that_shares_it_has_them() {
    let (mut b, first, start) = Bench::new(4);
    b.pass(STEP);
    b.shoot(3, marked);
    let second = b.keep();
    assert_ne!(first, second);
    b.cut(&first, start + 20_000, start + 21_000);
    assert!(!b.sent(&second).contains(&marked(3)));
    // One that only the longer recording has is not listed in the shorter one.
    b.cut(&second, start + 60_000, start + 61_000);
    assert_eq!(b.rec.edited(&first).unwrap().cuts.len(), 1);
    assert_eq!(b.rec.edited(&second).unwrap().cuts.len(), 2);

    b.rec.delete(&first).unwrap();
    assert!(!b.sent(&second).contains(&marked(3)));
}

#[test]
fn edits_outlive_a_restart_and_go_with_the_footage() {
    let (mut b, id, start) = Bench::new(4);
    let before = b.cut(&id, start + 20_000, start + 21_000).review;
    b.rec.stop(End::User, b.now);
    b.restart();
    assert_eq!(b.rec.edited(&id).unwrap().review, before);
    assert_eq!(b.edit_files(), 1);
    fs::write(b.root.join(EDITS).join("20200101-000000.bin"), "x").unwrap();
    b.restart();
    assert_eq!(b.edit_files(), 1, "edits of footage that is gone");

    b.rec.delete(&id).unwrap();
    b.rec.discard();
    assert_eq!((b.edit_files(), b.picture_files()), (0, 0));
}

#[test]
fn edits_that_cannot_be_read_show_nothing_rather_than_everything() {
    let (mut b, id, start) = Bench::new(4);
    b.cut(&id, start + 20_000, start + 21_000);
    b.rec.disk.run_pending();
    let file = edits_path(&b.root, &b.rec.runs[0].id);
    let good = fs::read(&file).unwrap();
    let newer = String::from_utf8(good.clone()).unwrap();
    let newer = newer.replace("\"version\":1", "\"version\":2");
    for bad in [
        &b"nonsense"[..],
        b"",
        &good[..good.len() - 1],
        newer.as_bytes(),
    ] {
        fs::write(&file, bad).unwrap();
        b.restart();
        assert!(b.rec.edited(&id).is_err());
        assert!(b.rec.review_picture(&id, start).is_err());
        assert!(b.rec.erase_cut(&id).is_err());
        let range = Range::new(start, start + 1).unwrap();
        assert!(b.rec.edit(&id, Change::Cut { range }).is_err());
    }
    fs::write(&file, good).unwrap();
    b.restart();
    assert_eq!(b.rec.edited(&id).unwrap().cuts.len(), 1);
}

#[test]
fn deleting_what_was_cut_removes_the_files_and_the_review_stays_the_same() {
    let (mut b, id, start) = Bench::new(7);
    let range = b.cut(&id, start + 20_000, start + 31_000).cuts[0].range;
    let before = b.rec.edited(&id).unwrap().review;
    let used = b.rec.used();
    let edited = b.rec.erase_cut(&id).unwrap();
    assert_eq!(edited.review, before);
    assert_eq!((edited.cut_pictures, b.picture_files()), (0, 5));
    assert!(edited.cuts[0].deleted);
    assert!(b.rec.used() < used);
    assert!(b.rec.edit(&id, Change::Uncut { range }).is_err());
    assert!(b.rec.picture(&id, 3).is_err());

    // Capture was still on. It goes on, and a restart reads the same.
    b.pass(STEP);
    b.shoot(2, marked);
    b.rec.stop(End::User, b.now);
    b.restart();
    let after = b.rec.edited(&id).unwrap();
    assert_eq!(after.review.cuts, before.cuts);
    assert!(after.cuts[0].deleted);
    // The clip does not grow. The two new pictures are in the buffer.
    assert_eq!(b.rec.playback(&id, b.now).unwrap().frames.len(), 5);
    assert_eq!(b.picture_files(), 7);
    for (name, path) in children(&b.root.join("footage").join(&b.rec.runs[0].id)) {
        let file = fs::read(path).unwrap();
        let has = |n| file.windows(11).any(|part| part == &marked(n)[..]);
        assert!(!has(3) && !has(4), "{name}");
    }
}

#[test]
fn pictures_cut_while_still_on_their_way_are_not_written_afterwards() {
    let (mut b, _, start) = Bench::new(1);
    // Three the writer has not got to.
    for n in 2..=4 {
        b.pass(STEP);
        let tick = b.rec.begin_tick(b.now, b.wall).unwrap();
        let grab = Grab::Frame {
            file: marked(n),
            width: SIZE.0,
            height: SIZE.1,
            seen: Seen::default(),
        };
        let saved = tick.save(&grab);
        b.rec.end_tick(tick, grab, saved);
    }
    b.rec.save(30 * 60_000, b.now, b.wall).unwrap();
    let id = b
        .rec
        .list(b.now)
        .iter()
        .map(|r| r.id.clone())
        .max()
        .unwrap();
    // Alone on the disk, the first one has no time beside it that could be shown.
    assert!(b.rec.edited(&id).unwrap().review.pictures.is_empty());
    b.cut(&id, start + 1_000, start + STEP * 3 + 1);
    b.rec.erase_cut(&id).unwrap();
    // Only the one from before the cut is left.
    assert_eq!(b.picture_files(), 1);
}

#[cfg(windows)]
#[test]
fn a_cut_picture_that_could_not_be_deleted_goes_at_the_next_start() {
    use std::os::windows::fs::OpenOptionsExt;

    let (mut b, id, start) = Bench::new(7);
    b.cut(&id, start + 20_000, start + 31_000);
    let (path, _) = b.rec.runs[0].picture(3);
    // The writer lets go of its own handles once the files are on the disk.
    b.rec.disk.let_go();
    let held = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let from = b.rec.disk.mark();
    b.rec.erase_cut(&id).unwrap();
    let to = b.rec.disk.mark();
    b.rec.disk.run_pending();
    assert!(!b.rec.disk.wait(from, to));
    assert_eq!(b.picture_files(), 6);
    drop(held);
    // The app goes away before it tries again.
    b.restart();
    assert_eq!(b.picture_files(), 5);
    assert!(b.rec.edited(&id).unwrap().cuts[0].deleted);
}

#[test]
fn a_cut_from_a_longer_recording_is_deleted_only_as_far_as_this_one_goes() {
    let (mut b, _, start) = Bench::new(6);
    b.pass(STEP);
    b.shoot(12, marked);
    b.rec.stop(End::User, b.now);
    let long = b.keep();
    b.cut(&long, start + 40_000, start + 90_000);
    let run = b.rec.runs[0].id.clone();
    b.rec
        .add_kept(KeptKind::Clip, run, (1, 1), None, None, b.wall + 5_000)
        .unwrap();
    let short = b.keep_id_of(1);
    let edited = b.rec.erase_cut(&short).unwrap();
    assert!(
        !edited.cuts[0].deleted,
        "some of its pictures are still there"
    );
    assert!(b.rec.edited(&long).unwrap().cut_pictures > 0);
    assert!(b.rec.erase_cut(&long).unwrap().cuts[0].deleted);
}

impl Bench {
    /// The kept recording that holds only this many segments
    fn keep_id_of(&self, segments: usize) -> String {
        let holds = |id: &String| {
            let kept = &self.rec.kept[self.rec.position(id).unwrap()];
            self.rec.segments(kept).1.len() == segments
        };
        let mut ids = self.rec.list(self.now).into_iter().map(|r| r.id);
        ids.find(holds).unwrap()
    }
}

/// Made up footage, cuts and areas, checked against the tracker's claim math and against what must never happen.
#[test]
fn whatever_is_cut_the_rest_agrees_with_the_tracker_and_holds_nothing_private() {
    let mut seed: u64 = 7;
    let mut random = move |below: i64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((seed >> 33) as i64) % below
    };
    let theirs = |ranges: &[Range]| -> Vec<evidence::SourceRange> {
        let ranges = ranges.iter();
        ranges
            .filter_map(|r| evidence::SourceRange::new(r.start_ms, r.end_ms))
            .collect()
    };
    for _ in 0..3000 {
        let mut at = 1_000;
        let (mut shots, mut stretches) = (Vec::new(), Vec::new());
        for n in 1..=(2 + random(12) as u32) {
            let next = at + 1 + random(12);
            let (width, height) = [(32, 32), (64, 32)][(random(8) == 0) as usize];
            shots.push(Shot {
                n,
                at_ms: at,
                width,
                height,
            });
            let captured = random(5) > 0;
            stretches.push(Known {
                range: Range::new(at, next).unwrap(),
                reason: [Cover::Paused, Cover::Captured][captured as usize],
            });
            at = next;
        }
        stretches.pop();
        let span = Range::new(1_000, shots.last().unwrap().at_ms).unwrap();
        let source = Source {
            span,
            shots,
            stretches,
        };
        let mut some = |up_to: i64| -> Vec<Range> {
            let some = (0..random(up_to)).filter_map(|_| {
                let from = 995 + random(span.end_ms - 990);
                Range::new(from, from + 1 + random(20))
            });
            some.collect()
        };
        let cuts = some(4);
        let masks = some(3);
        let edits = Edits {
            cuts: (cuts.iter())
                .map(|&range| Cut {
                    range,
                    deleted: false,
                })
                .collect(),
            masks: (masks.iter().enumerate())
                .map(|(i, &range)| Mask {
                    range,
                    x: 16 * (i as u32 % 2),
                    y: 0,
                    width: 16,
                    height: 32,
                    of_width: 32,
                    of_height: 32,
                })
                .collect(),
        };
        let outcome = source.review(&edits);
        let review = &outcome.review;

        let (span, captured) = (theirs(&[span]), theirs(&source.captured()));
        let claim = evidence::preview_recorded_claim(&evidence::ClaimInput {
            supported_human: &span,
            project: &span,
            selection: &span,
            captured: &captured,
            shown: &captured,
            cuts: &theirs(&review.cuts),
            ..Default::default()
        });
        assert_eq!(claim.submitted, theirs(&review.covered));
        assert_eq!(claim.submitted_ms, review.covered_ms);
        assert_eq!(claim.eligible_ms - claim.uncovered_ms, source.captured_ms());

        assert_eq!(outcome.sent.len(), review.pictures.len());
        assert_eq!(
            outcome.sent.len() + outcome.left_out.len(),
            source.shots.len()
        );
        for shot in &outcome.sent {
            assert!(!cuts.iter().any(|cut| cut.holds(shot.at_ms)));
            // Every picture is at the edge of or inside time that is left.
            let shows = |c: &Range| (c.start_ms..=c.end_ms).contains(&shot.at_ms);
            assert!(review.covered.iter().any(shows));
            let on = masks_on(shot, &edits.masks);
            assert!(on
                .iter()
                .all(|m| (m.of_width, m.of_height) == (shot.width, shot.height)));
        }
        for covered in &review.covered {
            assert!(!cuts.iter().any(|cut| cut.within(covered).is_some()));
            // Both ends are shown by a picture that stays.
            for end in [covered.start_ms, covered.end_ms] {
                assert!(review.pictures.iter().any(|p| p.at_ms == end));
            }
        }
        for gap in &review.gaps {
            let known = review.covered.iter().chain(&review.cuts);
            assert!(known.into_iter().all(|r| r.within(&gap.range).is_none()));
        }
    }
}

#[cfg(windows)]
mod covering {
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ImageFormat, Rgb, RgbImage};

    use super::*;

    /// Grey, with something bright at the top left.
    fn scene() -> RgbImage {
        RgbImage::from_fn(SIZE.0, SIZE.1, |x, y| match (x, y) {
            (20..=40, 20..=30) => Rgb([255, 255, 255]),
            _ => Rgb([120, 120, 120]),
        })
    }

    /// As JPEG, which is all that earlier versions kept.
    fn draw(_: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let encoder = JpegEncoder::new_with_quality(&mut out, 80);
        scene().write_with_encoder(encoder).unwrap();
        out
    }

    fn draw_png(_: u32) -> Vec<u8> {
        let mut out = Vec::new();
        scene()
            .write_with_encoder(PngEncoder::new(&mut out))
            .unwrap();
        out
    }

    /// Footage from before an update and after it can lie in one recording.
    #[test]
    fn both_kinds_of_picture_in_one_recording_are_played_cut_and_covered() {
        let mut b = Bench::empty();
        let start = b.wall;
        b.shoot(6, |n| if n < 3 { draw(n) } else { draw_png(n) });
        let id = b.keep();
        let kinds = |sent: &[Vec<u8>]| -> Vec<ImageFormat> {
            sent.iter()
                .map(|p| image::guess_format(p).unwrap())
                .collect()
        };
        let (jpeg, png) = (ImageFormat::Jpeg, ImageFormat::Png);
        assert_eq!(kinds(&b.sent(&id)), [jpeg, jpeg, png, png, png, png]);

        let change = cover(start, start + 50_001, start, [20, 20, 21, 11]);
        b.rec.edit(&id, change).unwrap();
        b.cut(&id, start + 30_000, start + 30_001);
        b.restart();
        let sent = b.sent(&id);
        assert_eq!(kinds(&sent), [jpeg, jpeg, png, png, png]);
        assert!(sent.iter().all(|p| brightest(p) < 200));

        b.rec.erase_cut(&id).unwrap();
        b.restart();
        assert_eq!(b.picture_files(), 5);
        assert_eq!(kinds(&b.sent(&id)), [jpeg, jpeg, png, png, png]);
    }

    fn brightest(jpeg: &[u8]) -> u8 {
        let picture = image::load_from_memory(jpeg).unwrap().to_luma8();
        picture.pixels().map(|p| p.0[0]).max().unwrap()
    }

    fn cover(start: i64, end: i64, on: i64, area: [u32; 4]) -> Change {
        Change::Cover {
            range: Range::new(start, end).unwrap(),
            at_ms: on,
            x: area[0],
            y: area[1],
            width: area[2],
            height: area[3],
        }
    }

    #[test]
    fn an_area_is_painted_over_in_its_range_only_and_takes_no_time() {
        let mut b = Bench::empty();
        let start = b.wall;
        b.shoot(5, draw);
        let id = b.keep();
        let change = cover(start + 10_000, start + 20_001, start, [20, 20, 21, 11]);
        let edited = b.rec.edit(&id, change).unwrap();
        assert_eq!(edited.review.covered_ms, 40_000);
        let mask = &edited.masks[0];
        assert_eq!((mask.x, mask.y, mask.width, mask.height), (16, 16, 32, 16));
        assert_eq!(edited.review.masks, edited.masks);
        assert_eq!(edited.most_covered, 3);
        let bright: Vec<bool> = b.sent(&id).iter().map(|p| brightest(p) > 200).collect();
        assert_eq!(bright, [true, false, false, true, true]);
        assert_eq!(b.sent(&id), b.sent(&id), "the same bytes every time");
        // The user's own view is not painted over.
        let own = b.rec.picture(&id, 2).unwrap().open().unwrap();
        assert!(brightest(&own) > 200);

        let mask = edited.masks[0].clone();
        let edited = b.rec.edit(&id, Change::Uncover { mask }).unwrap();
        assert!(edited.masks.is_empty());
        assert!(b.sent(&id).iter().all(|p| brightest(p) > 200));
    }

    /// A window that was resized shows the private thing somewhere else.
    #[test]
    fn a_picture_of_another_size_is_cut_instead_of_covered_in_the_wrong_place() {
        let mut b = Bench::empty();
        let start = b.wall;
        b.shoot(3, draw);
        b.pass(STEP);
        b.size = (200, 96);
        b.shoot(3, draw);
        let id = b.keep();
        let change = cover(start, start + 60_000, start, [20, 20, 21, 11]);
        let edited = b.rec.edit(&id, change).unwrap();
        assert_eq!(secs(start, &edited.review.covered), [(0, 20)]);
        assert_eq!(secs(start, &edited.review.cuts), [(20, 50)]);
        assert_eq!(edited.left_out.len(), 3);
        assert!(edited.left_out.iter().all(|l| l.why == Why::Covered));
        assert!(b.sent(&id).iter().all(|p| brightest(p) < 200));
    }

    #[test]
    fn nothing_left_to_see_is_no_evidence() {
        let mut b = Bench::empty();
        let start = b.wall;
        b.shoot(4, draw);
        let id = b.keep();
        let whole = |area| cover(start, start + 11_000, start, area);
        assert!(b.rec.edit(&id, whole([0, 0, 160, 96])).is_err());
        assert!(b.rec.edit(&id, whole([160, 0, 1, 1])).is_err());
        assert!(b.rec.edit(&id, whole([0, 0, 0, 5])).is_err());
        b.rec.edit(&id, whole([0, 0, 80, 96])).unwrap();
        let edited = b.rec.edit(&id, whole([80, 0, 80, 96])).unwrap();
        assert_eq!(secs(start, &edited.review.covered), [(20, 30)]);
        assert_eq!(edited.cut_pictures, 0);
        // Only what the user cut is deleted, not what an area hides.
        b.rec.erase_cut(&id).unwrap();
        assert_eq!(b.picture_files(), 4);
    }

    /// The log says how large a picture is. If the file is something else, the area is not where it should be.
    #[test]
    fn a_picture_that_is_not_what_the_log_says_is_not_shown() {
        let mut b = Bench::empty();
        let start = b.wall;
        b.shoot(2, marked);
        let id = b.keep();
        let change = cover(start, start + 1, start, [0, 0, 16, 16]);
        b.rec.edit(&id, change).unwrap();
        assert!(b.rec.review_picture(&id, start).unwrap().open().is_err());
    }
}

#[test]
fn a_request_gets_the_pictures_of_its_minutes_only_with_cuts_and_areas_applied() {
    let (mut b, id, start) = Bench::new(31);
    let taken = |plan: &proof::Plan| plan.pictures.iter().map(|p| (p.at_ms - start) / 1000).collect::<Vec<_>>();
    let all = b.rec.requested(start + 60_000, start + 120_000);
    assert_eq!(taken(&all), [60, 70, 80, 90, 100, 110, 120]);
    assert_eq!((all.covered_ms, all.recorded_ms), (60_000, 60_000));
    assert_eq!(all.recordings.len(), 1);
    assert_eq!(all.recordings[0].range, Range { start_ms: start + 60_000, end_ms: start + 120_001 });

    // Minutes nothing was captured in.
    let none = b.rec.requested(start + 3_600_000, start + 4_000_000);
    assert!(none.pictures.is_empty() && none.recordings.is_empty() && none.recorded_ms == 0);

    b.cut(&id, start + 80_000, start + 90_001);
    let cut = b.rec.requested(start + 60_000, start + 120_000);
    assert_eq!(taken(&cut), [60, 70, 100, 110, 120]);
    assert_eq!((cut.covered_ms, cut.recorded_ms), (30_000, 60_000));
    assert_ne!(cut.version, all.version);
    for chosen in &cut.pictures {
        assert!(b.rec.review_picture(&chosen.recording, chosen.source_ms).is_ok());
    }
    assert!(b.rec.review_picture(&id, start + 80_000).is_err());

    let area = Change::Cover {
        range: Range { start_ms: start, end_ms: start + 200_000 },
        at_ms: start + 60_000,
        x: 0,
        y: 0,
        width: 16,
        height: 16,
    };
    b.rec.edit(&id, area).unwrap();
    let covered = b.rec.requested(start + 60_000, start + 120_000);
    assert_eq!(taken(&covered), taken(&cut));
    assert_ne!(covered.version, cut.version, "what is painted on a picture counts");
}

#[test]
fn a_clip_and_a_longer_recording_of_the_same_minutes_send_each_picture_once() {
    let (mut b, _, start) = Bench::new(7);
    b.pass(STEP);
    b.shoot(6, marked);
    b.keep();
    let plan = b.rec.requested(start, start + 1_800_000);
    assert_eq!(plan.pictures.len(), 13);
    assert_eq!(plan.recordings.len(), 1, "the shorter one adds nothing");
}

#[test]
fn a_request_gets_nothing_from_footage_whose_cuts_cannot_be_read() {
    let (mut b, id, start) = Bench::new(7);
    b.cut(&id, start + 20_000, start + 30_000);
    b.rec.disk.run_pending();
    fs::write(edits_path(&b.root, &b.rec.runs[0].id), b"garbage").unwrap();
    b.restart();
    let plan = b.rec.requested(start, start + 60_000);
    assert!(plan.pictures.is_empty());
    assert_eq!(plan.unreadable, 1);
}
