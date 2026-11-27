# Parallax — complete tracker delivery plan

Updated: 2026-11-28 (Asia/Kolkata).
Source baseline: `jeremy341/Parallax@0a144a6db89c9063e6dbc4964eddc4fed2f1ae9a`.
Working agreement: make regular commits and reviewable pull requests; do not push changes to `main`, merge pull requests, publish the private repository, deploy a public service, or contact program staff as part of this implementation request.

## 1. Outcome and definition of done

Build a usable, passive, privacy-conscious AI work tracker with real account data, correct time accounting, explicit submission consent, restricted external review, reliable clients, reproducible tests, and an operable central service. Preserve the existing Parallax visual design and the substantial Kairos-derived implementation.

There are three separate completion states:

1. **Software implemented:** the code, migrations, UI, scripts and documentation in this plan exist in reviewed branches; meaningful tests pass against PostgreSQL; the real ingestion-to-dashboard-to-review flow is exercised.
2. **Release validated:** signed builds have been tested on Windows, macOS and Linux, including a low-spec physical Windows machine; production identity, hosting, backup restore, real workload and current prices are verified.
3. **Bounty eligible:** organizers confirm counting and team eligibility, pilots validate accuracy, programs accept the evidence, and confirmed records reach the required Unified Projects DB totals.

A code change or passing synthetic test cannot establish learning, real adoption, organizer acceptance, physical-machine performance or a bounty win. Keep unknown/unverified states visible. Never replace an unavailable measurement with a fabricated zero or a sample result.

### Authoritative source material

- [User checklist](https://chatgpt.com/space/page_38e469c92a84819182585c42251be590).
- [Archived organizer posts](https://chatgpt.com/space/page_a89b110ff31c81918f39e2dcc91b8054).
- [Bounty announcement](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029).
- [Weighted-project clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045523264749?thread_ts=1795045121.671029&cid=C01FXNNF6F2).
- [Accepted-hours clarification](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045778156379?thread_ts=1795045121.671029&cid=C01FXNNF6F2).
- [No calendar deadline](https://hackclub.slack.com/archives/C0C78SG9L/p1795288393406019?thread_ts=1795045430.905499&cid=C0C78SG9L).
- The checklist links separate requirements/acceptance, tracking/API, privacy/review, validation/release, pilot/adoption, hosting/operations and submission documents. Treat their quantitative trial targets as proposed acceptance criteria until reviewers approve them.
- Existing architecture context: `STACK_PROPOSAL.md`, `FEATURES.md`, `TIER2_SPEC.md`, `METRICS.md`, `KAIROS_AUDIT.md`, `parallax-kairos/NOTICE.md`, `parallax-kairos/CHANGES.md`.
- [Merged dashboard PR #1](https://github.com/jeremy341/Parallax/pull/1) is implementation evidence, not proof of live tracking.

The published target is **1,000 weighted projects** recorded in the Unified Projects DB. A separate organizer clarification requires **10,000 accepted tracked hours** actually entering the YSWS DB. No supplied source establishes a conversion between these units. Report both independently; get the official weighting, duplicate and correction rules in writing. The archived posts say the first qualifying submission wins, with no calendar deadline. Reconfirm current bounty availability before submission.

## 2. Baseline audit

### Already present; preserve and verify

- `parallax-kairos/`: active Rust workspace with core, CLI, agent, server, release and simulation crates.
- `kairos/`: upstream snapshot; preserve provenance and do not develop the new product in this copy.
- `site/`: Astro static site with React product pages and the existing dark dashboard.
- Platform capture for Windows, macOS and multiple Linux desktops; supported-agent parsers; focus/presence, editor heartbeats, project attribution, Git metadata, pause/exclusions and local logs.
- Device pairing, HCA OIDC and localhost mock authentication, cookie sessions, CSRF and same-origin protections, API keys, request limits, hash-chained upload and recovery.
- PostgreSQL migrations, credit-v8, cross-device carving of human spans, day rollups, profiles, project aliases, Git evidence, account export/deletion and staff tools.
- Existing Rust integration/property tests and release/install machinery.

### Verified gaps at the baseline

- Real app API returns 30 days of summary data, while UI history, filters, yearly calendar, detailed overlap and per-project Today fields are absent.
- Timeline queries use uncarved spans while day totals use carved spans; this can disagree for overlapping devices.
- Program keys can read private accounts and hidden projects without a user consent/grant check. Legacy staff review reads ordinary history directly.
- No immutable evidence preview/submission, scoped reviewer grant, expiry/revocation or accepted-record ledger.
- Ingestion persists arbitrary sealed JSON fields, so the server does not enforce the advertised metadata-only boundary.
- No user activity retention policy or control.
- The productive-struggle module is explicitly a prototype with placeholder parameters and missing evidence rules. It is not validated and must not silently become the credit rule.
- Restored server migrations/integration tests had not been run against a database.
- Nested workflow directories do not activate GitHub Actions at repository root.
- Deployment assets, meaningful root README, public root license declaration, real installer configuration, measured capacity/cost and physical platform evidence are incomplete.
- Some public docs still say no server exists and contain nonfunctional example installation URLs.

## 3. Requirement-to-evidence matrix

| Rule | Implementation and product acceptance | Evidence needed beyond code |
| --- | --- | --- |
| 1. AGPLv3 | Root license; retained upstream notices; source link; contribution/build instructions; license inventory for vendored charts/fonts | Owner publishes complete corresponding source and release artifacts |
| 2. Productive struggle | Human time separated from agent runtime; uncertainty visible; versioned reproducible calculation; no prompt/token/LOC effort score | Consented beginner and experienced sessions, reviewer assessment and measured over/undercount |
| 3. Useful independently | Today, trends, project history, tools, habits, comparisons, calendar, readable empty states, clear controls | Pilot participants find it useful without prizes |
| 4. Passive | Background capture; short sessions and project switches; pause/exclude; restart/sleep/offline recovery | Real session recordings across supported platforms |
| 5. Central service | Accounts, public-by-default aggregate profiles, projects, Git, live updates, pairing and device management | Deployed same-origin service and real connected-client smoke test |
| 6. Privacy | Metadata allowlist; routine logs private; preview/submit/revoke; export/deletion/retention; clear data map | Pilot consent and privacy usability feedback |
| 7. Harness coverage | Preserve existing parsers; documented adapter contract/capabilities/version handling; fixture requirements | Verify the pilot's first two high-usage tools and subsequent supported versions |
| 8. Platforms/lightweight | Root CI matrix, packaging, signed-update configuration, diagnostics and benchmark harness | Physical Windows/macOS/Linux smoke tests and low-spec CPU/RAM/disk/battery results |
| 9. Trustworthy | Union across devices/projects, agent-only excluded, deterministic replay, idempotent recovery, suspicious evidence explicitly labelled | Independent reviewers validate submitted hours and acceptable error thresholds |
| 10. Auditability | Immutable project/range packet; digest, rule version, timeline, gaps, Git metadata; authorized reviewer only; audit trail | Independent reviewer can assess pilot packets without broad routine-log access |
| 11. Hosting cap | Batch limits, indexed bounded reads, retention, reproducible load runner, backup/recovery and cost worksheet | Measured representative load and current all-in costs at or below $500/month |

Target workload: 15,488 monthly active users and 109,759 logged hours/month. Installs, locally logged events, rejected submissions and unconfirmed database records do not count as accepted bounty progress.

## 4. Architecture and ownership

Keep Rust/Axum/PostgreSQL as the server and Rust as the local capture/replay core. Keep Astro + React for the product UI, consistent with the recorded owner decision. Do not resurrect the obsolete Python/Svelte prototype architecture.

Data flow:

1. Platform and harness adapters emit typed, content-free observations locally.
2. The local recorder seals an append-only hash chain and buffers offline.
3. Authenticated bounded batches upload to the server; validation occurs before persistence.
4. The existing versioned credit engine computes candidate human intervals. Global carving assigns overlapping human intervals once.
5. Shared accounting partitions human, agent and observed coverage. The app, evidence packets and replay use the same definitions.
6. Routine data remains owner-private. User-selected public aggregates are a separate projection.
7. The owner previews an immutable project/date snapshot, then explicitly submits that exact digest to a selected reviewer/program.
8. Review decisions and external acceptance records are separate from observations and computed totals.

A hash chain establishes internal consistency, not that a user or device told the truth. Do not describe client-supplied events as tamper-proof evidence.

### Repository map

| Path | Purpose |
| --- | --- |
| `plan.md` | This living scope, decisions, acceptance gates and progress |
| `parallax-kairos/crates/core` | Event types, adapters, deterministic accounting/replay |
| `parallax-kairos/crates/agent` | Passive capture, local API, upload, tray and diagnostics |
| `parallax-kairos/crates/server` | Auth, ingestion, rollups, app/evidence/program APIs and PostgreSQL |
| `site/src/app` | Real dashboard, evidence/reviewer and privacy product flows |
| `site/src/content/docs/docs` | User-facing installation, privacy, counting, limitations and adapters |
| `.github/workflows` | Active pull-request CI and controlled release builds |
| `scripts`, `deploy`, `docs` | Repeatable verification, operations, pilot and submission material |

## 5. Exact time semantics

All timestamps are UTC epoch seconds; all intervals are half-open `[start,end)`. User-visible calendar dates use the account's IANA timezone. Split using actual timezone boundaries so 23/25-hour DST days do not become 24-hour assumptions.

Let H be the union of credited human intervals after deterministic global carving, A the union of agent-running intervals, and O the explicitly observed coverage, augmented by H and A when required. Then:

- human-only = H minus A.
- human + agent = H intersect A.
- agent-only = A minus H.
- unknown = O minus (H union A).
- counted = human-only + human + agent.
- inclusive agent runtime = human + agent + agent-only.
- observed = the four exclusive buckets added together.

Unknown is insufficient evidence **inside recorded coverage**. Overnight, sleep, disconnected or untracked wall time is not automatically unknown, productive or idle. A capability failure must be visible without inventing captured hours. Document exactly which bounded observations create coverage.

Required invariants:

- Durations finite and nonnegative; overlap cannot exceed human or agent totals.
- Four exclusive buckets sum to observed union; counted never includes agent-only.
- Two devices recording the same second cannot double the person's credited total.
- Carve globally before filtering by project or device, with deterministic priority and tie breaks.
- Bucket sums in API, chart, project, day, packet and replay agree to the documented floating-point tolerance.
- Retries, duplicate inputs, reordering within supported ingest semantics and split/offline batches do not inflate time.
- Aliases and project switches retain deterministic attribution; never allocate the same human second to two projects.
- No fabricated language/editor/OS attribution. Missing telemetry stays explicitly unreported.
- Current-day results are clipped to the actual clock; no future tail is shown as completed work.
- Each result identifies credit/accounting versions and coverage/range limits.
- Empty accounts return valid empty/zero data; missing fields from older servers remain unknown in the UI.

Keep observed input, counted work and inferred productive struggle distinct. Do not enable unvalidated exclusion rules merely to make a dashboard number look more credible.

## 6. App/API contract

Maintain existing `counted_s` and inclusive `agent_s` fields for compatibility. Add a shared bucket object:

```json
{
  "human_only_s": 50,
  "human_agent_s": 50,
  "agent_only_s": 50,
  "unknown_s": 0,
  "observed_s": 150
}
```

### Read endpoints

- `GET /api/app/me`: account, timezone, role and CSRF token; no cache.
- `GET /api/app/dashboard`: real history, day totals, Today timeline, observed/agent intervals, projects, devices, rules and range metadata.
- `GET /api/app/project?name=...`: canonical project detail, actual totals, history and Git milestones.
- Validate dates, finite timestamps, range order, bounded history (maximum 366 calendar dates), project names and device ownership.
- Supply actual hourly history entries compatible with current UI: date, hour, project, language, editor, OS, class, counted seconds, agent seconds and overlap. Keep missing dimensions empty/unreported; never derive effort from them.
- The default history must support the existing 12-month calendar and all selected ranges. Explicitly disclose a shorter retained horizon if applicable.
- Query filters must not alter global carving or expose another account. Frontend filters operate consistently over the supplied history; filtered totals must reconcile.
- Reuse live SSE notification infrastructure to refresh data, coalesce bursts and reconnect. Provide a bounded polling fallback, cancellation, stale/loading/error states and no request leaks on navigation.

### Product states and controls

- Today: counted total, human-only, overlap, agent-only excluded, unknown coverage, timeline and projects.
- Trends/Projects/Tools/Habits: real ranges, multi-select filters, hourly/day/week summaries, calendar and comparisons.
- Keep sample mode explicit; never fall back to sample data on a failed real request.
- First-use page: explain collection, connect account/device, show diagnostics, start passive capture and verify the first event.
- Discoverable links/actions for pause/exclude instructions, profile visibility, device management, export, retention and account deletion.
- Responsive and keyboard-usable controls, labelled charts and readable mobile tables. Preserve established design tokens.
- Public profile aggregates remain separate from private chronological activity and submitted evidence.

## 7. Privacy, evidence and review

### Collection boundary

Allow only schema-defined event metadata: timestamps, kinds, capability labels, project/session identifiers, boolean/input masks, bounded counts, Git IDs and supported relative-path metadata. Reject unknown or nested content fields before inserting any row. Validate shape/limits and version. Do not silently strip a field from an already sealed event, which would invalidate its hash.

No routine prompt/reply/source text, screenshots, keystroke content, window titles, full browsing URLs or arbitrary command output. Existing adapter source logs may be read locally to derive metadata; they must not be uploaded wholesale. Relative paths and project names are sensitive metadata and must be clearly disclosed.

### Evidence packet lifecycle

1. Owner chooses a single project, bounded dates and intended recipient.
2. Server constructs a metadata-only immutable draft snapshot from the shared accounting path.
3. Preview shows exact fields, timeline, counted/agent/unknown totals, algorithm versions, caveats and Git summary. It excludes unrelated projects and routine raw event bodies.
4. Owner explicitly submits the reviewed packet/digest. Stale or tampered preview cannot authorize a different snapshot.
5. A packet is visible only to its owner and the explicitly authorized reviewer/program while its grant is live. A generic staff role or possession of an unrelated program key is insufficient.
6. Record view/submit/revoke/review actions. Owner can revoke future access; expired/revoked packets are denied immediately.
7. Reviewer records an independent assessment and reason; decisions do not rewrite the original observations or computed claim.
8. Provide owner download/export and an accessible reviewer view. State that already downloaded copies cannot be recalled.

State transitions, recipients, expiry and revocation must be server-enforced. Use opaque IDs, ownership checks, constant failure semantics where appropriate, CSRF on cookie mutations, transaction boundaries and least-privilege access.

### Legacy access fixes

- Program-key reads may only expose the explicitly permitted projection. No arbitrary private account or hidden-project access.
- Identity lookup by email/Slack ID cannot enumerate all accounts for any program key.
- Public profiles can expose chosen aggregates, not routine raw event bodies or unrestricted chronology.
- Replace or restrict legacy staff activity views so they cannot bypass submission consent.
- Admin account/service maintenance and reviewed audit access must be explicit, logged and distinct.

### Retention, export and deletion

- Publish a data map covering local log, uploaded raw events, spans/rollups, evidence packets, account/auth data, audit metadata and backups.
- Offer bounded retention choices with clear effective horizon. Prune safely and transactionally; preserve device chain cursor/anchors needed for future upload.
- Ensure replays/rebuilds cannot silently resurrect deleted events or erase retained summaries. State which history is no longer replayable after deletion.
- Include new packet/ledger data in account export and delete/revoke relationships on account deletion.
- Preserve only specifically disclosed minimal security audit metadata where required by existing implementation; remove the misleading promise that absolutely every byte is gone if it is not.
- Backups follow their stated expiry; deleting live data does not immediately erase offline backup copies.

## 8. Accepted-project ledger

Build a ledger that can represent organizer-confirmed facts without claiming automatic access to the Unified Projects DB.

Required record data: local project/packet reference, program, external DB record ID, status, weight, accepted seconds/hours, confirming actor, confirmation timestamp/source, and revision/correction history.

- Proposed/unverified/rejected records contribute zero to accepted totals.
- Only confirmed accepted records count; weight and accepted hours are separate sums.
- Duplicate external records must not count twice, including cross-program conflicts. Preserve corrections rather than overwriting their history.
- Reject negative/non-finite weight or duration; do not allow approved hours beyond the submitted claim without an explicit separately documented correction policy.
- Reviewer decisions alone do not imply Unified DB acceptance.
- Revoke access independently of whether a historical external acceptance was recorded; expose this distinction.
- API/UI must distinguish no confirmed records from externally verified total zero and unknown total completeness.
- Show targets 1,000 weighted projects and 10,000 hours independently.
- Provide a reconciliation/export format and document manual confirmation until an official integration contract is approved.

## 9. Harnesses, desktop reliability and productive struggle

Preserve existing adapters for Claude Code, Codex, Cursor, Copilot, Gemini, opencode, Cline/Roo/Kilo, Qwen, Pi, Hermes, Amp and other included readers. A parser file is not certification of current tool support.

Document the adapter interface, event schema, source version/capabilities, local-only parsing, fixture requirements and failure behavior. New versions must fail visibly/conservatively when unsupported. Choose the first two pilot harnesses based on actual pilot usage; no model vendor gets a scoring advantage.

Test desktop transitions: very short burst; rapid projects; idle; screen lock; sleep/wake; crash/restart; no foreground backend; Wayland restrictions; multiple devices; offline queue/resync; revoked device; malformed events; very large log; clock rollback/future skew; editor relay preservation; uninstall.

The struggle prototype's placeholder constants and incomplete E3/P1/P2 rules remain labelled experimental. Do not treat prompt count, token usage, code volume, complexity or expensive model access as learning/effort. CJK/no-space languages, reading without input, mouse-only activity, long prompts, automatic edits and bridge gaps are calibration risks to measure. If adding any rule, preserve versioned replay and add its counterexamples before enabling it.

## 10. Delivery sequence and PR boundaries

Dependencies are explicit; implementation starts only after this initial plan is committed.

| Batch | Scope | Acceptance |
| --- | --- | --- |
| PR A — plan | Complete plan, baseline audit and source/decision record | Requirements mapped; external gates explicit; no source behavior changed |
| PR B — accounting/API | Shared interval partition, replay, real history/ranges/overlap, matching Today/projects | Core invariant tests and PostgreSQL app tests pass |
| PR C — consent/privacy | Metadata validation, safe program access, evidence lifecycle/review, retention and accepted ledger | Cross-user/program/revocation/stale-preview tests and migration tests pass |
| PR D — product flows | Live dashboard wiring, unknown/coverage display, evidence preview/submit/revoke/review, privacy controls, onboarding | Build and meaningful UI/data tests; real-flow smoke |
| PR E — release/operations | Root CI, license/readme, deployment, adapter/pilot/submission docs, load/cost/recovery tools | Config/build/script validation; current measured results recorded honestly |
| PR F — integration follow-up | Resolve cross-batch issues, final runtime proof, update status/evidence | Full applicable suite passes; PR dependency order clear |

Use focused commits within each batch. Keep new feature branches separate from main. Dependent PRs may form a stack, with the final integration branch holding the complete proposed product. Publish PR descriptions explaining the actual problem, resulting behavior, tests and remaining limitations. Do not merge or enable auto-merge.

## 11. Verification strategy

### Local baseline and disposable database

Use a disposable localhost PostgreSQL instance and isolated test schemas; never point tests at production. Run migrations from an empty database and run twice where appropriate to verify migration bookkeeping. Save command, environment/tool versions, commit and result.

Canonical commands (from repository root; scripts may wrap these):

```sh
cd parallax-kairos
cargo fmt --all -- --check
cargo test --locked -p parallax-core
PARALLAX_TEST_DATABASE_URL=postgres://... cargo test --locked -p parallax-server
cargo test --locked -p parallax-agent -p parallax-cli -p parallax-release -p parallax-sim
cd ../site
npm ci
npm test
npm run build
```

Use actual package names from Cargo manifests when invoking individual crates. Some desktop tests require a real desktop or platform and must be recorded as not run when unavailable. Do not label skipped physical/platform tests as passed.

### Required regression fixtures

- H=[0,100), A=[50,150) gives human-only 50, overlap 50, agent-only 50, counted 100.
- Empty history; agent-only session; unknown observed coverage; short (<60s) human session; parallel projects/devices; overlapping agent sessions.
- Global carving then project/device filters; alias merge/unmerge; dates crossing UTC/local midnight and DST.
- Duplicate/retry/split batches; offline delayed uploads; process restart; invalid clock; future tails.
- API history totals, Today timeline, project totals and replay agree.
- User A cannot read/submit/revoke user B's packets; unassigned reviewer/program cannot read them.
- Preview hash tampering, expiry, revocation and repeated submit; transactional snapshot behavior.
- Dangerous metadata fields rejected before persistence; all legitimate existing adapter event shapes still ingest.
- Legacy API cannot bypass packet consent; public aggregates do not reveal hidden projects or private identities.
- Accepted-record deduplication, rejection, correction, reviewer/program scope and separate targets.
- Retention and deletion preserve future upload/rebuild behavior and remove exposed records as documented.
- Empty/error/loading/offline UI, invalid custom dates, explicit demo mode, keyboard paths, mobile overflow and live refresh cleanup.

### End-to-end scenario

Create disposable accounts, pair a device, upload a sealed known session through the real route, read real dashboard/project JSON, preview a project packet, explicitly submit it, read it with an authorized reviewer, deny a different reviewer, record an externally marked test acceptance, export/reconcile, revoke and verify denial. These are synthetic test records, never pilot or accepted bounty counts.

## 12. Release, hosting and operations

- Add active root pull-request CI for Rust/core/server with PostgreSQL and frontend build/tests.
- Add Windows/macOS/Linux client build/package jobs with recorded platform target, version, checksum and signing verification.
- Do not generate or commit production signing keys, HCA secrets, database credentials or reviewer tokens. CI release secrets and production domains are owner-provided.
- Fail closed or document development-only defaults for placeholder install/update hosts and signing keys.
- Deploy static site and API on one origin so cookie/CSRF rules work; proxy auth, API, device, profile/settings/review and event stream paths deliberately.
- Separate development mock auth from production HCA; localhost mock sign-in must not become an internet authentication method.
- PostgreSQL migrations run before traffic; health/readiness, logs without content/tokens, process restarts and TLS are explicit.
- Back up database and required packet data; test restore into a disposable instance. Record recovery point/time targets as proposed until measured.
- Monitor ingest rejection/latency, credit lag, active connections, DB size/index growth, queue depth, failed uploads, retention job failures, disk and backup age.
- Roll back application version with compatible schema; destructive migrations require backup and a separate migration decision.
- Provide incident steps for bad credit revision, compromised device/key, leaked packet, database unavailability and disk exhaustion.

### Load and cost model

Let E = measured events per logged hour, B = measured bytes/event including database/index overhead, and R = chosen retention months.

- Monthly events = 109,759 × E.
- Monthly event data = monthly events × B.
- Retained event storage approximately = monthly event data × R, plus derived spans, indexes, packets, auth/audit and free-space headroom.
- Measure burst concurrency, upload batch size, dashboard refresh/read mix and offline resync; MAU alone is not concurrent users.
- Cost = application + database + persistent storage + backups + egress + monitoring + any paid auth/other service.
- Record current provider quote/invoice, region, currency, tax treatment and measurement date. Subsidized/free hosting still needs an honest resource/cost explanation.
- A worksheet is not proof of meeting $500. Do not publish a passing cost claim without measured load and complete price inputs.

## 13. Pilot, adoption and submission work

Prepare these deliverables now; execution requires real people and program decisions:

1. Program/reviewer contact and written agreement: what counts, evidence accepted, confirmation path into Unified DB, weighting/duplicates and the 1,000/10,000 relationship.
2. Consent form and data explainer, participant eligibility, withdrawal/deletion procedure and device/harness inventory.
3. Beginner and experienced builder sample; include focused work, short bursts, switches, unattended agents, reading, testing, offline and multiple devices.
4. Independent self-report and reviewer assessments; measure overcount, undercount, unknown share, false positives/negatives and disagreement. Do not treat self-report alone as ground truth.
5. Agree expansion thresholds before broad rollout; stop or narrow rollout on privacy failures, inflated unattended time, unreliable capture or unexplained bias.
6. Reconcile first accepted record, first cohort, participating programs and confirmed aggregate progress. Do not substitute installation/download counts.
7. Record support incidents, reliability and user usefulness feedback.
8. Keep a release/validation matrix, cost evidence, data map, threat model, reviewer walkthrough, known limitations and rule-by-rule submission bundle.
9. Confirm a submission lead, team split/eligibility, contractor/staff rules and any YSWS incentive deductions. Archived terms allow AI-assisted development but require actual acceptance criteria.
10. Recheck current organizer guidance and bounty availability before submitting.

No outreach, account invitation, paid provisioning, production deployment or bounty submission is authorized merely by preparing these templates.

## 14. Initial risk register

| Risk | Mitigation / release gate |
| --- | --- |
| Computed activity mistaken for learning | Explicit labels and unknowns; independent pilot validation; keep prototype rules out of production credit |
| Double counting across devices/projects | Global deterministic carving, shared partition and property/integration tests |
| Consent bypass through old API/review UI | Restrict every legacy path; negative authorization tests |
| Raw content enters a metadata system | Allowlist + nested shape validation + fixtures; reject before persistence |
| Retention corrupts hash/replay | Preserve upload cursor/anchors; test cutoff, resync, rebuild and deletion |
| Third-party parsers drift | Version/capability reporting, safe failure and real-version fixtures |
| Private repository prevents AGPL public proof | Add licensing now; owner must authorize/publicize corresponding source separately |
| Placeholder installer or production mock auth | Truthful docs; deployment config validation; no fake download claims |
| Load estimate excludes operational costs | Measured workload, full line-item worksheet and restore evidence |
| Acceptance rule ambiguity | Independent counters, external confirmation and correction ledger |
| Cross-platform CI mistaken for physical validation | Separate build, smoke, low-spec and battery evidence states |
| Unknown credentials or official integration | Configurable documented interfaces; never invent an official API contract |

## 15. Progress and evidence ledger

Initial plan committed before implementation. Status vocabulary: **implemented**, **verified**, **pending external evidence**, **blocked**, **not started**. Only mark verified when the corresponding test/measurement or external record exists.

| Item | Initial status | Evidence / next action |
| --- | --- | --- |
| Checklist and source archive read | Verified | Links in section 1 |
| Baseline exact source checkout | Verified | Commit and tree verified against GitHub |
| Code audit | Verified | Gaps recorded in section 2 |
| Full plan | Implemented | This file |
| Core accounting + real API | Not started | PR B |
| Privacy/evidence/ledger/retention | Not started | PR C |
| Live product flows | Not started | PR D |
| Active CI, release/ops/docs | Not started | PR E |
| Integrated PostgreSQL proof | Not started | PR F |
| Actual user recording/pilot review | Pending external evidence | P03/P05 in source checklist |
| Physical platform/low-spec benchmarks | Pending external evidence | Release matrix |
| Measured target load and <=$500 bill | Pending external evidence | Operations worksheet |
| Public AGPL release and hosted service | Pending external evidence | Owner release actions |
| Confirmed accepted weighted projects | Unverified / 1,000 | No claim of zero; ledger completeness unknown |
| Confirmed accepted hours | Unverified / 10,000 | No conversion inferred |
| Bounty eligibility/award | Pending external evidence | Organizer confirmation and complete submission bundle |

Append actual commit hashes, PR URLs, commands and results as implementation completes. Keep unfinished items explicit instead of changing the meaning of done.

