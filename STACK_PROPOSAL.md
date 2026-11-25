# Stack proposal (for ADR, 2026-11-25)

Status: **proposal, not accepted.** Needs a decision record and a Windows benchmark before adoption (handoff §22, §25.2).

## 1. Constraints that drive the choice

- Runs as a normal user on Windows, macOS and Linux, on low-spec machines (requirement 8).
- Local-first daemon; collects content-free events; never runs a model (rule 1 of ARCHITECTURE_DECISION.md).
- Licence AGPL-3.0 (requirement 1).
- Small install footprint and no admin rights.
- The engine is deterministic and replayable; a second implementation must be able to reproduce its output bit for bit.
- Hosted server, accounts and cost are later phases (requirements 5 and 11).

## 2. Options

| Option | Daemon and engine | Website and dashboard | Pros | Cons |
|---|---|---|---|---|
| A. Keep Kairos stack | Rust (axum, tokio) | Server-rendered Askama templates | Reuses working code and tests | Heavy for a marketing site; templating tied to server |
| B. Split (recommended) | Rust (reuse `parallax-core` and `parallax-agent`) | Astro static site for landing and docs; Svelte SPA for the local dashboard, served by the daemon on loopback | Small single binary; static site costs almost nothing to host; dashboard is light | Two languages; Rust build times on Windows |
| C. All TypeScript | Node daemon | SvelteKit | One language | Node runtime needed on low-spec machines; packaging harder; engine reproducibility weaker |

## 3. Recommendation: option B

- **Engine and daemon: Rust.** It already exists in the copy, compiles on Windows, and gives a single static binary. The struggle module lives here.
- **Landing and docs: Astro.** Ships HTML with no JavaScript by default, which suits low-spec readers and privacy.
- **Local dashboard: Svelte with Vite**, built to static files and served by `parallaxd` on `127.0.0.1` with a random per-install token. It is not hosted anywhere.
- **Storage: SQLite** for the local event store, as in the handoff (WAL, single writer). The hash chain format stays Kairos-compatible.
- **Server (later):** decide in its own ADR. Candidates: keep Axum, or a managed Postgres with a small API. Not needed for V1.

## 4. What changes in the copy

- `crates/server` (Axum, Askama, Postgres, Hack Club Auth) is not part of V1. Keep it in the repo, out of the default build, until the server ADR is decided.
- New folders: `site/` (Astro) and `dashboard/` (Svelte). The daemon serves `dashboard/dist`.

## 5. Risks

- Rust build time on Windows for a first contributor: measure it on the reference machine.
- Two toolchains (Rust and Node) in one repo: CI must run both.
- Svelte dashboard and the loopback token: must be tested for cross-origin requests (handoff S03).

## 6. Not decided

- Whether the marketing site is public before the tool works.
- Hosting provider for `site/`.
- Whether Hack Club Auth and Hackatime stay in the server phase (see CHANGES.md in `parallax-kairos`).

## Decision: landing and docs site (2026-11-25)
- Chosen: Astro, static output, no client JavaScript, plain CSS design tokens (no Tailwind).
- Not decided: hosting provider, and whether the dashboard stays Svelte.
- Reason: multi-page and Markdown content for privacy and docs; same toolchain as the portfolio.

## Decision 2: one app, public pages and product UI together (2026-11-25)

**Chosen by the owner:** everything in Astro with React islands, not Kairos's Rust templates for the product UI.

What this means:
- `site/` is one Astro project (static output). Public pages (`/`) are plain HTML, plain CSS (`src/styles/global.css`) and one small canvas script. No framework runs on them.
- Product pages (`/app/...`) use React islands, Tailwind v4 and the shadcn registry layout. Tailwind is imported only by `src/layouts/App.astro`, so its reset never touches public pages.
- Charts are Bklit UI (React, d3), installed as source into `src/components/charts/` through the `@bklit` shadcn registry. Chart tokens (`--chart-*`) are set in `src/styles/app.css` to the Parallax palette: cyan is the machine's view, magenta is the person's view.
- Both layers share one palette. Fonts are self-hosted from npm (`@fontsource/*`): Geist, Geist Mono, Archivo Black (hero word only).
- Data: the product will read the Rust server's JSON API (`/api/v1/users/{username}/stats`, `.../spans`, `.../heartbeats/spans`, leaderboards, device auth). Kairos's server-rendered pages stay in `parallax-kairos` until the Astro app replaces them, then are removed.

Costs we accepted:
- The Kairos UI (profile, review, settings, admin, device flow) has to be rebuilt in the new app. Nothing here is built yet beyond one chart demo at `/app`.
- Auth and forms (sessions, CSRF, uploads) now cross the Astro/Rust boundary and need a deliberate design (same-origin proxy or cookie-compatible API) before any product page ships.
- A JS runtime ships on product pages. Public pages stay JS-light.
- Rules for charts: step curves for binned counts (a smooth line invents data), never a single effort score, show unknown time as its own mark.
