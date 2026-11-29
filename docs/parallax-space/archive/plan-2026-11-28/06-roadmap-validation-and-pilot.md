# Roadmap, validation and pilot

Start by reconciling the implementation baseline. Prove one consented physical session from capture to independent review, then validate platforms, privacy, cost and confirmed program adoption.

Planning baseline: 28 November 2026. See [Consolidated implementation plan](01-consolidated-implementation-plan.md) for decisions, sources and exact status. These are design and acceptance criteria, not a shipment claim.

## 16. Retention, hosting, and resource budget

### 16.1 Separate existing contracts from new media policy

The integrated implementation documents metadata retention choices, packet/grant lifecycles, and account deletion. Preserve those controls while adding media-specific lifecycle state; do not make screen recordings inherit a long metadata retention by accident. [Integration plan][s-integration-plan]

| Item | Existing documented behavior or new proposal | Required treatment |
|---|---|---|
| Activity metadata | Existing choices 30/90/180/365 days; default 365 in inspected plan | Keep existing user's choice; explicitly version any new default |
| Raw replay context | Existing bounded replay context | Preserve required recomputation boundary without importing raw content |
| Draft evidence packets | Existing 7-day draft lifecycle | Reconcile new media pins with draft expiry |
| Reviewer grants | Existing 30-day grant lifecycle | Access expiry is not the same as deleting media |
| Snapshot cleanup | Existing cleanup after expiry | Do not assume the same TTL applies to uploaded video |
| Rolling unpinned buffer | Proposed 15 minutes | Overwrite/expire locally |
| Local project media | Proposed 7 days, subject to budget and explicit pins | Visible expiry; no promise that 4 GiB always holds seven days |
| Submitted media | Proposed 30-day baseline | Must cover agreed review/appeal windows; extensions change the cost forecast |
| Backups | Runbook policy needs actual enforcement | Verify expiry and replay deletion/revocation state after restore |

Before the pilot accepts submissions, choose one coherent review deadline, appeal window, media expiry, and backup purge policy. A user must see the actual retention promise, not a mixture of unrelated defaults.

### 16.2 Workload

Zach's target is 15,488 monthly active users and 109,759 tracked hours/month within $500/month hosting. At a 30-day month, that is approximately 7.09 tracked hours per active user and 152.44 average concurrent tracked users. These are calculations from the stated workload, not measured production usage. [Bounty announcement][s-bounty]

Load tests should include an explicitly synthetic 10× average concurrency case, reconnect storms, late uploads, dashboard reads, and reviewer traffic. Logged hours do not capture every idle connection or failed upload.

### 16.3 Storage scenarios for required media

Use decimal MB/GB below. Assume all tracked hours are submitted and 30 days are retained at steady state. Real upload fraction and actual encoded size must replace these assumptions.

| Scenario | Assumed media/hour | Monthly retained volume | Storage-only at $0.015/GB-month |
|---|---:|---:|---:|
| 6 frames/minute, average 100 kB/frame | 36 MB | 3,951 GB | $59.27 |
| 6 frames/minute, average 150 kB/frame | 54 MB | 5,927 GB | $88.90 |
| 6 frames/minute, average 200 kB/frame | 72 MB | 7,903 GB | $118.54 |
| Continuous encoded video at 1 Mbit/s | 450 MB | 49,392 GB | $740.87 |

These are arithmetic scenarios, not measured compression benchmarks. Interframe encoding, readability, multiple surfaces, added transition samples, thumbnails, derivatives, retries, and retention can change the result substantially.

Cloudflare R2 Standard pricing checked on 28 November lists $0.015/GB-month storage, $4.50/million Class A operations, and $0.36/million Class B operations, with free allowances and billing-unit rounding. Use this as a dated comparison basis, not a vendor commitment or all-in price. [Official pricing][s-r2]

At one object per minute there are about 6.59 million writes/month, or roughly $29.63 before free allowances and rounding. One object per frame at six frames/minute creates about 39.51 million writes, roughly $177.81 on the same simplified basis. Grouping frames into logical chunks matters, although local durability must still happen more frequently.

Continuous 1 Mbit/s remote video retained for a month exceeds the full budget in storage alone under this scenario. The likely affordable path is readable sampled timelapse evidence, local processing, efficient chunks, and controlled retention.

Do not reduce the bill by uploading only highlights while claiming full-interval evidence. All claimed ranges must remain reviewable under the named sampled-evidence policy.

### 16.4 Proposed monthly envelope

| Line | Planning allocation |
|---|---:|
| Application/API and workers | $80 |
| PostgreSQL compute and storage | $100 |
| Backups and restore storage | $30 |
| Media storage | $110 |
| Media operations, thumbnails and processing | $55 |
| Logs/monitoring/domains and operational services | $25 |
| Optional analysis allowance | $20 |
| Headroom | $80 |
| **Total** | **$500** |

These are spending envelopes to validate, not available vendor quotes or demonstrated capacity. Do not hide classifier spending outside the forecast merely because it uses a different API bill. Report manual reviewer hours separately as an operational cost even if the bounty's hosting cap does not include them.

One image analysis per minute across the target workload would require about 6.59 million image analyses/month. The timing path must not require that workload. Optional analysis should be bounded to selected evidence, cached by content/rule version where appropriate, and fall back to manual review.

### 16.5 Resource gates

Benchmark a real older Windows laptop, macOS, and Linux with the chosen desktop stack. Report CPU, memory, battery impact, bytes written per hour, buffer recovery, upload bandwidth, and text readability for standard and detailed capture.

The existing metadata target of less than 100 MB RSS and less than 1% of one logical core in a defined session is a proposed goal, not a measured whole-recorder result. Report recorder and analysis overhead separately; do not reuse the metadata target as a claim about the new product.

At 54 MB/hour, a 4 GiB local budget holds roughly 79.5 recorded hours before overhead. At higher bitrates it holds much less. Warn before required evidence is lost and make budget limitations visible.

## 17. Requirements traceability

| Requirement | Architecture response | Evidence needed to close it |
|---|---|---|
| R01 — AGPLv3/open source | Preserve project licensing, provenance and required component source | Publicly accessible corresponding source for bounty components, tagged release, notices/dependency inventory, reproducible builds |
| R02 — Productive-struggle hours | Human-time ledger plus contextual evidence and learner-aware review | Consented sessions, independent review, error/fairness analysis |
| R03 — Useful without rewards | Personal timeline/trends and optional non-submission mode | Repeated voluntary use and concrete user feedback |
| R04 — Passive | Automatic project tracking and media preservation after setup | Five-minute burst, two-hour session, project switching, restart tests |
| R05 — Central accounts/public-by-default profiles/projects/Git/live stats | Existing server/frontend; public handle/profile presence with private activity/evidence boundaries | Two-user live flow, verified public/private projections, measured sync-to-display latency |
| R06 — Privacy-conscious adoption | Granular controls, local storage, cuts, preview, minimal upload | Permission/egress/lifecycle tests and actual participant acceptance |
| R07 — Broad harness/model coverage | Owned versioned adapters, capability matrix and plugin contract | Current native-client fixtures and graceful partial support |
| R08 — Windows/macOS/Linux and low-spec | Native capture adapters and sampled baseline | Physical-device install/capture/resume/performance evidence |
| R09 — Trustworthy hours | Deterministic union, provenance, explicit uncertainty and anti-duplication | Replay, adversarial/failure cases, field errors and limitations |
| R10 — External audit | Frozen ranges, source-time media, selected excerpts and scoped access | Independent reviewer reproduces claim and explains decision |
| R11 — $500 target | Compact metadata, chunked selected media, bounded optional analysis | Measured load plus current all-in forecast at target workload |

All requirements come from the announcement; the particular mechanisms are our design. [Bounty requirements][s-bounty]

Mandatory recording could improve auditability while reducing privacy acceptance and low-spec usability. Those are real trade-offs to measure. The policy should not be called a bounty success merely because its architecture is internally consistent.

## 18. Sequenced implementation workstreams

No calendar estimates are claimed here. Sequence by dependencies and completion evidence.

### W0 — Reconcile the implementation baseline

Review the complete integration branch against main, resolve the divergence, preserve existing attribution, and run the established integration/native-build gates. Inventory existing modules before adding replacements.

**Done when:** one release-candidate commit contains the intended integrated implementation, starts against PostgreSQL, displays a real activity trace, and has reproducible verification receipts. Existing CI success is useful evidence but is not a fresh local or physical-device test.

### W1 — Version policy, consent, and schemas

Introduce recorded-evidence policy v2, explicit personal/submission modes, permission revision events, media manifests, edit manifests, and exact review ranges. Update the older Space specifications in a separate authorized implementation/update task; this report records the required changes.

Preserve current authentication, CSRF/same-origin controls, scoped grants, immutable preview/digest behavior, revocation, and the persistent fresh-upload privacy boundary.

**Done when:** a synthetic packet with cuts, missing coverage, and optional metadata off has consistent local/server/UI interpretation; old packets remain readable under their original policy.

### W2 — Build the native recorder and local archive

Implement selected-surface capture, visible state, 15-minute lookback, automatic project retention, durable fragments, readable previews, storage limits, and source-time manifests. Reuse suitable Lapse/Lookout recording source only after checking the actual component/license and adapting its lifecycle; do not assume its existing cloud/publishing behavior matches ours. Lapse already vendors Lookout recording components. [Lapse repository description][s-lapse] [Lookout integration][s-lookout]

**Done when:** a real short session and a long session survive restart/crash boundaries without fabricated coverage; saved history is limited to footage that actually existed.

### W3 — Improve observations and scoped telemetry

Add missing committed-text provenance, editor/run/test lifecycle, foreground/project association, and optional browser context. Prefer direct native events over guessing from text, and record capability gaps.

**Done when:** selected pilot clients generate an accurate, bounded event stream with optional fields disabled at the retention boundary; no raw key log is required.

### W4 — Extend canonical accounting with coverage and cuts

Implement the agreed precision/version migration, global interval partition, candidate states, required-media policy, unioned time cuts, exact review ranges, and legacy comparison.

**Done when:** local replay, server API, timeline, exported manifest, submission claim, and reviewer reduction agree exactly on deterministic fixtures and the first physical session.

### W5 — Port agent adapters and implement episode markers

Copy selected published Trajectory files with provenance; remove all runtime coupling; implement the owned sink and normalization; start with the pilot's most-used client. Add inspectable deterministic markers before optional semantic analysis.

**Done when:** Parallax works without Trajectory installed, no upstream binary/service is invoked, supported events are deduplicated, and an architectural critique/verification episode links to correctly attributed evidence.

### W6 — Complete editing, preview, and review

Build synchronized playback and timeline editing, separate cut/redact/remove-metadata actions, full reviewer-view preview, upload of edited derivatives, immutable submission revisions, and reasoned range decisions.

**Done when:** a participant removes private content, sees the correct claim reduction, and an independent reviewer can reproduce and assess the resulting packet without private routine-history access.

### W7 — Reconcile Hackatime and program integration

Preserve real heartbeat relay, expose canonical Parallax time, show discrepancies, test retry/partial-batch behavior, and make the program acceptance ledger record exact source/decision revisions.

Prepare concrete integration questions and sample packets. Do not send outreach under the current instruction.

**Done when:** a controlled session has documented Parallax/remote totals and a supported correction path; any program acceptance appears only after actual authorized confirmation.

### W8 — Validate lifecycle, platforms, privacy, and cost

Exercise installation, permission changes, updates, shutdown, uninstall, deletion, restore, offline recovery, native captures, unsupported clients, and realistic load. Measure full media and optional-analysis costs.

**Done when:** the stated release matrix has physical verification, trusted platform-appropriate production signing/integrity checks, actual install/update/uninstall results, resource/readability measurements, and an all-in forecast within the target budget with headroom. CI-built packages or a throwaway test signature do not by themselves establish a production release.

### W9 — Independent pilot and adoption

Run a small consented cohort with beginners and experienced participants, varied input methods/languages, and real reviewer participation. Agree the rubric and numerical field gates before expansion.

Track one independently accepted project first, then cohort repeatability. Confirm official database hours and weights separately, with correction history and deduplication.

**Done when:** actual program records and external confirmation support adoption claims. A local counter or successful demo is insufficient.

### Dependency order

W0 precedes extending the existing implementation. W1 establishes the contract. W2, W3, and the basic adapter work in W5 can then proceed in parallel. W4 integrates observations and capture; W6 completes the first reviewable slice. W7 and W8 prepare a safe operational pilot. W9 follows external agreement and real verification.

## 19. Validation and release gates

### 19.1 Deterministic invariants

1. Human time never exceeds elapsed user-global wall-clock time.
2. Parallel devices/projects/agents do not duplicate human seconds.
3. Agent events alone create no human-time credit.
4. Optional permission settings do not create a score multiplier.
5. WPM display settings do not change accounting.
6. Duplicate/reordered complete event sets replay consistently.
7. Pauses, sleep, permission loss and capture failure produce explicit boundaries.
8. Time cuts subtract their eligible intersection once.
9. Playback speed and repeated footage do not change source duration.
10. Required media cannot be replaced by a disconnected metadata aggregate.
11. Unknown human activity is not asserted to be human absence.
12. Review/external corrections reference immutable prior revisions.

### 19.2 Focused fixture matrix

| Case | Expected result |
|---|---|
| Five-second and five-minute work bursts | Immediate durable start/end samples; no wait for a full minute or ordinary flush, and no silent boundary suppression |
| Two-hour project session | Start remains available after the ring rotates |
| Save past with recorder previously off | Only actually captured history available; no invented footage |
| Agent runs while participant leaves | No automatic human credit from runtime |
| Participant tests/reads while agent runs | Human time counted once, with relevant context |
| Quiet reasoning on unchanged screen | Recording preserved; inference/uncertainty explicit |
| Relevant tutorial vs unrelated video | No domain-only blanket verdict; correction supported |
| Background music on another monitor | Does not erase simultaneous project work |
| Two devices or monitors | Parallel tracks do not multiply hours |
| Overlapping time cuts | Unioned subtraction, not sum of cut lengths |
| Remove footage already excluded as agent-only | No second human-time deduction |
| Mask a secret or remove optional prompt excerpt | No automatic time loss if required evidence remains sufficient |
| Entire required evidence obscured | Pending/unsubmitted state, not falsely verified |
| Prompt logging off, prompt visible in video | Accurate disclosure and scoped pixel controls |
| Collector/queue failure | Coding client unaffected; capture loss visible |
| Repeated native/history import | Stable identity and no added credit |
| Clock jump, sleep, DST, late upload | Correct elapsed durations and explicit uncertainty |
| Permission revocation and fresh-upload boundary | No retroactive collection/upload outside consent |
| Pause, native client keeps logging, resume, then history backfill | Paused/disallowed period remains excluded from normal reconciliation |
| Resume/recover an ongoing project | Valid project-preservation policy restored; quiet resumed work does not rotate out |
| Cut near a keyframe or sparse-sample boundary | No removed content leaks; actual kept/cut source ranges match the encoded derivative |
| Stale last frame after capture stops | Not extended as fresh evidence |
| Malicious instructions in a prompt or screen | Classifier treats them as inert evidence |
| Unauthorized reviewer or expired grant | Private content unavailable |
| Redaction export | No leak in thumbnails, OCR, summaries, metadata, logs or source URLs |
| Delete/restore/backup | Deletion/revocation state remains effective after restore |

### 19.3 Field evaluation

Use consented, annotated sessions rather than comparing only against an AI estimate. For the timing task, record observable activity and participant annotations. For productive-struggle judgments, use multiple reviewers, explicit context, and disagreement analysis; do not call subjective reference labels objective mental-state truth.

Measure:

- Absolute duration error, signed overcount/undercount, and unknown coverage.
- Error by beginner/experienced group, language/input method, workflow, OS and adapter.
- Incorrect exclusions and successful participant corrections.
- Reviewer minutes per submitted hour and time to resolve unclear intervals.
- Reviewer agreement and appeal/reversal reasons.
- Recording readability and missed short-event rate.
- Onboarding abandonment, pause/exclusion use, and willingness to keep using the product.
- CPU, RAM, battery, writes/hour, upload bytes, processing time and all-in cost.

Split tuning and evaluation by participant. Use percentages only where the reference duration is large enough to make them meaningful. Do not choose the configuration that simply produces the most approved time.

Numerical field-accuracy and reviewer-efficiency gates remain to be agreed from the first labeled pilot and before expansion. Hard accounting/privacy invariants do not wait for that calibration.

## 20. Migration and rollout

### 20.1 Existing observations

Keep V8 and earlier evidence versions identifiable. Run new calculations in comparison/shadow mode first, publish deltas and reasons, and preserve the old result for reproducibility.

Do not apply required-recording eligibility retroactively to historical program decisions or pretend old metadata was video-backed. New submissions use the policy the participant and program actually accepted.

### 20.2 Existing privacy boundaries

Preserve the existing “from now” boundary for automatic telemetry uploads, relay, normal history reconciliation, retries, and recovery. An adapter discovering an old native transcript must not bypass it.

A separately previewed and explicitly approved media submission may include earlier footage captured under valid local consent, together with its specifically approved supporting facts. That is a packet-scoped authorization, not a change to the automatic upload floor or permission to capture the past retroactively. Retrospective file imports similarly require their own explicit scope; automatic backfill must never silently resurrect a capture-disabled period.

New capture permissions are prospective. Enable neither recorder nor semantic analysis silently during an application update.

### 20.3 Release shape

Ship one coherent Parallax installation and adapter management experience. Keep unsupported OS/client combinations visibly limited rather than advertising universal coverage before verification.

Expose policy/adapter versions and known limitations. Roll back a faulty adapter or ruleset without destroying original evidence or rewriting accepted records.

### 20.4 Rollout stages

1. Developer fixtures and local physical recordings.
2. Small internal/volunteer pilot with no unverified official acceptance claims.
3. Independent reviewer trial using the exact previewed packet.
4. One participating program with an agreed evidence/retention policy.
5. Broader rollout after timing, privacy, performance, reviewer effort and costs meet gates.

This plan authorizes none of the required person-directed outreach or publication. Those actions remain unperformed.

## 21. Open decisions and how they close

| Question | Current position | Closing evidence/authority |
|---|---|---|
| Does six-frame/minute evidence suffice for a program? | Provisional baseline with readability/coverage limits | Actual reviewer pilot |
| Is mandatory recording acceptable to privacy-conscious participants? | User-chosen product direction with scoping and local controls | Real opt-in/adoption feedback, including refusal reasons |
| Exact idle/carry/read thresholds | Versioned pilot values, no universal optimum | Held-out timing evaluation |
| Productive-struggle rubric | Observable episode rubric, learner context, human decision | Program/reviewer agreement and disagreement analysis |
| Buffer/cadence/resolution on old hardware | 15-minute lookback; sampled profile plus optional detail | Physical resource/readability benchmarks |
| Remote retention and appeal duration | 30-day media starting proposal | One coherent program policy and revised cost forecast |
| Which adapters ship first? | Pilot's most-used clients, not every upstream advertised client | Actual cohort usage and compatibility tests |
| Exact Hackatime interval ingestion | Not assumed to exist | Maintainer-approved contract if pursued |
| Weighted-project/hour relationship | Track 1,000 weighted projects and 10,000 accepted hours independently | Authoritative organizer explanation |
| What is “Time Wars”? | Unidentified | Exact project/post/repository reference |
| Final deployment/domain/signing arrangement | Not changed in this planning pass | Verified release and authorized operational setup |

These questions do not block building the first local vertical slice. They do block overstating bounty qualification, privacy acceptance, numerical accuracy, or deployment readiness.

## 22. The first complete milestone

Build one physical, consented project session that includes:

- A short manual edit.
- An architectural discussion with an agent.
- A participant challenge and revised decision.
- Testing while the agent runs.
- A period with no supported human work.
- A private interval the participant removes.
- Optional detailed browser/prompt metadata disabled for part of the session.
- A preserved recording that survives a restart.

The participant must be able to review it, cut it, preview the evidence, and submit a frozen packet. An independent reviewer must reproduce the remaining source-time claim and record a reasoned decision. Local replay, server API, UI, export, packet, and accepted ranges must agree.

That milestone demonstrates the intended product more convincingly than adding another opaque score. It also identifies the actual bottlenecks before broader adapter coverage or expensive AI analysis.

## 23. Delivery checklist

- [ ] Baseline branch reconciled and verified.
- [ ] Revised policy and privacy contract versioned.
- [ ] Native rolling buffer and project preservation demonstrated.
- [ ] Recording gaps and optional sensor gaps visible.
- [ ] Source-time cuts and masks correctly separated.
- [ ] Owned Trajectory-derived code has no upstream runtime dependency.
- [ ] Human/agent accounting reconciles across devices.
- [ ] Evidence episodes have actor/source attribution.
- [ ] No WPM, verbosity, model-price or permission reward multiplier.
- [ ] Exact reviewer preview and scoped access work.
- [ ] Review/external acceptance use immutable range revisions.
- [ ] Physical OS/low-spec evidence recorded.
- [ ] Full media lifecycle and backup deletion tested.
- [ ] Cost forecast includes media, operations and optional analysis.
- [ ] Independent review and actual program adoption confirmed.

Every box is an implementation or external verification task unless separately evidenced. This document does not mark them complete merely because the plan exists.

[s-bounty]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029
[s-integration-plan]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/plan.md
[s-lapse]: https://github.com/hackclub/lapse/blob/main/AGENTS.md
[s-lookout]: https://github.com/hackclub/lookout/blob/main/docs/integration.md
[s-r2]: https://developers.cloudflare.com/r2/pricing/
