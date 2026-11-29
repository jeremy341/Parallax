# Capture and privacy

Recording is required only for hours submitted under the recorded-evidence policy. Start with permissioned native capture, local lookback and project preservation. Consent, edit and preview come before media upload.

Planning baseline: 28 November 2026. See [Consolidated implementation plan](01-consolidated-implementation-plan.md) for decisions, sources and exact status. These are design and acceptance criteria, not a shipment claim.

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

[s-nvidia]: https://www.nvidia.com/en-us/geforce/news/nvidia-app-download-and-features/
[s-w3c]: https://www.w3.org/TR/screen-capture/
[s-mdn]: https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia
