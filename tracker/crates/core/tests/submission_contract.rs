//! The synthetic v2 packet: an hour with two overlapping captures, a five-minute capture gap, overlapping cuts
//! and every optional signal off.
use parallax_core::evidence::{duration_ms, RangeReviewDecision, SourceRange};
use parallax_core::privacy::ObservedActor;
use parallax_core::submission::*;

const FIXTURE: &str = include_str!("fixtures/submission_v2.json");
/// Also reproducible without this crate: SHA-256 of the fixture as JSON with sorted keys and no whitespace.
const FIXTURE_DIGEST: &str = "sha256:7b9446b28615e661bf8cba107cd17d975b9a0cdd3e2c2508f411cb49d5ac12f8";
const BASE: i64 = 1_800_000_000_000;

fn at(minute: i64) -> i64 {
    BASE + minute * 60_000
}

fn range(from: i64, to: i64) -> SourceRange {
    SourceRange::new(at(from), at(to)).unwrap()
}

fn packet() -> Packet {
    parse_packet(FIXTURE).unwrap()
}

fn minutes(ms: i64) -> i64 {
    assert_eq!(ms % 60_000, 0);
    ms / 60_000
}

/// Eligible, uncovered, cut and submitted minutes.
fn totals(packet: &Packet) -> [i64; 4] {
    let claim = replay(packet).unwrap();
    [claim.eligible_ms, claim.uncovered_ms, claim.cut_ms, claim.submitted_ms].map(minutes)
}

fn digest_of(edit: impl FnOnce(&mut Packet)) -> String {
    let mut p = packet();
    edit(&mut p);
    preview_digest(&p).unwrap()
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
        range: range(33, 34),
        content_digest: format!("sha256:{}", "d".repeat(64)),
    });
}

fn mask() -> Mask {
    Mask { fragment_id: "fragment-a".into(), range: range(1, 2), x: 10, y: 20, width: 200, height: 40 }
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
            granted_at_ms: at(90),
            revoked_at_ms: None,
        },
    }
}

#[test]
fn cuts_subtract_eligible_time_once() {
    let claim = replay(&packet()).unwrap();
    assert_eq!(totals(&packet()), [50, 5, 14, 31]);
    assert_eq!(claim.submitted, vec![range(0, 10), range(20, 23), range(32, 45), range(50, 55)]);

    // Repeating a cut, or cutting inside one, removes nothing more.
    let mut again = packet();
    again.edits.cuts.extend([range(10, 18), range(12, 16)]);
    assert_eq!(totals(&again), [50, 5, 14, 31]);

    // Cuts over time that was never claimable cost nothing.
    let mut none = packet();
    none.edits.cuts = vec![range(25, 30), range(46, 48), range(55, 60)];
    assert_eq!(totals(&none), [50, 5, 0, 45]);
}

#[test]
fn uncovered_time_is_not_claimable() {
    assert_eq!(replay(&packet()).unwrap().uncovered, vec![range(45, 50)]);

    let mut unrecorded = packet();
    unrecorded.media.clear();
    assert_eq!(totals(&unrecorded), [50, 50, 0, 0]);

    // A duplicate clip cannot create time.
    let mut duplicated = packet();
    let mut copy = duplicated.media[0].clone();
    copy.fragment_id = "fragment-a-copy".into();
    duplicated.media.push(copy);
    assert_eq!(totals(&duplicated), [50, 5, 14, 31]);
}

#[test]
fn optional_data_and_masks_do_not_change_time() {
    let off = replay(&packet()).unwrap();

    let mut on = packet();
    share_browser_context(&mut on);
    assert_eq!(replay(&on).unwrap(), off);

    let mut masked = packet();
    masked.edits.masks.push(mask());
    assert_eq!(replay(&masked).unwrap(), off);
    assert_eq!(duration_ms(&off.submitted), off.submitted_ms);
}

#[test]
fn digest_is_stable_across_order_and_formatting() {
    assert_eq!(preview_digest(&packet()).unwrap(), FIXTURE_DIGEST);

    let reordered = digest_of(|p| {
        p.media.reverse();
        p.edits.cuts.reverse();
        p.supported_human.reverse();
    });
    assert_eq!(reordered, FIXTURE_DIGEST);

    let canonical = canonical_json(&packet()).unwrap();
    assert_eq!(preview_digest(&parse_packet(&canonical).unwrap()).unwrap(), FIXTURE_DIGEST);
}

#[test]
fn digest_changes_on_any_edit() {
    let edits: Vec<fn(&mut Packet)> = vec![
        |p| p.packet_id.push('x'),
        |p| p.project_ref.push('x'),
        |p| p.accounting_rule = "credit_v9".into(),
        |p| {
            p.revision = 2;
            p.previous_digest = Some(FIXTURE_DIGEST.into());
        },
        |p| p.selection[0].end_ms += 1,
        |p| p.supported_human[0].end_ms -= 1,
        |p| p.project_time[0].end_ms -= 1,
        |p| p.edits.cuts[0].start_ms += 1,
        |p| p.edits.cuts.push(range(12, 16)),
        |p| p.edits.masks.push(mask()),
        |p| p.media[0].surface_id.push('x'),
        |p| p.media[0].derivative_digest = format!("sha256:{}", "e".repeat(64)),
        |p| {
            p.media.pop();
        },
        |p| p.permissions[0].mode = Mode::Personal,
        |p| p.permissions[0].optional.browser_context = true,
        |p| p.capture_consents[0].notice_version.push('x'),
        |p| p.capture_consents[0].revoked_at_ms = Some(at(120)),
        share_browser_context,
    ];
    let mut seen = vec![FIXTURE_DIGEST.to_string()];
    for edit in edits {
        let digest = digest_of(edit);
        assert!(!seen.contains(&digest), "edit {} left the digest unchanged", seen.len());
        seen.push(digest);
    }
}

#[test]
fn invalid_ranges_are_rejected() {
    let bad = SourceRange { start_ms: at(5), end_ms: at(5) };
    assert_eq!(rejected(|p| p.edits.cuts.push(bad)), "invalid source range");
    assert_eq!(rejected(|p| p.supported_human[0] = bad), "invalid source range");
    assert_eq!(rejected(|p| p.media[0].range = bad), "invalid source range");
    assert_eq!(rejected(|p| p.selection.clear()), "invalid source range");
    assert_eq!(rejected(|p| p.selection[0].start_ms = -1), "invalid source range");
    assert_eq!(rejected(|p| p.selection[0].end_ms = 1 << 53), "invalid source range");
    assert_eq!(rejected(|p| p.edits.cuts.push(range(59, 61))), "range outside selection");
    assert_eq!(rejected(|p| p.media[2].range = range(50, 61)), "range outside selection");
    assert_eq!(
        rejected(|p| {
            p.edits.masks.push(mask());
            p.edits.masks[0].range = range(39, 41);
        }),
        "invalid mask"
    );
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
    assert_eq!(parse("credit_v10", "credit_v12"), "unknown accounting rule");
    assert_eq!(parse("credit_v10", "v10"), "unknown accounting rule");
    assert_eq!(parse(version, "\"contract_version\": 2, \"note\": 1"), "malformed packet");
    assert_eq!(parse("\"start_ms\"", "\"note\": 1, \"start_ms\""), "malformed packet");

    // Packets counted under the other replayable rules are readable.
    for rule in ["credit_v8", "credit_v9", "credit_v11"] {
        assert!(parse_packet(&FIXTURE.replacen("credit_v10", rule, 1)).is_ok());
    }
}

#[test]
fn capture_needs_consent_at_the_time() {
    assert_eq!(rejected(|p| p.capture_consents.clear()), "media outside capture consent");
    assert_eq!(rejected(|p| p.capture_consents[0].granted_at_ms = at(1)), "media outside capture consent");
    assert_eq!(rejected(|p| p.capture_consents[0].revoked_at_ms = Some(at(55))), "media outside capture consent");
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
    assert_eq!(with_item(|p| p.optional_items[0].range = range(31, 34)), "optional item overlaps a cut");
    // Switching a signal on later does not reach back.
    assert_eq!(
        with_item(|p| {
            let mut later = p.permissions[0].clone();
            later.revision = 2;
            later.effective_from_ms = at(34);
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

    let mut edited = p.clone();
    edited.edits.cuts.push(range(0, 1));
    assert_eq!(validate_approval(&edited, &approved), Err("approval is for a different preview"));

    let mut revoked = approved.clone();
    revoked.consent.revoked_at_ms = Some(at(91));
    assert_eq!(validate_approval(&p, &revoked), Err("approval was revoked"));

    let mut personal = p.clone();
    personal.permissions[0].mode = Mode::Personal;
    assert_eq!(validate_approval(&personal, &approval(&personal)), Err("personal mode cannot submit"));

    let mut capture_only = approved;
    capture_only.consent = p.capture_consents[0].clone();
    assert_eq!(validate_approval(&p, &capture_only), Err("consent does not cover review submission"));
}

/// The fixture's last capture ends at minute 60.
#[test]
fn approval_cannot_come_before_the_capture_it_covers() {
    let p = packet();
    let mut approved = approval(&p);
    approved.consent.granted_at_ms = at(60);
    assert_eq!(validate_approval(&p, &approved), Ok(()));

    approved.consent.granted_at_ms = at(60) - 1;
    assert_eq!(validate_approval(&p, &approved), Err("approval is earlier than the capture"));
}

#[test]
fn a_new_packet_revision_names_the_one_it_replaces() {
    let first = packet();
    let mut second = first.clone();
    second.revision = 2;
    second.previous_digest = Some(FIXTURE_DIGEST.into());
    second.edits.cuts.push(range(0, 1));
    assert_eq!(validate_successor(&first, &second), Ok(()));

    second.revision = 3;
    assert_eq!(validate_successor(&first, &second), Err("not the next packet revision"));
}

fn decision(approved: &Approval) -> Decision {
    Decision {
        number: 1,
        rubric_version: "draft-1".into(),
        decided_at_ms: at(100),
        review: RangeReviewDecision {
            submission_revision: approved.preview_digest.clone(),
            accepted: vec![range(0, 10), range(32, 40)],
            reason: "matches the recording".into(),
        },
    }
}

/// The approval is given at minute 90.
#[test]
fn decisions_follow_the_approval_and_each_other() {
    let p = packet();
    let approved = approval(&p);
    let mut first = decision(&approved);
    first.decided_at_ms = at(90);
    assert_eq!(validate_decision(&p, &approved, None, &first), Ok(()));

    first.decided_at_ms = at(90) - 1;
    assert_eq!(validate_decision(&p, &approved, None, &first), Err("decision is earlier than the approval"));

    let first = decision(&approved);
    let mut correction = first.clone();
    correction.number = 2;
    correction.decided_at_ms = at(100) - 1;
    assert_eq!(
        validate_decision(&p, &approved, Some(&first), &correction),
        Err("decision is earlier than the one it corrects")
    );
}

#[test]
fn decisions_are_exact_ranges_of_the_approved_claim() {
    let p = packet();
    let approved = approval(&p);
    let first = decision(&approved);
    assert_eq!(validate_decision(&p, &approved, None, &first), Ok(()));

    let mut correction = first.clone();
    correction.number = 2;
    correction.review.accepted = vec![range(0, 10)];
    assert_eq!(validate_decision(&p, &approved, Some(&first), &correction), Ok(()));
    assert_eq!(validate_decision(&p, &approved, None, &correction), Err("not the next decision revision"));

    let mut over_a_cut = first.clone();
    over_a_cut.review.accepted = vec![range(10, 20)];
    assert_eq!(validate_decision(&p, &approved, None, &over_a_cut), Err("accepted range outside submission"));

    let mut stale = first;
    stale.review.submission_revision = format!("sha256:{}", "0".repeat(64));
    assert_eq!(validate_decision(&p, &approved, None, &stale), Err("stale submission revision"));
}
