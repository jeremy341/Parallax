# Accounting and reviewer workflow

Meter human work once across all devices and projects, intersect it with qualifying visual coverage, then subtract unioned source-time cuts. Preserve uncertainty and keep reviewer decisions tied to exact ranges.

Planning baseline: 28 November 2026. See [Consolidated implementation plan](01-consolidated-implementation-plan.md) for decisions, sources and exact status. These are design and acceptance criteria, not a shipment claim.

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

[s-fairness]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061754832879
[s-model-context]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795018974741509
[s-client-trust]: https://hackclub.slack.com/archives/C01FXNNF6F2/p1795204995561369
[s-credit-constants]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/lib.rs
[s-credit]: https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/parallax-kairos/crates/core/src/credit.rs
[s-judge]: https://papers.nips.cc/paper_files/paper/2023/hash/91f18a1287b398d378ef22505bf41832-Abstract-Datasets_and_Benchmarks.html
[s-boilermaker]: https://vuink.com/post/wrssnphorq-d-dpbz/the-boilermaker-story-or-knowing-where-to-tap
