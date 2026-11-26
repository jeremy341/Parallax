# Parallax: feature inventory

Written before the backend was removed, so nothing that existed is lost from the record. Status words:

- **Working**: built and covered by tests in the copy at `parallax-kairos/`.
- **Partial**: built, but with known gaps (noted).
- **Planned**: designed in the docs, not built.
- **Removed**: the server, deleted from the working tree. Its committed code stays in git history, except the dashboard endpoint noted in section 5.

Source paths are relative to `parallax-kairos/` unless noted.

Honesty note: the rows were written from the source tree, its file names, its README and its tests. Only the core test suite (185 tests) and the server's dashboard endpoint were run in this session. "Working" means the code exists and has tests or a clear implementation; it does not mean every row was exercised end to end.

## 1. Background tracker (`crates/agent`, binary `parallaxd`)

| Feature | Status | Notes |
|---|---|---|
| Foreground window tracking (focus) | Working | Polls the active window every 15 s, or every 3 s when a terminal or editor may be starting an agent. Emits only on change. (`focus.rs`) |
| Classification of apps | Working | Terminals, editors, browsers, agent apps (desktop and CLI), docs, testing, unknown. Windows, macOS and Linux paths. (`classify.rs`, `platform/`) |
| Project detection | Working | From the process working directory, editor command line, and window title. Git root used as project ID. (`classify.rs`, `project_ids.rs`) |
| Presence (input) mask | Working | One 60-bit mask per minute, one bit per second, from the OS idle timer. Mouse and keyboard both count. (`recorder.rs`, `platform/windows.rs`) |
| Hash-chained event log | Working | Append-only JSONL events per day, each carrying the hash of the previous one. Break in the chain is detectable. (`recorder.rs`, `core/src/event.rs`) |
| Upload of batches | Partial | Batches with a resume point. Had no target once the server was removed. (`upload.rs`) |
| Exclusions | Working | `parallax exclude <folder>` keeps a folder out completely. (`exclusions.rs`) |
| Pause and resume | Working | `parallax pause [30m|1h|2h|tomorrow]`, `parallax resume`. (`core` and CLI) |
| Tray icon | Working on Windows and Linux | Pause, open, status. (`tray/`) |
| Self-update | Working | Checks for and applies new releases, with a signature check in `crates/release`. (`update.rs`) |
| Diagnostics | Working | `parallax doctor`, a diagnostic log. (`diag.rs`, CLI) |
| Status | Working | `parallax status`. (`status.rs`) |
| Local relay | Working | Hands heartbeats from editors' WakaTime plugins to the next destination. (`relay.rs`) |
| Session readers for agents | Working | Reads each agent's own logs, never its content. Sources: Claude Code (and its history), Codex, Cline, Copilot (and CLI), Cursor, Gemini, Hermes, opencode, Pi, Qwen, Amp (via plugin), Antigravity, T3 Code. (`core/src/sources/`) |
| Git evidence | Working | Commit times and diff sizes, used as evidence, not as hours. (`git.rs`, 1851 lines with tests) |
| GNOME Shell extension | Working on GNOME | Focus reporting from Wayland. (`core/src/gnome_extension.rs`, `packaging/gnome-extension`) |
| Installer and service | Working on Windows | `install.ps1`, `install.sh`, a systemd unit `parallaxd.service`. Starts at login, runs as the user. |

## 2. Credit rules (`crates/core`)

| Feature | Status | Notes |
|---|---|---|
| Credit rule V8 | Working | The current rule (`credit.rs`, `CURRENT = V8`, `REVISION = 7`). Constants and their known problems are in `KAIROS_AUDIT.md`. |
| Earlier rules V1 to V7 | Working | Kept for replay (`parallax report --rule v1…v8`). |
| Typing credit | Working, unvalidated | Words divided by an assumed 35 WPM. |
| Reading credit | Working, unvalidated | Shown words divided by an assumed 230 WPM. |
| Answer and think time | Working, unvalidated | Constants `ANSWER_*`, `THINK_SECS` 120. |
| Editing credit | Working | Evidence from saved files near an agent edit. |
| Bridging of focus-only gaps | Working, disputed | Up to 180 s per gap. Listed as a problem in the audit. |
| Turn cap | Working | An agent turn with no reply stays open at most 4 hours (`TURN_MAX_SECS`). Turns never add time; they limit bridging and editor time. |
| Pause cap | Working | A pause lasts at most 25 hours (`PAUSE_MAX`). |
| Struggle layer v1 | Prototype | `struggle.rs`: one claim per 60 s window with attended seconds, unknown seconds, lower and upper bounds. Attended time, rubber-stamp runs and typed answers only. Constants are placeholders. Nothing calls it. Known faults, confirmed by a temporary test: three quick approvals spread over two hours removed 7,100 of 7,260 input seconds from the upper bound, and 15 hours with no signal between two window changes reported 0 s unknown. |
| Range plus unknown output | Planned | The handoff's central rule. Not in Kairos. |

## 3. Command-line tool (`crates/cli`, binary `parallax`)

Commands from the usage string:

- `parallax analyze [--days N] [--json] [--think-secs S] [DIR…]`: summarise a time range from local logs.
- `parallax report [--date] [--rule] [--json [--spans [--tune KEY=VALUE]]]`: credit per day under any rule, with a tuning override.
- `parallax verify [--date]`: check the hash chain of the local log.
- `parallax install [--no-login] [--keep-wakatime] [--server URL]` and `parallax uninstall`.
- `parallax wakatime [on|off]` and `parallax hackatime`: manage the WakaTime and Hackatime routing.
- `parallax exclude [PATH | --list | --remove PATH]`.
- `parallax login [--code] [--server URL]` and `parallax logout`. Needs the server.
- `parallax status`, `parallax doctor`, `parallax update [--check]`.
- `parallax hook` and `parallax hooks print`: shell and agent hooks.
- `parallax pause` and `parallax resume` (through the daemon).

## 4. Editor and browser integrations

| Feature | Status | Notes |
|---|---|---|
| WakaTime-compatible heartbeats | Working | Editor plugins send to Parallax, which passes each one on to its original destination (Hackatime for most people). (`wakatime.rs`, `wakatime_cli.rs`, `shadow.rs`) |
| Config shadowing | Working | Points WakaTime configs at Parallax and takes them back on uninstall. (`shadow.rs`) |
| Browser extension | Working, not published | Chrome, Firefox and shared code. Counts time spent testing a localhost app, by tab class only. (`extension/`) |
| PowerShell profile hook | Working | `pwsh_profile.ps1`. (`cli/src/pwsh.rs`) |

## 5. Server (`crates/server`): removed, then restored (not yet run)

The Axum server, Postgres storage and web pages. Everything below existed in the removed copy. On 26 November it was restored
from git (before commit c54b1b7). It compiles with its tests; **the tests and the server have not been run**, because no
database was available. The old HTML pages came back with it and are to be replaced page by page.

**New pages under `/app/`** (React, in `site/src/app/`): a dashboard with a left sidebar (Today, seen twice; Trends;
Projects; Languages & tools; Habits, with an activity calendar and weekday and hour charts), date ranges and filters, a
time graph in three categories (you with no agent, you while an agent ran, and agent only, which doesn't count), a
read-only computers page and a project page. They are fed by three new session
endpoints (`/api/app/me`, `/api/app/dashboard`, `/api/app/project`, in `api/app.rs`). They have only been seen with
sample data (`?demo=1`; `?demo=today-only` shows what the server can send now; `?demo=empty` a new account). The server
does not yet send your input periods, agent periods, time per project for today, or agent time per project, so those show
as not reported. It also sends no history, so date ranges, filters, the calendar, the hour chart and most breakdowns work
only with sample data. Not built yet: settings, managing computers, public profiles, leaderboards, review, admin, goals,
badges, and imports or exports.

**Accounts and sign-in**
- Hack Club Auth sign-in (OIDC) and a mock provider for local testing (`auth/`).
- Device sign-in: a 6-character code approved in the browser, a device token per computer, revoke a device, rename a device (`api/device.rs`, `web/device.rs`).
- Browser sessions with CSRF protection, sign out everywhere, banned accounts (`auth/`, `accounts.rs`).
- Editor keys for the read API and program keys for partner programs (`programs.rs`, `accounts.rs`).
- Admin roles and admin pages: roles, programs, key creation and revocation (`web/admin.rs`).

**Ingest**
- `POST /api/v1/events`: batch upload, up to 5,000 events, verified against the stored chain head, rejected if the chain breaks (`api/events.rs`).
- WakaTime-compatible heartbeat endpoints (`wakatime.rs`).
- Per-device heartbeats and spans (`api/stats.rs`).
- Git dates and commit evidence checks (`signals.rs`, `agent_work.rs`).

**Read API** (Hackatime-compatible)
- `/api/v1/users/{username}/stats`: totals, daily average, languages, projects, streak, categories, focus and agent seconds, with filters by project, category and "no AI coding".
- `/api/v1/users/{username}/projects` and `…/projects/details`.
- `/api/v1/users/{username}/project/{name}`.
- `/api/v1/users/{username}/heartbeats/spans`, and `/api/v1/users/{username}/spans`.
- `/api/v1/users/{username}/trust_factor`.
- `/api/v1/leaderboard` (daily and weekly).
- `/api/v1/users/lookup_email/…` and `lookup_slack_uid/…`.
- `/api/v1/users/{username}/dashboard`: added and removed without ever being committed, so git does not have it. Series by day, week and weekday-hour, unknown time.

**Pages**
- Landing page, `/me` dashboard (server-rendered: streak, daily bars, rows by project, live view, goals), public profile `/@{username}`, project pages `/@{username}/p/{project}`.
- Leaderboards page.
- Extension install page, device connect page.
- Settings: profile, project list, merge and unmerge project aliases, editor keys, devices, export, delete account.
- Export of all of the user's data (`web/export.rs`).
- Review pages for a reviewer: a person's page, their GitHub activity, a trust level, and notes (`web/review.rs`).
- Live stream of the day's activity (`live.rs`, server-sent events).
- Downloads: install scripts and release files under `/download/`.

**Signals** (shown next to a record; they never change credit)
- Days over 12 hours (`long_day`, notice).
- Unbroken input over 4 hours (`unbroken_input`).
- Overlapping focus across devices (`overlap`, more than 10 minutes a day).
- No output for 5 hours (`no_output`).
- Commit dates that do not fit the sessions (`commit_dates`).
- A device that is blind, with no focus or idle backend (`blind_device`).
- Upload more than 48 hours late (`late_upload`).

**Limits and security**
- Per-IP and per-key rate limits for web, auth, device, events, heartbeats, API, export and "rewind" (`limits.rs`).
- Trusted-proxy handling for forwarded addresses, tested (`limits.rs`).
- Security headers and request logging (`security.rs`).

**Operations**
- Postgres schema migrations applied at start (`db.rs`).
- Background jobs (`jobs.rs`), streak calculation (`streak.rs`), leaderboard cache (`leaderboard.rs`).
- Aliases for project names (`aliases.rs`).
- Docker image, Docker Compose with Postgres, Caddy config, backup and disk-guard scripts, and a publish-release script (`deploy/`, `Dockerfile`). **Removed in this change.**

## 6. Public site (`site/`)

One dark page in React and Tailwind CSS, built to static HTML by Astro, with Bklit UI charts. See `site/DESIGN.md`.

| Section or feature | Status | Notes |
|---|---|---|
| Hero | Working | The headline beside an oversized logo whose two rows slide while the pointer is over it. |
| Two views chart | Working | One real day under "One hour, seen twice.": agent running, input, and both at once, split or lined up, with the current rule's counted total. |
| What we can't tell | Working | Six blind spots, stated on the page. |
| Footer parallax | Working | The giant name snaps together on hover, click or tap. |
| Charts | Working | Bklit charts: area, stacked bar, donut and heatmap, with hover readings. The dashboard's have only shown sample data. |
| What is Parallax | Working | Three steps beside parts of the dashboard filled with sample data, labelled as such. |
| Two views, features, tools, privacy, FAQ, closing | Working | Each idea is labelled partly built, prototype or planned. |
| Floating section nav, drifting waves | Working | Motion stops under reduced motion. |
| `site/scripts/export-day.py` | Working | Regenerates `src/data/day.json` from a copy of a log. |

Removed with the redesign: the light theme and theme toggle, the pixel-font design system and shade-block hero, the `/app` sample chart (its React page and Bklit line chart), and the `/app/dashboard` page. The dashboard source is kept, untracked, in `prior-draft/dashboard-api/`. The rest is in git history.

## 6b. Documentation (`/docs/`)

17 pages in Starlight with a docs home, search (in production builds), a sidebar filter, and a Markdown version of every
page. Written from the source code. See `site/DESIGN.md`.

## 7. Ideas and plans (documented, not built)

- A local dashboard served by the daemon on loopback with a random per-install token (`STACK_PROPOSAL.md`, option B).
- SQLite event store, replacing the JSONL files (handoff).
- A model-free "struggle" layer: claims with ranges and an unknown band (`struggle.rs` is the start).
- Evidence bundles for an auditor (`REQUIREMENTS.md` ledger).
- Editor and OS breakdowns on the dashboard (the API did not return them).
- Goals, which Parallax does not have yet.
- A new server, to be decided in its own ADR.
