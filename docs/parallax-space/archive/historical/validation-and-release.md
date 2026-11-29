# Validation and release checklist

Record results by commit, OS, adapter version, fixture, rule version, date, command, expected/actual output, and pass/fail. Never label the merged sample-data dashboard as a production pass.

## Ship gates

| Gate | Test | Proposed pass criteria |
|---|---|---|
| G1 Server starts on PostgreSQL | Fresh and upgraded DB; migrations, sign-in, ingest, resync, read API and restore | Suite green; archive logs and failing seeds; demonstrate restore in staging |
| G2 Same answer end to end | One real recording and deterministic fixtures, across days and projects | UI, API, replay and export agree exactly on fixture totals; unavailable is visibly different from zero |
| G3 No impossible totals | Unattended agent; parallel devices; duplicates; retries; clock skew; sleep and DST | Zero agent-only credited in controlled cases; never double count wall-clock time; late upload updates the right bucket |
| G4 Works for people | Beginners and experienced builders, different typing habits/languages, assistive input, silent reading, long and short sessions | Report median and p90 absolute error, overcount/undercount and unknown coverage by group; agree numeric field gates with reviewers before expansion |
| G5 Auditable and private | Preview packet, independent review, refusal/deletion and unauthorized users | Same versioned total reproduces; routine data denied to reviewers, logs and public profiles; lifecycle tests pass |
| G6 OS and adapter release | Windows/macOS/Linux clean installs plus low-spec Windows; common pilot adapters | Start/login, pause, offline capture, updates, revocation and uninstall pass; report measured CPU/RAM/battery/disk and release known limitations |
| G7 Capacity and cost | Peak and steady-state synthetic load, delayed uploads, realistic dashboard mix | Forecast at or below $500/month at target usage; staged failure and recovery documented before expanding |

## Fixture pack

- Five-minute work burst, continuous focused work, project switch, mixed agent/human overlap, long unattended run, aborted turn with missing completion, no usable signal, and browser testing of a local app.
- Cross-device overlap and conflicting project attribution, reconnect with replays and late batches, missing event followed by reset, timezone/daylight boundary.
- Characterization for non-space-script prompts, pasted logs, mouse-only presence, bridges between focus events, sparse events and very long gaps. Include regressions from the [baseline audit](https://github.com/jeremy341/Parallax/blob/main/KAIROS_AUDIT.md), and verify newcomers’ work isn’t treated as less valuable.
- Participant observation: opt in, use short after-session notes and a labeled review sample as imperfect references, collect minimal data, and report disagreements and uncertainty. No universal error bar until evidence supports it.

## Release record template

| Check | Status | Evidence |
|---|---|---|
| Release commit and rule version | Pending | |
| Fixture suite and PostgreSQL tests | Pending | |
| Live dashboard recording on target OSes | Pending | |
| Privacy and reviewer checks | Pending | |
| Installation, update and rollback | Pending | |
| License/provenance and notices | Pending | |
| Load run, cost and operational review | Pending | |
