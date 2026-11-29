# W4 Accounting Coverage and Time Cuts

[Source in Parallax Space](https://chatgpt.com/space/page_5ad3aceccb1c8191be8f847430f50de0)

**Partial · 29 November 2026.** The V10 personal ledger is in; exact agreement with recorded submissions and exports remains open.

Keep one consistent human-time ledger with separate agent runtime. Evidence coverage determines whether time can be submitted under the future v2 policy.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] V10 counts observed work once across overlaps. Eligible manual editor heartbeats use the Hackatime default 120-second cap; the first heartbeat earns zero. Supported short pauses can count up to 30 seconds and are separate from temporary quiet-reading estimates.

- [x] The dashboard leads with Counted work time and separates agent runtime from human input. Unusual patterns and missing coverage can be flagged for review without changing totals or treating them as fraud.

- [x] Source-time interval/cut math, missing coverage and validation primitives are tested. Historical V8/V9 comparisons do not alter official dashboard totals.

# Work still open

- [ ] Integrate candidate states, real per-surface coverage and required-media eligibility into the same time model for replay, API, timeline, export and reviewer decisions.

- [ ] Wire overlapping cuts to subtract the union of eligible intersections once. Pixel-only masks and removing optional metadata must not automatically reduce credit.

- [ ] Verify timezone, device overlap, pause, gaps and source-vs-playback behavior on one physical capture and its submitted derivative.

# Done when

Replay, API, exported claim, preview and reviewer reductions agree exactly on deterministic fixtures and that captured session.

# Sources

[Consolidated plan, workstream W4](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR #10](https://github.com/jeremy341/Parallax/pull/10) · [Counting rule docs](https://parallax.dino.icu/docs/counting-rule/)
