# Implementation Documents

[Source in Parallax Space](https://chatgpt.com/space/page_90942fad0bd08191a597acfc98f3200a)

The 28 November 2026 consolidated plan is the design baseline. For what has actually shipped and what is still open, use the [Build and Release Checklist](checklist.md).

# Current decision

Parallax is built for Zach’s bounty: tracking human project work with AI. **No AI dependency anywhere in Parallax is a product-wide constraint, not a first-release limit.** Do not ship model SDKs, model weights, hosted inference integrations, or local inference runtimes as part of Parallax. Tracking, recording, bookmarking, submissions, review and acceptance work without a model, provider account or API key. Adapters may observe metadata from tools participants choose to run; they do not invoke those tools for inference. [Activity Bookmarks for Recording Review](activity-bookmarks.md) replaces the original plan’s optional AI analysis stages (§9.4 and related settings and cost assumptions). The original file remains the design record, not the current policy.

# Keep the Space and repository in sync

When Parallax reaches a milestone or phase checkpoint, or Jerry and Joel agree to change the plan, update the Space and the repository in the same work item. Put implementation status and evidence in the matching W0–W9 phase and checklist; put changes to design or policy in Implementation Documents and the matching repo docs. Link the Space page and the PR or commit in both directions. Separate planned, partial, tested, merged and deployed. A draft or chat proposal is not an approved change.

Before closing the checkpoint, verify both copies match. If either side cannot be updated, write **sync pending** on the side that can be updated, with the missing side and the next action. Use repo code, tests and deployment evidence for what shipped; use agreed decisions for scope and intent. If the two disagree, resolve that explicitly rather than copying one over the other. This rule does not authorize merging, deploying or publishing.

# Original plan

- [Full consolidated implementation plan (.md)](archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · All decisions, architecture, pilot values, validation criteria and 59 source references.

- [Plan discussion summary (.txt)](archive/plan-2026-11-28/02-plan-discussion-summary.txt) · The original chat summary attachment, including the rationale behind the decisions.

[Open the original GPT conversation](https://chatgpt.com/share/e/6b0c33e2-5c3c-83eb-90b5-07309602186f)

# Working specifications

- [Capture and Privacy (.md)](archive/plan-2026-11-28/03-capture-and-privacy.md) · Permissions, selected-surface capture, rolling buffer, automatic project retention, cuts, redaction, and safe export.

- [Accounting and Review (.md)](archive/plan-2026-11-28/04-accounting-and-review.md) · One versioned human-time ledger, learner-relative evidence, no model- or permission-based bonuses, and independently reviewable source-time ranges.

- [Adapters and Integrations (.md)](archive/plan-2026-11-28/05-adapters-and-integrations.md) · Versioned event contracts, Parallax-owned Trajectory-derived adapters, Hackatime reconciliation, and program acceptance records.

- [Roadmap, Validation and Pilot (.md)](archive/plan-2026-11-28/06-roadmap-validation-and-pilot.md) · Workstreams W0–W9, physical tests, privacy and lifecycle gates, all-in hosting budget, and the real-program pilot.

# Policy boundaries

- Recording is required for submitted intervals, not personal analytics. A saved local clip does not award time.

- Optional context can support verification, but declining it is not a penalty. Users approve the derivative that leaves the device.

- Time cuts remove corresponding eligible minutes. Pixel masking and removing optional metadata do not automatically remove time.

- Explainable activity bookmarks help reviewers navigate recordings. They are not decisions and do not change hours. See [Activity Bookmarks for Recording Review](activity-bookmarks.md).

# Next action

Use the [Build and Release Checklist](checklist.md) for the current phase status and one detailed Page per workstream. For the organizer’s wording and official targets, see [Bounty Rules and Zach’s Sources](bounty-rules.md).
