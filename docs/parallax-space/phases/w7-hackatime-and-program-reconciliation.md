# W7 Hackatime and Program Reconciliation

[Source in Parallax Space](https://chatgpt.com/space/page_9db491f5c1188191b7abc3bb2c8147fc)

**Partial · 29 November 2026.** Manual gap parity and a local diagnostic exist; remote reconciliation and program corrections are still open.

Use Hackatime as a comparable manual coding signal without equating separate clocks or inventing external acceptance.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] Eligible manual heartbeats use Hackatime’s default 120-second capped gap; Parallax has extra scope/overlap rules, so totals can still differ.

- [x] Existing relay remains unchanged; the capped-gap diagnostic uses local inputs and does not fetch remotely accepted totals.

# Work still open

- [ ] Run a controlled real relay session and compare timestamps, attribution and totals with the remote result. Test duplicates, retries, partial batches and corrections.

- [ ] Keep four distinct records: locally tracked, submitted, reviewer-accepted, and externally confirmed. Store source/decision revisions for supported corrections.

- [ ] Prepare a sample integration packet and questions about weights and hours; no outreach without approval.

# Done when

Document an actual remote comparison and correction path. Record program acceptance only after independently confirmed authorized evidence.

# Sources

[Consolidated plan, workstream W7](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR #10](https://github.com/jeremy341/Parallax/pull/10) · [Hackatime duration semantics](https://github.com/hackclub/hackatime/blob/main/ARCHITECTURE.md#3-heartbeat-ingestion-and-duration-semantics)
