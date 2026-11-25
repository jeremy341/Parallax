# Metric catalogue (V1)

Every metric has: id, definition, inputs, version, validation status, kill criterion. A metric is shown to anyone as a number only if its status is at least `measured-against-pilot`. Until then it is labelled **hypothesis**.

Status values: `hypothesis` → `reliability-measured` (reviewer agreement reported) → `validated` (agreement above the pre-registered threshold on held-out people).

| id | Metric | Definition | Inputs | Version | Status | Kill criterion |
|---|---|---|---|---|---|---|
| M1 | attended_s | Seconds with human presence and input or focus, per interval (Tier 1) | present, focus, idle, agent events | rules v1 | hypothesis | Reviewers disagree with attended spans beyond the pre-set tolerance |
| M2 | unknown_s | Seconds without usable signal | all | rules v1 | hypothesis | none (unknown is always reported) |
| M3 | struggle_lower_s | Union of candidate-evidence intervals (P1–P3) | candidates | rules v1 | hypothesis | P-rule agreement with reviewer labels below chance |
| M4 | struggle_upper_s | attended_s minus union of exclusions | exclusions | rules v1 | hypothesis | Reviewers rate most excluded intervals as genuine |
| M5 | attempt_cycles_per_h | Count of attempt→observation→revision cycles (P1) per attended hour | cmd, diff, prompt | rules v1 | hypothesis | Agreement with "adaptation" label below pre-set kappa |
| M6 | novelty_share | Share of first-seen languages, extensions, cmd classes in the interval vs own history (P2) | ledger | rules v1 | hypothesis | Novelty does not correlate with reviewer-rated challenge above chance |
| M7 | human_decisions_per_agent_h | Human accept/reject/edit decisions per agent-hour (P3) | decision events | rules v1 | hypothesis | Edits are mostly formatting or scaffolding |
| M8 | rubber_stamp_share | Share of attended time flagged E2 | answered | rules v1 | hypothesis | Reviewers rate most flagged as genuine review |
| M9 | loop_share | Share flagged E3 | err_sig, diff, shape | rules v1 | hypothesis | Flaky-test counterexample flagged above threshold |
| M10 | pure_wait_share | Share flagged E4 | present, focus | rules v1 | hypothesis | Reviewers say reading was happening above threshold |
| M11 | prompt_writing_s | Observed prompt-writing time from input mask; fallback word-count estimate is reported separately and labelled | present, prompt | features v1 | hypothesis | Mask-based time disagrees with reference clock beyond tolerance |

## Rules for reporting

1. Report M2 (unknown) with every other number. A total without unknown is not a valid output.
2. Never sum M3 and M4 into one figure. Show the range.
3. Each reported number carries its rule_version and feature_version.
4. A metric whose inputs were missing for part of the period shows coverage, not a silently lower value.

## Pilot requirements before any status change

- Reviewer agreement ceiling measured first (TIER2_SPEC §5.5).
- Pre-registered tolerance and threshold per metric, written before the pilot.
- Error reported by slice: beginner/expert, tool, accessibility input.
