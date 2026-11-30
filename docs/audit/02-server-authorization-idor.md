# Server HTTP authorization and IDOR

Scope: Route registration in `tracker/crates/server/src/lib.rs` and `tracker/crates/server/src/api/*`, `src/web/*`, plus auth, device, token, Wakatime, program-key and public-read handlers those routes call. Reviewed session identity, device/editor/program credentials, object-level owner filters for devices, projects, aliases, archive flags, tokens, exports, review targets and sessions, staff role boundaries, and explicit form-to-column updates. I checked the browser extension's request shape only to assess the page-address promise. The local regression tests use two mock users and a program key. I did not test a deployed service or third-party integration.

## Summary

Counts by severity: **High 1 (FIXED), Medium 1 (NEEDS-DECISION), Low 0, Info 0.** A program API key used to grant global access to private profiles, hidden projects, exact activity spans and email/Slack lookups. That bypass is now closed until a participant-level program grant exists. Browser mutations and device APIs are account-scoped, and regular users cannot reach staff review routes. One policy gap remains: reviewer-role sessions can inspect any participant history; W6 requires scoped, expiring reviewer access, but the current routes are global. The report records that distinction as a decision item rather than changing internal staff review behavior without a role policy.

## Findings table

| ID | Severity | Type | Confidence | Status | Title |
| --- | --- | --- | --- | --- | --- |
| 02-01 | High | security, privacy | High | FIXED | Program keys bypassed per-user privacy and could resolve private identifiers |
| 02-02 | Medium | privacy | Medium | NEEDS-DECISION | Reviewer role has global access to participant histories |

### Route-by-route authorization matrix

“Signed-in” means the session cookie is loaded by the web middleware. Mutating web routes also require same-origin and a CSRF token unless noted. Axum GET routes also accept HEAD; the read API CORS middleware answers OPTIONS preflight. “Program key” means a valid `kp_` credential; 02-01 documents its corrected public-only scope. “Reviewer” and “admin” can inspect global staff review pages; 02-02 records the unimplemented W6 scoping requirement.

| Method | Route | Who may call it | Object and role boundary |
| --- | --- | --- | --- |
| GET | `/` | Anonymous | Public landing page or static site shell. |
| GET | `/install` | Anonymous | Public install information. |
| GET | `/me` | Anonymous shell redirect when hosted; signed-in page otherwise | Shell/redirect contains no other user's data; app data APIs enforce the session. |
| GET | `/me/live` | Signed-in | Stream is joined using only `session.user.id`. |
| POST | `/me/timezone` | Signed-in | Updates only `session.user.id`; CSRF and same-origin. |
| GET | `/api/app/me` | Signed-in | Returns current session identity and its CSRF value; anonymous gets 401. |
| GET | `/api/app/settings` | Signed-in | Settings are queried by current session user ID; anonymous gets 401. |
| GET | `/api/app/settings/tracking-comparison` | Signed-in | Comparison is computed for current session user; anonymous gets 401. |
| GET | `/api/app/dashboard` | Signed-in | Dashboard queries use current session user ID; ignores alternate user identifiers. |
| GET | `/api/app/project` | Signed-in | Project name is resolved only inside current session user's catalog. |
| GET | `/api/app/projects` | Signed-in | Catalog query is scoped by current session user ID. |
| POST | `/api/app/projects/archive` | Signed-in | Name/alias is resolved and updated with `user_id = session.user.id`; CSRF and same-origin. |
| POST | `/api/app/projects/repository` | Signed-in | Repository override update is scoped by current session user ID; CSRF and same-origin. |
| GET | `/api/app/prompts` | Signed-in | Prompt totals are queried by current session user ID. |
| POST | `/api/app/devices/unlink` | Signed-in | Device update requires both submitted device ID and current session user ID; CSRF and same-origin. |
| GET | `/api/app/review` | Reviewer or admin | Staff check; audit-logged. Search/home covers users globally. |
| GET | `/api/app/review/@{username}` | Reviewer or admin | Staff check; target is selected by username, with no reviewer-to-user assignment check (02-02). |
| GET | `/api/app/review/@{username}/github` | Reviewer or admin | Staff check; target selected by username; GitHub check uses configured server token (02-02). |
| POST | `/api/app/review/@{username}/trust` | Reviewer or admin | Staff check and CSRF. Reviewer may set non-banned trust levels; only admin may ban/unban; self-change is refused. |
| POST | `/api/app/review/@{username}/notes` | Reviewer or admin | Staff check and CSRF; note target comes from username path; writes target user ID and author session ID. |
| GET | `/leaderboards` | Anonymous | Public aggregate leaderboard. |
| GET | `/extension` | Anonymous | Public extension page. |
| GET | `/@{username}` | Anonymous for public profile; owner may see own private profile | Checks `is_public` or current-session ownership; hidden projects filtered for non-owner. |
| GET | `/@{username}/p/{*project}` | Anonymous for public project; owner may see own private/hidden project | Checks profile visibility and project `user_id`; hidden project returns 404 to non-owner. |
| GET | `/device` | Signed-in | Approval page checks a live device code and displays the requested device. |
| POST | `/device/approve` | Signed-in | CSRF; code becomes associated with current session user ID. |
| GET | `/device/connect` | Signed-in | Creates one-time PKCE grant for current session user; validates loopback callback inputs. |
| GET | `/settings` | Signed-in | Queries profile, aliases, devices, editor key and token settings by current session user ID. |
| POST | `/settings/profile` | Signed-in | Explicit update list keyed by current session user ID; unrecognized `role`, `user_id`, email and identity fields are not mass-assigned. |
| POST | `/settings/projects` | Signed-in | Hidden flag update is scoped by current session user ID and project name/alias. |
| POST | `/settings/projects/merge` | Signed-in | Both project IDs must exist in current user's catalog and be unmerged. |
| POST | `/settings/projects/unmerge` | Signed-in | Alias map is loaded only for current session user. |
| POST | `/settings/key` | Signed-in | Rotates editor key for current session user. |
| POST | `/settings/devices/rename` | Signed-in | Update includes `devices.id` and `devices.user_id = session.user.id`. |
| POST | `/settings/devices/revoke` | Signed-in | Revocation includes device ID and current session user ID. |
| GET | `/settings/export` | Signed-in | Export worker receives only current session user ID; no user selector. |
| POST | `/settings/delete` | Signed-in | Self-delete uses session user ID and requires exact own-username confirmation; CSRF and feature flag. |
| POST | `/settings/tokens` | Signed-in | Toggles/deletes token data only for current session user ID. |
| POST | `/settings/markdown-reading` | Signed-in | Updates only current session user ID. |
| GET | `/admin` | Admin | Explicit admin-only check; user search, audit log and program/key inventory. |
| POST | `/admin/role` | Admin | Explicit admin-only check and CSRF; account role updated by submitted username; self-role change refused. |
| POST | `/admin/programs` | Admin | Explicit admin-only check and CSRF. |
| POST | `/admin/programs/key` | Admin | Explicit admin-only check and CSRF; new key shown once with no-store. |
| POST | `/admin/programs/revoke` | Admin | Explicit admin-only check and CSRF; revokes a unique key prefix. |
| GET | `/review` | Reviewer or admin | Same staff check as `/api/app/review`; view audit-logged. |
| GET | `/review/@{username}` | Reviewer or admin | Same global target selection as app review route (02-02). |
| GET | `/review/@{username}/github` | Reviewer or admin | Same global target selection as app review route (02-02). |
| POST | `/review/@{username}/trust` | Reviewer or admin | Same trust transition policy as app review route; CSRF. |
| POST | `/review/@{username}/notes` | Reviewer or admin | Same staff and target checks as app review route; CSRF. |
| GET | `/auth/login` | Anonymous or signed-in | OIDC flow binds state to flow cookie; `next` is constrained to a local path. |
| GET | `/auth/callback` | Flow-cookie holder with matching state | One-use/expiring flow row and OIDC nonce/PKCE verification; creates a session for the returned identity. |
| POST | `/auth/logout` | Signed-in | Deletes only current session token hash; CSRF and same-origin. |
| POST | `/auth/logout-all` | Signed-in | Deletes only sessions with current session user ID; CSRF and same-origin. |
| GET | `/mock-auth/oauth/authorize` | Only when mock auth is configured | Local mock identity provider; not registered in HCA mode. |
| POST | `/mock-auth/oauth/authorize` | Only when mock auth is configured | Mock sign-in approval; not registered in HCA mode. |
| GET | `/mock-auth/.well-known/openid-configuration` | Only when mock auth is configured | Mock OIDC discovery; not registered in HCA mode. |
| POST | `/mock-auth/oauth/token` | Only when mock auth is configured | Mock authorization-code exchange; not registered in HCA mode. |
| GET | `/mock-auth/oauth/userinfo` | Only when mock auth is configured, with mock access token | Mock identity lookup; not registered in HCA mode. |
| GET | `/mock-auth/oauth/discovery/keys` | Only when mock auth is configured | Mock signing keys; not registered in HCA mode. |
| POST | `/api/v1/device/start` | Anonymous | Creates short-lived device code and poll token; rate-limited. |
| POST | `/api/v1/device/poll` | Anonymous with poll token | Poll token is hashed, one-time handoff; approved user's device token is minted once. |
| POST | `/api/v1/device/exchange` | Anonymous with one-time code and matching PKCE verifier | Grant row fixes owner user ID; code is consumed once. |
| GET | `/api/v1/device/me` | Device token | Device ID and user ID derive from bearer token. |
| POST | `/api/v1/device/logout` | Device token | Revokes only token's device ID. |
| POST | `/api/v1/events` | Device token | Upload is associated with token's device and user; request cannot choose another owner. |
| GET | `/api/v1/device/tracking-preferences` | Device token | Reads preferences for token's user ID. |
| GET | `/api/v1/tokens` | Device token | Reads token opt-in for token's user ID. |
| POST | `/api/v1/tokens` | Device token | Upload is stored under token's device and user IDs; opt-in is serialized with writes. |
| GET | `/api/v1/users/{username}/spans` | Owner's editor key only | `visible` resolves the owner from the key; handler refuses non-owner even for a public profile. |
| POST | `/api/hackatime/v1/users/current/heartbeats` | Editor key | User ID comes from key, not request body/path. |
| POST | `/api/hackatime/v1/users/current/heartbeats.bulk` | Editor key | User ID comes from key, not request body/path. |
| POST | `/api/v1/users/current/heartbeats` | Editor key | User ID comes from key, not request body/path. |
| POST | `/api/v1/users/current/heartbeats.bulk` | Editor key | User ID comes from key, not request body/path. |
| GET | `/api/v1/users/lookup_slack_uid/{id}` | No successful caller until per-user identity grants exist | Invalid/non-program key gets 401; a valid program key gets 403 without resolving the identifier (02-01). |
| GET | `/api/v1/users/lookup_email/{email}` | No successful caller until per-user identity grants exist | Invalid/non-program key gets 401; a valid program key gets 403 without resolving the identifier (02-01). |
| GET | `/api/v1/users/{username}/stats` | Anonymous, own editor key, or program key for public profile only | Program-key reads are audited; private profiles return 403 and public profile rules apply (02-01). |
| GET | `/api/v1/users/{username}/projects` | Anonymous, own editor key, or program key for public profile only | Hidden project names are removed for non-owners, including program keys (02-01). |
| GET | `/api/v1/users/{username}/projects/details` | Anonymous, own editor key, or program key for public profile only | Private targets are denied; hidden projects are filtered (02-01). |
| GET | `/api/v1/users/{username}/project/{*name}` | Anonymous, own editor key, or program key for public profile only | Private targets and hidden projects return 403/404; hidden aliases use the same owner-scoped map (02-01). |
| GET | `/api/v1/users/{username}/heartbeats/spans` | Owner editor key only | Exact spans are denied to anonymous and program callers, even when the profile is public (02-01). |
| GET | `/api/v1/users/{username}/trust_factor` | Anonymous | Public response intentionally exposes only masked trust level/value. |
| GET | `/api/v1/leaderboard` | Anonymous | Public aggregate; optional credentials only affect rate-limit identity. |
| GET | `/api/v1/leaderboard/daily` | Anonymous | Public aggregate; optional credentials only affect rate-limit identity. |
| GET | `/api/v1/leaderboard/weekly` | Anonymous | Public aggregate; optional credentials only affect rate-limit identity. |
| GET | `/healthz` | Anonymous | Read-only readiness status. |
| GET | `/static/{*path}` | Anonymous | Public allowlisted asset serving. |
| GET | `/og.png` | Anonymous | Public image. |
| GET | `/parallax-og.png` | Anonymous | Public image. |
| GET | `/favicon.svg` | Anonymous | Public icon. |
| GET | `/parallax-icon.svg` | Anonymous | Public icon. |
| GET | `/install.ps1` | Anonymous | Public installer script. |
| GET | `/install.sh` | Anonymous | Public installer script. |
| GET | `/download/latest/{file}` | Anonymous | Public release download; filename/target are validated. |
| GET | `/download/{version}/{target}/{file}` | Anonymous | Public release download; filename/target are validated. |
| GET | `/{Astro site path}` fallback | Anonymous | Static site shell/content; app data still comes through authenticated APIs. |

## Details

### 02-01 — Program keys bypassed per-user privacy and could resolve private identifiers

- **What:** Before the fix, any live program key was treated as a sufficient grant for any user. It could read a private user's stats, hidden project names/details and exact heartbeat spans, and use email or Slack ID lookup to obtain an account ID. Program keys are scoped to a program row, but there is no program-to-user participation, enrollment or consent relation in the schema.
- **Where:** Before the fix, `tracker/crates/server/src/api/read.rs:163-183` set `Access { owner: false, program: true }` for every valid `Caller::Program`; `:157-160` documents that only a program the user joined should see hidden projects. `:678-695` allowed exact spans to owners or program callers. The old `:760-797` identity lookup resolved email/Slack for any program key. `tracker/crates/server/src/programs.rs:175-195` only records reads. `tracker/crates/server/migrations/0001_init.sql:45-68` defines programs and keys without a participant/grant table. Current denial logic is in `api/read.rs:171-179` and `:760-767`.
- **Impact:** A key issued for one program can access another user's private project names and time-of-day activity, and can confirm email/Slack identifiers. This harms participants whose profiles or projects they marked private/hidden, including teenagers whose activity histories reveal work schedules and repositories.
- **How I proved it:** Before the fix, `cargo test -p parallax-server --test authorization_idor a_program_key_cannot_read_an_unenrolled_private_users_data_over_local_http -- --nocapture` failed locally with HTTP 200 and a response containing the private user's `300` seconds and hidden project name. After the fix, `cargo test -p parallax-server --test authorization_idor -- --nocapture` passed 2/2 against the loopback listener, including the expanded cross-user ownership checks. No remote service was contacted.
- **Fix:** Commit `ea92a61` makes program-key reads follow public-profile visibility, filters hidden projects, denies exact spans, and returns 403 for identity lookups without resolving whether the identifier exists. Public aggregate reads remain available when the user made the profile public.
- **Regression test:** `a_program_key_cannot_read_an_unenrolled_private_users_data_over_local_http`; `session_forms_cannot_change_another_users_devices_projects_or_role_over_local_http`.

### 02-02 — Reviewer role has global access to participant histories

- **What:** `reviewer` and `admin` roles can access review routes for any username. The staff check is role-only; there is no reviewer-to-user assignment or consent grant. Admin's global access is expected for internal oversight, but the same route allows a reviewer-role account to inspect every user's private event history.
- **Where:** `tracker/crates/server/src/web/review.rs:62-94` checks only `is_staff()` in `ReviewAccess`; `:932-945` and `:1245-1260` select the target by path username and proceed to load its review data. Trust and note writes also accept the username target at `:1310-1344`. W6 says scoped and expiring reviewer access is still open and requires reviewers not to see unrelated private history.
- **Impact:** A reviewer-role account can inspect unrelated users' device names, exact activity spans, commit metadata, project names and review notes. The role is admin-granted, so this is a broad privileged-data boundary rather than an unauthenticated IDOR.
- **How I proved it:** `ReviewAccess` has no target-authorization branch after the role check. Existing `tracker/crates/server/tests/review.rs::review_pages_are_for_staff_only` confirms normal users are denied while reviewer/admin sessions can open arbitrary username paths; `native_review_uses_the_same_roles_evidence_csrf_and_audit_log` exercises reviewer reads and mutations.
- **Fix:** Needs a product decision about the current `reviewer` role's audience. Proposal: keep global internal investigation explicitly admin-only; create participant-approved, expiring reviewer grants scoped to an immutable approved packet, and require those grants on independent reviewer routes. This changes the current reviewer workflow, so I did not guess or silently restrict it.
- **Regression test:** Existing `review_pages_are_for_staff_only`; add assigned/unassigned packet cases when the grant model is approved.

## Privacy-promise check

| Promise / decision relevant to HTTP authorization | Status | Evidence |
| --- | --- | --- |
| Project hiding is privacy for the public; only the owner and programs the user joined can see hidden projects. | HELD after fix | `api/read.rs:171-179` gives program keys public-profile scope only; `hidden_for` filters hidden names for those callers. The loopback test confirms private data is refused. |
| W6 reviewers receive only the participant-approved derivative and cannot see unrelated private history. | BROKEN / gate still open | W6 is Partial and scoped/expiring reviewer access remains unimplemented. Current `/review/@{username}` handlers accept any username for any reviewer/admin (`web/review.rs:62-94, 932-945`) and load private history; see 02-02. |
| Personal settings, devices, projects, aliases, token uploads, exports and browser sessions are account-scoped. | HELD | The expanded loopback test verifies cross-user device/project/alias/token/session attempts and that settings/export responses include only the current user. |
| Page addresses never leave the browser. | HELD for the first-party extension transport | `tracker/extension/src/api.js:1-20` sends only browser family, coarse kind and optional local port to `http://127.0.0.1:24826`; `classify.js:1,17-30` returns only kind/port. No server route is the extension's destination. The server event API is separately device-token authenticated. |

## Out of area

- W6's broader reviewer assignment/consent model needs a product decision and likely a separate access-grant mechanism (02-02). Current reviewer and admin role gates are enforced, but reviewer access is global across usernames.
- Capture/adapters, retention/deletion beyond the account-scoped export/delete routes, and outbound data flows were not audited here.

## Not verified

- A full `cargo test -p parallax-server` attempt showed the private-profile regression returning 200 in the shared target. After forcing a source rebuild, the program-key regression passed 1/1; the full crate suite has not yet completed successfully.
- I did not launch a standalone server binary; the regression uses `TestApp`, which starts a local loopback Axum listener with mock auth.
- I did not run the browser extension test suite; the page-address check above is source inspection only.
- HCA production OIDC, deployed proxy behavior, external program-key consumers and live data were not tested.
