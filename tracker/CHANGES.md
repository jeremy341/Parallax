# Changes from upstream Kairos (500b7cf)

## Renamed
- Crates: `kairos-core` → `parallax-core`, `kairos-agent` → `parallax-agent`; library `parallax_core`.
- Binary: `kairosd` → `parallaxd`. Other binaries and paths follow the same pattern.
- Data and runtime paths: `kairos` → `parallax` (data dir, socket name, temp prefixes).
- Service and bundle identifiers: `dev.obayy.kairos` → `dev.parallax.parallaxd`; D-Bus `dev.obayy.Kairos` → `dev.parallax.Parallaxd`; `/dev/obayy/Kairos` → `/dev/parallax/Parallaxd`.
- GNOME extension UUID and Firefox extension ID → `parallax-focus@parallax.example`.
- Domains: `kairos.hackclub.com` and `kairos.obayy.dev` → `parallax.example` (placeholder, not a real host).
- Repository references → `OWNER/parallax` placeholder.
- Test data project names `ObayM/…` and `obaym/…` → `example/…`.

## Removed
- Upstream brand mark in `crates/core/src/brand.rs` replaced with a placeholder cross.
- Upstream tagline "Kairos is Greek for the right moment" replaced with "Parallax: one thing, seen from two angles" (the meaning of a parallax shift).
- "Made for Hack Club" kept, at the owner's request. It states where the upstream code came from; it does not claim Hack Club endorses this version.
- `.github/workflows/lab-nightly.yml`, which called the upstream repository's reusable workflow.
- Git history of this copy. Upstream provenance is in `NOTICE.md`.

## Kept on purpose (functional integrations, not branding)
These still point at Hack Club services. Changing them changes behaviour, so each needs a decision:
- Hack Club Auth sign-in: `HCA_URL`, `crates/server/src/auth/*`, `config.rs`, templates.
- Hackatime relay and API: `crates/core/src/wakatime.rs`, `crates/cli/src/hackatime.rs`, `crates/cli/src/wakatime.rs`, `crates/agent/src/wakatime.rs`. Default URL `hackatime.hackclub.com`.
- Test fixtures that name Hack Club Auth subjects.

## Not changed (format compatibility)
- The event log format and hash chain. By reading the hashing code, no hash input contains the name. Not yet verified by running an existing Kairos log file through the renamed build.

## Not verified at the initial rebrand
- Full end-to-end runtime behavior on Windows was not verified during the initial rebrand. The current release workflow builds Windows x64 binaries, but a build does not prove runtime behavior. The original parent-folder `build-rebrand.log` is not tracked here.
- At that checkpoint, the placeholder domains and server defaults had not been checked against a deploy path. The current deployment files are maintained under `tracker/deploy/`; this historical note does not describe their current status.

## Test edits forced by the rename
- `crates/core/src/update.rs` `cleanup_removes_leftovers_only`: expected list re-sorted (`other.old` now sorts first).
- `crates/agent/src/tray/icon.rs` `field_icon_is_white_on_brand_blue`: sample point moved to an empty cell of the placeholder mark.

## New: struggle layer v1 (prototype)
- `crates/core/src/struggle.rs` (registered in `lib.rs`). Reads the same events as Kairos and produces one claim per 60 s window: attended seconds (input in the Present mask), unknown seconds, an informational unattended-agent figure (E1), and an upper and lower bound.
- Implemented: Tier 1 attended time from the mask; E2 rubber-stamp runs; P3 typed answers as candidates.
- Not implemented (listed in each claim): E3 loops and P1 attempt-observation-revision (need command events), P2 novelty (needs a history ledger).
- Placeholders, not validated: WINDOW_S, FOCUS_TAIL_S, AGENT_TAIL_S, READ_WPM (Kairos's constant), E2_MIN_RUN, P3_MIN_ANSWER_WORDS.
- Kairos's own credit path is unchanged. The struggle module reads events and does not call `credit_v8`.
- Tests: 7 in `struggle::tests`, covering mask decoding, invariants, E2 exclusion totals, P3 lower bound, determinism, and the subtract/intersect helpers.

## Server: removed, then restored (2026-11-26 checkpoint)
- The server crate was removed in commit c54b1b7 and restored from the commit before it on 2026-11-26. At that restoration checkpoint, it compiled, but its tests and a live server had not been exercised because no test database was available.
- Added: `crates/server/src/api/app.rs` (session JSON for the site pages: `/api/app/me`, `/api/app/dashboard`, `/api/app/project`) and `crates/server/tests/app_api.rs`. `total_since` in `crates/server/src/web/pages.rs` is now `pub(crate)`.
- The Dockerfile, `deploy/`, and CI Postgres step had not yet been restored at that checkpoint. The current repository includes `tracker/Dockerfile`, `tracker/deploy/`, and `.github/workflows/tracking-pr.yml`; that workflow starts PostgreSQL 16 and runs `cargo test --locked --workspace` with `PARALLAX_TEST_DATABASE_URL` set.

## Kairos v0.1.27 feature sync

Ported the upstream changes through `34d9f23b4401ff2c52c60ce65fefedfc76d28670`, keeping Parallax's identity, local mode, and additional agent readers. This includes V9 with V8 replay, terminal session attribution, desktop backend and file/Git tracking changes, agent reader updates, and opt-in token statistics for connected accounts.

The server applies the commit-attribution and token migrations after Parallax's existing tool-word migration. Docker and Compose configuration support a local self-hosted server.

## Claude Code reader: missed prompts and replies (2026-12-23)

Compared with Kairos over one day of the same sessions, the reader missed 22 prompts and 48 replies, and counted 2 prompts T3 Code wrote itself. `crates/core/src/sources/claude.rs`, `crates/core/src/sources/t3code.rs` and `crates/core/src/parse.rs` now:

- Count a prompt sent from T3 Code while the agent works. Its line has no origin, so it counts only when T3 Code's store shows a person typed it. Reading it also stops it from vouching for a prompt T3 Code writes itself, or from spoiling the next typed one.
- Report the reply, and the start of the work, when a finished background task or a task T3 Code delegated wakes the agent after its reply. There is no prompt for it. Only after a prompt a person typed. `credit_v11` already gives such a reply no thinking time.
- Keep an open turn, a pending wake-up and the time of the last T3 Code prompt over a restart of `parallaxd`.
- Leave the `/compact` T3 Code sends to an idle thread out of the check on the prompt typed after it. Kairos drops that prompt.
- Look up T3 Code's store without a temporary index, which took minutes on a store of several GB and held up every agent log meanwhile.

Not taken over from Kairos: turns started by a slash command or by text a hook adds, and closing a turn 60 seconds after an API error (it closes at the next prompt).

## `credit_v11`: Kairos's current rule (2026-12-23)

Adapted from Kairos v0.1.63 at `7c5c88797e601d613f35d4344474afab9f846c59`, whose live rule is `credit_v17`. Our V9 is Kairos's V9. V11 adds to it, from the Kairos rules named here:

- `credit_v10`: terminal and testing time while an agent works in the project ends 30 seconds after the last input, and one reply is read for at most 20 minutes.
- `credit_v11`: a prompt, reply or answer that names no project is labeled with the one project its session's edits prove.
- `credit_v12`: an agent turn that names no project counts as running in every project.
- `credit_v14`: a reply that follows another of its session with no prompt between gets no thinking time.
- `credit_v16`: a prompt typed in an agent terminal that shows no project fits it, and so do its session's replies and answers for an hour.

Not carried over, because Parallax does not record the facts they read: when a queued prompt was sent (`credit_v13`), kept screenshots of creative work (`credit_v15`), and which windows are T3 Code's, for prompts typed there on this device or for an agent on another (`credit_v17`). The project label on agent runtime is also unchanged.

Parallax's own part is pauses. A new pause replaces the one before it, tracking off has no 25-hour limit, and a pause pairs with its resume in the order they were written. V1 to V10 give the same results as before. V11 is the current rule from migration 0021 on; earlier totals stay as they were counted (see `docs/observed-v10-migration.md`).

## New: submissions and review (server)
- Migration 0029, `crates/server/src/submissions/`, `docs/review.md`. Off until an admin opens a program.
- New review signal `regular_input`, also asked about by picture checks. Large-commit, cross-account and GitHub checks apply to submissions only.

## Programs take submissions themselves (2027-01-01)

- The submit link is gone: `/submit/{program}`, its pages, its setting under Programs and its `link-` claims. Parallax has no form to send a project in. A program takes submissions and reviews them on its own site, and reads what the person allowed from the API.
- The approval page lists permissions only. There are no projects or dates to pick. A program names the projects and dates it wants in each request; left out means every project that isn't hidden. Hidden projects are never named or readable, and one request still covers at most 366 days.
- The sentence about `review` now says it opens the whole record. A connection approved on the older text opens none of it until the person approves again (`app_grants.review_terms`). `record_open` says which, in the lookup, the connected apps and the export.
- Resuming on any computer ends a timed pause all of them share (`credit::REVISION` 19). Before, the other computers stayed paused until the time ran out.

## The API works like Hackatime's (2027-01-01)

A program that works against Hackatime changes only the base URL, its client id and secret, and its key. Counted time still comes from `parallax_1`, so totals differ. The remaining differences are in the docs under "For programs".

- New: `authenticated/project_time`, `authenticated/heartbeats/latest`, `my/heartbeats`, `my/heartbeats/most_recent`, `stats`, `banned_users/counts` and `currently_hacking` under `/api/v1`; the WakaTime-style reads under `/api/hackatime/v1/users`; `/api/summary`; badges by person and project under `/api/v1/badge`; `/oauth/token/info` and `/oauth/introspect`.
- **Changed answers, for programs already using the API:** a private account is 403 `user has disabled public stats`, not 404. A banned account shows as red instead of missing. The trust level of any account is public, private ones included. One heartbeat is answered with 202 and a bulk with 201; it was the other way round.
- Reads cover at most 2 years instead of 366 days. Program tokens and keys may make 300 requests a minute.
- Signing in again with a connected program skips the approval page when it asks for no more than was allowed, at the same return address. Each sign-in gives a new token and the earlier ones keep working (migration 0042). Removing the program ends them all.
- The `review` scope, `/api/v1/program/*` and claims are only for programs a Parallax admin has verified. **When upgrading, mark the programs that review with Parallax as verified on the admin page, or their keys get 403 `not_verified`.** Taking verification away stops that access at once. Everything else works for programs that aren't verified.

## What other trackers had and Parallax did not (2027-01-01)

From the list in `docs/competitors.md`, kept to tracking time, showing it and letting programs read it. How time is counted did not change.

- **Website:** AI usage at list prices, a recap of a month or year with a picture to save, goals by month and language with days off and a history, leaderboards for the month and per language with a person search, project tags, time per commit and per branch, time by computer, "Is my time being counted?", live figures on Today, the change from the period before in Trends, language colours, a light and dark switch, and settings screens for webhooks, API tokens and the account log.
- **Sharing:** switches for what a public profile shows, up to five https links on it, one project by an address that can't be guessed, and README cards (`/card/{username}/totals.svg`, `languages.svg`, `year.svg`). Every public answer obeys the switches. The AI tools switch had done nothing since the profile moved to the website; now that it works again it starts off for everyone.
- **Deleting history:** days or one project, for good. Uploads and imports can't bring it back, and no other project gains the time (`deleted_history`).
- **Tracker and command line:** `parallax today`, `week`, `projects` and `statusline`; `parallax doctor` and `status` say what can keep time from being counted; the tray shows today's top three projects; VS Code and the browser popup show today's time. Hidden projects are left out where others could see them.
- **Proxies:** the system's proxy settings and SOCKS proxies are used now, except for calls to this computer.
- **Desktop app:** Week and Day beside Today, a shortcut to pause (off until set), a warning when no time is being counted (off until turned on), and a time-lapse made from a kept recording, on this computer only.
- **Removed:** `parallax note` and `parallax notes`. Old `note` lines in a log are still read and uploaded; nothing writes new ones, and an old `notes.jsonl` is left alone. The separate "focus hint" about video, social, game and chat windows is gone; those are plain totals beside the other window kinds, and what a verified program reads is the same.
- The public profile named nobody on a real server (`@undefined`). It names its owner again.
- Server migrations 0043 to 0047.

## Staying up
- Windows starts parallaxd again within 5 minutes if it stops without being quit, through a per-user scheduled task. Quit keeps it closed until the next sign-in. The installer and the updater register the task, and uninstalling removes it.
- When parallaxd stops, it gives the WakaTime config back its earlier settings, and takes it again at the next start. wakatime-cli holds every heartbeat back, Hackatime's too, while one of its servers is closed.
