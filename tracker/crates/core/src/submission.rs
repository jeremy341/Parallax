//! Submission contract v2, a proposal described in `docs/submission-contract-v2.md`: the types, checks, preview digest
//! and time replay for one recorded-evidence packet. Nothing stores or sends a packet. Times are source time in
//! milliseconds since the Unix epoch, and every range is half-open [start_ms, end_ms). `capture.rs` makes the media part
//! from the desktop recorder's log.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::capture::{longest_step_ms, GapReason, SurfaceKind, COVERAGE_RULE, INTERVALS_MS};
use crate::credit::{Credit, ReadingGap, Rule};
use crate::evidence::{
    intersect, normalize, preview_recorded_claim, subtract, validate_review, ClaimInput, ClaimPreview,
    RangeReviewDecision, SourceRange,
};
use crate::privacy::{ObservedActor, OptionalSignals};

pub const CONTRACT_VERSION: u32 = 2;
/// The largest integer every JSON reader holds exactly.
const MAX_INTEGER: i64 = (1 << 53) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Personal,
    Submission,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    LocalCapture,
    ReviewSubmission,
}

/// What was switched on from `effective_from_ms` until the next revision. It never reaches back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionRevision {
    pub revision: u32,
    pub effective_from_ms: i64,
    pub mode: Mode,
    pub optional: OptionalSignals,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsentReceipt {
    pub receipt_id: String,
    pub purpose: Purpose,
    /// The permission revision in effect when consent was given.
    pub permission_revision: u32,
    /// Which notice text the participant was shown.
    pub notice_version: String,
    /// Who may receive the packet. Set for review submission, absent for local capture.
    pub recipient: Option<String>,
    pub granted_at_ms: i64,
    pub revoked_at_ms: Option<i64>,
}

/// One picture of a fragment. Its time stays when the picture does not, so the reviewer sees that something was removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub at_ms: i64,
    pub width: u32,
    pub height: u32,
    /// Digest of the edited picture that leaves the device. Absent exactly when the picture is not sent.
    pub derivative_digest: Option<String>,
}

/// One stretch of captured surface without a gap: every step between two pictures is short enough for
/// `capture::COVERAGE_RULE`. It states that footage exists, not that anyone was attentive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaFragment {
    pub fragment_id: String,
    pub capture_session_id: String,
    pub device_id: String,
    /// Absent when the recorder does not log it, as today.
    pub boot_id: Option<String>,
    pub surface_id: String,
    pub surface_kind: SurfaceKind,
    /// Absent when the recorder keeps a single clock reading per session, as today.
    pub clock_map_revision: Option<u32>,
    pub frame_interval_ms: u32,
    /// Two or more, in time order.
    pub pictures: Vec<Picture>,
}

impl MediaFragment {
    /// From the first picture to the last.
    fn range(&self) -> Option<SourceRange> {
        SourceRange::new(self.pictures.first()?.at_ms, self.pictures.last()?.at_ms)
    }

    /// Like `range`, but holds the last picture too.
    fn instants(&self) -> Option<SourceRange> {
        self.range().map(|r| SourceRange { end_ms: r.end_ms + 1, ..r })
    }
}

/// A stretch of a capture session without footage, and why. It explains uncovered time and never changes any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureGap {
    pub capture_session_id: String,
    pub range: SourceRange,
    pub reason: GapReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PendingReason {
    /// Signs of reading or deciding, without input that the counting rule could credit.
    QuietReading,
}

/// Time the counting rule leaves out but a reviewer may resolve. Never part of the claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingRange {
    pub range: SourceRange,
    pub reason: PendingReason,
}

/// Pixels hidden in the pictures of one fragment taken in `range`. A mask changes no time, except that a picture hidden
/// from edge to edge shows nothing and is not sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    pub fragment_id: String,
    pub range: SourceRange,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditManifest {
    /// Source time removed from both the claim and the submitted media.
    pub cuts: Vec<SourceRange>,
    pub masks: Vec<Mask>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionalKind {
    BrowserContext,
    AgentExcerpt,
}

/// Extra context the participant chose to share. It never adds or removes time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalItem {
    pub item_id: String,
    pub kind: OptionalKind,
    pub actor: ObservedActor,
    pub range: SourceRange,
    pub content_digest: String,
}

/// Exactly what the participant previews and a reviewer receives. Any change makes a new digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packet {
    pub contract_version: u32,
    pub packet_id: String,
    pub revision: u32,
    /// Preview digest of the revision this one replaces.
    pub previous_digest: Option<String>,
    pub project_ref: String,
    /// The counting rule that produced `supported_human` and `project_time`. Replay does not run it again.
    pub accounting_rule: String,
    /// The rule that turns pictures into covered time.
    pub coverage_rule: String,
    /// The source time being submitted. Everything else in the packet lies inside it.
    pub selection: Vec<SourceRange>,
    pub supported_human: Vec<SourceRange>,
    pub pending_human: Vec<PendingRange>,
    pub project_time: Vec<SourceRange>,
    pub permissions: Vec<PermissionRevision>,
    pub capture_consents: Vec<ConsentReceipt>,
    pub media: Vec<MediaFragment>,
    pub capture_gaps: Vec<CaptureGap>,
    pub edits: EditManifest,
    pub optional_items: Vec<OptionalItem>,
}

/// The participant's consent to send one previewed packet. Kept beside the packet, not inside its digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub preview_digest: String,
    pub consent: ConsentReceipt,
}

/// A reviewer's decision on one packet. A correction is a new decision with the next number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub number: u32,
    /// Digest of the decision this one corrects.
    pub previous_digest: Option<String>,
    pub rubric_version: String,
    pub decided_at_ms: i64,
    /// `submission_revision` holds the packet's preview digest.
    pub review: RangeReviewDecision,
}

/// Reads a packet, refusing other contract versions, unknown fields and anything `validate` refuses.
pub fn parse_packet(json: &str) -> Result<Packet, &'static str> {
    #[derive(Deserialize)]
    struct Header {
        contract_version: u32,
    }
    let header: Header = serde_json::from_str(json).map_err(|_| "not a submission packet")?;
    if header.contract_version != CONTRACT_VERSION {
        return Err("unknown contract version");
    }
    let packet = serde_json::from_str(json).map_err(|_| "malformed packet")?;
    validate(&packet)?;
    Ok(packet)
}

fn valid_time(at: i64) -> bool {
    (0..=MAX_INTEGER).contains(&at)
}

fn valid_range(range: &SourceRange) -> bool {
    valid_time(range.start_ms) && valid_time(range.end_ms) && range.start_ms < range.end_ms
}

fn within(ranges: &[SourceRange], outer: &[SourceRange]) -> bool {
    subtract(ranges, outer).is_empty()
}

fn unique<'a>(mut ids: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    ids.all(|id| !id.is_empty() && seen.insert(id))
}

fn valid_digest(digest: &str) -> bool {
    digest
        .strip_prefix("sha256:")
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn check_receipt<'a>(
    permissions: &'a [PermissionRevision],
    receipt: &ConsentReceipt,
) -> Result<&'a PermissionRevision, &'static str> {
    if receipt.receipt_id.is_empty() || receipt.notice_version.is_empty() {
        return Err("incomplete consent receipt");
    }
    if !valid_time(receipt.granted_at_ms)
        || receipt.revoked_at_ms.is_some_and(|at| !valid_time(at) || at <= receipt.granted_at_ms)
    {
        return Err("invalid consent time");
    }
    let named_recipient = receipt.recipient.as_deref().is_some_and(|r| !r.is_empty());
    let recipient_ok = match receipt.purpose {
        Purpose::LocalCapture => receipt.recipient.is_none(),
        Purpose::ReviewSubmission => named_recipient,
    };
    if !recipient_ok {
        return Err("recipient does not match consent purpose");
    }
    permissions
        .iter()
        .filter(|p| p.effective_from_ms <= receipt.granted_at_ms)
        .max_by_key(|p| p.effective_from_ms)
        .filter(|p| p.revision == receipt.permission_revision)
        .ok_or("consent does not match the permission revision in effect")
}

/// The source time during which the permission history allowed an item of this kind to be shared.
fn permitted(permissions: &[PermissionRevision], kind: OptionalKind) -> Vec<SourceRange> {
    permissions
        .iter()
        .filter(|p| match kind {
            OptionalKind::BrowserContext => p.optional.browser_context && p.optional.reviewer_share,
            OptionalKind::AgentExcerpt => p.optional.may_share_with_reviewers(),
        })
        .filter_map(|p| {
            let next = permissions.iter().map(|q| q.effective_from_ms).filter(|&at| at > p.effective_from_ms).min();
            SourceRange::new(p.effective_from_ms, next.unwrap_or(MAX_INTEGER))
        })
        .collect()
}

pub fn validate(packet: &Packet) -> Result<(), &'static str> {
    if packet.contract_version != CONTRACT_VERSION {
        return Err("unknown contract version");
    }
    if packet.packet_id.is_empty() || packet.project_ref.is_empty() {
        return Err("missing packet or project identifier");
    }
    if packet.revision == 0 || (packet.revision == 1) != packet.previous_digest.is_none() {
        return Err("invalid packet revision");
    }
    if packet.previous_digest.as_deref().is_some_and(|d| !valid_digest(d)) {
        return Err("invalid digest");
    }
    // Not parallax_1: it reads all of a person's computers together, and counted from one computer's log alone it can
    // claim time that another one's pause or agent takes away.
    let rule = Rule::parse(&packet.accounting_rule).filter(|r| r.name() == packet.accounting_rule);
    if !matches!(rule, Some(Rule::V8 | Rule::V9 | Rule::V10 | Rule::V11)) {
        return Err("unknown accounting rule");
    }
    if packet.coverage_rule != COVERAGE_RULE {
        return Err("unknown coverage rule");
    }

    let pending = pending_ranges(packet);
    let lists = [&packet.selection, &packet.supported_human, &pending, &packet.project_time, &packet.edits.cuts];
    if packet.selection.is_empty() || !lists.iter().all(|list| list.iter().all(valid_range)) {
        return Err("invalid source range");
    }
    if !lists.iter().all(|list| within(list, &packet.selection)) {
        return Err("range outside selection");
    }

    let mut permissions: Vec<&PermissionRevision> = packet.permissions.iter().collect();
    permissions.sort_by_key(|p| p.revision);
    if !permissions.iter().all(|p| p.revision > 0 && valid_time(p.effective_from_ms))
        || !permissions
            .windows(2)
            .all(|w| w[0].revision < w[1].revision && w[0].effective_from_ms < w[1].effective_from_ms)
    {
        return Err("invalid permission history");
    }
    if packet.permissions.iter().any(|p| p.optional.cloud_analysis) {
        return Err("cloud analysis is not supported");
    }

    if !unique(packet.capture_consents.iter().map(|c| c.receipt_id.as_str())) {
        return Err("duplicate or empty identifier");
    }
    let mut capture_allowed = Vec::new();
    for receipt in &packet.capture_consents {
        check_receipt(&packet.permissions, receipt)?;
        if receipt.purpose != Purpose::LocalCapture {
            return Err("packet may only hold capture consents");
        }
        capture_allowed.extend(SourceRange::new(receipt.granted_at_ms, receipt.revoked_at_ms.unwrap_or(MAX_INTEGER)));
    }

    if !unique(packet.media.iter().map(|m| m.fragment_id.as_str())) {
        return Err("duplicate or empty identifier");
    }
    for fragment in &packet.media {
        let ids = [&fragment.capture_session_id, &fragment.device_id, &fragment.surface_id];
        if ids.iter().any(|id| id.is_empty()) || fragment.boot_id.as_deref() == Some("") {
            return Err("incomplete media fragment");
        }
        if !INTERVALS_MS.contains(&fragment.frame_interval_ms) {
            return Err("unsupported picture interval");
        }
        if !fragment.pictures.iter().all(|p| valid_time(p.at_ms) && p.width > 0 && p.height > 0) {
            return Err("invalid picture");
        }
        let longest = longest_step_ms(fragment.frame_interval_ms);
        if !fragment.pictures.windows(2).all(|w| (1..=longest).contains(&(w[1].at_ms - w[0].at_ms))) {
            return Err("pictures too far apart or out of order");
        }
        let (Some(range), Some(instants)) = (fragment.range(), fragment.instants()) else {
            return Err("media fragment needs two pictures");
        };
        if !within(&[range], &packet.selection) {
            return Err("range outside selection");
        }
        if !within(&[instants], &capture_allowed) {
            return Err("media outside capture consent");
        }
    }

    for gap in &packet.capture_gaps {
        if gap.capture_session_id.is_empty() || !valid_range(&gap.range) {
            return Err("invalid capture gap");
        }
        if !within(&[gap.range], &packet.selection) {
            return Err("range outside selection");
        }
        let same = packet.media.iter().filter(|m| m.capture_session_id == gap.capture_session_id);
        let captured: Vec<SourceRange> = same.filter_map(MediaFragment::range).collect();
        if !intersect(&[gap.range], &captured).is_empty() {
            return Err("capture gap overlaps footage");
        }
    }

    for mask in &packet.edits.masks {
        let Some(fragment) = packet.media.iter().find(|m| m.fragment_id == mask.fragment_id) else {
            return Err("invalid mask");
        };
        let fits = |p: &Picture| {
            u64::from(mask.x) + u64::from(mask.width) <= u64::from(p.width)
                && u64::from(mask.y) + u64::from(mask.height) <= u64::from(p.height)
        };
        let mut masked = fragment.pictures.iter().filter(|p| holds(&mask.range, p.at_ms)).peekable();
        if !valid_range(&mask.range)
            || !fragment.instants().is_some_and(|all| within(&[mask.range], &[all]))
            || mask.width == 0
            || mask.height == 0
            || masked.peek().is_none()
            || !masked.all(fits)
        {
            return Err("invalid mask");
        }
    }

    for fragment in &packet.media {
        for (picture, sent) in fragment.pictures.iter().zip(sent_pictures(fragment, &packet.edits)) {
            match &picture.derivative_digest {
                Some(_) if !sent => return Err("digest of a picture that is not sent"),
                None if sent => return Err("picture without a digest"),
                Some(digest) if !valid_digest(digest) => return Err("invalid digest"),
                _ => {}
            }
        }
    }

    if !unique(packet.optional_items.iter().map(|i| i.item_id.as_str())) {
        return Err("duplicate or empty identifier");
    }
    for item in &packet.optional_items {
        if !valid_digest(&item.content_digest) {
            return Err("invalid digest");
        }
        if !valid_range(&item.range) {
            return Err("invalid source range");
        }
        if !within(&[item.range], &packet.selection) {
            return Err("range outside selection");
        }
        if !intersect(&[item.range], &packet.edits.cuts).is_empty() {
            return Err("optional item overlaps a cut");
        }
        if !within(&[item.range], &permitted(&packet.permissions, item.kind)) {
            return Err("optional item was not permitted");
        }
    }
    Ok(())
}

fn pending_ranges(packet: &Packet) -> Vec<SourceRange> {
    packet.pending_human.iter().map(|p| p.range).collect()
}

fn holds(range: &SourceRange, at: i64) -> bool {
    (range.start_ms..range.end_ms).contains(&at)
}

/// Whether masks hide a picture from edge to edge.
fn hidden(picture: &Picture, masks: &[&Mask]) -> bool {
    let masks: Vec<&&Mask> = masks.iter().filter(|m| holds(&m.range, picture.at_ms)).collect();
    if masks.is_empty() {
        return false;
    }
    let (width, height) = (i64::from(picture.width), i64::from(picture.height));
    let rows = |m: &Mask| (i64::from(m.y), i64::from(m.y) + i64::from(m.height));
    let mut edges = vec![0, height];
    edges.extend(masks.iter().flat_map(|m| <[i64; 2]>::from(rows(m))).filter(|y| (0..height).contains(y)));
    edges.sort_unstable();
    edges.dedup();
    // Between two edges every row is hidden alike. Pixel columns are ranges like any other.
    edges.windows(2).all(|band| {
        let across = masks.iter().filter(|m| rows(m).0 <= band[0] && band[1] <= rows(m).1);
        let across = across.filter_map(|m| {
            let x = i64::from(m.x);
            SourceRange::new(x, x + i64::from(m.width))
        });
        within(&[SourceRange { start_ms: 0, end_ms: width }], &across.collect::<Vec<_>>())
    })
}

/// Which pictures of a fragment the reviewer receives: none inside a cut, none that masks hide completely, and none left
/// so alone by that that it covers no time any more.
pub fn sent_pictures(fragment: &MediaFragment, edits: &EditManifest) -> Vec<bool> {
    let cuts = normalize(&edits.cuts);
    let masks: Vec<&Mask> = edits.masks.iter().filter(|m| m.fragment_id == fragment.fragment_id).collect();
    let pictures = &fragment.pictures;
    let left: Vec<usize> = (0..pictures.len())
        .filter(|&i| !cuts.iter().any(|cut| holds(cut, pictures[i].at_ms)) && !hidden(&pictures[i], &masks))
        .collect();
    let mut sent = vec![false; pictures.len()];
    for step in left.windows(2) {
        if pictures[step[1]].at_ms - pictures[step[0]].at_ms <= longest_step_ms(fragment.frame_interval_ms) {
            sent[step[0]] = true;
            sent[step[1]] = true;
        }
    }
    sent
}

/// What the pictures that are sent still cover, by the same rule as when they were captured.
fn shown(fragment: &MediaFragment, edits: &EditManifest) -> Vec<SourceRange> {
    let sent = sent_pictures(fragment, edits);
    let times: Vec<i64> = fragment.pictures.iter().zip(sent).filter(|(_, sent)| *sent).map(|(p, _)| p.at_ms).collect();
    let steps = times.windows(2).filter(|w| w[1] - w[0] <= longest_step_ms(fragment.frame_interval_ms));
    steps.filter_map(|w| SourceRange::new(w[0], w[1])).collect()
}

/// The claim as it stands while the participant is still editing. Checks nothing; `replay` is what counts.
pub fn draft_claim(packet: &Packet) -> ClaimPreview {
    let captured: Vec<SourceRange> = packet.media.iter().filter_map(MediaFragment::range).collect();
    let shown: Vec<SourceRange> = packet.media.iter().flat_map(|m| shown(m, &packet.edits)).collect();
    preview_recorded_claim(&ClaimInput {
        supported_human: &packet.supported_human,
        pending_human: &pending_ranges(packet),
        project: &packet.project_time,
        selection: &packet.selection,
        captured: &captured,
        shown: &shown,
        cuts: &packet.edits.cuts,
    })
}

/// The claim a packet supports: supported human time in the project and selection that its pictures cover, less the cuts.
pub fn replay(packet: &Packet) -> Result<ClaimPreview, &'static str> {
    validate(packet)?;
    Ok(draft_claim(packet))
}

/// The time parts of a packet, from what the counting rule made of the tracker's events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClaimTimes {
    pub supported_human: Vec<SourceRange>,
    pub pending_human: Vec<PendingRange>,
    pub project_time: Vec<SourceRange>,
}

/// Takes one project's time out of a ledger, rounded to the nearest millisecond, which moves no border between two
/// credits apart. `review` comes from `credit::reading_review_gaps`. Time of other projects stays out, so that a packet
/// does not tell about them. Recording has no say in any of this.
pub fn claim_times(credits: &[Credit], review: &[ReadingGap], project: &str, selection: &[SourceRange]) -> ClaimTimes {
    let ms = |secs: f64| (secs * 1000.0).round() as i64;
    let credited = credits.iter().filter(|c| c.project.as_deref() == Some(project));
    let credited: Vec<SourceRange> = credited.filter_map(|c| SourceRange::new(ms(c.start), ms(c.end))).collect();
    let review = review.iter().filter(|g| g.project == project);
    let review: Vec<SourceRange> = review.filter_map(|g| SourceRange::new(ms(g.start), ms(g.end))).collect();

    let supported_human = intersect(&credited, selection);
    let pending = subtract(&intersect(&review, selection), &supported_human);
    ClaimTimes {
        project_time: normalize(&[supported_human.as_slice(), &pending].concat()),
        supported_human,
        pending_human: pending
            .into_iter()
            .map(|range| PendingRange { range, reason: PendingReason::QuietReading })
            .collect(),
    }
}

/// Object keys sorted, no whitespace. The sort is explicit because another crate can make serde_json keep
/// insertion order.
fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by_key(|(key, _)| *key);
            out.push('{');
            for (i, (key, value)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::from(key.as_str()).to_string());
                out.push(':');
                write_canonical(value, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, value) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(value, out);
            }
            out.push(']');
        }
        scalar => out.push_str(&scalar.to_string()),
    }
}

fn canonical(value: &impl Serialize) -> Result<String, &'static str> {
    let value = serde_json::to_value(value).map_err(|_| "cannot be encoded")?;
    let mut out = String::new();
    write_canonical(&value, &mut out);
    Ok(out)
}

fn sha256(bytes: &str) -> String {
    format!("sha256:{}", crate::update::hex(&Sha256::digest(bytes.as_bytes())))
}

fn sort_ranges(ranges: &mut [SourceRange]) {
    ranges.sort_by_key(|r| (r.start_ms, r.end_ms));
}

/// The bytes the preview digest covers. List order carries no meaning, so every list is sorted first.
pub fn canonical_json(packet: &Packet) -> Result<String, &'static str> {
    validate(packet)?;
    let mut p = packet.clone();
    for list in [&mut p.selection, &mut p.supported_human, &mut p.project_time, &mut p.edits.cuts] {
        sort_ranges(list);
    }
    p.pending_human.sort_by_key(|r| (r.range.start_ms, r.range.end_ms, r.reason));
    p.permissions.sort_by_key(|r| r.revision);
    p.capture_consents.sort_by(|a, b| a.receipt_id.cmp(&b.receipt_id));
    p.media.sort_by(|a, b| a.fragment_id.cmp(&b.fragment_id));
    p.capture_gaps.sort_by(|a, b| {
        let key = |g: &CaptureGap| (g.range.start_ms, g.range.end_ms, g.reason);
        a.capture_session_id.cmp(&b.capture_session_id).then_with(|| key(a).cmp(&key(b)))
    });
    p.edits.masks.sort_by(|a, b| {
        let key = |m: &Mask| (m.range.start_ms, m.range.end_ms, m.x, m.y, m.width, m.height);
        a.fragment_id.cmp(&b.fragment_id).then_with(|| key(a).cmp(&key(b)))
    });
    p.optional_items.sort_by(|a, b| a.item_id.cmp(&b.item_id));
    canonical(&p)
}

pub fn preview_digest(packet: &Packet) -> Result<String, &'static str> {
    Ok(sha256(&canonical_json(packet)?))
}

/// What a correction names, so that the decision it corrects cannot be changed afterwards.
pub fn decision_digest(decision: &Decision) -> Result<String, &'static str> {
    let mut d = decision.clone();
    sort_ranges(&mut d.review.accepted);
    sort_ranges(&mut d.review.accepted_pending);
    Ok(sha256(&canonical(&d)?))
}

/// `next` replaces `previous` without rewriting it.
pub fn validate_successor(previous: &Packet, next: &Packet) -> Result<(), &'static str> {
    validate(next)?;
    let digest = preview_digest(previous)?;
    if next.packet_id != previous.packet_id
        || Some(next.revision) != previous.revision.checked_add(1)
        || next.previous_digest != Some(digest)
    {
        return Err("not the next packet revision");
    }
    Ok(())
}

pub fn validate_approval(packet: &Packet, approval: &Approval) -> Result<(), &'static str> {
    if approval.preview_digest != preview_digest(packet)? {
        return Err("approval is for a different preview");
    }
    let permission = check_receipt(&packet.permissions, &approval.consent)?;
    if approval.consent.purpose != Purpose::ReviewSubmission {
        return Err("consent does not cover review submission");
    }
    if permission.mode != Mode::Submission {
        return Err("personal mode cannot submit");
    }
    if approval.consent.revoked_at_ms.is_some() {
        return Err("approval was revoked");
    }
    let last_picture = packet.media.iter().filter_map(MediaFragment::range).map(|r| r.end_ms).max();
    if last_picture.is_some_and(|at| approval.consent.granted_at_ms < at) {
        return Err("approval is earlier than the capture");
    }
    let claim = draft_claim(packet);
    if claim.submitted.is_empty() && claim.pending.is_empty() {
        return Err("packet has no recorded time to review");
    }
    Ok(())
}

pub fn validate_decision(
    packet: &Packet,
    approval: &Approval,
    previous: Option<&Decision>,
    decision: &Decision,
) -> Result<(), &'static str> {
    validate_approval(packet, approval)?;
    let digest = &approval.preview_digest;
    if previous.is_some_and(|p| p.review.submission_revision != *digest) {
        return Err("previous decision is for a different preview");
    }
    let number = previous.map_or(Some(1), |p| p.number.checked_add(1));
    if number != Some(decision.number) {
        return Err("not the next decision revision");
    }
    if decision.previous_digest != previous.map(decision_digest).transpose()? {
        return Err("decision does not name the one it corrects");
    }
    if decision.rubric_version.is_empty() || decision.review.reason.trim().is_empty() {
        return Err("decision needs a rubric version and a reason");
    }
    let mut accepted = decision.review.accepted.iter().chain(&decision.review.accepted_pending);
    if !valid_time(decision.decided_at_ms) || !accepted.all(valid_range) {
        return Err("invalid source range");
    }
    if decision.decided_at_ms < approval.consent.granted_at_ms {
        return Err("decision is earlier than the approval");
    }
    if previous.is_some_and(|p| decision.decided_at_ms < p.decided_at_ms) {
        return Err("decision is earlier than the one it corrects");
    }
    validate_review(digest, &replay(packet)?, &decision.review)
}
