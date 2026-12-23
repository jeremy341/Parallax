# Submission contract v2

**Status: proposal, awaiting maintainer agreement.** Nothing here is approved policy. The types and checks exist in
`crates/core/src/submission.rs`, with a synthetic packet in `crates/core/tests/fixtures/submission_v2.json`. No
database, API, recorder or UI uses them, and no packet is stored or sent.

## Modes

| Mode | What it allows |
| --- | --- |
| `personal` | Private tracking and analytics. Recording is not required. Nothing can be submitted. |
| `submission` | The participant may approve a packet for review. Claimed time needs recorded coverage. |

Personal totals come from the counting ledger as they do today. This contract does not change them.

## Source time

All times are integer milliseconds since the Unix epoch, after the source clock has been mapped to wall time. Ranges
are half-open, `[start_ms, end_ms)`, with `0 <= start_ms < end_ms <= 2^53 - 1`. Playback length is never claim length.

## Permission revisions

| Field | Meaning |
| --- | --- |
| `revision` | 1 or higher, increasing |
| `effective_from_ms` | Start of this revision; it lasts until the next one. Increases with `revision` |
| `mode` | `personal` or `submission` |
| `optional` | `privacy::OptionalSignals`, all off unless switched on |

A revision applies forward only. `optional.cloud_analysis` must be `false`: Parallax does not use model services.

## Consent receipts

A receipt covers one purpose.

| Field | Meaning |
| --- | --- |
| `receipt_id` | Unique identifier |
| `purpose` | `local_capture` or `review_submission` |
| `permission_revision` | The revision in effect at `granted_at_ms` |
| `notice_version` | Which notice text was shown |
| `recipient` | Who may receive the packet; `null` for `local_capture` |
| `granted_at_ms` | When consent was given |
| `revoked_at_ms` | When it was withdrawn, or `null` |

Consent to record is not consent to send. Capture receipts travel inside the packet. The review-submission receipt is
given after the preview, so it sits beside the packet in the approval.

## Packet

| Field | Meaning |
| --- | --- |
| `contract_version` | `2` |
| `packet_id`, `revision`, `previous_digest` | Revision 1 has no previous digest; later ones name the one they replace |
| `project_ref` | The submitted project |
| `accounting_rule` | `credit_v8`, `credit_v9`, `credit_v10` or `credit_v11` |
| `selection` | Source time being submitted |
| `supported_human` | Human time the rule supports, limited to the selection |
| `project_time` | Time attributed to the project, limited to the selection |
| `permissions`, `capture_consents` | As above |
| `media` | Media manifest |
| `edits` | Edit manifest |
| `optional_items` | Extra context the participant chose to share |

Every range in a packet lies inside `selection`, so a packet carries no history from outside what was submitted.

### Media manifest

One entry per captured stretch: `fragment_id`, `capture_session_id`, `device_id`, `boot_id`, `surface_id`,
`clock_map_revision`, `frame_interval_ms`, `range` and `derivative_digest` (`sha256:` and 64 lowercase hex digits, of
the edited media). A fragment must lie inside the time covered by capture consent. Overlapping and repeated fragments
add no time. `range` is the captured source span;
the derivative leaves out any part of it that was cut.

### Edit manifest

- `cuts`: source ranges removed from the claim and from the submitted media. Cuts may overlap.
- `masks`: `fragment_id`, `range`, `x`, `y`, `width`, `height`. A mask hides pixels and changes no time.

Deleting private local data is a lifecycle action outside the packet. Footage that no longer exists is simply absent
from `media`, and its time becomes uncovered.

### Optional items

`item_id`, `kind` (`browser_context` or `agent_excerpt`), `actor`, `range` and `content_digest`. Items never add or
remove time. An item is accepted only if, for its whole range, the permissions then in effect allowed sharing it:

- `browser_context` needs `browser_context` and `reviewer_share`.
- `agent_excerpt` needs `inspect_agent_content_locally`, `retain_selected_excerpts` and `reviewer_share`.

An item that touches a cut is rejected. Drop it, or shorten it to the kept time, before the preview.

## Claim replay

```text
eligible  = supported_human ∩ project_time ∩ selection
covered   = eligible ∩ union(media ranges)
uncovered = eligible − covered
submitted = covered − union(cuts)
```

This is `evidence::preview_recorded_claim`. Cut time is `covered − submitted`, so overlapping cuts, cuts over
agent-only time and cuts over unrecorded time are never deducted twice.

The fixture covers 60 minutes: 50 eligible, 5 uncovered, 14 cut, 31 submitted.

## Preview digest

The digest identifies exactly what the participant previewed.

1. Sort the lists: ranges by `(start_ms, end_ms)`; `permissions` by `revision`; `capture_consents` by `receipt_id`;
   `media` by `fragment_id`; `masks` by `(fragment_id, start_ms, end_ms, x, y, width, height)`; `optional_items` by
   `item_id`. Ranges are not merged.
2. Encode as UTF-8 JSON in RFC 8785 form: object keys sorted, no whitespace. Every field is present, including
   `null` and `false`. All numbers are integers.
3. The digest is `sha256:` followed by the lowercase hex SHA-256 of those bytes.

## Approval and revisions

- An **approval** holds `preview_digest` and a `review_submission` receipt. It is valid only for that digest, under a
  `submission` permission revision, while not revoked, and if it was given no earlier than the end of the last capture
  in the packet.
- A **packet revision** is never edited in place. Any change makes a new digest and needs a new approval. The next
  revision keeps `packet_id`, adds 1 to `revision` and sets `previous_digest`.
- A **decision** holds `number`, `rubric_version`, `decided_at_ms` and `evidence::RangeReviewDecision`
  (`submission_revision` is the preview digest, `accepted` the exact ranges, `reason` required). Accepted ranges must
  lie inside the submitted ranges. It is dated no earlier than the approval, or than the decision it corrects. A
  correction is a new decision with the next number; earlier ones are kept.

## Readers and older policies

- A v2 reader refuses other contract versions, unknown accounting rules and unknown fields. It does not guess.
- A later contract version gets its own reader. The v2 reader stays, so v2 packets remain readable.
- V8, V9 and V10 personal totals stay replayable through the ledger (`parallax report --rule v8`, `--rule v9` and `--rule v10`), and so do V11 totals (`--rule v11`).
  They are not turned into packets, and recorded eligibility is not applied to them after the fact.
- A packet records the rule that produced its supported time. Replay uses the frozen ranges and never recounts them.
- There is no earlier packet format on `main`.

## Limits

The checks show that a packet is consistent. They do not show that the client reported the truth: the participant's
device supplies the intervals, the permission history and the media digests. The approval check sees only the
permission revisions the packet holds. A digest is not a signature.

## Not covered

Storage, migrations, HTTP, capture and playback; monotonic clock mapping, frame timestamps and capture health; the
playback-to-source mapping; checking that media bytes match their digests or omit cut footage; bookmarks; reviewer
grants, expiry, deletion and access logs.

## Open questions

1. May new submissions use an older rule, or only the current `credit_v11`? Does recorded eligibility need its own
   counting rule?
2. May footage captured in personal mode be submitted later? The draft allows it if capture consent covered it.
3. Must sharing be allowed when the context was observed (the draft), or can a packet approval share it later?
4. Are two consent purposes enough? Do receipts need an expiry, a retention period or an appeal window?
5. What does revocation after approval mean for copies already received and for decisions already made?
6. Can evidence be masked so heavily that its time no longer qualifies? Who decides?
7. What capture interval and readability does recorded evidence need?
8. Should pending or candidate time appear in a packet, apart from the supported claim?
9. Should reviewers see the exact cut ranges and the permission settings, as the draft packet does?
10. Should device, boot and surface identifiers be random per packet?
11. Should the unused `cloud_analysis` permission be removed from `OptionalSignals`?
12. Should the consent ledger on the earlier integration branch be ported, or designed again? Either needs
    migrations numbered 0021 or higher.
