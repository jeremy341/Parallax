# W6 Privacy Editing Preview and Independent Review

[Source in Parallax Space](https://chatgpt.com/space/page_a155257fd65c819193ebf07d12a496c8)

**Partial · 29 November 2026.** Review flags and range-validation foundations exist; no recorded packet has passed independent review.

Let a participant inspect and remove private content before upload, then show an independent reviewer exactly what the participant approved.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] [PR #10](https://github.com/jeremy341/Parallax/pull/10) adds review-side timing and validation foundations, plus temporary review-only signals. A flagged span is a question for review, not a decision or a proof of dishonesty.

# Work still open

- [ ] Build synchronized playback and separate actions for removing time, masking pixels, and removing optional metadata.

- [ ] Implement [Activity Bookmarks for Recording Review](../activity-bookmarks.md) in preview and review. Markers open the right source-time range in the approved recording, disappear or clip correctly after private cuts, and do not change credit. Reviewers can inspect unmarked footage too.

- [ ] Generate only the approved derivative. Cover keyframe/sparse sample boundaries and prevent removed data leaking through thumbnails, OCR, logs, summaries or source URLs.

- [ ] Add immutable revisions, scoped and expiring reviewer access, and reasoned exact-range decisions with corrections.

# Done when

Independently reproduce one participant’s consented preview and recalculated claim after a private cut; confirm reviewers cannot see unrelated private history.

# Sources

[Consolidated plan, workstream W6](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR #10](https://github.com/jeremy341/Parallax/pull/10)
