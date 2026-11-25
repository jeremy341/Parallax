# Tier 2 spec — struggle evidence layer (draft v0.1, no code)

**Decisions recorded 2026-11-25 (user):** (A) accept the two-tier framing with exclusion-first rules and a bounded range, no single score; (B) new local-only collectors are allowed, subject to the privacy contract below.
**Still open:** which point of the range is submitted (program policy), and whether to contact the Kairos maintainers or organisers.
**Constraint kept:** no AI/ML in the tracker. All rules are deterministic and versioned. Stack is not chosen.

Everything below is a **hypothesis to test**, not a validated measure. Numeric parameters are placeholders to be set by the pilot, not by intuition.

## 1. Output object: a claim

One claim per attended interval (Tier 1 output), never a score.

```text
Claim {
  claim_id, schema_version
  project_ref            // as Tier 1 resolves it
  interval [start,end)   // half-open, wall clock; Tier 1 rule id + version
  attended_basis         // which Tier-1 evidence made it attended
  exclusions[]           // {rule_id, rule_version, sub-interval, reason_code}
  candidate_evidence[]   // {rule_id, rule_version, sub-interval, reason_code}
  evidence_digests[]     // hash commitments to local evidence items
  range { lower_s, upper_s }   // struggle-seconds bounds inside the interval
  unknown_s              // seconds with no usable signal (never = fraud)
  status                 // "computed" | "user_submitted" | "reviewed"
}
```

- `upper_s` = interval length minus the union of exclusions.
- `lower_s` = union of sub-intervals covered by at least one candidate-evidence rule.
- Between them: "reviewer judgement needed". Missing signal goes to `unknown_s`.
- Three record types are stored separately and never merged: **observation** (sensor event), **inference** (a rule's output), **judgement** (a reviewer's decision, with reason and reviewer id).
- A claim can be recomputed from the retained local evidence by anyone with the rule version. That is the audit property.

## 2. Local-only derived features (new collectors, opt-in)

Raw commands, stderr, prompts, code, paths and URLs never enter the event log. Only these derived fields do:

| Feature | Derivation | Stays local? | Uploaded |
|---|---|---|---|
| `cmd_class` | command name matched against a fixed allowlist: test runner, build, linter, package manager, git, interpreter/run, other. No arguments. | yes | counts per class only if user submits |
| `exit_ok` | exit code zero or not | yes | counts only |
| `dur_s` | command duration | yes | no |
| `err_sig` | salted hash (per-user salt) of the first error line after normalising numbers, paths and hex. Unrecognised shapes → `none`. | yes | commitment only |
| `test_delta` | pass/fail counts from known test-runner summary lines | yes | no |
| `lang`, `ext` | from editor heartbeats and file extensions | yes | no |
| `first_seen_flags` | per-user ledger: language, extension, cmd_class, package-name hash seen before? | ledger yes | only a boolean per interval |
| `decision_kind` | accept / reject / edit after an agent proposal, if the harness exposes it | yes | counts only |

Collector rules:
- Opt-in, per feature, with a plain statement of what leaves the device (nothing but commitments and submitted claims).
- Shell and test-runner hooks must be removable cleanly and must never block the user's command.
- Package names: hash locally; the ledger never leaves the device.
- Cold start: an empty ledger yields `unknown`, never "novel" or "routine".
- Low spec: hooks must add no measurable latency to commands; to be benchmarked.

## 3. Rules (versioned; each with a kill criterion)

Parameters in `[brackets]` are placeholders.

### Exclusions

| ID | Rule | Inputs | Kill criterion |
|---|---|---|---|
| E1 unattended | Agent active and no attended presence in the interval | Tier 1 | already Tier 1; no kill test |
| E2 rubber-stamp | k ≥ [3] consecutive agent questions answered with latency < `shown_words / [fast-read wpm]` and `answer_words` ≈ 0, with no other attended activity in between | `Answered` events | reviewers rate more than [x]% of flagged intervals as genuine review |
| E3 loop | Within a window of [n] minutes, the same `err_sig` recurs [m]+ times **and** the edit shape (same file region, similar added/removed size) recurs, with no change in `cmd_class` mix, file set or prompt shape | `err_sig`, `Diff`, `Shape` | Debugging a flaky test is flagged as a loop in more than [x]% of reviewed cases (known counterexample) |
| E4 pure waiting | Human present but no input, no save, no command, no focus change for > [t] while agent runs, and no reading proxy | Tier 1 + presence | Reviewers say reading was happening in more than [x]% (silent-reading counterexample) |

### Candidate evidence (positive)

| ID | Rule | Inputs | Kill criterion |
|---|---|---|---|
| P1 attempt→observation→revision | Command with `exit_ok = false` or `test_delta` worsening, followed within [w] by a change in file set, `cmd_class`, or prompt shape, then a re-run | command features, `Diff`, `Shape` | Agreement with reviewers' "adaptation" label below chance or below a pre-set kappa |
| P2 novelty vs own history | First-seen language, extension, `cmd_class` or package inside the interval, against the user's local ledger, with a minimum history depth | ledger | Reviewer-rated relative challenge does not correlate with novelty above chance; or tool-hopping, scaffolders or generated imports inflate it |
| P3 human decision on agent output | Human edits after an agent proposal, or a rejection followed by a changed prompt shape, with `human_lines` above [x] within [w] | `Heartbeat`, `AgentEdit`, `decision_kind` | Edits are mostly formatting or scaffolding |

### Counterexamples that must be in the fixture set

Silent reading and reasoning; split screen (docs plus agent); voice and switch input; scripted loops that vary a character each time; flaky tests; a beginner doing a trivial task slowly; an expert doing routine work fast; overnight agent runs; two agents at once; offline then late upload; clock change; paused tracking.

## 4. Gaming and honest limits

- The device is untrusted. A hash-chained log shows no later edits against a known head; it does not show honest capture.
- A scripted user can vary a loop to dodge E3, or run a harmless command to look like P1. Defences: random reviewer sampling of unflagged intervals, cross-checks against remote Git times, and keeping the rules unpublished only as a last resort (publish them; the audit property depends on replay).
- P-rules never establish learning. They narrow reviewer effort. The range, not a number, is the product.
- Novelty penalises long-time experts doing deep work in familiar tools. That is a known false-negative direction; the range stays wide for them rather than treating familiar as unproductive.

## 5. How the rules get tested before anything is built

1. Build fixtures for every counterexample above from scripted sessions (no real users).
2. Run candidate rules on replayed fixtures to check determinism and no double counting.
3. Consented pilot (EXPERIMENTAL_DESIGN.md): independent reviewers label intervals blind; compare rule output with labels; report agreement, disagreement, and per-slice error for beginner/expert, tool, and accessibility input.
4. A rule that meets its kill criterion is dropped, not tuned until it passes.
5. Record the reviewer agreement ceiling first; if reviewers disagree with each other, no rule can be validated against them.

## 6. Interface to Tier 1

Tier 2 needs from Tier 1: attended intervals with project attribution, agent runtime lanes, `Answered`, `Heartbeat`, `Diff`, `FileSave`, `Shape`, `Present`. All are in Kairos `500b7cf` today except the new features in §2. If the baseline's log format changes, an adapter pinned to a version is required. If the maintainers will not keep a stable export, fall back to its read API or to a Hackatime-style export.

## 7. Decisions still needed

1. Which point of the range is submitted (organisers).
2. The pilot's consent text and whether minors take part (guardian consent, organiser approval).
3. Whether to contact the Kairos maintainers before the sidecar is built.
4. Candidate parameter values: none are set; the pilot sets them.
