//! The synthetic v2 packet: twelve minutes with a picture every ten seconds, two captures that overlap, two minutes
//! without footage, overlapping cuts, some pending time and every optional signal off. `submission_v2_claim.json` holds
//! the claim and digest it must give, so that anything else that reads packets can be checked against the same files.
use parallax_core::capture::GapReason;
use parallax_core::credit::{Credit, CreditClass, ReadingGap};
use parallax_core::evidence::{duration_ms, review_outcome, ClaimPreview, RangeReviewDecision, SourceRange};
use parallax_core::privacy::ObservedActor;
use parallax_core::submission::*;

const FIXTURE: &str = include_str!("fixtures/submission_v2.json");
/// Worked out second by second outside this crate. The digest is the SHA-256 of the fixture as JSON with sorted keys and
/// no whitespace.
const EXPECTED: &str = include_str!("fixtures/submission_v2_claim.json");
const BASE: i64 = 1_800_000_000_000;
/// Eligible, uncovered, cut, unshown, submitted and pending seconds of the fixture.
const TOTALS: [i64; 6] = [600, 120, 113, 20, 347, 80];

#[derive(serde::Deserialize)]
struct Expected {
    preview_digest: String,
    claim: ClaimPreview,
}

fn expected() -> Expected {
    serde_json::from_str(EXPECTED).unwrap()
}

fn at(second: i64) -> i64 {
    BASE + second * 1000
}

fn range(from: i64, to: i64) -> SourceRange {
    SourceRange::new(at(from), at(to)).unwrap()
}

fn packet() -> Packet {
    parse_packet(FIXTURE).unwrap()
}

fn digest(letter: &str) -> String {
    format!("sha256:{}", letter.repeat(64))
}

/// Gives every picture that is sent a digest and takes it from the others, as an export after an edit does.
fn export(p: &mut Packet) {
    for fragment in &mut p.media {
        let sent = sent_pictures(fragment, &p.edits);
        for (picture, sent) in fragment.pictures.iter_mut().zip(sent) {
            let old = picture.derivative_digest.take();
            picture.derivative_digest = sent.then(|| old.unwrap_or_else(|| digest("b")));
        }
    }
}

fn edited(edit: impl FnOnce(&mut Packet)) -> Packet {
    let mut p = packet();
    edit(&mut p);
    export(&mut p);
    p
}

fn totals(packet: &Packet) -> [i64; 6] {
    let c = replay(packet).unwrap();
    [c.eligible_ms, c.uncovered_ms, c.cut_ms, c.unshown_ms, c.submitted_ms, c.pending_ms].map(|ms| {
        assert_eq!(ms % 1000, 0);
        ms / 1000
    })
}

fn rejected(edit: impl FnOnce(&mut Packet)) -> &'static str {
    let mut p = packet();
    edit(&mut p);
    validate(&p).unwrap_err()
}

fn share_browser_context(p: &mut Packet) {
    p.permissions[0].optional.browser_context = true;
    p.permissions[0].optional.reviewer_share = true;
    p.optional_items.push(OptionalItem {
        item_id: "context-1".into(),
        kind: OptionalKind::BrowserContext,
        actor: ObservedActor::Human,
        range: range(190, 200),
        content_digest: digest("d"),
    });
}

/// A corner of the pictures at 10 and 20 seconds
fn mask() -> Mask {
    Mask { fragment_id: "a-1".into(), range: range(10, 25), x: 10, y: 20, width: 200, height: 40 }
}

fn approval(p: &Packet) -> Approval {
    Approval {
        preview_digest: preview_digest(p).unwrap(),
        consent: ConsentReceipt {
            receipt_id: "submit-1".into(),
            purpose: Purpose::ReviewSubmission,
            permission_revision: 1,
            notice_version: "draft-1".into(),
            recipient: Some("program-synthetic".into()),
            granted_at_ms: at(900),
            revoked_at_ms: None,
        },
    }
}

#[test]
fn the_fixture_gives_the_claim_worked_out_by_hand() {
    let claim = replay(&packet()).unwrap();
    assert_eq!(claim, expected().claim);
    assert_eq!(preview_digest(&packet()).unwrap(), expected().preview_digest);
    assert_eq!(totals(&packet()), TOTALS);
    assert_eq!(claim.eligible_ms, claim.uncovered_ms + claim.cut_ms + claim.unshown_ms + claim.submitted_ms);
    assert_eq!(duration_ms(&claim.submitted), claim.submitted_ms);
}

#[test]
fn cuts_subtract_eligible_time_once() {
    // Repeating a cut, or cutting inside one, removes nothing more.
    let again = edited(|p| p.edits.cuts.extend([range(95, 155), range(120, 140), range(100, 185)]));
    assert_eq!(totals(&again), TOTALS);

    // Cuts over time that was never claimable cost nothing: unrecorded, and an agent alone.
    let none = edited(|p| p.edits.cuts = vec![range(430, 500), range(675, 688)]);
    assert_eq!(totals(&none), [600, 120, 0, 0, 480, 90]);
}

/// A picture inside a cut may not stand for the time beside the cut, and without it that time shows nothing.
#[test]
fn a_cut_that_removes_pictures_costs_the_time_up_to_the_next_ones() {
    let cut = |from, to| totals(&edited(|p| p.edits.cuts = vec![range(from, to)]));
    assert_eq!(cut(41, 49), [600, 120, 8, 0, 472, 90]);
    assert_eq!(cut(40, 41), [600, 120, 1, 19, 460, 90]);
    assert_eq!(cut(41, 51), [600, 120, 10, 10, 460, 90]);
    // From one picture to the next: the first goes, the second stays.
    assert_eq!(cut(40, 50), [600, 120, 10, 10, 460, 90]);

    // The picture on the end of the selection covers nothing once those before it are gone, so it is not sent either.
    let tail = edited(|p| p.edits.cuts = vec![range(600, 720)]);
    let last = tail.media[1].pictures.last().unwrap();
    assert_eq!((last.at_ms, &last.derivative_digest), (at(720), &None));
    validate(&tail).unwrap();
}

#[test]
fn a_packet_holds_a_digest_for_exactly_the_pictures_it_sends() {
    let removed = |p: &Packet| p.media[0].pictures.iter().position(|p| p.derivative_digest.is_none()).unwrap();
    let i = removed(&packet());
    assert_eq!(packet().media[0].pictures[i].at_ms, at(100));
    assert_eq!(
        rejected(|p| p.media[0].pictures[i].derivative_digest = Some(digest("b"))),
        "digest of a picture that is not sent"
    );
    assert_eq!(rejected(|p| p.media[0].pictures[0].derivative_digest = None), "picture without a digest");
    assert_eq!(rejected(|p| p.edits.cuts.push(range(50, 51))), "digest of a picture that is not sent");
    assert_eq!(rejected(|p| p.media[0].pictures[0].derivative_digest = Some("sha256:0".into())), "invalid digest");
}

#[test]
fn uncovered_time_is_not_claimable() {
    assert_eq!(replay(&packet()).unwrap().uncovered, vec![range(420, 540)]);

    let unrecorded = edited(|p| p.media.clear());
    assert_eq!(totals(&unrecorded), [600, 600, 0, 0, 0, 0]);

    // A duplicate clip cannot create time.
    let duplicated = edited(|p| {
        let mut copy = p.media[0].clone();
        copy.fragment_id = "a-1-copy".into();
        p.media.push(copy);
    });
    assert_eq!(totals(&duplicated), TOTALS);
}

#[test]
fn few_pictures_cannot_claim_much_time() {
    let far = "pictures too far apart or out of order";
    assert_eq!(rejected(|p| drop(p.media[0].pictures.remove(5))), far);
    assert_eq!(rejected(|p| p.media[0].pictures.swap(1, 2)), far);
    assert_eq!(rejected(|p| p.media[0].pictures[1].at_ms = at(0)), far);
    assert_eq!(rejected(|p| p.media[0].frame_interval_ms = 6_000), far);
    assert_eq!(rejected(|p| p.media[0].frame_interval_ms = 3_600_000), "unsupported picture interval");
    assert_eq!(rejected(|p| p.media[0].frame_interval_ms = 0), "unsupported picture interval");
    assert_eq!(rejected(|p| p.media[0].pictures.truncate(1)), "media fragment needs two pictures");
    assert_eq!(rejected(|p| p.media[0].pictures.clear()), "media fragment needs two pictures");
    // One and a half intervals is the most, as in the recorder.
    assert!(validate(&edited(|p| p.media[2].pictures[1].at_ms = at(285))).is_ok());
    assert_eq!(rejected(|p| p.media[0].pictures[1].at_ms = at(15) + 1), far);
}

#[test]
fn pending_time_stays_apart_and_needs_footage_too() {
    let claim = replay(&packet()).unwrap();
    assert_eq!(claim.pending, vec![range(310, 360), range(690, 720)]);

    // Time that is supported as well is not pending.
    let overlapping = edited(|p| p.pending_human.push(PendingRange { range: range(0, 90), ..p.pending_human[0].clone() }));
    assert_eq!(totals(&overlapping), TOTALS);

    let without = edited(|p| p.pending_human.clear());
    assert_eq!(totals(&without), [600, 120, 113, 20, 347, 0]);
}

#[test]
fn optional_data_and_masks_do_not_change_time() {
    let off = replay(&packet()).unwrap();
    assert_eq!(replay(&edited(share_browser_context)).unwrap(), off);
    assert_eq!(replay(&edited(|p| p.edits.masks.push(mask()))).unwrap(), off);
}

#[test]
fn a_picture_masked_from_edge_to_edge_shows_nothing() {
    let half = |x| Mask { fragment_id: "a-1".into(), range: range(40, 41), x, y: 0, width: 960, height: 1080 };
    assert_eq!(totals(&edited(|p| p.edits.masks = vec![half(0)])), TOTALS);
    assert_eq!(totals(&edited(|p| p.edits.masks = vec![half(0), half(0)])), TOTALS);
    // The step on either side of the picture is gone.
    let both = edited(|p| p.edits.masks = vec![half(960), half(0)]);
    assert_eq!(totals(&both), [600, 120, 113, 40, 327, 80]);
    let corner_free = edited(|p| {
        p.edits.masks = vec![half(0), Mask { height: 1079, ..half(960) }];
    });
    assert_eq!(totals(&corner_free), TOTALS);
}

#[test]
fn a_mask_fits_the_pictures_it_is_for() {
    let with = |edit: fn(&mut Mask)| {
        rejected(|p| {
            p.edits.masks.push(mask());
            edit(&mut p.edits.masks[0]);
        })
    };
    assert_eq!(with(|m| m.fragment_id = "other".into()), "invalid mask");
    assert_eq!(with(|m| m.width = 0), "invalid mask");
    assert_eq!(with(|m| m.x = 1721), "invalid mask");
    assert_eq!(with(|m| m.y = u32::MAX), "invalid mask");
    assert_eq!(with(|m| m.range = range(290, 310)), "invalid mask");
    // Between two pictures it would hide nothing, which the participant should hear.
    assert_eq!(with(|m| m.range = range(11, 19)), "invalid mask");
    // The last picture of a fragment can be masked.
    let last = SourceRange { start_ms: at(720), end_ms: at(720) + 1 };
    let p = edited(|p| p.edits.masks.push(Mask { fragment_id: "a-2".into(), range: last, ..mask() }));
    assert_eq!(validate(&p), Ok(()));
}

#[test]
fn gaps_explain_and_never_contradict_the_footage() {
    let without = edited(|p| p.capture_gaps.clear());
    assert_eq!(totals(&without), TOTALS);
    assert_eq!(rejected(|p| p.capture_gaps[0].range = range(299, 540)), "capture gap overlaps footage");
    assert_eq!(rejected(|p| p.capture_gaps[0].range = range(540, 540 + 181)), "range outside selection");
    assert_eq!(rejected(|p| p.capture_gaps[0].capture_session_id.clear()), "invalid capture gap");
    // Another session has footage there, which says nothing about this one.
    assert_eq!(packet().capture_gaps[0].reason, GapReason::Paused);
}

#[test]
fn digest_is_stable_across_order_and_formatting() {
    let reordered = edited(|p| {
        p.media.reverse();
        p.edits.cuts.reverse();
        p.supported_human.reverse();
        p.pending_human.reverse();
        p.capture_gaps.reverse();
    });
    assert_eq!(preview_digest(&reordered).unwrap(), expected().preview_digest);

    let canonical = canonical_json(&packet()).unwrap();
    assert_eq!(preview_digest(&parse_packet(&canonical).unwrap()).unwrap(), expected().preview_digest);
}

#[test]
fn digest_changes_on_any_edit() {
    let edits: Vec<fn(&mut Packet)> = vec![
        |p| p.packet_id.push('x'),
        |p| p.project_ref.push('x'),
        |p| p.accounting_rule = "credit_v9".into(),
        |p| {
            p.revision = 2;
            p.previous_digest = Some(digest("0"));
        },
        |p| p.selection[0].end_ms += 1,
        |p| p.supported_human[0].end_ms -= 1,
        |p| p.pending_human[0].range.end_ms -= 1,
        |p| p.project_time[0].end_ms -= 1,
        |p| p.edits.cuts[0].start_ms += 1,
        |p| p.edits.cuts.push(range(110, 120)),
        |p| p.edits.masks.push(mask()),
        |p| p.media[0].surface_id.push('x'),
        |p| p.media[0].boot_id = Some("boot-1".into()),
        |p| p.media[0].pictures[0].derivative_digest = Some(digest("e")),
        |p| p.media[0].pictures[1].at_ms += 1,
        |p| {
            p.media.pop();
        },
        |p| p.capture_gaps[0].reason = GapReason::Locked,
        |p| p.permissions[0].mode = Mode::Personal,
        |p| p.permissions[0].optional.browser_context = true,
        |p| p.capture_consents[0].notice_version.push('x'),
        |p| p.capture_consents[0].revoked_at_ms = Some(at(800)),
        share_browser_context,
    ];
    let mut seen = vec![expected().preview_digest];
    for edit in edits {
        let digest = preview_digest(&edited(edit)).unwrap();
        assert!(!seen.contains(&digest), "edit {} left the digest unchanged", seen.len());
        seen.push(digest);
    }
}

#[test]
fn invalid_ranges_are_rejected() {
    let bad = SourceRange { start_ms: at(5), end_ms: at(5) };
    assert_eq!(rejected(|p| p.edits.cuts.push(bad)), "invalid source range");
    assert_eq!(rejected(|p| p.supported_human[0] = bad), "invalid source range");
    assert_eq!(rejected(|p| p.pending_human[0].range = bad), "invalid source range");
    assert_eq!(rejected(|p| p.selection.clear()), "invalid source range");
    assert_eq!(rejected(|p| p.selection[0].start_ms = -1), "invalid source range");
    assert_eq!(rejected(|p| p.selection[0].end_ms = 1 << 53), "invalid source range");
    assert_eq!(rejected(|p| p.edits.cuts.push(range(719, 721))), "range outside selection");
    assert_eq!(rejected(|p| p.pending_human[1].range = range(690, 721)), "range outside selection");
    assert_eq!(rejected(|p| p.media[1].pictures[18].at_ms += 1), "range outside selection");
    assert_eq!(rejected(|p| p.media[0].pictures[0].at_ms = -1), "invalid picture");
    assert_eq!(rejected(|p| p.media[0].pictures[0].width = 0), "invalid picture");
}

#[test]
fn unknown_versions_rules_and_fields_are_rejected() {
    let parse = |from: &str, to: &str| {
        let changed = FIXTURE.replacen(from, to, 1);
        assert_ne!(changed, FIXTURE);
        parse_packet(&changed).unwrap_err()
    };
    let version = "\"contract_version\": 2";
    assert_eq!(parse(version, "\"contract_version\": 3"), "unknown contract version");
    assert_eq!(parse(version, "\"contract_version\": 1"), "unknown contract version");
    assert_eq!(parse(version, "\"version\": 2"), "not a submission packet");
    assert_eq!(parse("credit_v11", "credit_v12"), "unknown accounting rule");
    assert_eq!(parse("credit_v11", "v11"), "unknown accounting rule");
    assert_eq!(parse("credit_v11", "parallax_1"), "unknown accounting rule");
    assert_eq!(parse("pictures_v1", "pictures_v2"), "unknown coverage rule");
    assert_eq!(parse(version, "\"contract_version\": 2, \"note\": 1"), "malformed packet");
    assert_eq!(parse("\"start_ms\"", "\"note\": 1, \"start_ms\""), "malformed packet");

    // Packets counted under the other replayable rules are readable.
    for rule in ["credit_v8", "credit_v9", "credit_v10"] {
        assert!(parse_packet(&FIXTURE.replacen("credit_v11", rule, 1)).is_ok());
    }
}

#[test]
fn capture_needs_consent_at_the_time() {
    let outside = "media outside capture consent";
    assert_eq!(rejected(|p| p.capture_consents.clear()), outside);
    assert_eq!(rejected(|p| p.capture_consents[0].granted_at_ms = at(1)), outside);
    assert_eq!(rejected(|p| p.capture_consents[0].revoked_at_ms = Some(at(700))), outside);
    // The last picture was taken at the moment consent ended.
    assert_eq!(rejected(|p| p.capture_consents[0].revoked_at_ms = Some(at(720))), outside);
    assert_eq!(
        rejected(|p| p.capture_consents[0].permission_revision = 2),
        "consent does not match the permission revision in effect"
    );
    assert_eq!(
        rejected(|p| p.capture_consents[0].recipient = Some("program".into())),
        "recipient does not match consent purpose"
    );
}

#[test]
fn optional_items_need_permission_and_never_survive_a_cut() {
    let with_item = |edit: fn(&mut Packet)| {
        rejected(|p| {
            share_browser_context(p);
            edit(p);
        })
    };
    assert_eq!(with_item(|p| p.permissions[0].optional.reviewer_share = false), "optional item was not permitted");
    assert_eq!(with_item(|p| p.optional_items[0].kind = OptionalKind::AgentExcerpt), "optional item was not permitted");
    assert_eq!(with_item(|p| p.optional_items[0].range = range(184, 190)), "optional item overlaps a cut");
    // Switching a signal on later does not reach back.
    assert_eq!(
        with_item(|p| {
            let mut later = p.permissions[0].clone();
            later.revision = 2;
            later.effective_from_ms = at(200);
            p.permissions[0].optional.browser_context = false;
            p.permissions.push(later);
        }),
        "optional item was not permitted"
    );
    assert_eq!(rejected(|p| p.permissions[0].optional.cloud_analysis = true), "cloud analysis is not supported");
}

#[test]
fn approval_is_bound_to_one_preview() {
    let p = packet();
    let approved = approval(&p);
    assert_eq!(validate_approval(&p, &approved), Ok(()));

    let cut_more = edited(|p| p.edits.cuts.push(range(0, 1)));
    assert_eq!(validate_approval(&cut_more, &approved), Err("approval is for a different preview"));

    let mut revoked = approved.clone();
    revoked.consent.revoked_at_ms = Some(at(901));
    assert_eq!(validate_approval(&p, &revoked), Err("approval was revoked"));

    let personal = edited(|p| p.permissions[0].mode = Mode::Personal);
    assert_eq!(validate_approval(&personal, &approval(&personal)), Err("personal mode cannot submit"));

    let mut capture_only = approved;
    capture_only.consent = p.capture_consents[0].clone();
    assert_eq!(validate_approval(&p, &capture_only), Err("consent does not cover review submission"));
}

#[test]
fn a_packet_without_recorded_time_cannot_be_approved() {
    let nothing = "packet has no recorded time to review";
    for empty in [edited(|p| p.media.clear()), edited(|p| p.edits.cuts = vec![range(0, 720)])] {
        assert_eq!(validate_approval(&empty, &approval(&empty)), Err(nothing));
    }
    let only_pending = edited(|p| p.supported_human.clear());
    assert_eq!(totals(&only_pending)[4..], [0, 80]);
    assert_eq!(validate_approval(&only_pending, &approval(&only_pending)), Ok(()));
}

/// The fixture's last picture is at second 720.
#[test]
fn approval_cannot_come_before_the_capture_it_covers() {
    let p = packet();
    let mut approved = approval(&p);
    approved.consent.granted_at_ms = at(720);
    assert_eq!(validate_approval(&p, &approved), Ok(()));

    approved.consent.granted_at_ms = at(720) - 1;
    assert_eq!(validate_approval(&p, &approved), Err("approval is earlier than the capture"));
}

#[test]
fn a_new_packet_revision_names_the_one_it_replaces() {
    let first = packet();
    let mut second = edited(|p| {
        p.revision = 2;
        p.previous_digest = Some(expected().preview_digest);
        p.edits.cuts.push(range(0, 1));
    });
    assert_eq!(validate_successor(&first, &second), Ok(()));

    second.revision = 3;
    assert_eq!(validate_successor(&first, &second), Err("not the next packet revision"));
}

fn decision(approved: &Approval) -> Decision {
    Decision {
        number: 1,
        previous_digest: None,
        rubric_version: "draft-1".into(),
        decided_at_ms: at(1000),
        review: RangeReviewDecision {
            submission_revision: approved.preview_digest.clone(),
            accepted: vec![range(0, 90), range(190, 225)],
            accepted_pending: vec![range(310, 340)],
            reason: "matches the recording".into(),
        },
    }
}

fn correction(first: &Decision) -> Decision {
    let mut next = first.clone();
    next.number += 1;
    next.previous_digest = Some(decision_digest(first).unwrap());
    next
}

/// The approval is given at second 900.
#[test]
fn decisions_follow_the_approval_and_each_other() {
    let p = packet();
    let approved = approval(&p);
    let mut first = decision(&approved);
    first.decided_at_ms = at(900);
    assert_eq!(validate_decision(&p, &approved, None, &first), Ok(()));

    first.decided_at_ms = at(900) - 1;
    assert_eq!(validate_decision(&p, &approved, None, &first), Err("decision is earlier than the approval"));

    let first = decision(&approved);
    let mut next = correction(&first);
    next.decided_at_ms = at(1000) - 1;
    assert_eq!(
        validate_decision(&p, &approved, Some(&first), &next),
        Err("decision is earlier than the one it corrects")
    );
}

#[test]
fn a_corrected_decision_cannot_be_changed_afterwards() {
    let p = packet();
    let approved = approval(&p);
    let mut first = decision(&approved);
    let next = correction(&first);
    first.review.accepted.reverse();
    assert_eq!(validate_decision(&p, &approved, Some(&first), &next), Ok(()), "order means nothing");

    first.review.accepted.pop();
    let unnamed = Err("decision does not name the one it corrects");
    assert_eq!(validate_decision(&p, &approved, Some(&first), &next), unnamed);
    let mut alone = first.clone();
    alone.previous_digest = Some(digest("0"));
    assert_eq!(validate_decision(&p, &approved, None, &alone), unnamed);
}

#[test]
fn decisions_are_exact_ranges_of_the_approved_claim() {
    let p = packet();
    let approved = approval(&p);
    let first = decision(&approved);
    assert_eq!(validate_decision(&p, &approved, None, &first), Ok(()));
    let outcome = review_outcome(&approved.preview_digest, &replay(&p).unwrap(), &first.review).unwrap();
    assert_eq!((outcome.accepted_ms, outcome.reduced_ms, outcome.accepted_pending_ms), (125_000, 222_000, 30_000));

    let mut next = correction(&first);
    next.review.accepted = vec![range(0, 10)];
    assert_eq!(validate_decision(&p, &approved, Some(&first), &next), Ok(()));
    assert_eq!(validate_decision(&p, &approved, None, &next), Err("not the next decision revision"));

    let refused = |edit: fn(&mut RangeReviewDecision)| {
        let mut other = decision(&approved);
        edit(&mut other.review);
        validate_decision(&p, &approved, None, &other).unwrap_err()
    };
    assert_eq!(refused(|r| r.accepted = vec![range(100, 120)]), "accepted range outside submission");
    // Beside a cut, where no picture is left
    assert_eq!(refused(|r| r.accepted = vec![range(90, 95)]), "accepted range outside submission");
    assert_eq!(refused(|r| r.accepted = vec![range(310, 340)]), "accepted range outside submission");
    // Pending time without footage cannot be resolved into work.
    assert_eq!(refused(|r| r.accepted_pending = vec![range(305, 310)]), "accepted range outside pending time");
    assert_eq!(refused(|r| r.submission_revision = digest("0")), "stale submission revision");
    assert_eq!(refused(|r| r.reason = " ".into()), "decision needs a rubric version and a reason");
}

#[test]
fn only_the_selected_project_leaves_the_ledger() {
    let credit = |start: f64, end: f64, project: Option<&str>| Credit {
        start: at(0) as f64 / 1000.0 + start,
        end: at(0) as f64 / 1000.0 + end,
        project: project.map(str::to_string),
        class: CreditClass::Editing,
    };
    let gap = |from, to, project: &str| {
        let c = credit(from, to, None);
        ReadingGap { start: c.start, end: c.end, project: project.into() }
    };
    let credits = [
        credit(0.0, 10.5, Some("a")),
        credit(10.5, 20.0004, Some("a")),
        credit(20.0004, 30.0, Some("b")),
        credit(30.0, 40.0, None),
        credit(90.0, 120.0, Some("a")),
    ];
    let times = claim_times(&credits, &[gap(15.0, 25.0, "a"), gap(50.0, 60.0, "b")], "a", &[range(5, 100)]);
    assert_eq!(times.supported_human, vec![range(5, 20), range(90, 100)]);
    let pending: Vec<SourceRange> = times.pending_human.iter().map(|p| p.range).collect();
    assert_eq!(pending, vec![range(20, 25)]);
    assert_eq!(times.project_time, vec![range(5, 25), range(90, 100)]);
}
