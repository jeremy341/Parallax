# W1 Policy Consent and Data Contracts

[Source in Parallax Space](https://chatgpt.com/space/page_970c80677fa081919b8e25d0bdcd2475)

**Partial · 29 November 2026.** V8/V9 replay and V10’s historical cutover are in; recorded-submission consent and packet contracts are not.

Separate personal analytics from the planned Parallax v2 recorded-evidence submission policy. Recording is a Parallax choice, not Zach’s requirement.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] Keep V8/V9 replay and Settings comparisons. Existing dashboard totals before the cutover remain on their prior terms; late old uploads remain available for comparison, not automatic credit. Minimum-agent enforcement gates future uploads only: it does not rewrite accepted event rows or V10 totals. V10 continues to count observed work once across overlaps and keeps agent runtime separate, as documented in [W4](w4-accounting-coverage-and-time-cuts.md).

- [x] [PR #10](https://github.com/jeremy341/Parallax/pull/10) adds interval and exact-review-range validation foundations; optional browser and Markdown context are scoped opt-ins, not recording consent.

# Work still open

- [ ] Define the explicit v2 personal/submission modes, purpose-scoped consent receipts and permission revisions.

- [ ] Record the product-wide no-AI-dependency rule. Version the deterministic bookmark rules; participant AI use remains in scope, and adapters only observe events. See [Activity Bookmarks for Recording Review](../activity-bookmarks.md).

- [ ] Implement source-time media and edit manifests, immutable approved preview digest, and exact range/decision revisions in the actual packet flow.

- [ ] Carry forward authentication, CSRF/same-origin controls, scoped grants, revocation and the fresh-upload privacy boundary.

# Done when

Replay one synthetic packet with overlapping cuts, absent coverage and optional metadata off; local UI and server must agree while old packet policies remain readable.

# Sources

[Consolidated plan, workstream W1](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR #10](https://github.com/jeremy341/Parallax/pull/10) · [Counting rule docs](https://parallax.dino.icu/docs/counting-rule/)
