# Privacy and reviewer evidence

## Proposed defaults

| Data | Local routine | Central routine store | Reviewer packet | Public profile |
|---|---|---|---|---|
| Time, coverage, coarse tool category, opaque project ID | Yes | Minimum needed for dashboard | Requested project/date only | Only user-approved visible summaries |
| Prompt/output text, screenshots, keystrokes, raw file paths/window titles, repository source | Do not collect for routine tracking | Never | Not in the pilot schema | Never |
| Git/test evidence | Normalize locally | Only scoped metadata where needed | Selected safe milestones and results | No private repo or test details |
| Account/device identities | Device registration | Minimum account and device linkage | Minimal reviewer identifier | Handle/display fields and intentionally public summaries |

Treat public-by-default profile presence separately from what is published. Make onboarding explicit about visible fields, provide profile controls, and confirm with reviewers that the chosen visibility meets the bounty. Never expose exact schedules, project names, raw input signals, minors’ identifiers or private audit data on a public profile by default. Use scoped random identifiers or a keyed mapping, not hashes of guessable raw paths.

## Packet format to pilot

- Packet ID, schema and rule version, opaque account/project and time range.
- Time by category, uncertainty/coverage and exclusion reasons; show day breakdown and overview first.
- Git/test milestones that the participant explicitly selected and can preview. Show why each is present and what it does or does not prove.
- Generate an immutable snapshot on submission, with reviewer access scoped to that program and packet. Keep review outcomes separate from raw events; log access and decisions; allow corrections to create a new snapshot.
- Reviewer outcomes: accept, reduce to supported time, or request clarification. Do not turn uncertainty into a fraud label. Explain review decisions and how to correct them.

## Before the pilot

- Verify routine payloads with synthetic fixtures containing marker secrets and paths; make tests fail if a marker appears in uploads, logs, public views or review exports.
- Test pause/exclusions at capture and upload, as well as export, retention/expiry, deletion and device revocation. Set retention periods with the program and state backup purge timing before collecting participant data.
- Test cross-account and cross-program access denial, link expiry and packet removal using dummy accounts. Keep staging seeded with synthetic data; collect participant data only with the program’s approved consent/safeguarding process.
- Document what the tracker cannot infer, particularly off-device work, silent thinking, and whether a time interval was educational. Never silently upgrade an estimate into an official verdict.
