# Parallax — complete tracker delivery plan

Updated: 2026-11-28 (Asia/Kolkata).
Source baseline: `jeremy341/Parallax@0a144a6db89c9063e6dbc4964eddc4fed2f1ae9a`.
Working agreement: make regular commits and reviewable pull requests; do not push changes to `main`, merge pull requests, publish the private repository, deploy a public service, or contact program staff as part of this implementation request.

Current delivery state: the planned software, product flows, migrations and operating tools are implemented on the review branches and assembled on the final `feat/parallax-integration` review branch. The integrated Rust/PostgreSQL gate, frontend type/data/build checks, desktop/mobile browser fixtures and operations tests have passed. The separate real HTTP/PostgreSQL/Chromium flow also passed: local mock OIDC, device approval, 14 sealed synthetic events, the real dashboard, explicit project metadata, private preview, scoped submission, independent review reduced to 36 seconds, unchanged snapshot digest and immediate revocation. Physical releases, field accuracy, production hosting/cost, public-source publication, real adoption and externally confirmed bounty acceptance remain separate gates. The original plan was committed as `8aa8705` before implementation.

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

### Archived award, eligibility and payout conditions

The [archived organizer announcement](https://chatgpt.com/space/page_a89b110ff31c81918f39e2dcc91b8054) offers **US$10,000** for the first qualifying tracker. These are the recorded organizer terms, not a new confirmation that the award remains available. Verify them with the organizer before committing a team or submitting a claim.

| Topic | Recorded condition / action |
| --- | --- |
| Eligible participants | Current Hack Clubbers, alumni, teen contractors and staff are included in the announcement. Confirm the actual team's current eligibility. |
| Individual or team | Either may enter. A team needs one submission lead responsible for communicating the final payout split. Record the agreed split before submission. |
| Existing contractors | Bounty work is outside the existing paid contract; counting it as contract hours requires an explicit exception from the bounty organizer. |
| Hack Club staff | The archived terms give the full US$10,000 for work wholly outside the normal workday, and US$5,000 when pursued during the workday. Confirm which case applies. |
| YSWS incentives | A follow-up proposes allowing YSWS participation while deducting the total YSWS value received by all team members from a winning bounty. Valuation uses the program's cost per hour in the Unified DB, including in-person programs/events, and may exceed the value a participant expects. Obtain confirmation of this deduction and valuation rule before relying on a payout estimate. |
| Acceptance and timing | All eleven requirements plus real program adoption/accepted DB records apply; archived replies describe a first-to-qualify race without a calendar deadline. The separate weighted-project and accepted-hour targets remain independent. |

The [original announcement](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029) also describes a historical Hackatime bill of US$213/month and the organizer's estimated US$55/month effective resource cost. Its reference server had 32 CPU cores, 192 GB RAM and 4 TB storage; the cited hour used about 10% CPU, 65 GB RAM, 1 TB storage, 1 MB/s network and 60 MB/s disk reads. These are archived comparison figures from the linked announcement, **not Parallax measurements or current hosting quotes**. They cannot substitute for the measured capacity and complete-cost procedure in section 12.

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
| 5. Central service | Accounts and public profile handles; separately opted-in project aggregates; projects, Git, live updates, pairing and device management | Deployed same-origin service and real connected-client smoke test |
| 6. Privacy | Keyed opaque file/project identities before sealing; local-only name map; strict metadata allowlist; private project defaults; explicit labels and preview/submit/revoke; export/deletion/retention | Pilot consent and privacy usability feedback |
| 7. Harness coverage | Preserve existing parsers; documented adapter contract/capabilities/version handling; fixture requirements | Verify the pilot's first two high-usage tools and subsequent supported versions |
| 8. Platforms/lightweight | Root CI matrix, packaging, signed-update configuration, diagnostics and benchmark harness | Physical Windows/macOS/Linux smoke tests and low-spec CPU/RAM/disk/battery results |
| 9. Trustworthy | Union across devices/projects, agent-only excluded, deterministic replay, idempotent recovery, suspicious evidence explicitly labelled | Independent reviewers validate submitted hours and acceptable error thresholds |
| 10. Auditability | Immutable project/range packet; digest, rule version, timeline, gaps, Git metadata; authorized reviewer only; audit trail | Independent reviewer can assess pilot packets without broad routine-log access |
| 11. Hosting cap | Batch limits, indexed bounded reads, retention, reproducible load runner, backup/recovery and cost worksheet | Measured representative load and current all-in costs at or below $500/month |

Target workload: 15,488 monthly active users and 109,759 logged hours/month. Installs, locally logged events, rejected submissions and unconfirmed database records do not count as accepted bounty progress.

## 4. Architecture and ownership

Keep Rust/Axum/PostgreSQL as the server and Rust as the local capture/replay core. Keep Astro + React for the product UI, consistent with the recorded owner decision. Do not resurrect the obsolete Python/Svelte prototype architecture.

Data flow:

1. Platform and harness adapters emit typed, content-free observations locally. Before sealing, the recorder replaces file paths and project identities with keyed opaque IDs; a private friendly-name map remains on that installation.
2. The local recorder seals an append-only hash chain and buffers offline. A persisted privacy upload floor prevents a fresh-account migration, reset or retry from uploading intentionally skipped old history.
3. Authenticated bounded batches upload to the server; validation occurs before persistence.
4. The existing versioned credit engine computes candidate human intervals. Global carving assigns overlapping human intervals once.
5. Shared accounting partitions human, agent and observed coverage. The app, evidence packets and replay use the same definitions.
6. Routine data remains owner-private. User-selected public aggregates are a separate projection.
7. The owner can explicitly save a project label/GitHub repository URL, previews an immutable project/date snapshot including only that saved metadata, then submits that exact digest to a selected reviewer/program.
8. Review decisions and external acceptance records are separate from observations and computed totals.

A hash chain establishes internal consistency, not that a user or device told the truth. Do not describe client-supplied events as tamper-proof evidence.

### Repository map

| Path | Purpose |
| --- | --- |
| `plan.md` | This living scope, decisions, acceptance gates and progress |
| `parallax-kairos/crates/core/src/accounting.rs`, `credit/` | Shared disjoint buckets, observation policy, deterministic carving and versioned credit |
| `parallax-kairos/crates/core/src/privacy.rs`, `pairing.rs`, `upload.rs` | Keyed file/project identities, private local labels, fresh-device migration and persistent upload floor |
| `parallax-kairos/crates/core/src/sources/`, `crates/agent/src/` | Passive platform/harness capture, local relay/API, sealing/upload, tray and diagnostics |
| `parallax-kairos/crates/cli/src/report.rs`, `account.rs` | Local replay/report, `parallax projects`, account connection and `login --from-now` |
| `parallax-kairos/crates/server/src/accounting.rs`, `api/app.rs` | Globally carved owner history, ranges, timeline, project detail and app contract |
| `parallax-kairos/crates/server/src/metadata.rs`, `wakatime.rs`, `api/events.rs` | Strict routine event and legacy-heartbeat boundaries, authenticated sealed ingestion |
| `parallax-kairos/crates/server/src/evidence.rs`, `project_settings.rs`, `retention.rs` | Scoped packets/review/acceptance ledger, explicit project metadata and bounded retention |
| `parallax-kairos/crates/server/src/api/read.rs`, `web/`, `security.rs` | Whole-day public projection, legacy access restrictions, export/deletion, same-origin and session protections |
| `parallax-kairos/crates/server/migrations/0011_consent.sql` | Retention settings, packets/decisions/acceptance revisions and private project defaults |
| `parallax-kairos/crates/server/migrations/0012_project_labels.sql` | Explicit label and metadata-save provenance; legacy inferred URLs are not packet consent |
| `parallax-kairos/crates/server/migrations/0013_retention_checkpoints.sql` | One derived boundary focus state per device |
| `site/src/app/api.ts`, `http.ts`, `analytics.ts`, `types.ts` | Real API mapping, request/error handling, ranges/filtering and explicit unknown dimensions |
| `site/src/app/DashboardPage.tsx`, `DayView.tsx`, `TrendsView.tsx`, `ProjectsView.tsx`, `ToolsView.tsx`, `HabitsView.tsx` | Live personal analytics and consistent bucket/filter views |
| `site/src/app/EvidencePage.tsx`, `PrivacyPage.tsx`, `SetupPage.tsx`, `ComputersPage.tsx` | Preview/submission/review/ledger, retention controls, onboarding and connected devices |
| `site/src/app/ProjectIdentity.tsx`, `ProjectSettings.tsx`, `ProjectPage.tsx` | Stable IDs with explicit display labels, project consent and detail |
| `site/tests/`, `parallax-kairos/crates/server/tests/` | Data/HTTP/browser checks, real HTTP/PostgreSQL browser smoke and authorization/accounting regressions |
| `site/src/content/docs/docs` | User-facing installation, privacy, counting, limitations and adapters |
| `.github/workflows` | Active pull-request CI and controlled release builds |
| `scripts`, `deploy`, `docs` | Repeatable verification, operations, pilot and submission material |

### Operating and release documentation map

| Document/tool | Decision or action it supports |
| --- | --- |
| `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `LICENSE` | Build orientation, contribution/review process, private vulnerability reporting and AGPLv3 declaration |
| `docs/development.md` | Local PostgreSQL/server/Astro origins, mock-auth limits, tests and legacy migration |
| `docs/data-map.md`, site privacy/install/WakaTime/commands pages | Every data boundary, owner controls, retention exceptions and supported editor setup |
| `docs/adapters.md` | Actual `Source` interface, privacy transformation, incremental parser/recovery fixtures and capability matrix |
| `docs/operations.md`, `deploy/` | Same-origin HCA deployment, private DB network, monitoring, backup/restore, incidents and rollback |
| `docs/capacity.md`, `docs/cost-input.example.json`, `scripts/load.py`, `scripts/cost.py` | Authorized bounded load exercise and complete price assumptions; unknown prices cannot produce a budget pass |
| `scripts/database.py`, `scripts/check-database-recovery.py` | Checksummed custom-format dump and empty-target restore; synthetic recovery proof |
| `docs/release.md`, `scripts/package-client.py`, `scripts/footprint.py` | Native artifact/version/signature verification and physical-machine measurements still to obtain |
| `docs/licenses.md`, `scripts/license_inventory.py` | Dependency declaration inventory, notices and corresponding-source release review |
| `docs/pilot.md`, `docs/submission.md` | Consent, labeled-session evaluation, organizer questions, staged adoption and acceptance reconciliation |
| `docs/verification-2026-11-28.md` | Complete integrated and component results, reproduction commands and explicit limits |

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

The implemented revision is `accounting-v1` with coverage policy `present-lookback-60s-v1`, layered over credit-v8. Presence contributes only its bounded one-minute observation window; H/A also imply coverage. Global human priority is typing, editing, terminal, testing, reading, bridge, then trip, with stable device/project tie breaks. An open agent turn has a bounded expiry under the existing credit rule; it does not authorize indefinite unattended human credit. Device/project filters operate after global carving.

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

## 6. Implemented app/API contract

All owner app JSON responses use `Cache-Control: no-store`; missing authentication is an explicit error, not a sample-data fallback. Browser mutations require the owner's session, CSRF token and same-origin checks. Device/program/editor credentials have separate scopes. Possession of a program key never makes a program the owner of routine history.

Existing `counted_s` and inclusive `agent_s` fields remain compatible. The shared bucket object is:

```json
{
  "human_only_s": 50,
  "human_agent_s": 50,
  "agent_only_s": 50,
  "unknown_s": 0,
  "observed_s": 150
}
```

### Endpoint, authorization and input table

`ID` below is an opaque server identifier; `project` is the canonical opaque project ID, never the display label. Every cookie-authenticated mutation includes `csrf` in addition to the listed fields.

| Endpoint | Authorization | Input and resulting scope |
| --- | --- | --- |
| `GET /api/app/me` | Owner session | Account handle/display fields, timezone, role, public-presence setting and CSRF token |
| `GET /api/app/dashboard` | Owner session | Optional `start_date`, `end_date` (`YYYY-MM-DD`), `project`, `device_id`; up to 366 ordered calendar dates, no future ending date; owner-only device/project filter; history, Today data, disjoint buckets, devices, rules, `project_labels` and available range |
| `GET /api/app/project` | Owner session | `name` is a stable project ID; optional dates/device; canonical detail, optional `display_name`, saved repository URL, history, buckets and Git summary |
| `GET /api/app/project-settings` | Owner session | `project`; returns `{project,display_name,repo_url,hidden}` for the canonical owned project |
| `POST /api/app/project-settings` | Owner session + CSRF | `{project,display_name,repo_url,hidden}`; optional label <=80 Unicode characters/no controls; optional exact GitHub HTTPS owner/repository URL, no credentials/query/fragment; explicit save provenance and alias-wide visibility |
| `GET /api/app/privacy` | Owner session | Actual horizon, allowed choices, retained cutoff, replay-context disclosure and separate packet/backup policies |
| `POST /api/app/privacy` | Owner session + CSRF | `{retention_days}` in `30,90,180,365`; transactionally prunes and reports the effective irreversible cutoff |
| `GET /api/app/evidence` | Owner session; staff role for `inbox=true` | Owner packet list or only that reviewer's active assigned inbox; at most 100 entries with truncation metadata |
| `POST /api/app/evidence/preview` | Owner session + CSRF | `{project,start,end,reviewer_username,program_slug}`; finite positive UTC seconds, past ordered range <=92 days, one owned canonical project, within retained history, at least one valid recipient |
| `GET /api/app/evidence/ID` | Owner, or assigned staff reviewer with live submitted grant | Exact snapshot and digest; unrelated accounts/staff receive not-found rather than packet contents |
| `POST /api/app/evidence/ID/submit` | Owner session + CSRF | `{expected_hash}`; approves exactly the stored draft digest and starts a 30-day access grant |
| `POST /api/app/evidence/ID/revoke` | Owner session + CSRF | Revokes future recipient access immediately; cannot recall downloaded copies |
| `POST /api/app/evidence/ID/decision` | Assigned reviewer session + CSRF, live submitted grant | `{decision,reason,supported_seconds}`; decision is `accepted`, `rejected` or `needs_changes`; nonblank reason <=2,000 bytes; optional finite supported seconds between zero and the submitted claim |
| `POST /api/app/evidence/ID/acceptance` | Assigned reviewer session + CSRF, live submitted program packet | `{external_record_id,status,weighted_projects,accepted_seconds,confirmation_source,expected_revision}`; exact external record, HTTPS source, bounds and revision checks below |
| `GET /api/app/acceptance` | Owner session; admin for `scope=service` | Account or audited service totals; only latest confirmed revisions contribute; explicit completeness/counting-rule disclaimers |
| `GET /api/v1/evidence/ID` | Bearer program key matching the live submitted grant | Only the granted packet; key possession cannot read unrelated owner activity |
| `POST /api/v1/evidence/ID/decision` and `/acceptance` | Matching program key + live grant | Same validated decision/acceptance body; bearer authentication replaces browser CSRF |
| `POST /api/v1/device/start`, `/poll`, `/exchange` | Bounded device-pairing challenge; owner approves in browser | Start/poll/exchange the one-use pairing flow; 4 KiB body limits; not an unauthenticated grant of user data |
| `GET /api/v1/device/me`; `POST /api/v1/device/logout` | Device bearer credential | Inspect or revoke only the paired device |
| `POST /api/v1/events` | Device bearer credential | `{events:[...]}`; bounded 8 MiB sealed batches; typed versioned allowlist, opaque file/project IDs, hash continuity, clock/size/count checks before persistence |
| `GET /me/live` | Owner session | SSE invalidation notifications for the owner's UI; no broadcast of routine event bodies |
| `/settings/export`, `/settings/delete`, `/settings/devices/*` | Owner session; CSRF for mutations and configured delete gate | Export, explicit account removal, rename/revoke devices; existing server-rendered controls remain available |
| `/@USERNAME`, legacy `/api/v1/users/USERNAME/...`, leaderboards | Public presence/visible-project projection; owner editor key can read its own allowed details | Whole-day aggregate windows for nonowners; hidden/alias projects excluded; no precise heartbeat chronology, private names/avatar/identities or broad program access |
| Legacy `/api/.../users/current/heartbeats[.bulk]` | Owner editor credential | Only constrained metadata with opaque `file:v1:` entity and optional `project:v1:` project; no raw names/paths/branches/unsupported fields; vanilla plugins must use the local relay |
| `/review/*`, `/admin/*` | Explicit authorized role; CSRF for mutations | Legacy review cannot bypass packet consent; narrowly authorized admin investigations and service ledger access remain audited |

The executable routing table is `crates/server/src/lib.rs` and the legacy read router is `api/read.rs`. Normal browser bodies are bounded to 16 KiB, program/API bodies to 2 MiB, and events explicitly to 8 MiB; the human-readable notes form has its own encoded-text allowance. Responses distinguish malformed input, unauthenticated access, denied/not-found resources and revision conflicts. Do not embed tokens in logs or issue reports.

### History, identity and live UI

- A default dashboard read supplies up to 366 calendar dates of history for the year calendar, clipped to retained availability. The compact default summary/timeline can cover a shorter display window; the explicit `range` and `available_from` distinguish requested and retained coverage.
- Each hourly history entry includes date/hour, stable project identity, class, counted/agent/overlap fields and the actually available language/editor/OS dimensions. Missing dimensions remain unreported, rather than guessed from a project name or model.
- Account timezone controls day boundaries. Date validation, inclusive calendar choices and actual UTC interval clipping handle DST and current-day partial intervals.
- Canonical project IDs remain unchanged in links, filters, aliases, event attribution and evidence. The owner-only `project_labels` map and project `display_name` are presentation data. A label is uploaded only by an explicit settings save; the local name map is never automatically sent.
- SSE coalesces invalidations and reconnects; bounded polling and stale/error/loading states support unavailable live connections. Requests/listeners are cancelled on navigation.
- Sample mode is visibly requested. Failed real API calls never masquerade as sample success or fabricated zero history.

### Implemented product surfaces

Today shows counted work, human-only/overlap/agent-only/unknown buckets, input/timeline context and projects. Trends, Projects, Tools and Habits use real history, custom ranges, multi-select filters, hourly/day/week views, calendar and comparisons. Project pages show stable identity plus explicit labels/repository settings and sharing controls. Setup explains installation, pairing and first-data validation; Computers shows connected-device state and links to owner management. Privacy exposes retention, export and deletion paths. Evidence supports exact preview, recipient selection, submission, revocation, assigned inbox, review reductions and separate acceptance/ledger views.

These flows preserve the existing dark dashboard design, responsive tables and keyboard-labelled controls. Browser fixtures cover desktop/mobile interactions; real capture accuracy and physical accessibility/usability require the external pilot. Profile presence, public aggregate sharing and packet submission are separate choices.

## 7. Implemented privacy, evidence and review boundaries

### Routine collection and identity

The recorder uses a private random per-install secret to transform every captured file-path field into `file:v1:<64 hex>` and every project identity/alias into `project:v1:<64 hex>` **before sealing**. These are keyed identities, not dictionary-guessable plain hashes of names. Equality within an installation remains observable. Different installations can produce different IDs for the same project; owners can deliberately merge aliases rather than relying on global identity correlation.

Friendly project names remain in the private local `private-project-names-v1` map. `parallax projects [--json]` shows that map locally and uploads nothing. File permissions/type checks protect the map/key; it is still sensitive local data. An opaque event chain does not make timing or repeated work anonymous.

The central schema permits only defined metadata: finite timestamps; known event/version/kind fields; bounded tool/model/session/capability strings; booleans/input masks; counts; safe Git IDs; opaque file/project IDs and constrained nested structures. Raw relative paths are **not** permitted merely because they are relative. Raw project names/branch names and arbitrary nested fields cannot use another ingest path to bypass the boundary. Validation runs before persistence; an invalid sealed event is rejected rather than stripped/resealed.

No routine prompt/reply/source text, screenshots, keystroke characters, window titles, full browsing URLs or command output is retained/uploaded as tracking data. Existing third-party harness logs may be read locally to derive allowed metadata; those logs may themselves contain sensitive content and are not uploaded wholesale. Numeric counts and a consistent chain do not prove that a source is truthful or that a person learned.

### Existing installations and the permanent upload floor

`parallax login --from-now --server URL` revokes the previous device, retains the sealed old local log, saves a fresh upload boundary and pairs a new device without sending old history. The exact boundary survives interrupted/lengthy browser sign-in. A failed revocation leaves the old account/cursor unchanged so the user can resolve the connection and retry.

The privacy boundary is persisted separately as `upload-privacy-floor.json`. Normal cursor reload, a server asking for earlier history, account reset/reconnect and upload mismatch recovery are clamped at or after this floor. A corrupt boundary fails closed; it must never silently reopen skipped raw history. Existing sealed chains are not rewritten. Previously uploaded history requires separate server retention/deletion actions; changing a local floor does not erase the server or operator backups.

### WakaTime/Hackatime boundary

The supported editor integration points plugins to the **local** agent relay, normally `http://127.0.0.1:24816/wakatime/v1`. `parallax install` configures it unless `--keep-wakatime`; `parallax wakatime on|off` explicitly controls it. The agent protects identifiers before sealing its routine events.

Direct vanilla WakaTime upload to the hosted Parallax server is unsupported. The compatibility endpoints reject raw entity paths, raw project names, branch/unsupported fields and malformed types. Their accepted shape uses only `time`, opaque `entity`, optional opaque `project`, bounded language/category/AI-session metadata, `is_write` and supported `type`; bulk is bounded to 5,000 entries. Invalid entries return `invalid_metadata` with local-relay guidance. This is an intentional privacy boundary, not a claim of transparent vanilla server compatibility.

An existing user-chosen third-party WakaTime/Hackatime forwarding destination is separate. It may receive the original heartbeat under its own policy; local-only Parallax use does not automatically disable that other service. Document and preserve the user's choice, and restore editor settings correctly on disable/uninstall.

### Explicit project metadata and publication

Project label and repository URL are optional owner-entered data. The API accepts at most 80 control-free label characters and a GitHub HTTPS owner/repository link with no credentials/query/fragment; it never fetches the URL. Empty/null fields clear stored values. An explicit save records `metadata_saved_at`; inherited automatically inferred repository links are not treated as packet consent.

New projects default hidden. Migration 0011 also makes previously imported projects hidden because old visibility did not record the new explicit publication choice. Profile-handle presence is separate from sharing project aggregates. Visibility covers the entire canonical alias group, invalidates leaderboard caches and is checked on public paths.

Nonowner public stats round requested windows to whole UTC-day boundaries, preventing arbitrary narrow-window queries from reconstructing a work schedule. Project details remove first/last/most-recent heartbeat times and raw heartbeat counts/language details where they would reveal chronology. Public profiles do not expose email/Slack identity mappings, avatars/display names, raw event bodies or precise activity streams. Public totals still reveal the aggregates the owner chose to publish; this is not an anonymity guarantee.

### Immutable evidence lifecycle

1. The owner chooses one canonical owned project, a past retained range of at most 92 days and at least one intended recipient: another account with reviewer/admin role, a program, or both.
2. A repeatable-read transaction and user lock construct the draft from shared accounting. Bounds are at most 100 active draft/submitted packets, 10,000 timeline segments, a 2 MiB serialized snapshot and 1,000 Git summary entries with truncation explicitly reported.
3. The snapshot freezes owner handle, stable project ID, selected dates, accounting/rule/coverage versions, segments/buckets, counted claim, caveats, Git summary and `project_metadata:{display_name,repo_url}` from that project's **explicitly saved** settings. It contains no unrelated project data, local name map or routine event bodies.
4. The draft initially expires after **7 days**. The owner previews the exact stored fields/digest. No recipient can use a draft as a grant.
5. Submission requires the owner's CSRF and exact `expected_hash`, then starts a **30-day** grant from submission. Repeated valid submission is idempotent. The recorded snapshot is unchanged by subsequent events, recalculation, labels, URLs or review decisions.
6. Only the owner or explicitly assigned reviewer/program may access the packet; recipient access additionally requires submitted status and an unexpired grant. Staff role alone and unrelated program keys are insufficient. A reviewer cannot be the submitting owner.
7. Revocation denies future recipient access immediately. Expired/revoked access remains denied even before a cleanup job updates stored status. Downloads already made cannot be recalled.
8. Assigned reviewers/programs append `accepted`, `rejected` or `needs_changes` with a reason and optional `supported_seconds` from zero up to the submitted claim. A reduction is stored independently; it does not rewrite observed/computed time. Reviewer-supported seconds and externally accepted seconds remain separate values.
9. Scheduled cleanup removes snapshot content **60 days after its expiry timestamp**. Revocation is immediate access removal, not a claim of immediate content/backup erasure. Packet metadata, digests, decision/acceptance records have their disclosed separate lifecycle; account deletion removes the owner's linked live records.

Views, preview, submit, revoke, decisions, acceptance and privileged investigations are audited. Response IDs are opaque, unknown/unrelated resources use bounded failure semantics, and cookie mutations require CSRF/same-origin validation.

### Legacy access and staff roles

Generic program-key reads receive only the same explicit public projection available to other nonowners. Program access to private evidence uses the submitted packet grant. Identity lookup by email/Slack ID is consent-scoped; a program key cannot enumerate the whole account directory. Legacy raw span/heartbeat reads and review pages cannot create a back door around the packet boundary. Administrative maintenance or an authorized investigation is separately restricted and audited, not described as routine reviewer consent.

### Retention, export and deletion

The production Compose preset and documented local startup explicitly enable `PARALLAX_SELF_DELETE=1`. The existing account deletion endpoint requires the owner session, same-origin/CSRF checks and exact username confirmation. Alternative operators must enable the flag to provide the advertised self-service flow; deletion still has the disclosed local-copy, backup and moderation-record limits.

| Data | Effective retention/removal behavior |
| --- | --- |
| Visible activity | Owner chooses 30/90/180/365 calendar days; default 365. Cutoff advances monotonically and increasing the setting cannot recover deleted history |
| Raw replay context | Up to 48 hours immediately before the visible cutoff: disclosed **N+2-day raw upper bound** |
| Derived focus state | At most one checkpoint per device at the raw cutoff, containing coarse focus class and opaque project. Original expired event/time/hash are removed; the synthetic checkpoint time is the boundary |
| Spans, day/tool rollups, heartbeats and Git summaries | Pruned/clipped to retained availability; replay and tool rebuilds must not resurrect old summaries or discard retained boundary credit |
| Device chain cursor/count/head/anchor | Preserved for future upload continuity; trimming events is not a chain reset |
| Local sealed logs/key/name map | Separate local lifecycle; server retention, pause and exclusions do not erase old local material |
| Draft/submitted packet content | 7-day draft expiry; submitted 30-day grant; snapshot content cleanup 60 days after expiry; revocation immediately blocks recipient access |
| Acceptance revisions | Retained as disclosed until account deletion; corrections append revisions rather than altering prior evidence |
| Account export | Includes retained activity, project labels/provenance, derived checkpoint, packets/decisions and acceptance history; never implies expired input is recoverable |
| Account deletion | Removes ordinary live account activity and linked evidence; routine deletion does not create a departed-account record |
| Moderation exception | Previously moderated/banned accounts can retain the disclosed minimal HCA subject/trust/staff-note record in `departed`; audit detail is scrubbed according to the deletion implementation |
| Backups | Operator expiry policy governs copies; the runbook proposes 30 days but the scripts do not enforce a storage lifecycle. Restore must replay later deletion/revocation actions before reopening traffic |

Retention updates lock devices before the user, matching ingestion ordering, and preserve acknowledged chain cursors. Background cleanup batches due accounts and invalidates public caches. API cutoff disclosure, boundary replay tests and transactional trimming make missing history explicit. Production operators must publish their real backup expiry and monitor failed cleanup; synthetic tests cannot establish production policy compliance.

## 8. Implemented accepted-project ledger and external limits

The ledger records externally attested facts supplied by an authorized reviewer/program. It does **not** connect to or independently verify the Unified Projects DB, and it does not invent an official ingestion API.

Every acceptance revision carries packet/canonical project, program, external record ID, status, weighted-project value, accepted seconds, confirming actor/key, timestamp, HTTPS confirmation source and expected revision. The submitted packet must name a program and the caller must have that packet's live reviewer/program grant.

- Status is `confirmed`, `unverified` or `rejected`; only latest **confirmed** revisions contribute. A zero in this service is not proof of zero accepted work elsewhere.
- External record IDs are nonempty, control-free and at most 200 bytes. They are globally unique across programs/packets; a packet has one external record. Corrections append a revision, check `expected_revision`, and reject stale/racing/cross-packet reuse.
- Weight must be finite, nonnegative and <=1e9; accepted seconds finite, nonnegative and no greater than the immutable submitted claim (floating tolerance 1e-6). A confirmation source is a bounded HTTPS URL without credentials. The server does not fetch that URL or certify its truth.
- Submitted claim, reviewer's optional supported seconds and externally accepted seconds are three distinct records. A reviewer decision alone does not imply Unified DB acceptance; reductions never mutate the packet. Any disagreement requires documented reviewer/program reconciliation.
- Account scope shows only the owner's records. `scope=service` requires admin and an audit entry. The latest 1,000 record rows can be truncated while totals are computed over all matching confirmed records; the response says so.
- The API labels its coverage `confirmed_records_in_this_service_only`, its official counting-rule status `unverified`, and independently displays **1,000 weighted projects** and **10,000 accepted hours**. No conversion is assumed.
- Revocation/expiry closes evidence access independently of a historical acceptance record. Corrections that require renewed access need a new valid consent flow; do not bypass an expired grant for convenience.
- Export and the pilot reconciliation table preserve confirmation source/date, corrections and completeness. External officials must validate the submitted records, counting policy and totals before they become bounty evidence.

## 9. Harnesses, desktop reliability and productive struggle

Preserve existing adapters for Claude Code, Codex, Cursor, Copilot, Gemini, opencode, Cline/Roo/Kilo, Qwen, Pi, Hermes, Amp and other included readers. A parser file is not certification of current tool support.

Document the adapter interface, event schema, source version/capabilities, local-only parsing, fixture requirements and failure behavior. New versions must fail visibly/conservatively when unsupported. Choose the first two pilot harnesses based on actual pilot usage; no model vendor gets a scoring advantage.

Test desktop transitions: very short burst; rapid projects; idle; screen lock; sleep/wake; crash/restart; no foreground backend; Wayland restrictions; multiple devices; offline queue/resync; revoked device; malformed events; very large log; clock rollback/future skew; editor relay preservation; uninstall.

The struggle prototype's placeholder constants and incomplete E3/P1/P2 rules remain labelled experimental. Do not treat prompt count, token usage, code volume, complexity or expensive model access as learning/effort. CJK/no-space languages, reading without input, mouse-only activity, long prompts, automatic edits and bridge gaps are calibration risks to measure. If adding any rule, preserve versioned replay and add its counterexamples before enabling it.

## 10. Delivery sequence, commits and PR boundaries

The initial plan was committed before source implementation. Work was divided into focused commits on branches, then assembled on the final `feat/parallax-integration` review branch; no main merge is part of this task. PRs are reviewable dependencies, not a claim of production release.

| Batch | Scope and review location | Delivery state |
| --- | --- | --- |
| Plan | [PR #2](https://github.com/jeremy341/Parallax/pull/2); initial commit `8aa8705` | Initial plan committed first; this final update records implemented semantics and remaining gates |
| Accounting/API | [PR #3](https://github.com/jeremy341/Parallax/pull/3) | Shared interval accounting, global carving/replay, real history/ranges/overlap and matching Today/project detail implemented |
| Consent/privacy/project settings | [PR #4](https://github.com/jeremy341/Parallax/pull/4) | Metadata privacy, migration/floor, scoped evidence/review/acceptance, retention/checkpoint, legacy boundaries and explicit project labels implemented; backend precedes consuming frontend |
| Product flows | [PR #5](https://github.com/jeremy341/Parallax/pull/5) | Live dashboard, ranges/filters, unknowns, setup/devices, labels, evidence/reviewer/ledger and privacy controls implemented |
| Release/operations | [PR #6](https://github.com/jeremy341/Parallax/pull/6) | Root CI, license/readme/security, same-origin deployment, package/recovery/load/cost tooling and pilot/release/submission docs implemented |
| Integration follow-up | [PR #7](https://github.com/jeremy341/Parallax/pull/7) | Combined regression gate and same-origin real HTTP flow, configuration fixes, evidence ledger and this plan update |

All six review PRs (#2–#7) are published in the dependency order above. No PR is merged or configured for auto-merge. The final branch contains the complete proposed tracker; main remains at the audited baseline. Component development commits include `6570b8e`, `c8df0db`, `b79d1b4` (operations/docs), `fe744a9` (explicit project metadata/packet context) and `279af72` (final privacy docs and component verification). Cherry-picking/rebasing can give integrated commits different hashes; the final PR head is the review source of truth. Local worktree integration merges are not independent shipped features.

Use descriptive commits explaining the concrete problem, resulting behavior and relevant test evidence. Preserve upstream notices and chart licenses. Keep raw private source discussions, credentials, participant material, builds and backups out of source control. Continue regular branch commits for remaining integration fixes; do not merge, auto-merge or push to main.

## 11. Verification strategy and observed results

### Integrated gate recorded on 2026-11-28 (Asia/Kolkata)

| Gate | Observed result | Meaning and limit |
| --- | --- | --- |
| Rust workspace with PostgreSQL 17 | **37 suites; 878 passed; 0 failed; 14 ignored** using `cargo test --locked --workspace -- --test-threads=4` | Integrated code/replay/DB/authorization tests passed. Ignored existing external/platform checks remain unverified, not passing |
| Clean frontend dependency install and type check | `npm ci`; `npm run check` passed | Check runs `astro sync && tsc --noEmit` so generated Astro types exist after a clean install |
| Frontend data/HTTP tests | **7 passed** | Mapping/filtering/request-error behavior; not real-participant accuracy |
| Production site build | **26 pages built** | Build output exists; not a public deployment |
| Chromium desktop/mobile fixture smoke | Passed | Live-contract UI interactions, responsive paths and error/empty states using synthetic fixture responses; separate from the real server flow |
| Operations suite | **10 Python tests passed**; workflow/Compose YAML and entrypoint shell syntax passed | Script behavior/config parsing. Local Docker execution is unavailable, so no container-runtime pass is implied |
| Real HTTP + PostgreSQL + Chromium flow | **Passed** | Actual PostgreSQL 17, Rust server, built Astro and Chromium; 14 sealed synthetic events; owner/reviewer sessions; explicit project metadata, preview/submit, independent 36-second review, immutable digest and immediate revocation. The harness sends sealed JSON bytes verbatim |
| Component backup/package/fixture/license tools | Passed within their recorded scope | Details in `docs/verification-2026-11-28.md`; synthetic restore and throwaway signatures do not establish production readiness |

The final integrated local results are recorded in the dated verification report. Remote checks are reported independently from their actual GitHub outcomes. The table reports local execution evidence, not an assertion that remote GitHub Actions or physical platform tests have already completed.

### Reproducible development commands

Use a disposable localhost PostgreSQL 17 cluster and isolated test schemas; never point tests at production. Recovery/live smoke additionally create uniquely named temporary databases and require that permission. The developer/operator supplies `PARALLAX_TEST_DATABASE_URL` securely. Migrations should be exercised from empty state and repeated for migration bookkeeping.

```sh
cd parallax-kairos
cargo test --locked --workspace -- --test-threads=4
cargo build --locked -p parallax-server
cargo build --locked -p parallax-core --example load_fixture
cd ../site
npm ci
npm run check
npm test
npm run build
npx playwright install --with-deps chromium
npm run test:browser
# With PARALLAX_TEST_DATABASE_URL, PARALLAX_TEST_SERVER_BIN and
# PARALLAX_TEST_FIXTURE_BIN pointing to this disposable cluster/built binaries:
npm run test:live
cd ..
python3 -m unittest discover -s scripts/tests -v
python3 scripts/check-database-recovery.py
sh -n deploy/entrypoint.sh
```

`PARALLAX_TEST_SERVER_BIN` is the absolute built `parallax-server` executable; `PARALLAX_TEST_FIXTURE_BIN` is the absolute `load_fixture` example. The live harness starts its own synthetic mock-auth service/proxy and temporary DB, then cleans up. It must send fixture bytes without JSON normalization because those bytes include the sealed representation. It does not contact real HCA or create real bounty progress. Browser fixture and real server checks must be reported separately.

Formatting is scoped to changed Rust files. The inherited repository is not globally formatted uniformly; an unrelated `cargo fmt --all` rewrite is not a release gate or a reason to modify untouched upstream files. Keep ignored hardware/external checks visible with reasons.

### Required regression evidence already represented in the suite

- H=[0,100), A=[50,150) gives human-only 50, overlap 50, agent-only 50, counted 100; observed union and exclusive bucket sums reconcile.
- Empty history; agent-only session; unknown bounded coverage; short human burst; parallel projects/devices; overlapping agents; global carve before project/device filters.
- Aliases, switches, DST/local midnight, current-clock clipping, duplicate/retry/split/offline batches and deterministic replay.
- App history, Today timeline, per-project totals and packet claims agree with accounting; absent telemetry is not fabricated.
- Wrong user/reviewer/program cannot read or mutate a packet; stale digest, expiry/revocation and repeated submit are enforced transactionally.
- Raw path/project/content/nested fields fail before persistence, including direct legacy heartbeats; keyed local map stays local; corrupt floor/retry/server reset cannot reopen old uploads.
- Legacy program/staff routes cannot bypass consent, public ranges cannot query arbitrary narrow windows, hidden aliases remain hidden and owner labels do not alter identity.
- Explicit project metadata captures once; inferred legacy repository links are excluded; later edits leave preview snapshot/digest unchanged.
- Supported-time reductions, external record deduplication, status changes, corrections, optimistic revisions, separate targets and scoped service ledger access.
- Retention preserves upload cursor and boundary focus, clips spans/tool rollups and prevents old-data resurrection; export/deletion include new records and disclosed exceptions.
- Empty/error/loading/offline UI, invalid custom dates, explicit demo mode, keyboard labels, mobile overflow, live refresh cleanup and same-origin handling.

### Real HTTP scenario and transport lesson

The passing live harness creates disposable accounts, signs in through a same-origin browser, pairs/approves a device, generates and uploads 14 sealed synthetic events, reads real dashboard/project JSON, saves explicit project metadata, previews/submits a packet, denies reviewer access before submission, records an independent 36-second supported-time assessment, verifies the immutable digest, and denies recipient access immediately after owner revocation. Separate PostgreSQL tests cover acceptance/retention, and synthetic browser fixtures exercise the retention UI and ledger empty state. No external acceptance record or participant activity is created by the live smoke test. Uploading an unchanged event object semantically is insufficient if serialization changes the sealed bytes; test and production replay must preserve the original sealed representation.

## 12. Release, hosting and operations

- Implemented active root pull-request CI for the Rust workspace with PostgreSQL 17 and frontend type/data/build/browser checks.
- Implemented Linux x86-64, Windows x86-64, macOS ARM64 and macOS x86-64 client build/package jobs. Artifacts include native target/version and verified test signatures; production OS signing/notarization and physical recording remain external gates.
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

## 14. Continuing risk register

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

## 15. Progress, evidence and completion ledger

The initial plan preceded implementation. Status vocabulary separates **implemented**, **verified in the stated environment**, **pending external evidence**, and **pending final integration**. A requirement stays open when its evidence requires real people, physical devices, a deployed service or official records.

| Item | Current status | Evidence / remaining action |
| --- | --- | --- |
| Checklist/source archive, baseline audit and plan-first commit | Verified | Section 1 source links; baseline `0a144a6`; initial plan `8aa8705`; PR #2 |
| Core accounting, replay and real app API | Implemented; integrated Rust/DB gate passed | PR #3; `core/accounting.rs`, server `accounting.rs`, `api/app.rs`, accounting/app tests |
| Keyed file/project capture, local name map and persistent fresh-upload floor | Implemented; integrated Rust gate passed | Core privacy/pairing/upload and agent upload tests; migration instructions in data map/install docs |
| Scoped privacy/evidence/review/accepted ledger | Implemented; integrated Rust/DB gate passed | PR #4; consent/project-settings tests; original component counts recorded separately |
| Retention, derived focus checkpoint and deletion/export | Implemented; integrated Rust/DB gate passed | Migrations 0011–0013; retention boundary tests; explicit N+2/checkpoint disclosure |
| Project labels, public projection and legacy access restrictions | Implemented; integrated Rust/DB gate passed | Owner settings/metadata provenance; alias/public/legacy route regressions |
| Live personal analytics and product flows | Implemented; type/data/build and desktop/mobile fixture gates passed | [PR #5](https://github.com/jeremy341/Parallax/pull/5); 7 Node tests, 26-page build and passing actual-server/browser flow |
| Root CI, platform packaging, deployment and operating docs | Implemented; script/static checks passed | [PR #6](https://github.com/jeremy341/Parallax/pull/6); 10 Python tests and parsed configs; GitHub Actions started, with final remote results recorded separately |
| Synthetic backup/restore and client package tools | Verified within synthetic/tool scope | `docs/verification-2026-11-28.md`; no production RPO/RTO or release signature claim |
| Integrated Rust/PostgreSQL proof | Verified | 878 passed, 0 failed, 14 ignored across 37 suites; exact command in section 11 |
| Real HTTP/PostgreSQL/Chromium proof | Verified with synthetic records | Complete local HTTP/browser/DB flow passed; see the dated verification report; no real participant or external acceptance claim |
| Final product/operations/integration PR publication | Published for review | [PR #5](https://github.com/jeremy341/Parallax/pull/5), [PR #6](https://github.com/jeremy341/Parallax/pull/6), [PR #7](https://github.com/jeremy341/Parallax/pull/7); all remain open, main unchanged |
| Consented real-user recording and independent pilot review | Pending external evidence | Written program agreement, participant consent, scenario/fairness/error assessment and usefulness evidence |
| Physical Windows/macOS/Linux, low-spec and battery benchmarks | Pending external evidence | Release matrix with actual hardware, permissions, capture/recovery and resource measurements |
| Production HCA, hosting, restore/monitoring and representative load | Pending external evidence | Operator credentials/domain, deployment authorization and measured readiness/capacity |
| Actual all-in monthly cost <=$500 at target workload | Pending external evidence | Complete current dated prices plus measured resources; worksheet alone cannot pass |
| Public AGPL corresponding source and signed downloadable release | Pending external evidence | Owner publication action, source/notices, trusted release/OS signatures and real install/update/uninstall |
| Confirmed weighted-project count /1,000 | Unverified | Authorized external DB confirmation, duplicate/correction reconciliation and completeness; not assumed zero |
| Confirmed accepted-hour count /10,000 | Unverified | Separate accepted-hour source/counting decision; no projects-to-hours conversion |
| Team eligibility, program acceptance and bounty award | Pending external evidence | Current organizer confirmation, team/payout rules, complete submission and official decision |

### Remaining actions in order

1. Inspect the current checks on [PR #7](https://github.com/jeremy341/Parallax/pull/7) and the native-build checks on [PR #6](https://github.com/jeremy341/Parallax/pull/6). The full local gate and real HTTP flow passed. Keep the 14 ignored desktop/download checks explicitly unverified; fix concrete CI failures before release.
2. Review the dependent PR stack with its recorded test evidence and known limits. Leave the PRs open for owner review; do not merge or push main as part of this task.
3. The owner selects a service operator, authorized domain/HCA setup, trusted signing arrangement, backup lifecycle and target physical devices, then approves the concrete release/deployment. Do not promote throwaway signed artifacts or placeholder configuration.
4. An authorized program contact confirms current rules, acceptance route, weighting/duplicates and both independent target totals. The prepared templates do not themselves authorize outreach.
5. Obtain participant consent and run the agreed independent pilot on actual supported harness/platform versions. Report overcount, undercount, unknown coverage, beginner/scenario fairness, usefulness and reviewer workload; agree rollout thresholds before expanding.
6. Measure native resources/battery and representative peak/offline-resync/server/restore behavior. Enter current complete costs and publish only conclusions supported by those measurements.
7. Reconcile official accepted DB records incrementally, preserving confirmations/corrections/completeness. Prepare a scrubbed public rule-by-rule bundle and obtain the owner's final submission authorization.

Software delivery and synthetic verification are concrete progress. They cannot replace external agreement, actual accepted records, measurements, publication or the award decision, and this plan must keep those distinctions intact through release.
