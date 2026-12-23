//! Submission contract v2, a proposal described in `docs/submission-contract-v2.md`: the types, checks, preview digest
//! and time replay for one recorded-evidence packet. Nothing stores or sends a packet. Times are source time in
//! milliseconds since the Unix epoch, and every range is half-open [start_ms, end_ms).
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::credit::Rule;
use crate::evidence::{
    intersect, preview_recorded_claim, subtract, validate_review, ClaimPreview, RangeReviewDecision, SourceRange,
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

/// One stretch of captured surface. It states that footage exists for `range`, not that anyone was attentive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaFragment {
    pub fragment_id: String,
    pub capture_session_id: String,
    pub device_id: String,
    pub boot_id: String,
    pub surface_id: String,
    pub clock_map_revision: u32,
    pub frame_interval_ms: u32,
    pub range: SourceRange,
    /// Digest of the edited media that leaves the device.
    pub derivative_digest: String,
}

/// Pixels hidden in one fragment. A mask never changes time.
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
    /// The source time being submitted. Everything else in the packet lies inside it.
    pub selection: Vec<SourceRange>,
    pub supported_human: Vec<SourceRange>,
    pub project_time: Vec<SourceRange>,
    pub permissions: Vec<PermissionRevision>,
    pub capture_consents: Vec<ConsentReceipt>,
    pub media: Vec<MediaFragment>,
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
    let rule = Rule::parse(&packet.accounting_rule).filter(|r| r.name() == packet.accounting_rule);
    if !matches!(rule, Some(Rule::V8 | Rule::V9 | Rule::V10 | Rule::V11)) {
        return Err("unknown accounting rule");
    }

    let lists = [&packet.selection, &packet.supported_human, &packet.project_time, &packet.edits.cuts];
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
        let ids = [&fragment.capture_session_id, &fragment.device_id, &fragment.boot_id, &fragment.surface_id];
        if ids.iter().any(|id| id.is_empty()) || fragment.frame_interval_ms == 0 {
            return Err("incomplete media fragment");
        }
        if !valid_digest(&fragment.derivative_digest) {
            return Err("invalid digest");
        }
        if !valid_range(&fragment.range) {
            return Err("invalid source range");
        }
        if !within(&[fragment.range], &packet.selection) {
            return Err("range outside selection");
        }
        if !within(&[fragment.range], &capture_allowed) {
            return Err("media outside capture consent");
        }
    }

    for mask in &packet.edits.masks {
        let inside =
            packet.media.iter().any(|m| m.fragment_id == mask.fragment_id && within(&[mask.range], &[m.range]));
        if !valid_range(&mask.range) || !inside || mask.width == 0 || mask.height == 0 {
            return Err("invalid mask");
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

/// The claim a packet supports: supported human time in the project and selection that has media, less the cuts.
pub fn replay(packet: &Packet) -> Result<ClaimPreview, &'static str> {
    validate(packet)?;
    let coverage: Vec<SourceRange> = packet.media.iter().map(|m| m.range).collect();
    Ok(preview_recorded_claim(
        &packet.supported_human,
        &packet.project_time,
        &packet.selection,
        &coverage,
        &packet.edits.cuts,
    ))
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

/// The bytes the preview digest covers. List order carries no meaning, so every list is sorted first.
pub fn canonical_json(packet: &Packet) -> Result<String, &'static str> {
    validate(packet)?;
    let mut p = packet.clone();
    for list in [&mut p.selection, &mut p.supported_human, &mut p.project_time, &mut p.edits.cuts] {
        list.sort_by_key(|r| (r.start_ms, r.end_ms));
    }
    p.permissions.sort_by_key(|r| r.revision);
    p.capture_consents.sort_by(|a, b| a.receipt_id.cmp(&b.receipt_id));
    p.media.sort_by(|a, b| a.fragment_id.cmp(&b.fragment_id));
    p.edits.masks.sort_by(|a, b| {
        let key = |m: &Mask| (m.range.start_ms, m.range.end_ms, m.x, m.y, m.width, m.height);
        a.fragment_id.cmp(&b.fragment_id).then_with(|| key(a).cmp(&key(b)))
    });
    p.optional_items.sort_by(|a, b| a.item_id.cmp(&b.item_id));

    let value = serde_json::to_value(&p).map_err(|_| "packet cannot be encoded")?;
    let mut out = String::new();
    write_canonical(&value, &mut out);
    Ok(out)
}

pub fn preview_digest(packet: &Packet) -> Result<String, &'static str> {
    let bytes = canonical_json(packet)?;
    Ok(format!("sha256:{}", crate::update::hex(&Sha256::digest(bytes.as_bytes()))))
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
    if packet.media.iter().any(|m| approval.consent.granted_at_ms < m.range.end_ms) {
        return Err("approval is earlier than the capture");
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
    if decision.rubric_version.is_empty() || decision.review.reason.trim().is_empty() {
        return Err("decision needs a rubric version and a reason");
    }
    if !valid_time(decision.decided_at_ms) || !decision.review.accepted.iter().all(valid_range) {
        return Err("invalid source range");
    }
    if decision.decided_at_ms < approval.consent.granted_at_ms {
        return Err("decision is earlier than the approval");
    }
    if previous.is_some_and(|p| decision.decided_at_ms < p.decided_at_ms) {
        return Err("decision is earlier than the one it corrects");
    }
    validate_review(digest, &replay(packet)?.submitted, &decision.review)
}
