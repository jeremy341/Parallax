# Build and Release Checklist

[Source in Parallax Space](https://chatgpt.com/space/page_38e469c92a84819182585c42251be590)

Use this checklist to track Parallax’s ten v2 workstreams. **8 partial · 2 planned · 0 complete** as of 29 November 2026. **Partial** means some deliverables are in place but the phase’s completion gate is still open. **Planned** means the implementation or field pilot still needs to start. Check a phase only when its linked page’s **Done when** gate is met.

[Implementation documents](implementation.md) · [Zach’s requirements and original posts](bounty-rules.md) · [Previous tasks and verification](archive/README.md)

**Next:** reconcile the baseline in W0 and settle the policy contract in W1. W2 capture, W3 signals, and W5 adapters can then proceed in parallel. W4 and W6 combine those into the first real recorded session with a private cut and independent review; W7–W9 cover external reconciliation, release validation and adoption.

**Product constraint:** Parallax tracks work with AI, but no part of Parallax may ship or depend on AI models or inference services. Bookmarks use deterministic rules. See [Activity Bookmarks for Recording Review](activity-bookmarks.md).

# First build slice

- [ ] [**W0 Implementation Baseline**](phases/w0-implementation-baseline.md) · **Partial.** PR #10 merged and its checks passed; integration reconciliation and a physical trace are still open. Gate: Review both sides of the divergence and preserve existing work and attribution. On one candidate commit, run PostgreSQL, integration and native-build gates and rehearse upgrade and rollback from the live schema. Then verify a real activity trace reaches Today, Trends and Projects with correct filters, calendar and empty states.

**Latest confirmed milestone: V10 personal tracking.** [PR #10](https://github.com/jeremy341/Parallax/pull/10) merged to `main` at `1ec917e`; [all PR checks](https://github.com/jeremy341/Parallax/actions/runs/46282126083) and the [Nest build](https://github.com/jeremy341/Parallax/actions/runs/46282731673) passed. The live [counting-rule docs](https://parallax.dino.icu/docs/counting-rule/) describe the prospective cutover, and the public health endpoint responded successfully. This does not close the v2 integration or recorded-evidence gates. Earlier [integration CI](https://github.com/jeremy341/Parallax/actions/runs/46065796282) and [native-build CI](https://github.com/jeremy341/Parallax/actions/runs/46064778795) remain useful synthetic evidence on their original commits. The [integration branch still diverges](https://github.com/jeremy341/Parallax/compare/main...395271c4cd77be161a259f7ff261b0a7142f8fb4).

- [ ] [**W1 Policy Consent and Data Contracts**](phases/w1-policy-consent-and-data-contracts.md) · **Partial.** V8/V9 replay and V10’s historical cutover are in; recorded-submission consent and packet contracts are not. Gate: Keep personal/legacy data readable on its original terms. Introduce explicit recording consent, media/edit manifests, immutable preview digest and exact review ranges. Test cuts, missing coverage and optional data disabled.

- [ ] [**W2 Native Recorder and Local Archive**](phases/w2-native-recorder-and-local-archive.md) · **Planned.** No native screen recording or archive acceptance test yet. Gate: Add selected surfaces, a visible indicator, immediate pause, bounded local lookback, automatic project preservation and storage limits. Demonstrate a 5-second session and one longer than the buffer, including recovery without fabricating coverage.

- [ ] [**W3 Activity Signals and Privacy Controls**](phases/w3-activity-signals-and-privacy-controls.md) · **Partial.** Observed editing and pilot context are in; a physical signal and capability matrix is still open. Gate: Add scoped editor, terminal, app, browser and agent context; enforce opt-ins before retention and prevent history imports from backfilling a pause.

- [ ] [**W4 Accounting Coverage and Time Cuts**](phases/w4-accounting-coverage-and-time-cuts.md) · **Partial.** The V10 personal ledger is in; exact agreement with recorded submissions and exports remains open. Gate: Replay, API, timeline, export and review must agree: avoid overlapping human credit, show uncertainty, require visual coverage for submitted time, and subtract only eligible source-time cuts once. On the aligned dashboard, distinguish counted time, agent-only time and unknown intervals.

- [ ] [**W5 Owned Agent Adapters and Episode Evidence**](phases/w5-owned-agent-adapters-and-episode-evidence.md) · **Partial.** Several local readers and a Trajectory-derived helper exist; the audited end-to-end adapter and episode gate remains. Gate: Port suitable published Trajectory code with notices; remove upstream runtime/service dependencies. Start with the most-used pilot harness. Surface human decision, revision and verification markers with timestamps and source attribution, not prompt scores. Use versioned activity rules rather than AI analysis of recorded content.

- [ ] [**W6 Privacy Editing Preview and Independent Review**](phases/w6-privacy-editing-preview-and-independent-review.md) · **Partial.** Review flags and range-validation foundations exist; no recorded packet has passed independent review. Gate: Cut time, redact pixels and remove optional metadata as separate actions. Verify the reviewer sees exactly the preview, and can reproduce the remaining claim and explain any range reduction. Share only the approved derivative with scoped, expiring access. Apply [Activity Bookmarks for Recording Review](activity-bookmarks.md): source-time navigation, private-cut removal, and no automatic changes to credited time.

# Release and adoption

- [ ] [**W7 Hackatime and Program Reconciliation**](phases/w7-hackatime-and-program-reconciliation.md) · **Partial.** Manual gap parity and a local diagnostic exist; remote reconciliation and program corrections are still open. Gate: Test real heartbeat relay, discrepancies, idempotency and corrections. Keep tracked, submitted, reviewer-accepted and externally confirmed totals separate.

- [ ] [**W8 Platform Lifecycle Privacy and Cost**](phases/w8-platform-lifecycle-privacy-and-cost.md) · **Partial.** Builds and installer/docs are in place; physical recording, lifecycle and cost gates remain open. Gate: Verify physical Windows, macOS and Linux including low-spec hardware; check signing, install/update/uninstall, offline recovery, expiry/deletion, retention and restore. Test bounded storage and all-in cost under $500/month at 15,488 monthly active users and 109,759 tracked hours/month.

- [ ] [**W9 Independent Pilot and Adoption**](phases/w9-independent-pilot-and-adoption.md) · **Planned.** No independently accepted recorded-evidence project or official totals verified. Gate: Agree with reviewers on the rubric, privacy, error and review-time gates. Include beginner and experienced participants; get the first independently accepted project into the official DB before expanding. Record external confirmations, duplicates and corrections. Sample unmarked ranges alongside marked ones to measure misses and fairness.

# External decisions and bounty evidence

- [ ] Confirm how organizers apply the 1,000 weighted-project criterion and the separate 10,000-hours statement. Track both independently until clarified; installs, local counters and demos do not count.

- [ ] Produce the rule-by-rule evidence bundle: AGPLv3 source and provenance, participant usefulness and privacy, cross-platform checks, independent review, budget and externally confirmed totals. Verify team eligibility and applicable payout adjustments separately.

**Not yet verified:** official project weight, official accepted hours, and an independent recorded-evidence pilot. Prepare sample packets and questions; no outreach is part of this checklist update.
