# Parallax: consolidated product and implementation plan

**Version:** 2.0 planning baseline  
**Date:** 28 November 2026, Europe/Berlin  
**Status:** Research-backed implementation plan; not a claim that the features below are implemented or that a program has approved the policy.

## Contents

- [Decisions and changes from the earlier plan](#0-purpose-and-decision-status)
- [Research completed and implementation status](#1-what-the-research-established)
- [Personal mode, required recording, and optional telemetry](#3-product-modes-and-the-meaning-of-optional)
- [Capture-the-past recorder](#4-capture-the-past-recording)
- [Submission cuts, redaction, and source time](#5-submission-cuts-redaction-and-source-time)
- [Canonical accounting and WPM](#7-canonical-human-time-accounting)
- [Engineering decisions and model fairness](#9-engineering-decisions-and-productive-struggle-evidence)
- [Owning Trajectory-derived code](#11-owning-the-trajectory-derived-code)
- [Component architecture and Hackatime integration](#12-overall-component-architecture)
- [Retention, costs, and resource budget](#16-retention-hosting-and-resource-budget)
- [Requirements and implementation workstreams](#17-requirements-traceability)
- [Validation and rollout](#19-validation-and-release-gates)
- [Open decisions and first milestone](#21-open-decisions-and-how-they-close)
- [Primary sources](#24-primary-source-register)

## 0. Purpose and decision status

Parallax should help people understand their work with AI and submit hours that another person can assess efficiently. Its central object is a synchronized timeline linking human activity, agent activity, project context, recorded visual evidence, selected conversation evidence, and review decisions.

This plan consolidates the earlier architecture research, the complete bounty-thread reread, the Parallax Space specifications, source audits of Parallax/Kairos/Hackatime, the Orion/Lapse/Lookout discussion, and the user's latest decisions. It deliberately changes the earlier recommendation that visual evidence be optional for submissions.

The product direction is:

> Passive project tracking, required visual evidence for submitted hours, optional richer telemetry, a capture-the-past recorder, and a review workflow that exposes human decisions without pretending to measure thought directly.

Four labels distinguish the authority of statements:

- **User decision:** explicitly requested in this conversation.
- **Working architecture:** the recommended implementation of those decisions, together with earlier recommendations carried forward here.
- **Pilot value:** a concrete starting configuration to test, not an empirically established optimum.
- **External dependency:** a question controlled by program reviewers, maintainers, infrastructure evidence, or bounty acceptance.

“Required recording” is interpreted as a requirement for hours submitted through the new recorded-evidence workflow. People can stop capture, revoke operating-system permissions, delete local material, or use personal analytics without submitting hours. Those controls do not create recorded evidence for the intervals they remove. This is not a proposal for compulsory all-day surveillance.

No Slack message, outreach, deployment, merge, or bounty submission was performed for this planning work.

### 0.1 Decisions made by the user

| ID | Decision | Consequence |
|---|---|---|
| D01 | Include richer editor, terminal, application, browser, and AI-session context | Implement modular sensors with explicit capability and privacy controls. |
| D02 | Some richer tracking must be opt-in and reversible | Distinguish required submission metadata from optional contextual metadata and optional content inspection. |
| D03 | More useful evidence may reduce deflation caused by insufficient context | Explain the benefit without promising approval, adding time, or rewarding permission settings. |
| D04 | Recording should be required for submitted hours | A video-free interval cannot pass the recorded-evidence submission policy merely because other telemetry is rich. |
| D05 | Users can cut private content out of a submission, reducing the corresponding claim | Apply time cuts in source time, intersected with otherwise eligible human work. Preserve visible gaps. |
| D06 | Recording should work like capture-the-past/Instant Replay | Use a pre-authorized rolling buffer, plus automatic preservation of project sessions before overwrite. |
| D07 | Copy suitable Trajectory code into Parallax and maintain it ourselves | No required Trajectory executable, daemon, account, cloud service, or automatic upstream dependency. |
| D08 | Recognize meaningful architectural questioning, criticism, and verification | Surface evidence episodes with source links and actor attribution. |
| D09 | Consider model/harness context and unequal access | Record observed context; do not introduce an inverse-price or weak-model reward multiplier. |
| D10 | Preserve privacy when sharing prompts | Separate inspection, retention, cloud processing, and reviewer sharing permissions. |
| D11 | Keep the Kairos-like Hackatime integration direction | Preserve compatibility while explicitly reconciling different time calculations. |
| D12 | Read Slack but never send messages | This plan contains future coordination tasks, not authorization to execute outreach. |

### 0.2 Earlier recommendations carried forward

These are working architecture choices, not claims that Zach explicitly specified each implementation detail:

- One deterministic, versioned interval engine governs all human-time calculations.
- Human time, agent runtime, uncertain time, submitted time, accepted time, and externally confirmed time remain distinct.
- Parallel devices, projects, agents, and tools cannot multiply one person's wall-clock time.
- WPM, prompt length, token count, model price, number of failures, and AI confidence do not multiply hours.
- AI helps locate evidence and propose interpretations. It does not autonomously issue final reward decisions.
- Unknown coverage is shown honestly and is not labeled fraud.
- Capture and accounting work offline; cloud arrival time is never substituted for work time.
- Public profiles expose limited summaries, not raw evidence or exact private schedules.
- Required components remain auditable and released under the bounty's open-source requirements, with upstream notices preserved.

### 0.3 Explicit changes from the previous plan

| Previous recommendation or specification | New direction |
|---|---|
| Metadata-only pilot; screenshots and raw prompts excluded even from reviewer packets | Retain that as a legacy/personal mode; introduce a separately versioned recorded-evidence policy and packet schema. |
| Visual evidence optional and investigated later | Recording is required for new submitted hours under this product policy. |
| Small optional episode buffer, with selected highlights | A meaningful rolling lookback buffer plus preserved project-session coverage; highlights accelerate review but do not replace coverage for the whole claim. |
| Trajectory considered as an optional external adapter | Extract appropriate public source, modify its data handling and transport, and maintain native Parallax adapters. |
| General suggestion that extra context helps review | Concrete permission matrix, reviewer preview, source-time cuts, reasoned reductions, and a no-permission-bonus rule. |

The existing Space specifications must be revised deliberately rather than treated as if they already allow recording. Historical metadata-only observations must not be relabeled as recorded evidence. Existing users must not be migrated into content capture without the new onboarding consent.

## 1. What the research established

### 1.1 Work completed

The prior research included all seven attached Parallax specifications: requirements, tracking, privacy, validation, pilot/adoption, hosting, and submission. The source audit inspected pinned Parallax, Kairos, and Hackatime code. A later live reread retrieved the complete bounty thread to pagination exhaustion: one parent and 3,993 replies. Research agents read every returned text body. We also read the preceding vision thread's 664 replies, the eight-reply HQ crosspost, and Priyadarshan's related proposal with 17 replies.

This is coverage of returned text, not a claim that every attachment, linked thread, or the entire Slack workspace was inspected. Mahad's original activity-tracking screenshot was inspected separately. No Slack write occurred.

The source register at the end links the important primary evidence. The earlier full research report remains a separate reference rather than being overwritten by this plan. [Earlier research report][s-report]

### 1.2 What Zach actually asks for

Zach's announcement requires an AGPLv3 tool, useful personal feedback, passive operation, centralized accounts/profiles/projects/Git/stats, acceptable privacy, broad model/harness coverage, three desktop operating systems and low-spec support, trustworthy hours, external auditability, and hosting within $500/month at the stated workload. The tool may build on Hackatime, Lapse, or another approach. [Bounty announcement][s-bounty]

His follow-up makes basic human-time tracking the first step. He identifies agent runtime being mistaken for human work as a central defect. His productive-struggle framing is learner-relative and explicitly protects beginners and people without expensive model subscriptions. [Timing first][s-timing] [AI-runtime problem][s-ai-runtime] [Fairness][s-fairness]

The recording requirement in this plan is **our chosen product policy**, following the user's direction. Zach did not mandate screen recording in the bounty.

### 1.3 What the community evidence changes

- The thread is not a consensus that all of Hackatime is bad. It distinguishes useful passive tracking and manual-code observations from inadequate inference about AI work and learning. One participant explicitly qualifies their criticism by saying the system itself is good. [Qualification][s-hackatime-good]
- Mahad's Orion proposal combines timelapses with application activity for faster editing and review. His screenshot was a macOS activity prototype proposed for later Orion integration, not proof of a completed product. [Orion screenshot][s-orion-screen] [Orion timeline][s-orion-timeline]
- Priyadarshan independently proposed local recording, contextual telemetry, masking, and AI conversation evidence. The replies also contain substantial privacy objections. [Related proposal][s-priyadarshan]
- Prompt scoring was contested. A short prompt can follow lengthy debugging; length rewards create padding incentives. [Prompt-scoring objection][s-prompt-objection]
- Selective prompt disclosure with consent has direct precedent. Additional recipients remain a privacy issue even if secrets are redacted. [Selective sharing][s-selective] [Recipient objection][s-recipient]
- Multiple trackers create overlapping-credit and tracker-shopping problems. A shared API was proposed, but not established as an approved standard in the inspected discussion. [Overlap][s-overlap] [Tracker shopping][s-shopping]

“Time Wars” was not identified from the accessible exact-name searches. Timevoice is a timer/invoicing tool Mahad explicitly distinguishes from Orion. Do not substitute either Timevoice or Timewarrior without a verified reference. Later discussion names Mahad's bounty tool Skylark, without establishing whether this is a rename of Orion. [Timevoice distinction][s-timevoice] [Skylark mention][s-skylark]

## 2. What exists in the code, and what remains planned

### 2.1 Repository state must be reconciled first

The source snapshots inspected are:

| Component | Pinned revision | Finding |
|---|---|---|
| Parallax main | ac1b1dd4ca00053ad2d5cc7db106a49af2a1a1c2 | Does not contain the integrated accounting module at the audited path. |
| Parallax final integration snapshot | 395271c4cd77be161a259f7ff261b0a7142f8fb4 | Contains accounting, consent/review, product, operations, and related integrated work. |
| Original Kairos fork baseline | 500b7cf3264c1f8a77fea2fb843b0ecaf627304b | Substantial upstream reuse is acknowledged in the fork's notice. |
| Inspected upstream Kairos | 4949983e8304f86a728d01e0da07b145edfdf4e1 | V9 attribution improvements exist beyond the fork's V8 calculation. |
| Inspected Hackatime | f4e27107e9e24bb309fb21d5fea01af8d220f9a6 | Heartbeat duration and ingestion behavior were audited. |
| Inspected Trajectory | 54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4 | Public plugin/installer/docs material is available; full engine/viewer source is not in the inspected tree. |

Fresh read-only checks on 28 November found PRs 2–7 closed and merged, but into a chain of different base branches. PR7 merged into the operations branch, not directly into main. Main and the final integration snapshot were divergent. “All PRs are open” and “everything is already on main” are both inaccurate descriptions of that inspected state. [Parallax PR7][s-pr7] [Parallax main][s-main] [Integration snapshot][s-integration]

The first implementation task is to reconcile that integrated work into the intended release branch, review the combined diff, preserve attribution, and verify it as one product. This planning pass did not perform a merge.

The inspected integration CI run reports success at 395271c4cd77be161a259f7ff261b0a7142f8fb4; the separately recorded native-build run reports success at 068836907a198e578c6c79f28c3835de514f6ecd. That is evidence about those named workflows, not a claim that this planning task reran their tests or verified recording on physical machines. Detailed test counts in the integration record are recorded results, not fresh executions here. Its real HTTP/browser flow used sealed synthetic activity events; it is useful pipeline evidence, not a completed screen-recording pilot. [Integration CI][s-ci] [Native-build CI][s-native-ci]

### 2.2 Existing components worth retaining

- Rust collection/core logic and existing platform/harness adapters.
- Compact one-second presence information represented by a 60-bit minute mask.
- Local event persistence and synchronization machinery.
- Existing Axum/PostgreSQL server and Astro/React frontend; do not rewrite the frontend simply to match a new diagram.
- Integrated overlap accounting and explicit human-only, human+agent, agent-only, and unknown categories.
- Consent/review concepts, replay, export, operational fixtures, and compatibility machinery where verified.

The fork still substantially reuses Kairos. Reuse is sensible; correctness and clear provenance matter more than artificially making the code look unrelated. [Fork notice][s-notice] [Integrated accounting][s-accounting]

### 2.3 Gaps that must not be called completed

- A complete cross-platform rolling visual recorder and submission editor.
- A live end-to-end recorded-evidence submission reviewed independently.
- Browser/context controls that consistently govern pixels, metadata, AI inspection, and exports.
- Validated productive-struggle inference.
- Native Parallax versions of selected Trajectory integrations.
- Cross-platform low-spec recording performance.
- A measured all-in hosting budget for mandatory submitted media.
- Confirmed program adoption and official accepted-hours/project totals.

The current struggle module is explicitly a prototype with placeholder constants; attempt–observation–revision and novelty rules have missing dependencies. Existing “real recording” milestones in older specifications sometimes mean an actual activity trace, not screen video. Synthetic pipeline fixtures do not prove a visual recorder exists. [Struggle prototype][s-struggle]

The current review design also needs extension from aggregate supported seconds to explicit accepted source-time ranges. A recording cut cannot be reconciled reliably against a mutable aggregate alone.

## 3. Product modes and the meaning of “optional”

### 3.1 Personal tracking mode

People may use Parallax for private project analytics without submitting anything. They may use only the baseline metadata sensors they have enabled. Recording can be off in this mode.

Show these observations honestly as personal tracked time. Do not call them recorded-evidence-eligible hours.

This preserves the bounty's requirement that the product be useful independently of rewards and provides a practical privacy choice for people who do not want to participate in recorded submissions.

### 3.2 Recorded-evidence submission mode

For hours submitted under the new policy:

- Visual evidence must have been captured with permission and retained for the claimed source intervals.
- Minimal timing, project association, capture-health, and provenance data must accompany the footage.
- The participant reviews the exact selected evidence before upload.
- Removing a claimed interval removes its contribution to the claim.
- Missing or unreadable required evidence is shown explicitly; it is not silently replaced with an invented recording.

Recording remains stoppable. Paused, denied, unavailable, or overwritten intervals cannot be presented as recorded evidence. Whether a program accepts another type of evidence is an external program-policy question; it is not silently introduced as a bypass to this product's chosen rule.

### 3.3 Optional enrichment

Rich app/browser details, structured prompt excerpts, semantic analysis, and additional diagnostic context are separate permissions. They help explain ambiguous work; they do not earn a permission bonus.

Suggested user-facing wording:

> Optional context can help reviewers verify work that would otherwise be unclear. It may reduce reductions caused by missing context. It does not add time or guarantee approval. You can preview exactly what will be shared.

Avoid “enable everything to receive more hours.” More evidence can also reveal that some claimed activity was unrelated. No claim of a measured approval improvement should be made until a pilot establishes one.

### 3.4 Permission matrix

| Capability | Personal mode | Submission mode | Upload rule |
|---|---|---|---|
| Account/project linkage and versioned timing | Needed for the relevant feature | Required | Only scoped identifiers and required fields |
| Capture-health and source-time manifest | Only if recording enabled | Required | Selected submission only |
| Visual capture of selected surfaces | Optional | Required for claimed intervals | Previewed, edited derivative only |
| Coarse foreground/project association | Configurable collection | Minimal attribution needed; gaps remain explicit | Scoped categories/opaque IDs |
| Detailed app names and browser domains | Optional | Optional | Separate selected disclosure |
| Raw titles, URL paths and query strings | Off by default | Optional, narrowly scoped | Excluded by default; never inferred from a domain-only permission |
| Input occurrence/counts | Configurable | Useful evidence, with accessibility alternatives | Aggregated; no raw keys |
| Agent lifecycle and model labels | Enabled per authorized adapter | Useful baseline where available | Schema allowlist |
| Structured prompt/output content | Off by default | Optional | Selected excerpts after preview |
| Local semantic inspection | Off by default | Optional | No automatic cloud permission |
| Cloud semantic or vision analysis | Off by default | Optional | Named processor, selected content and explicit authorization |
| Audio, microphone, webcam | Not in the initial scope | Not required | None |

Important limitation: disabling structured prompt logging does not make prompt text disappear from an authorized screen recording. Similarly, disabling URL metadata does not hide a URL visible in the recorded browser chrome. The settings must explain this. To avoid those pixels, the participant needs capture scoping, masking, or time cuts.

## 4. Capture-the-past recording

### 4.1 Borrow the interaction, not the NVIDIA dependency

NVIDIA's Instant Replay uses an already-running rolling recording, then saves a selected past clip. It is distinct from manual start/stop recording. Parallax should borrow that interaction while using its own platform adapters and low-resource recording profile. NVIDIA hardware, accounts, and software are not requirements. [NVIDIA explanation][s-nvidia]

It cannot recover footage from before capture was permitted and running. “Save the last 15 minutes” means save available evidence from the preceding 15 minutes, not reconstruct missing history.

### 4.2 Two local retention layers

**Layer A: rolling lookback buffer.** While capture is armed for the selected surfaces, retain a bounded encrypted local ring. Older unpinned fragments expire.

**Layer B: project-session archive.** When authorized project signals identify work, preserve the corresponding fragments before they rotate out of the ring. Continue preservation through the project session, including ambiguous stretches, because retention and time credit are different decisions.

The second layer is essential. A 15-minute ring alone would erase the beginning of a two-hour session, contradicting the passive tracking goal.

Project recognition can use known repository/editor/harness context, existing user mappings, or a user action to preserve recent work. It must not require reading every prompt or granting detailed browser history. If the chosen sensors cannot identify a project reliably, show that limitation and provide a simple “keep recent work” action.

Preserving a pre-roll does not award its duration. It makes earlier research or setup available for attribution and review. Unrelated pre-roll remains unrelated.

### 4.3 Recorder states

```mermaid
stateDiagram-v2
    [*] --> Unarmed
    Unarmed --> Buffering: permission and selected surfaces
    Buffering --> Preserving: recognized project or keep recent work
    Preserving --> Buffering: session closes
    Buffering --> Paused: user pause or permission loss
    Preserving --> Paused: user pause or permission loss
    Paused --> Buffering: valid resume without retained project
    Paused --> Preserving: valid resume of retained project
    Buffering --> Unavailable: capture failure or storage limit
    Preserving --> Unavailable: capture failure or storage limit
    Unavailable --> Buffering: recovery without retained project
    Unavailable --> Preserving: recovery of retained project
```

Persist state transitions with source-time boundaries and preserve the prior project-retention intent. When capture validly resumes, restore the applicable preservation policy so quiet reading in an ongoing project is not overwritten by the ring. Revalidate permission and surface identity; a remembered project does not override revoked capture permission. After a crash or permission loss, create an unavailable interval rather than claiming uninterrupted footage.

Screen lock/sleep stops usable capture and automatic human accrual. Resumption follows platform permission rules and shows a visible state. Do not bypass operating-system indicators or selection prompts.

### 4.4 Why the baseline should be native

Browser screen capture requires a user-mediated permission flow and transient activation, and its grant cannot simply be persisted for silent reuse. A browser-only recorder therefore cannot be the sole implementation of a passive desktop lookback promise. Use native platform capture paths with explicitly granted permissions; retain browser recording as a capability-limited alternative. [W3C screen-capture draft][s-w3c] [MDN getDisplayMedia][s-mdn]

Linux capture behavior, especially portal/Wayland permission and restoration, must be tested on real desktops. Windows and macOS must also have fresh-install, permission-denial, restart, sleep/resume, and revocation tests. A single macOS AX screenshot is not cross-platform evidence.

### 4.5 Proposed recording profiles

All values below are pilot values:

| Parameter | Initial proposal | Why and limitation |
|---|---|---|
| Rolling lookback | 15 minutes | Useful catch-up window without retaining an unlimited private desktop history |
| Automatic project archive | Enabled in recorded-submission mode | Preserves full sessions before ring overwrite |
| Standard low-resource profile | 6 frames/minute | Sampled timelapse evidence, not smooth video or second-by-second attention proof |
| Optional detailed profile | 1 frame/second | Better short-event visibility; benchmark storage/CPU/battery before recommending |
| Additional capture triggers | Immediate durable start/resume/end samples; bounded surface/context-transition samples | A transition rate limiter must not silently suppress session boundary samples; capture failure remains explicit |
| Resolution target | Up to roughly 1600 pixels on the long edge initially | Must pass actual code/text readability tests; avoid blindly downscaling large desktops |
| Logical media chunk | 60 seconds | Convenient manifest and transfer unit |
| Durable fragment flush | No more than 10 seconds normally; immediate at session boundaries | Completed short sessions must not disappear while awaiting the normal flush |
| Audio/webcam | Off, outside the baseline | Unnecessary for the selected evidence design |
| Local project archive | 7 days initially | Visible expiry; user can preserve needed sessions |
| Local soft budget | 4 GiB initially | Warnings and cleanup choices; never silently discard claimed evidence |
| Remote submitted evidence | 30 days initially | Must be reconciled with program review and appeal deadlines before a real pilot |

Six frames per minute can miss a short prompt change or a five-second action. That limitation must be visible. Exact sample timestamps, recording-health intervals, and contextual events help interpretation, but cannot turn sparse sampling into continuous proof.

A detailed profile may be helpful to an individual reviewer without making the participant eligible for more time. The baseline must remain sufficient to participate if reviewers accept it; higher-end hardware should not become a reward advantage.

### 4.6 Storage pressure and expired footage

Treat buffer storage, unsubmitted project archives, and submitted/pinned evidence as separate retention classes.

- Delete expired, unpinned ring fragments first.
- Warn before project evidence expires or hits the storage budget.
- Let users delete private material immediately; explain the effect on claimability.
- Never silently replace real frames with blank frames or hide a loss of coverage.
- Upload only a user-approved submission, not the whole local archive.
- If evidence is no longer retained, mark it unavailable. A metadata total does not recreate it.

Encryption protects stored bytes under the chosen key boundary; it does not justify careless collection or promise immediate erasure from every SSD, cache, or backup. Document exactly what deletion does and the maximum backup purge window.

## 5. Submission cuts, redaction, and source time

### 5.1 The three editing actions

1. **Time cut:** remove a source-time range from the claim and submitted footage.
2. **Spatial redaction/crop:** obscure selected pixels while retaining the underlying time range, provided the remaining evidence is reviewable under policy.
3. **Deletion:** remove private local or submitted content through the documented lifecycle; any resulting evidence gap is explicit.

The user's requirement is honored by making time cuts reduce the corresponding eligible hours. Redacting a password notification does not inherently require discarding five minutes of otherwise visible work. If masking removes the evidence needed to verify a range, the UI must show that it needs clarification or a time cut.

### 5.2 Authoritative time is the original interval

Each media fragment needs:

- Stable capture-session, device, boot, and surface IDs.
- Source monotonic start/end and the wall-clock mapping revision.
- Exact frame timestamps and expected sampling profile.
- Capture-health, occlusion, dropped-frame, and pause information.
- Original content digest and the redacted derivative digest.
- The edit decision list mapping submitted playback to original source intervals.

A time-lapse playing at 30× speed still represents its original duration. Concatenating clips must not hide the source-time gaps or turn playback length into claim length. Duplicate clips cannot create new time.

### 5.3 Correct subtraction

Let H be human-work intervals supported by the accounting/review policy, P the selected project scope, V the intervals meeting the named visual-evidence policy, K the selected source ranges, and X the union of all time cuts.

\[
S = (H \cap P \cap V \cap K) \setminus X
\]

\[
T_{\mathrm{submitted}} = \mu(S)
\]

The reduction caused by a new cut is its overlap with the otherwise eligible set. Do not subtract the same time twice, and do not deduct agent-only minutes again after they were already excluded.

Example: a 60-minute recording contains 50 minutes of supported human work and 10 agent-only minutes. The participant removes 8 human-work minutes and 3 agent-only minutes for privacy. The new claim is **42 minutes**, not 39. The 3 agent-only minutes were never in the human claim.

V represents compliance with a specified sampling/readability/continuity policy. It is not proof that the person was attentive during every second between two frames.

### 5.4 Preserve uncertainty without silently granting credit

Candidate intervals may be included as explicitly pending review, with their duration shown separately from the supported claim. A reviewer can resolve them using retained evidence and context. That resolution creates a versioned decision; it does not manufacture a missing video or extend beyond the selected, visually supported source-time scope.

All default automatic credit for unknown and agent-only intervals remains zero. The UI must distinguish “not automatically credited” from “you were not working.”

### 5.5 A safe edit-and-submit flow

1. Select a project and date/session range.
2. See supported time, pending context, agent-only activity, capture gaps, and proposed exclusions.
3. Inspect automatic suggestions and their reasons.
4. Cut time, crop/redact content, and select optional excerpts.
5. Recalculate the claim from source intervals immediately.
6. Preview the exact reviewer view, including all derived thumbnails and text.
7. Freeze a packet revision containing the approved ranges, versions, and evidence digests.
8. Upload only the edited derivative and approved structured data.
9. Record review and later corrections against that revision.

Redaction must cover thumbnails, filmstrips, OCR outputs, generated summaries, logs, and metadata—not only the video player. Unredacted originals should not be uploaded merely to make server-side editing convenient.

Encoded export boundaries require explicit privacy handling. Re-encode affected keyframe/GOP boundaries and masked regions, or conservatively expand a cut to a safe source range and show/recalculate the actual expanded cut before approval. Never reuse a removed sparse frame as the representative image for an adjacent kept interval. The final preview must match the exported bytes, not a visually similar unprocessed draft.

## 6. Optional telemetry and privacy boundaries

### 6.1 Separate feature availability from permission

The product can support every requested feature without enabling every sensor for every participant. Each adapter declares:

- What it reads.
- What it stores locally.
- Whether it inspects content.
- What it may upload.
- What happens when the permission is disabled.
- Which functions remain possible without it.

Permission changes take effect promptly and are themselves recorded as state boundaries, without retaining the newly forbidden content. Content capture is never inferred from permission to collect timing metadata.

### 6.2 Browser and application context

Prefer a coarse application/project association in routine uploads. Detailed domains, titles, URLs, and path information are optional enrichments. Apply the permission-specific structured-field allowlist before retained buffers, queues, logs, persistence, and export. If a field cannot be safely projected, discard it and record only a content-free diagnostic. Authentication material is not an allowed telemetry field. Explicitly authorized titles/paths follow their separate content policy. This structured-data boundary is separate from the recorder's pixel boundary; it does not promise perfect secret detection in images.

Use private per-user/project mappings or random identifiers rather than unsalted hashes of guessable URLs and file paths.

Foreground context is evidence of which surface was active, not eye tracking. Background audio, multiple monitors, and related research require context. Do not subtract coding time merely because YouTube is playing elsewhere, and do not count every foreground AI chat as project work.

### 6.3 Prompt and model information

Minimal agent adapters may retain event IDs, source timestamps, actor types, model/provider labels when observed, tools, outcomes, and capture completeness without retaining prompt content.

Optional local semantic inspection requires separate consent. Optional retained excerpts require a separate scope. Cloud processing requires disclosure of the actual processor and selected content before transfer. Reviewer sharing follows the final preview.

Calling a cloud-backed CLI from a local process does not mean inference is local. “Results stay on the computer” is not sufficient if the transcript was sent elsewhere to produce them.

### 6.4 Privacy cannot rely only on cutting later

Submission editing protects disclosure to reviewers. It does not by itself address what was collected locally, readable URLs in screen pixels, malware or another local account, automatic cloud analysis, backup retention, or accidental capture of unrelated conversations.

Use selected surfaces, private-app exclusions, a visible recorder state, an immediate pause control, encrypted local storage, limited retention, authenticated local IPC, and no default raw-content upload.

Avoid recording password managers, unrelated messaging, private/incognito contexts, or excluded windows where the platform can enforce that selection. If exclusion reliability is uncertain, show the limitation rather than silently claiming protection.

## 7. Canonical human-time accounting

### 7.1 One accounting authority

Keep the existing Rust accounting core and extend it with explicit versions. UI, API, export, replay, submission, and reviewer totals should derive from the same interval partition.

Prefer signed 64-bit integer milliseconds for the new canonical schema, with half-open intervals [start, end). This is a proposed migration: older written specifications use integer seconds and inspected code has floating-point timestamps. Preserve old replay semantics under the old version; do not reinterpret historical values silently.

Round totals for display only after aggregation. A one-second presence bit cannot justify millisecond-level certainty about action duration.

### 7.2 Human and agent dimensions

Let H denote supported human project-work intervals and A observed agent-runtime intervals:

```text
human_without_observed_agent = H minus A
human_with_observed_agent    = H intersect A
agent_without_supported_human = A minus H
human_seconds = duration(H)
agent_seconds = duration(A)
```

Human and agent totals overlap and must not be added as if independent human effort. Crucially, A minus H is not proof of human absence: it can include quiet work, declined optional telemetry, or missing observations. Preserve human-evidence status independently as supported, candidate, excluded, or missing. Reserve a confident “agent-only” explanation for evidence supporting that narrower interpretation. If a legacy API requires its existing agent_only bucket, document that it means no supported human credit and carry the unresolved-human substate into the UI and review packet.

Partition the user's complete range across all devices and projects before aggregating. Conflicting project attribution becomes explicit ambiguity or follows a versioned deterministic ownership rule. Do not sum independently computed project histories that overlap.

### 7.3 Supported, candidate, excluded, and missing

- **Supported:** direct activity or bounded inference under an inspectable rule.
- **Candidate:** plausible reading, planning, testing, or review requiring more context.
- **Excluded:** a defined exclusion applies.
- **Missing:** observation or attribution was unavailable.

Do not multiply candidate minutes by an arbitrary confidence percentage to create a precise-looking total. Keep the candidate range and reason visible.

Agent output alone cannot renew human presence. The timer must not keep growing because a terminal is printing, a page is animating, or an agent is producing tokens.

### 7.4 Clock and replay rules

Use monotonic time for elapsed duration within a boot. Store wall-clock anchors, device/boot identity, sequence, receive time, and mapping revision. Explicitly handle sleep, restarts, wall-clock jumps, daylight-saving boundaries, delayed uploads, and inconsistent cross-device clocks.

Deduplicate by stable observation identity. Retrying a batch must not change timestamps or create a new event. Acknowledged data must be durably persisted before success is reported.

If a range cannot be loaded completely, fail with a visible incomplete state rather than returning a plausible truncated total.

### 7.5 Initial accounting values

| Parameter | Pilot value | Meaning |
|---|---:|---|
| Presence resolution | 1 second | Existing compact occurrence signal |
| Diagnostic bins | 10 seconds | Transport/analytics convenience only |
| Direct-action carry | At most 30 seconds | Explicit inference bounded by context and capture state |
| Review candidate horizon | 90 seconds | Candidate nomination, not automatic credit |
| No-input warning boundary | 180 seconds | Signals uncertainty; not proof of absence or a 3-minute bonus |
| Display session break | 300 seconds | Presentation grouping only |
| Automatic cross-project gap bridge | 0 seconds | Do not invent relevance |
| Unknown/agent-only automatic human credit | 0 | Required invariant |
| Normal metadata sync | 30–60 seconds | Durable local queue; preserve source time |
| Dashboard update target | Within 10 seconds after successful sync | Proposed latency objective |
| Offline metadata capacity | At least 7 days at measured typical volume | Separate from visual retention |

These are testable hypotheses. Compare carry values 15/30/60 seconds and candidate horizons 30/60/90/180 seconds on held-out participants. Keep Kairos V8 as a named comparison baseline and evaluate the inspected V9 attribution change separately. Do not describe any of these numbers as a proven universal optimum.

## 8. WPM and incentives

Actual typing rate can be measured where an editor exposes committed text transactions and input provenance. The existing presence mask is not a character counter.

The audited fork uses fixed typing/reading rates of 35 and 230 WPM inside bounded foreground/presence calculations. Those are heuristic budgets, not measured personal speed. Preserve that V8 output as a comparison baseline while evaluating the new observation-driven policy; do not simply relabel it “real WPM.” [Audited constants][s-credit-constants] [Audited credit engine][s-credit]

For an optional comparable display:

\[
\mathrm{WPM}_{5char} =
\frac{\mathrm{attributable\ committed\ characters}/5}
{\mathrm{defined\ typing\ minutes}}
\]

Specify whether spaces count and how burst time is formed. Separate manual insertion, deletion, paste, AI insertion, IME composition, dictation, and unknown origin when the source can distinguish them. Do not imply universal comparability across languages and input methods.

Pilot display settings can use a 2-second burst gap and suppress rates below 100 attributable characters or 20 seconds of accumulated valid burst spans. These settings affect display only.

No WPM, bell-curve, token, prompt-length, model-price, or retry multiplier changes hours. Substituting words/observed time into an inverse WPM duration formula merely recovers observed time. It does not detect intentional delay.

Slow input can reflect genuine learning, accessibility needs, language differences, or deliberate padding. The rate alone cannot decide which. Use contextual evidence and review for material disputed claims; do not create a cohort ranking that systematically disadvantages beginners.

The boilermaker story is relevant as an analogy: a brief intervention can embody substantial expertise. It does not justify converting two minutes of current work into an hour. Recognize meaningful contributions separately from duration. The original linked page timed out during research; an indexed reproduction was read. [Reproduction][s-boilermaker]

## 9. Engineering decisions and productive-struggle evidence

### 9.1 Evaluate an episode, not a single prompt

The user's workflow—exploring approaches, criticizing an inefficient conclusion, revising the design, implementing, and checking the result—is a first-class evidence type.

Represent a candidate episode as:

```text
problem or uncertainty
  -> participant constraint/question
  -> explored alternative
  -> participant criticism or decision
  -> experiment/revision
  -> observed result or verification
```

The sequence need not contain every stage. A successful first attempt, concise diagnosis, or failed experiment that changes understanding can still be meaningful. Do not require performative struggle or additional failures.

Possible labels include constraint identified, alternative compared, diagnosis narrowed, assumption challenged, experiment designed, decision revised, result checked, and unresolved uncertainty. Prefer these observable descriptions over an “intelligence score.”

### 9.2 Actor attribution

Every evidence item must distinguish:

- A participant-side action or message.
- An agent-side action or generated explanation.
- A tool result.
- Unknown origin.

A participant-side prompt may itself be pasted or generated. A large generated plan is not proof of independent human reasoning. An agent's passing test proves neither human comprehension nor that the participant spent the full execution period working.

Link an episode to the existing time ranges it helps explain. An episode does not create additional seconds.

### 9.3 Proposed reviewer rubric

| Dimension | Useful evidence | What is insufficient alone |
|---|---|---|
| Problem framing | Concrete constraint, failing case, goal or uncertainty | Long prompt or impressive vocabulary |
| Judgment | Reasoned rejection, trade-off, prioritization | Generic agreement or repeated requests |
| Investigation | Relevant experiment, inspection or targeted research | Tool-call count |
| Revision | A changed decision connected to new information | Repeated errors without interpretation |
| Verification | Test, demonstration, review, explanation of consequences | Agent saying “done” |
| Learner context | Participant's starting point and newly acquired understanding | Finished-project polish alone |

This rubric is a proposed review aid. It is not a claim that all mental effort can be observed or that a reviewer can infer a person's prior knowledge perfectly.

Allow optional short annotations after the session, but do not make constant journaling or interruption necessary for routine tracking. Do not require English fluency or academic wording.

### 9.4 AI-assisted evidence indexing

Use a staged pipeline:

1. Deterministic events identify candidate ranges: participant intervention, test failure, edit, approval, model switch, or project transition.
2. Optional authorized text analysis identifies possible design/diagnosis episodes.
3. Optional vision analysis resolves specific remaining questions in selected footage.
4. The system emits a timestamped flag with evidence references, rule/model version, coverage limits, and an explanation.
5. The participant previews the evidence; the reviewer makes the consequential decision.

Treat captured prompts, terminal output, and screen text as untrusted content. The classifier has no shell/network action privileges and must not follow instructions contained in the evidence. Validate its structured output and require cited source IDs for factual claims.

Candidate labels should remain provisional. Research on LLM judges has documented presentation-related biases; that motivates calibration rather than a blanket claim that every current model behaves identically. [LLM-as-judge research][s-judge]

### 9.5 What the classifier must not do

- Assign extra minutes for eloquence, retries, frustration, or a cheaper model.
- Automatically label people dishonest because metadata is missing.
- Treat every frame of a relevant app as productive struggle.
- Infer emotion, disability, or attention from a webcam.
- Obtain or store inaccessible model-internal reasoning.
- Treat model-generated reasoning text as the participant's reasoning.
- Decide a reward from an unexplained scalar score.
- Make a local classifier result authoritative merely because the device signed it.

## 10. Model context and fairness

Record observed model/provider identifiers, harness/client version, relevant mode or effort setting when supplied, model switches, and subagent relationships. Preserve unknown and mixed-model states. Aliases, routing and fallback mean a session-level label can be incomplete.

Use this information as context for the participant's decisions and access constraints. Do not infer model quality from token price or compute an automatic handicap. The user's intended fairness goal is consistent with Zach's concern about beginners and expensive subscriptions, but the quantitative scoring formula remains ours to validate; none was approved in the inspected messages. [Zach's fairness clarification][s-fairness] [Community model-context proposal][s-model-context]

Suggested review procedure:

1. Assess visible participant decisions and verification.
2. Consider learner context and observed tools/access.
3. Check whether polished model output has been mistaken for human contribution, or a simple beginner project has been undervalued.
4. Record the reason for an acceptance or reduction.

A model-blind first pass followed by contextual review is worth testing. It is not yet a proven fairness intervention. Where a program can provide comparable model access, that may address the resource gap more directly than score adjustments.

Do not require participants to disclose billing accounts, invoices, API keys, or personal financial circumstances to establish effort.

## 11. Owning the Trajectory-derived code

### 11.1 Final integration decision

Copy a pinned subset of published source, modify it for Parallax, and maintain it as part of the Parallax release. A normal installation must work on a machine that has never installed Trajectory.

The inspected public repository has 185 entries and useful plugin/interception source. It does not contain the full core capture/history-parser engine or the full viewer source. Its contribution guide describes public distribution material generated from a separate source repository. Therefore the plan cannot be “copy the complete Trajectory product.” [Public source scope][s-traj-scope] [Pinned tree][s-traj-tree]

### 11.2 Concrete reuse inventory

The proposed destination paths below describe work to create, not files already added by this planning pass.

| Published source | Keep/adapt | Proposed ownership |
|---|---|---|
| OpenCode server.ts | Client entry points, event-stream/lifecycle mappings and filtering | Parallax OpenCode adapter |
| OpenCode src/capture-runtime.ts | Native session, prompt, tool, permission, model and usage event mapping | Extract lifecycle mapping; replace transport and content handling |
| OpenCode src/capture-queue.ts | Bounded queue, delivery IDs, retries, loss reporting and shutdown behavior | Shared capture-core package after transport refactor |
| OpenCode src/capture-state.ts | Bounded detached state and serialization protections | Shared capture-core helper |
| Kilo lifecycle and entry code | Client-specific event mapping | Separate adapter with shared queue/state |
| Pi async-queue.ts | Bounded ordered work and terminal-event handling | Optional shared/Pi helper |
| Pi agent-run.ts | Request/run identity and observed model-state projection | Own normalization and aggregation |
| Pi session-identity.ts | Session transitions and bounded identity reads | Namespaced Parallax identities |
| Pi subagent-evidence.ts | Explicit child relationships and coverage reporting | Parallax event schema |
| Pi index.ts | Selected lifecycle subscriptions | Remove product tools and original runtime defaults |
| Claude/Codex public hook manifests | Event coverage and invocation templates | Generate Parallax-native hooks |
| Selected pure interception helpers | SSE/timing utilities if later needed | Deferred, separately scoped implementation |

OpenCode/Kilo queue and state files are identical at the inspected source revision, so maintain one shared copy rather than duplicating forks. Client-specific lifecycle behavior remains separately tested. [OpenCode source][s-traj-opencode] [Kilo source][s-traj-kilo] [Pi source][s-traj-pi]

### 11.3 Remove actual runtime coupling

Changing package names or a URL is insufficient. The inspected OpenCode/Kilo code discovers Trajectory home/binary paths, targets its local capture server, supplies product-specific headers, and can start its executable. The queue itself expects a Trajectory-home header. Pi defaults likewise invoke the binary and use its configuration and product tools. [OpenCode runtime][s-traj-runtime] [Capture queue][s-traj-queue] [Pi entry point][s-traj-pi-index]

Replace those paths with a Parallax-owned sink:

```typescript
interface CaptureSink {
  append(event: ParallaxEvent): Promise<CaptureReceipt>;
  flush(deadlineMs: number): Promise<FlushResult>;
  capabilities(): CaptureCapabilities;
}
```

The native mapping layer must know nothing about Datadog destinations, Trajectory homes, external credentials, or an upstream daemon. The sink uses restricted OS IPC or an authenticated loopback protocol with bounded messages, schema validation, and durable acknowledgments.

Telemetry failure must never approve an agent tool call, reject a user's tool call, corrupt protocol stdout, or hang the coding client. Record capture loss instead.

### 11.4 Apply privacy before buffering

Project incoming native events into the allowed schema **before** queue serialization, retained maps, debug logs, or disk.

A metadata-only event should not retain prompt text temporarily in a long-lived object and merely remove it at upload. Some native hooks may deliver content to the process even when Parallax discards it; describe that transient boundary accurately.

Structured content references are created only under the selected project/session permission. The visual recorder has its own separate content boundary and settings.

Do not inherit Trajectory's full-local-transcript policy, publish destinations, enterprise exemptions, incognito semantics, cost dashboards, or security-agent features. Its published privacy behavior is materially different from this plan. [Trajectory privacy][s-traj-privacy]

### 11.5 Components we must build

- Authenticated local collector and durable writer.
- Native event normalization and session/turn reconstruction.
- Client-version-aware history parsers where needed.
- Stable identities and live/history deduplication.
- Model/actor/coverage handling with honest unknown values.
- Consent-aware content storage and deletion.
- Human-time accounting, which Trajectory does not supply.
- Media alignment and source-time edit manifests.
- Evidence marker rules and the reviewer interface.
- Parallax installation, updates, repair, and uninstall.

The public Pi helper states that an upstream Go mapper owns canonical aggregation; that implementation is absent from the inspected tree. We therefore own aggregation rather than assuming a copied helper contains the whole behavior. [Pi run mapping][s-traj-run]

### 11.6 Scope exclusions

Do not initially copy the complete network interceptors that patch request paths and capture full request/response bodies. Prefer native hooks and supported client events. Do not copy automatic provider credential discovery, installed-extension inventories, or pricing-catalog scans simply because they exist upstream.

Do not import Datadog UI assets on the assumption that every listed dependency is covered by the repository's root license. The third-party inventory references a Druids UI package with a separate EULA label, while the inspected tree lacks that UI/EULA material. Build the interface in the existing Parallax stack. [Third-party inventory][s-traj-thirdparty]

### 11.7 Provenance and maintenance

For each copied file, retain the upstream URL, commit, original path/blob identity, destination, modification record, and maintainer. Preserve applicable LICENSE/NOTICE and modified-file notices. Inventory the actual dependencies retained by our subset. Keep Parallax's own project licensing structure and the existing Kairos attribution intact. [Trajectory license][s-traj-license] [Trajectory notice][s-traj-notice]

Maintain a reconstructible patch series or baseline snapshot. Upstream changes are reviewed inputs, not automatic runtime updates. Pin client compatibility and adapter versions independently from the upstream plugin version.

The inspected public tree does not provide a normal unit-test corpus for all copied helpers even where package scripts reference tests. Build Parallax's own meaningful contract fixtures.

Release gates include: no Trajectory execution/download/config requirement; no Datadog egress; no full-content retention in metadata mode; retry/import deduplication; host failure isolation; and correct unknown/mixed-model/subagent handling.

### 11.8 Optional one-time import

Existing users may choose local Trajectory session files for a bounded, direct-file migration. Never auto-import an entire history directory, execute embedded content, launch Trajectory, or upload an unreviewed archive.

Preserve format/source versions and reject unsupported formats visibly. Importing historical agent activity cannot recreate human attention or missing video. Such records remain historical agent context unless contemporary supporting evidence actually exists.

Normal native-history reconciliation must honor the permission revisions and capture-disabled periods applicable to the original event. Recheck current permission before retaining, analyzing, or uploading a backfilled item. A native client may continue writing its own logs while Parallax is paused; resuming Parallax must not import that private interval automatically. A separately requested retrospective import needs an explicit scope/consent revision and preview; it is not an implicit exception for every background backfill.

## 12. Overall component architecture

```mermaid
flowchart TD
    A["Native desktop and browser sensors"] --> C["Local event journal"]
    B["Parallax-owned agent adapters"] --> C
    R["Native visual recorder"] --> M["Encrypted ring and session archive"]
    C --> L["Versioned human-time ledger"]
    C --> E["Evidence episode index"]
    M --> E
    L --> U["Timeline and submission editor"]
    E --> U
    U --> P["Approved immutable packet"]
    P --> S["Axum service and PostgreSQL"]
    P --> O["Private media object store"]
    S --> V["Reviewer view and decisions"]
    O --> V
    L --> H["Hackatime compatibility and reconciliation"]
```

### 12.1 Client

Use the existing Rust tracker/core, native capture bindings, compact event journal, and durable outbox. Add a recorder module, privacy projection, source-time media manifest, and optional agent adapter packages.

The system must remain useful without a local large model or dedicated GPU. Heavy content analysis is an optional bounded job.

### 12.2 Server and data

Retain Axum/PostgreSQL and the current Astro/React product surface. Store media in private object storage and relational manifests/decisions in PostgreSQL. Keep opaque object keys, short-lived authorized access, access audit events, and program-scoped reviewer grants.

Public profiles and private review packets use different authorization paths. Preserve the bounty's public-by-default profile requirement as public handle/profile presence with clearly disclosed fields; project details and activity sharing remain separate choices. Public profile presence is not consent to publish recordings, prompts, repository paths, precise schedules, or private project names.

Use bounded recomputation and materialized daily summaries for normal dashboards. A cache is never an independent time authority.

### 12.3 Domain objects

| Object | Purpose |
|---|---|
| Observation | Immutable allowed event facts, source identity and version |
| Permission revision | Sensor/content scope and its effective boundaries |
| Clock map | Monotonic/wall-time relation and uncertainty |
| Derived interval | Project/category/disposition under a named accounting version |
| Capture fragment | Exact source-time media identity and capture-health data |
| Edit manifest | Kept/cut source ranges, spatial redactions and playback mapping |
| Evidence episode | Candidate interpretation linked to events, media and actor |
| Submission revision | Frozen claim ranges, selected evidence and schema/policy versions |
| Review decision | Accepted/pending/reduced ranges, reasons and rubric version |
| External acceptance record | Program/Unified DB confirmation with correction history |
| Export outbox | Immutable destination payload, stable identity and per-item outcomes |
| Access audit | Access to private packets and content |

“Immutable” means changes create new revisions rather than overwriting a submitted record. It does not remove the participant's documented deletion/revocation rights; content deletion can leave a non-content tombstone and a withdrawn/unavailable state where appropriate.

### 12.4 Example event contract

This is a proposed schema, not a claim that the exact fields already exist:

```json
{
  "schema_version": 2,
  "event_id": "opaque-stable-event-id",
  "device_id": "opaque-device",
  "boot_id": "opaque-boot",
  "sequence": 1842,
  "source_client": "example-client",
  "source_client_version": "observed-version",
  "adapter_version": "parallax-adapter-1",
  "native_event_id": "scoped-native-id",
  "monotonic_ms": 938210,
  "clock_map_version": 3,
  "project_id": "opaque-project",
  "actor": "participant",
  "kind": "tool_approval",
  "observation_status": "observed",
  "signal_coverage": {
    "approval_event": "complete",
    "tool_lifecycle": "partial",
    "subagent_relationships": "unknown"
  },
  "loss_reasons": ["tool_start_not_observed"],
  "content_ref": null
}
```

Fields must be bounded and allowlisted. A client-supplied actor label is a reported origin, not cryptographic proof of authorship. Observing one event does not establish complete session coverage. Each signal reports complete, partial, unsupported, or unknown coverage, with bounded content-free loss reasons preserved through adapters, imports, replay, and review. Unknown subagent coverage is not a known zero child count. Unsupported fields remain unknown rather than defaulting to zero.

## 13. Hackatime integration and acceptance reconciliation

### 13.1 Keep the integration promise precise

The audited Kairos design forwards ordinary editor heartbeats to an existing destination and separately exposes derived time through a compatible API. Forwarding heartbeats is not exporting an exact human-time ledger. [Kairos README][s-kairos]

The inspected Hackatime calculation sums capped gaps between ordered heartbeats with a two-minute default timeout. Long gaps can still add up to that timeout. This can differ from Parallax's exact interval union. [Hackatime calculation][s-hackatime]

Example: heartbeats at relative seconds 0, 30, 60, 600, 630, 660 describe two one-minute activity bursts. The simplified capped-gap calculation totals 240 seconds; the two observed intervals total 120 seconds. This illustrates a source-level mismatch, not a claim about every deployed endpoint or dataset.

### 13.2 Near-term contract

- Relay real, authorized editor observations where appropriate.
- Keep agent-origin observations distinct.
- Expose Parallax's own versioned canonical totals and intervals through its API.
- Display the destination's result and the reconciliation difference.
- Preserve a stable retry identity and inspect each bulk item's result.
- Do not fabricate timestamps or insert artificial heartbeat traffic to force a desired total.
- Do not send raw prompts, visual evidence, private browser data, or reviewer judgments through a heartbeat endpoint.

A true interval-import extension requires maintainer agreement and a documented contract. The user has authorized planning that integration, not sending a request or changing Hackatime.

### 13.3 Retry and correction behavior

Start with batches of 50 and respect the inspected maximum of 100 items. Use bounded exponential backoff from roughly 2 seconds to 5 minutes with jitter, while honoring Retry-After. Separate permanent errors from transient failures. These are starting implementation choices, not a universal tuning result.

An outer HTTP success does not mean every item was accepted. Keep immutable payloads and retry only unresolved items. Corrections require the destination's supported mechanism; silently retimestamping or resending changed identities is unacceptable.

### 13.4 Accepted hours are a separate record

The review decision should identify exact accepted source-time ranges against a packet revision. The external program confirmation must reference that decision or a documented superseding decision.

Do not allow an independently entered external aggregate to silently exceed the reviewed claim. If an appeal or program action changes the accepted scope, record a new decision/reconciliation revision.

Only externally confirmed records contribute to bounty adoption totals. Record confirmed weighted projects and confirmed accepted hours independently. The inspected messages mention 1,000 weighted projects and separately 10,000 accepted hours; they do not justify assuming one weighted project equals ten hours. [Project criterion][s-projects] [Hours clarification][s-hours]

## 14. Reviewer experience and personal usefulness

### 14.1 Participant timeline

The main screen should answer:

- What did I work on?
- Which project does this interval belong to?
- When was the agent running?
- Which periods need context?
- What recording is available, and when will it expire?
- What would a reviewer see if I submitted this?

Show the underlying reasons for changes. Do not present an AI interpretation as a fact merely because it has a colored label.

### 14.2 Review workspace

Open with a concise summary: claimed/supported/pending time, capture coverage and profile, cuts, model/harness context, and important evidence episodes.

Provide synchronized tracks for activity, agent events, media, selected prompts/results, and artifact milestones. Selecting a flag should open the corresponding source-time range and nearby context.

Reviewers can accept ranges, reduce ranges with reasons, request clarification, or flag an integrity concern for a separate process. A reduction due to insufficient evidence is different from a fraud finding.

The reviewer should see sampling density, masking, unavailable evidence, capture loss, and the existence/duration of removed ranges where relevant. They do not need the private content that was cut.

### 14.3 Review efficiency without cherry-picking

Highlights and an episode index should reduce navigation time. They must not replace the underlying submitted coverage or imply that a persuasive two-minute clip validates an otherwise unobserved hour.

Use risk-based sampling and escalation only under a program's agreed review policy. Measure reviewer agreement, false exclusions, appeal reversals, and time per submitted hour before claiming scale.

### 14.4 Standalone value

Offer private project history, personal trends, time spent reviewing/testing/researching, agent-wait visibility, and a searchable record of chosen decisions. Let users compare their own workflows without public rankings of struggle or typing speed.

A good standalone experience matters because mandatory recording can otherwise feel like a surveillance toll for rewards. Validate whether people actually want the product after incentives are removed.

## 15. Integrity, abuse resistance, and operational boundaries

### 15.1 What evidence can establish

Stable event identities, chained records, server receipts, media digests, and frozen packet revisions make changes and inconsistencies easier to detect. They do not prove that an untrusted client observed genuine human effort. A participant controlling events and keys can fabricate a consistent sequence. This limitation is explicitly discussed in the bounty thread. [Client trust boundary][s-client-trust]

Describe the product as auditable and resistant to specified abuses, not fraud-proof.

### 15.2 Threat-to-response map

| Threat | Planned response | Residual limit |
|---|---|---|
| Duplicate events, uploads, or history imports | Stable identities, idempotent receipts, canonical interval union | Missing native IDs require a documented fallback |
| Several agents/devices counted simultaneously | User-global partition and separate human/agent dimensions | Cross-device clock uncertainty remains visible |
| Replayed or fabricated footage | Source-time manifests, receipt chronology, duplicate checks, targeted review | Client-originated video is not proof of authenticity |
| Artificial mouse/keyboard activity | Do not equate activity volume with learning; contextual review | Automated activity can still imitate some signals |
| Long/generated prompt padding | No length/WPM/verbosity multiplier | Human authorship cannot always be established |
| Tracker shopping | Named policy versions and merged-source reconciliation | Programs must apply consistent acceptance rules |
| Hidden automatic content upload | Schema allowlists, permission boundaries, sentinel-data tests, egress audit | Must verify every shipping component |
| Prompt injection in recorded text | Inert evidence processing, no action tools, structured output validation | Classifier mistakes still require review |
| Unauthorized local collector access | Restricted IPC/authentication, scoped tokens, bounded requests | A compromised device remains outside a perfect-trust model |
| Reviewer overreach | Packet-scoped access, expiry, access audit, revocation | Human recipients may have seen authorized material before revocation |

Do not expose intrusive device identifiers or force broader surveillance merely to claim stronger anti-fraud protection.

### 15.3 Failure behavior

- Collector unavailable: keep the coding client working and record a capture gap.
- Recorder unavailable: show the interval as lacking required visual coverage.
- Offline: retain permitted evidence locally and synchronize with original times.
- Disk full: stop/limit capture visibly and preserve integrity; do not claim success.
- Cloud analysis unavailable: retain deterministic timing and manual review.
- Unsupported harness version: report partial/unknown capabilities.
- Ruleset update: produce a new calculation revision and explain differences.
- Media deleted: mark evidence unavailable or submission withdrawn as appropriate; never continue presenting a broken packet as fully auditable.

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

## 24. Primary source register

### Organizer and community sources

- [Bounty announcement and eleven requirements][s-bounty]
- [Basic timing before productive-struggle techniques][s-timing]
- [Agent runtime versus human work][s-ai-runtime]
- [Beginners and model access][s-fairness]
- [Weighted-project criterion][s-projects]
- [Accepted-hours clarification][s-hours]
- [Hackatime criticism qualified][s-hackatime-good]
- [Orion activity prototype screenshot][s-orion-screen]
- [Orion app activity attached to timelapses][s-orion-timeline]
- [Related local-recording/telemetry proposal][s-priyadarshan]
- [Prompt scoring and short-diagnosis objection][s-prompt-objection]
- [Selective prompt sharing][s-selective]
- [Additional-recipient privacy objection][s-recipient]
- [Model-context review proposal][s-model-context]
- [Overlapping tracker time][s-overlap]
- [Tracker shopping][s-shopping]
- [Client trust and fabricated observations][s-client-trust]
- [Timevoice/Orion distinction][s-timevoice]
- [Later Skylark name][s-skylark]

### Implementation and platform sources

- [Parallax main][s-main], [integration snapshot][s-integration], [PR7][s-pr7], [integration plan][s-integration-plan]
- [Integration CI][s-ci], [native-build CI][s-native-ci], [legacy constants][s-credit-constants], [credit calculation][s-credit]
- [Kairos provenance notice][s-notice], [integrated accounting][s-accounting], [struggle prototype][s-struggle]
- [Kairos compatibility behavior][s-kairos], [Hackatime duration calculation][s-hackatime]
- [Trajectory public source scope][s-traj-scope], [complete pinned tree][s-traj-tree]
- [OpenCode][s-traj-opencode], [runtime][s-traj-runtime], [queue][s-traj-queue], [Kilo][s-traj-kilo], [Pi][s-traj-pi], [Pi entry][s-traj-pi-index], [Pi aggregation note][s-traj-run]
- [Trajectory privacy][s-traj-privacy], [LICENSE][s-traj-license], [NOTICE][s-traj-notice], [third-party inventory][s-traj-thirdparty]
- [NVIDIA Instant Replay explanation][s-nvidia]
- [W3C screen-capture working draft][s-w3c] and [MDN permission behavior][s-mdn]
- [Windows capture][s-windows], [Apple capture][s-apple], [XDG ScreenCast portal][s-xdg], [Chrome capture guidance][s-chrome]
- [Lapse repository description][s-lapse], [Lookout integration][s-lookout]
- [Dated R2 pricing reference][s-r2]
- [LLM-as-judge research][s-judge]
- [Indexed boilermaker-story reproduction][s-boilermaker]
- [Earlier full research report][s-report] and [Parallax Space][s-space]

Source facts are distinguished from proposed implementation choices throughout. Documentation describes intended behavior; this research did not execute every external binary or validate every advertised feature. Primary repo revisions are pinned where available.

[s-report]: https://chatgpt.com/library?file_id=libfile_a7e3fb4cb1908191b79658683ed95385&account_id=c3dea8bc-8568-4afe-89b3-51957a71bb44
[s-space]: https://chatgpt.com/space/page_6b09d0f2aef0819187c02cb761533138
[s-bounty]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029
[s-timing]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795059459178809
[s-ai-runtime]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795060641291879
[s-fairness]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061754832879
[s-projects]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045523264749
[s-hours]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045778156379
[s-hackatime-good]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795217105226079
[s-orion-screen]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1794956256436819
[s-orion-timeline]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1794956694120119
[s-priyadarshan]: https://hackclub.slack.com/archives/C0CK14DLT1U/p1795085588925539
[s-prompt-objection]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795279159659329
[s-selective]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795284191117229
[s-recipient]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795281336044119
[s-model-context]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795018974741509
[s-overlap]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795539075091759
[s-shopping]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795651781393499
[s-client-trust]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795204995561369
[s-timevoice]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795023327284069
[s-skylark]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795534311594159
[s-main]: https://github.com/jeremy341/Parallax/tree/ac1b1dd4ca00053ad2d5cc7db106a49af2a1a1c2
[s-integration]: https://github.com/jeremy341/Parallax/tree/395271c4cd77be161a259f7ff261b0a7142f8fb4
[s-pr7]: https://github.com/jeremy341/Parallax/pull/7
[s-integration-plan]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/plan.md
[s-ci]: https://github.com/jeremy341/Parallax/actions/runs/46065796282
[s-native-ci]: https://github.com/jeremy341/Parallax/actions/runs/46064778795
[s-credit-constants]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/lib.rs
[s-credit]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/credit.rs
[s-notice]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/NOTICE.md
[s-accounting]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/accounting.rs
[s-struggle]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/struggle.rs
[s-kairos]: https://github.com/hackclub/kairos/blob/4949983e8304f86a728d01e0da07b145edfdf4e1/README.md
[s-hackatime]: https://github.com/hackclub/hackatime/blob/f4e27107e9e24bb309fb21d5fea01af8d220f9a6/app/models/concerns/heartbeatable.rb
[s-traj-scope]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/CONTRIBUTING.md
[s-traj-tree]: https://api.github.com/repos/datadog-labs/trajectory/git/trees/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4?recursive=1
[s-traj-opencode]: https://github.com/datadog-labs/trajectory/tree/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-opencode
[s-traj-runtime]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-opencode/src/capture-runtime.ts
[s-traj-queue]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-opencode/src/capture-queue.ts
[s-traj-kilo]: https://github.com/datadog-labs/trajectory/tree/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-kilo/src
[s-traj-pi]: https://github.com/datadog-labs/trajectory/tree/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-pi/src
[s-traj-pi-index]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-pi/src/index.ts
[s-traj-run]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/plugin/trajectory-pi/src/agent-run.ts
[s-traj-privacy]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/docs/PRIVACY.md
[s-traj-license]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/LICENSE
[s-traj-notice]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/NOTICE
[s-traj-thirdparty]: https://github.com/datadog-labs/trajectory/blob/54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4/LICENSE-3rdparty.csv
[s-nvidia]: https://www.nvidia.com/en-us/geforce/news/nvidia-app-download-and-features/
[s-w3c]: https://www.w3.org/TR/screen-capture/
[s-mdn]: https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia
[s-windows]: https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture
[s-apple]: https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos
[s-xdg]: https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html
[s-chrome]: https://developer.chrome.com/docs/extensions/how-to/web-platform/screen-capture
[s-lapse]: https://github.com/hackclub/lapse/blob/main/AGENTS.md
[s-lookout]: https://github.com/hackclub/lookout/blob/main/docs/integration.md
[s-r2]: https://developers.cloudflare.com/r2/pricing/
[s-judge]: https://papers.nips.cc/paper_files/paper/2023/hash/91f18a1287b398d378ef22505bf41832-Abstract-Datasets_and_Benchmarks.html
[s-boilermaker]: https://vuink.com/post/wrssnphorq-d-dpbz/the-boilermaker-story-or-knowing-where-to-tap
