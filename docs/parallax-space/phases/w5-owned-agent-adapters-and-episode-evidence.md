# W5 Owned Agent Adapters and Episode Evidence

[Source in Parallax Space](https://chatgpt.com/space/page_11458d82cdd8819192ca73de310eb719)

**Partial · 29 November 2026.** Several local readers and a Trajectory-derived helper exist; the audited end-to-end adapter and episode gate remains.

Recognize useful human decisions and verification around agent work without charging extra time for model output or prompt length.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] [PR #10](https://github.com/jeremy341/Parallax/pull/10) includes a bounded Trajectory-derived snapshot helper, Apache license and attribution, and an owned metadata projector. It does not establish a full live Trajectory adapter.

- [x] Content-free human response, completed agent reply and agent edit markers exist. T3 Code’s local reply evidence and the Oh My Pi local log reader have fixture coverage; OpenCode and Claude support is not proof that every backend or provider is covered.

# Work still open

- [ ] Pick the highest-value pilot harness. Complete an owned sink with stable IDs, deduplication, provenance, privacy filtering and failure isolation.

- [ ] Publish tested versions and unsupported local/remote pathways. Verify the product works without the Trajectory binary, account or service.

- [ ] Demonstrate one human decision, revision and test/verification episode linked to exact evidence ranges. Keep subjective judgments with reviewers.

- [ ] Generate [Activity Bookmarks for Recording Review](../activity-bookmarks.md) from versioned rules and attributed edit, test and response events without inspecting prompt text or footage. An agent reply is context, not a participant action.

# Done when

Run with no upstream runtime and show one correctly attributed, deduplicated episode on a real pilot client.

# Sources

[Consolidated plan, workstream W5](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR #10](https://github.com/jeremy341/Parallax/pull/10)
