# HTTP headers, proxy trust, and rate limits

Scope: Reviewed `tracker/crates/server/src/security.rs`, `limits.rs`, `lib.rs`, `config.rs`, `assets.rs`, `live.rs`, `web/mod.rs`, `api/read.rs`, `api/device.rs`, `tokens.rs`, relevant auth and web response handlers, their tests, and `tracker/deploy/nest/{README.md,provision.sh}` plus the Compose example. Checked CSP nonce flow, security headers, CORS, cache headers, cookies, origin and host construction, proxy address parsing, body limits, HTTP methods, error responses and logs, static asset lookup, and `/me/live`. Did not verify the live service or the Nest proxy configuration, nor perform a production deployment or external request.

## Summary: counts by severity; one-paragraph verdict in plain language for a non-expert.

Counts in this audit draft: **Critical 0, High 0, Medium 3, Low 1, Info 0**. The server has useful protections already: it pins external URLs to `PUBLIC_URL`, checks origins on cookie-authenticated mutations, serves embedded assets by exact hashed name, limits SSE to three streams per user, and logs route patterns without query strings. I found response caching gaps for authenticated data and unbounded concurrent SSE refresh jobs; the SSE issue is fixed and its regression is verified. The cache and HSTS fixes are committed but await the full server test run. The Nest deployment documents a reverse proxy without configuring its trusted peer range, so production per-client rate limiting is unconfirmed.

## Findings table

| ID | Severity | Type | Confidence | Status | Title |
|---|---|---|---|---|---|
| 15-01 | Medium | privacy | High | OPEN | Authenticated HTML and device API responses can be cached |
| 15-02 | Medium | security | High | FIXED | Live updates can spawn overlapping database refresh jobs |
| 15-03 | Medium | security | Medium | Nest proxy address is not configured as trusted for client rate limits |
| 15-04 | Low | security | High | HTTPS responses lack application HSTS |

## Details

### 15-01 — Authenticated HTML and device API responses can be cached

What: Several user-specific responses had no `Cache-Control: no-store`. In particular, the fallback `/me` HTML contains personal tracking totals, project names, device names and a session-derived CSRF value; `GET /api/v1/device/me` returns the username and device activity state; `GET /api/v1/tokens` returns a personal collection preference. Responses authenticated by cookies or bearer tokens should not be retained by shared or browser caches.

Where: `tracker/crates/server/src/web/pages.rs:483` rendered the personal dashboard with `render`; `tracker/crates/server/src/web/mod.rs:147` returned downstream responses without a general authenticated cache directive. `tracker/crates/server/src/api/device.rs:214` and `tracker/crates/server/src/tokens.rs:47` returned private JSON without one. Existing private settings, review JSON, export and SSE paths already set `no-store`.

Impact: A misconfigured shared cache between users could serve one user’s personal dashboard or device JSON to another request for the same URL. This may expose project names, activity summaries, device names, and CSRF material.

How I proved it: Source inspection showed the listed handler responses had no cache directive. Regression assertions were added in `tests/web.rs` (`the_dashboard_walks_a_new_user_through_setup`), `tests/devices.rs` (`a_computer_that_signs_in_again_gets_their_device_back` helper), and `tests/tokens.rs` (`devices_send_token_hours_only_while_the_person_has_them_on`). The Cargo test command has not completed yet because the shared audit target directory is contended.

Fix: Commit `d114003` applies `no-store` to all `/api/*` responses, all `/api/app/*` responses (including errors), and responses rendered with a valid web session. Integration assertions are committed; the full server suite is currently running, so this finding remains OPEN until they pass.

Regression test: `the_dashboard_walks_a_new_user_through_setup`, `a_computer_that_signs_in_again_gets_their_device_back`, and `devices_send_token_hours_only_while_the_person_has_them_on`.

### 15-02 — Live updates can spawn overlapping database refresh jobs

What: Each committed upload calls `live::publish`. With an open stream, `Hub::begin` gives every call a new ticket and `publish` immediately spawns a task. The ticket check prevents an older snapshot from overwriting a newer one, but it does not limit how many snapshot tasks are concurrently waiting on the database pool and running snapshot queries.

Where: `tracker/crates/server/src/live.rs:151` (`Hub::begin`) and `:194-218` (`publish`); uploads call it after every committed event batch at `tracker/crates/server/src/api/events.rs:257`. The per-device events bucket allows a burst of 60 requests (`limits.rs:36`).

Impact: A signed-in user with an open dashboard can send a burst of uploads from one or more devices and cause many redundant database reads at once. The three-stream per-user cap does not bound these background jobs, so this can consume shared pool capacity and slow other users.

How I proved it: Before the fix, `cargo test --offline -p parallax-server --lib one_snapshot_refresh_runs_at_a_time_per_user` failed with `left: 100, right: 1`. After the fix, `cargo test --offline -p parallax-server --lib live::tests` passed all four live unit tests.

Fix: Commit `be117ae` coalesces refresh work to one in-flight task per user and at most one follow-up pass when uploads arrive during that refresh. It skips an intermediate snapshot if newer data arrived and removes idle channels after the worker completes.

Regression test: `live::tests::one_snapshot_refresh_runs_at_a_time_per_user`; `live::tests::hub_caps_streams_and_coalesces_snapshots` also checks latest-state delivery.

### 15-03 — Nest proxy address is not configured as trusted for client rate limits

What: The deployment guide says a Nest reverse proxy forwards the public domain to port `18787`, but the provisioned environment omits `PARALLAX_TRUSTED_PROXY`. The config defaults the trusted-proxy list to empty, so `client_ip` ignores `X-Forwarded-For` and uses the socket peer. If requests reach the app from a shared proxy address, unrelated users share the same per-IP buckets. The XFF parser otherwise trusts headers only while walking peers explicitly configured as trusted and does not log client IPs in the request or audit log.

Where: `tracker/deploy/nest/README.md:3`; `tracker/deploy/nest/provision.sh:37-48`; `tracker/crates/server/src/config.rs:99-107`; `tracker/crates/server/src/limits.rs:97-129`.

Impact: A user behind the same proxy can consume a shared rate-limit bucket and cause other users’ requests or sign-ins to receive 429 responses. I found no application audit-log field that records client IPs, so I did not find an IP-forgery path into those logs.

How I proved it: The deployment docs and provisioning template omit the setting, while `Config::from_vars` defaults to an empty list and `client_ip` ignores XFF for untrusted peers. Existing unit coverage `limits::tests::forwarded_only_from_trusted_peers` verifies this safe fallback. I could not verify the actual source IP or direct reachability of Nest’s proxy in this local-only audit.

Fix: OPEN pending a local operational check on the Nest host: identify the exact reverse-proxy peer CIDR, ensure the application port is reachable only through that proxy, then set `PARALLAX_TRUSTED_PROXY` to the exact range. Do not guess `loopback` or trust all proxies. No commit hash; no safe CIDR value can be determined from this worktree.

Regression test: Existing `limits::tests::forwarded_only_from_trusted_peers` and `limits::tests::forwarded_through_two_proxies`; deployment source-range behavior requires a deployment-side check.

### 15-04 — HTTPS responses lack application HSTS

What: The application security middleware sets CSP, `nosniff`, Referrer-Policy, frame controls, Permissions-Policy and COOP, but does not set `Strict-Transport-Security`. The deploy docs describe a TLS-terminating proxy but do not document a proxy-injected HSTS header.

Where: `tracker/crates/server/src/security.rs:64-88`; `tracker/deploy/nest/README.md:3-4`.

Impact: If the outer proxy does not add HSTS, browsers can be downgraded to HTTP by a network attacker on a later navigation. This is hardening; production proxy response headers were not reachable or checked.

How I proved it: The middleware source had no HSTS directive. Added `hsts_is_present_for_https_public_origins_only`; it is not verified yet due to Cargo lock contention.

Fix: Commit `d114003` emits `Strict-Transport-Security: max-age=31536000` only when configured `PUBLIC_URL` is HTTPS, without `includeSubDomains` or `preload`. The HTTPS and local-HTTP assertions are committed; the full server suite is currently running, so this finding remains OPEN until they pass.

Regression test: `hsts_is_present_for_https_public_origins_only`.

## Privacy-promise check

- Request URLs, codes, and API keys are not written to request logs: **HELD**. `security::log` records the matched route pattern, method, status and duration rather than raw URI or query (`security.rs:87-101`).
- Personal responses are not shared through HTTP caches: **BROKEN in the reviewed fallback dashboard and device JSON responses**; see 15-01. Fix pending verification.
- The proxy-derived client IP is not persisted to audit rows or request logs in the reviewed paths: **HELD** (`audit.rs:4-10`; `security.rs:87-101`). Rate-limit behavior behind Nest remains unverified; see 15-03.
- Page addresses never leave the browser: **Not applicable to these server transport handlers**; the checked server logging path does not record full request URLs.
- No AI model, inference service or external telemetry was found in the reviewed transport paths: **HELD for this scope**.

## Out of area

- Broader account-data retention and deletion behavior in database handlers and background jobs.
- Whether database driver diagnostics in server logs contain personal values; public `AppError` responses return only the generic `internal` message, but a full log-retention review was not part of this area.

## Not verified

- No live-site, Hack Club, GitHub API, or other third-party requests were made.
- The focused live unit suite passed 4/4. The full server test suite is still running; its final result is not yet verified.
- Actual Nest proxy source CIDR, ingress restriction of port `18787`, and any HSTS added by the outer proxy.
- Request timeout behavior at the Nest edge, production source maps in the built Astro artifact, and bandwidth impact from the lack of compression middleware.
