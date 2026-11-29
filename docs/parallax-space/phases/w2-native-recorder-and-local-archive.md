# W2 Native Recorder and Local Archive

[Source in Parallax Space](https://chatgpt.com/space/page_13316b1b721c8191aab8abb1e55cb38b)

**Planned · 29 November 2026.** No native screen recording or archive acceptance test yet.

Capture only approved surfaces and make the current recording state and limits clear. Keep the first recorder local; capture is evidence, not credit.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

Scope and local privacy requirements are designed. Native recorded capture, retention and recovery are not checked off.

# Work still open

- [ ] Implement selected-surface capture, a visible indicator, immediate pause, permission-loss handling, and inspectable per-surface source-time coverage.

- [ ] Build a bounded local lookback (15 minutes proposed), automatic protection of real project fragments, durable writes, a readable local preview and explicit storage/expiry limits.

- [ ] Review suitable Lapse/Lookout code and licenses before reuse. Keep source/provenance and adapt to Parallax’s local, user-approved lifecycle.

# Done when

Demonstrate a real five-second session and one longer than the buffer, including sleep, crash/restart, permission loss and a request to save while recording was off. Recovered coverage must reflect only what actually existed.

# Sources

[Consolidated plan, workstream W2](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md)
