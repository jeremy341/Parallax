# Activity Bookmarks for Recording Review

[Source in Parallax Space](https://chatgpt.com/space/page_d7f8b81608cc81919d34c71d5b5a56eb)

**Product-wide architecture · Clarified 29 November 2026.** Parallax tracks human work with AI for [Zach’s bounty](bounty-rules.md). AI is part of what participants can use, not a dependency of Parallax. The product does not ship or call an LLM, vision model, AI SDK or inference service for any feature, including optional paths. Recording bookmarks will be deterministic and are not yet implemented. This supersedes the optional AI analysis stages in §9.4 of the [original consolidated plan](archive/plan-2026-11-28/01-consolidated-implementation-plan.md); it is not limited to the first release.

# Architecture boundary

```mermaid
flowchart LR
  A["Participant tools including AI agents"] -->|Scoped observations only| B["Parallax event journal"]
  B --> C["Deterministic timing"]
  B --> D["Deterministic bookmarks"]
  E["Authorized recording"] --> F["Participant preview and privacy cuts"]
  C --> F
  D --> F
  F --> G["Human reviewer"]
  G --> H["Accepted source-time ranges"]
```

Adapters read supported event metadata and identify its origin where possible. Agent events may provide context, but no part of Parallax starts a model, delegates judgment to one, or requires a coding agent to be installed or available. The bookmark engine does not inspect screen text, footage or transcripts to infer meaning. Keep timing, markers and acceptance separate: a marker is a pointer, not proof of authorship or a change in counted time.

# What the timeline shows

| Marker | What triggers it | What it means |
| --- | --- | --- |
| **Work moment** | An attributed participant edit, test run, response, or return to project work after an agent reply | A place to inspect a decision or action. If the actor is unknown, label it unknown rather than human. An agent reply alone is context. |
| **Evidence gap** | Missing input data, capture stopped, footage unavailable, or clock alignment uncertain | Say which evidence is missing. Missing input does not mean inactivity, and missing recording is a separate coverage issue under the submission policy. |
| **Unusual activity** | A rule detects a pattern such as near-continuous input or overlapping device activity | A low-priority note, not a suspicion score. Sustained mouse use and assistive input can produce ordinary examples. |

# How bookmarks work

- Build on versioned, deterministic rules and scoped events similar to [PR #10](https://github.com/jeremy341/Parallax/pull/10). PR #10 ships tracking and review signals, not recording bookmarks.

- Save the source-time point or range, reason code and plain-language evidence, device or surface when known, actor or unknown, and rule version. Map it to the matching captured surface with a little nearby context. If the footage or clock mapping is missing, show that explicitly rather than jumping to a guessed clip.

- Group adjacent repeats. Let reviewers filter marker types, navigate the full approved timeline, and inspect unmarked ranges. No marker is proof of attention, learning, or fraud. A marker never adds or subtracts time, changes a trust score, or becomes a public label. Reviewers make and explain any consequential decision from approved evidence under the existing rules.

# Privacy and submission

Use content-free events where possible and do not add permissions just to generate a bookmark. Show only the markers and evidence included in the participant-approved preview. Remove markers in private cuts; clip any crossing ranges and playback context to the approved footage, splitting or dropping a marker if its reason relies on removed evidence. Do not expose removed content or metadata through labels, source links, thumbnails, exports, or logs. A reviewer must be able to inspect the surviving submission without access to the original private history.

# Pilot acceptance

- [ ] On a real consented recording, edit and test markers open the correct source-time ranges, including after cuts, reconnects, and playback-speed changes.

- [ ] An agent running while the participant reads quietly does not turn the entire stretch into credited work or an inactivity verdict. Missing input and missing capture render distinctly. Marker generation never changes counted time.

- [ ] A private cut and an optional metadata removal leave no recoverable details from those sources in the reviewer view. The reviewer receives exactly what the participant previewed.

- [ ] Compare review time and missed useful moments on flagged and sampled unmarked ranges. Include quiet work and assistive input before tuning rules, and agree on the release thresholds with pilot reviewers.

[Implementation documents](implementation.md) · [Build and Release Checklist](checklist.md)
