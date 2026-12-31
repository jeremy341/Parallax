# Submission contract v2

**Status: proposal, awaiting maintainer agreement.** Nothing here is approved policy. The types and checks exist in
`crates/core/src/submission.rs`, `capture.rs` and `evidence.rs`, with a synthetic packet in
`crates/core/tests/fixtures/submission_v2.json` and the claim it must give in `submission_v2_claim.json`. No database,
API, recorder or UI uses them, and no packet is stored or sent. While that is so, the draft may change without a new
version number.

## Modes

| Mode | What it allows |
| --- | --- |
| `personal` | Private tracking and analytics. Recording is not required. Nothing can be submitted. |
| `submission` | The participant may approve a packet for review. Claimed time needs recorded coverage. |

Personal totals come from the counting ledger as they do today. This contract does not change them: the ledger takes
no recording as input, and nothing here writes to it.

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
| `accounting_rule` | `credit_v8`, `credit_v9`, `credit_v10` or `credit_v11`. Not `parallax_1`, the live rule: it reads all of a person's computers together, and a count from one computer's log can claim time another one's pause or agent takes away |
| `coverage_rule` | `pictures_v1`, the rule that turns pictures into covered time |
| `selection` | Source time being submitted |
| `supported_human` | Human time the rule supports, limited to the selection |
| `pending_human` | Time the rule leaves out but a reviewer may resolve, each range with a `reason` |
| `project_time` | Time attributed to the project, limited to the selection |
| `permissions`, `capture_consents` | As above |
| `media` | Media manifest |
| `capture_gaps` | Where a capture session has no footage, and why |
| `edits` | Edit manifest |
| `optional_items` | Extra context the participant chose to share |

Every range and picture in a packet lies inside `selection`, so a packet carries no history from outside what was
submitted. A picture may lie exactly on the end of the selection. A selection that begins between two pictures starts to
be covered at the first picture inside it, so the app should offer picture times as borders.

`claim_times` takes `supported_human`, `pending_human` and `project_time` out of the ledger for one project. Time of
other projects is left out rather than marked, so a packet does not tell about them. The only pending reason today is
`quiet_reading`, from `credit::reading_review_gaps`.

### From pictures to covered time

The recorder takes one picture every ten seconds, not video. `pictures_v1` says what that covers:

> Two pictures cover the time between them, `[first, second)`, when they follow each other in one capture session with
> nothing logged in between, and are at most one and a half picture intervals apart (15 s at a picture every 10 s).

- Nothing before the first or after the last picture of such a stretch is covered. A lone picture covers nothing.
- A pause, lock, sleep, hidden window, failed or lost picture, deleted segment or late picture ends the stretch. The
  time from the last picture before it to the first one after it is not covered.
- The picture interval must be 1 to 10 seconds. Without that limit, two pictures and a long interval would cover hours.
- Covered means that footage exists on both sides of a moment. It does not prove what happened between two pictures, or
  that anyone was attentive.

This is the recorder's own rule (`coverage` in `apps/desktop/src-tauri/src/recorder/footage.rs`).

**After an edit the same rule is applied again to the pictures that are left.** A cut removes every picture taken in it.
A removed picture may not stand for the time beside the cut, so that time is only covered if the pictures left on both
sides are close enough together. A cut from 0:41 to 0:51 removes the picture at 0:50, and then 0:40 to 0:41 and 0:51 to
1:00 show nothing either. That time is `unshown`: the participant sees it apart from the cut, before approving. A cut
that falls between two pictures costs only itself.

### Media manifest

One entry per unbroken stretch of pictures: `fragment_id`, `capture_session_id`, `device_id`, `boot_id`, `surface_id`,
`surface_kind` (`screen` or `window`), `clock_map_revision`, `frame_interval_ms` and `pictures`. A stretch has two or
more pictures in time order, none further from the next than the rule allows, and lies inside the time covered by capture
consent. Overlapping and repeated fragments add no time.

Each picture has `at_ms`, `width`, `height` and `derivative_digest` (`sha256:` and 64 lowercase hex digits, of the edited
picture). The digest is `null` exactly when the picture is not sent, because

- it lies in a cut,
- masks hide it from edge to edge, or
- the pictures around it are gone, so that it covers no time any more.

The time of a removed picture stays, so that the reviewer sees that and where something was removed. Digests of the
unedited pictures are not in the packet: they would let a reviewer test guesses about what was cut or masked.

`boot_id` and `clock_map_revision` are `null` with today's recorder, which logs neither.

### Capture gaps

`capture_session_id`, `range` and `reason`, in the recorder's words: `paused`, `edge` (before the first or after the last
picture), `dropped` (deleted since), `asleep`, `stalled`, `locked`, `hidden`, `blocked`, `not_responding`,
`screen_missing`, `blank`, `failed` or `lost`. Gaps explain uncovered time. They never change any, and one that overlaps
footage of its own session is refused.

### From the recorder's log

`capture::read_log` reads the unsealed log segments of one capture session, and `Capture::manifest` makes the fragments
and gaps for a selection.

| Packet | Recorder |
| --- | --- |
| `at_ms` | `started_at` of the session plus the entry's `t` |
| `width`, `height` | The `frame` entry |
| `surface_kind` | `surface.kind`. The window title and app name are not read |
| `reason` of a gap | `miss.reason`, or the kind of the entries around the gap |
| `frame_interval_ms` | `FRAME_INTERVAL_MS`, which the log does not hold |
| `derivative_digest` | Not stored. Computed when the edited picture is exported |
| `capture_session_id`, `device_id`, `surface_id` | Chosen at export. The recorder's own ids are local times |
| `capture_consents` | Not stored. See open question 13 |

### Edit manifest

- `cuts`: source ranges removed from the claim and from the submitted media. Cuts may overlap.
- `masks`: `fragment_id`, `range`, `x`, `y`, `width`, `height`. A mask hides pixels in the pictures taken in its range and
  changes no time. It must hit at least one picture and fit all it hits, so it is split where a window changed size. A
  picture hidden completely shows nothing, like one that was cut.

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
uncovered = eligible − captured
submitted = (eligible ∩ shown) − union(cuts)
unshown   = (eligible ∩ captured) − union(cuts) − shown
pending   = ((pending_human − supported_human) ∩ project_time ∩ selection ∩ shown) − union(cuts)
```

`captured` is what all pictures cover, `shown` what the pictures that are sent still cover. `shown` lies inside
`captured`. This is `evidence::preview_recorded_claim`.

- `eligible = uncovered + cut + unshown + submitted`, always. Overlapping cuts, cuts over agent-only time and cuts over
  unrecorded time are never deducted twice.
- No time is submitted without footage. Time without it is shown as `uncovered` and stays in the personal total.
- `pending` is reported beside the claim and is in none of the other numbers.

The fixture covers 720 seconds: 600 eligible, 120 uncovered, 113 cut, 20 unshown, 347 submitted, and 80 pending beside
that. `submission_v2_claim.json` was worked out second by second without this code. An app or server that reads packets
should be tested against the same two files.

## Preview digest

The digest identifies exactly what the participant previewed.

1. Sort the lists: ranges by `(start_ms, end_ms)`; `permissions` by `revision`; `capture_consents` by `receipt_id`;
   `media` by `fragment_id`; `capture_gaps` by `(capture_session_id, start_ms, end_ms)` and then in the order of the
   reasons above; `masks` by `(fragment_id, start_ms, end_ms, x, y, width, height)`; `optional_items` by
   `item_id`. Ranges are not merged.
2. Encode as UTF-8 JSON in RFC 8785 form: object keys sorted, no whitespace. Every field is present, including
   `null` and `false`. All numbers are integers.
3. The digest is `sha256:` followed by the lowercase hex SHA-256 of those bytes.

## Approval and revisions

- An **approval** holds `preview_digest` and a `review_submission` receipt. It is valid only for that digest, under a
  `submission` permission revision, while not revoked, if it was given no earlier than the last picture in the packet,
  and if the packet has submitted or pending time.
- A **packet revision** is never edited in place. Any change makes a new digest and needs a new approval. The next
  revision keeps `packet_id`, adds 1 to `revision` and sets `previous_digest`.
- A **decision** holds `number`, `previous_digest`, `rubric_version`, `decided_at_ms` and `evidence::RangeReviewDecision`:
  `submission_revision` is the preview digest, `accepted` the exact ranges of submitted time, `accepted_pending` the exact
  ranges of pending time resolved as work, and `reason` is required. Neither can reach outside its own time, so a
  reviewer cannot accept time without footage. It is dated no earlier than the approval, or than the decision it corrects.
- A **correction** is a new decision with the next number and the digest of the one it corrects, so earlier decisions are
  kept and cannot be changed unnoticed. The digest is made like the preview digest, with both lists of ranges sorted.
- `evidence::review_outcome` gives the accepted time, the reduction and the accepted pending time.

## Readers and older policies

- A v2 reader refuses other contract versions, unknown accounting rules and unknown fields. It does not guess.
- A later contract version gets its own reader. The v2 reader stays, so v2 packets remain readable.
- V8, V9 and V10 personal totals stay replayable through the ledger (`parallax report --rule v8`, `--rule v9` and `--rule v10`), and so do V11 totals (`--rule v11`). Submissions sent through a program's key do not use packets: the server takes their time from its own count, which joins all computers.
  They are not turned into packets, and recorded eligibility is not applied to them after the fact.
- A packet records the rule that produced its supported time. Replay uses the frozen ranges and never recounts them.
- There is no earlier packet format on `main`.

## Limits

The checks show that a packet is consistent. They do not show that the client reported the truth: the participant's
device supplies the intervals, the permission history, the picture times and the media digests. The approval check sees
only the permission revisions the packet holds. A digest is not a signature.

## Not covered

Storage, migrations, HTTP, capture and playback; limits on packet size; aligning the recorder's clock with the tracker's;
checking that pictures match their digests and were masked as stated; whether the captured surface shows the claimed
project; bookmarks; reviewer grants, expiry, deletion and access logs.

## Open questions

1. A packet cannot name the live rule, `parallax_1`. May it name an older one, or does a packet need a count the
   server made over all computers?
2. May footage captured in personal mode be submitted later? The draft allows it if capture consent covered it.
3. Must sharing be allowed when the context was observed (the draft), or can a packet approval share it later?
4. Are two consent purposes enough? Do receipts need an expiry, a retention period or an appeal window?
5. What does revocation after approval mean for copies already received and for decisions already made?
6. Can evidence be masked so heavily, short of completely, that its time no longer qualifies? Who decides?
7. Is a picture every ten seconds enough, and how readable must it be?
8. May a reviewer turn pending time into accepted time, as the draft allows, or only ask about it?
9. Should reviewers see the exact cut ranges and the permission settings, as the draft packet does?
10. Should device, boot and surface identifiers be random per packet?
11. Should the unused `cloud_analysis` permission be removed from `OptionalSignals`?
12. Should the consent ledger on the earlier integration branch be ported, or designed again? Either needs
    migrations numbered 0021 or higher.
13. The recorder keeps no consent receipt, so the draft refuses everything recorded so far. Should turning capture on
    write one, with the notice version that was shown?
14. Any surface covers any claimed time: a recording of one window backs work done in another, and one computer's
    recording backs work done on a second. Should claimed time name its device, and does a single window qualify?
15. Is it right that a cut also costs the time up to the next picture on either side (`unshown`)? The alternative is to
    trust time that no picture in the packet shows.
