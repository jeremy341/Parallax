# Server HTTP authorization and IDOR

Scope: Route registration in `tracker/crates/server/src/lib.rs` and `tracker/crates/server/src/api/*`, `src/web/*`, plus auth, device, token, Wakatime, program-key and public-read handlers those routes call. Reviewed session identity, device/editor/program credentials, object-level owner filters for devices, projects, aliases, archive flags, tokens, exports, review targets and sessions, staff role boundaries, and explicit form-to-column updates. The local regression tests use two mock users and a program key. I did not test a deployed service or third-party integration.

## Summary

Counts by severity: **High 1 (OPEN), Medium 0, Low 0, Info 0.** A program API key currently acts as a global grant to private profiles, hidden projects and exact activity spans, and can resolve any user's email or Slack ID to an account ID. The code has no program-to-user enrollment or consent record, so the key cannot establish that the target joined its program. Most browser mutations do derive the target owner from the signed-in session, device APIs derive the owner from the bearer token, and staff routes distinguish reviewer from admin. The local regression covering the program-key leak is written but its Cargo run is queued behind the shared target lock.

## Findings table

| ID | Severity | Type | Confidence | Status | Title |
| --- | --- | --- | --- | --- | --- |
| 02-01 | High | security, privacy | High | OPEN | Program keys bypass per-user privacy and can resolve private identifiers |

### Route-by-route authorization matrix

“Signed-in” means the session cookie is loaded by the web middleware. Mutating web routes also require same-origin and a CSRF token unless noted. “Program key” means a valid `kp_` credential; the current behavior and gap are detailed under 02-01.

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
| GET | `/api/app/review/@{username}` | Reviewer or admin | Staff check; target is selected by username, with no reviewer-to-user assignment check. |
| GET | `/api/app/review/@{username}/github` | Reviewer or admin | Staff check; target selected by username; GitHub check uses configured server token. |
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
| GET | `/review/@{username}` | Reviewer or admin | Same global target selection as app review route. |
| GET | `/review/@{username}/github` | Reviewer or admin | Same global target selection as app review route. |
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
| GET | `/api/v1/users/lookup_slack_uid/{id}` | Program key | **02-01:** resolves any account's Slack ID; no per-program user grant check. |
| GET | `/api/v1/users/lookup_email/{email}` | Program key | **02-01:** resolves any account's email; no per-program user grant check. |
| GET | `/api/v1/users/{username}/stats` | Anonymous for public profile; own editor key; program key | **02-01:** program key bypasses `is_public` for any target. |
| GET | `/api/v1/users/{username}/projects` | Anonymous for public profile; own editor key; program key | Public hidden-project filter is applied to anonymous/owner? **02-01:** program key currently sees hidden projects. |
| GET | `/api/v1/users/{username}/projects/details` | Anonymous for public profile; own editor key; program key | Same target gate; **02-01:** program key currently bypasses private and hidden-project settings. |
| GET | `/api/v1/users/{username}/project/{*name}` | Anonymous for public profile; own editor key; program key | Same target gate; **02-01:** program key currently bypasses private and hidden-project settings. |
| GET | `/api/v1/users/{username}/heartbeats/spans` | Owner editor key or program key | Public callers refused exact spans; **02-01:** any program key is treated as an authorized program. |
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

### 02-01 — Program keys bypass per-user privacy and can resolve private identifiers

- **What:** Any live program key is accepted as sufficient authorization for any user. It can read a private user's stats, hidden project names/details and exact heartbeat spans, and use email or Slack ID lookup to obtain an account ID. Program keys are scoped to a program row, but there is no program-to-user participation, enrollment or consent relation in the schema.
- **Where:** `tracker/crates/server/src/api/read.rs:147-177` creates `Access { owner: false, program: true }` for every valid `Caller::Program`; `:157-160` says only a program the user joined should see hidden projects. `:681-689` permits exact spans when `access.program`. `:700-775` lets any program caller resolve email/Slack identifiers and only audits the read. `tracker/crates/server/src/programs.rs:175-195` records access but does not authorize it. `tracker/crates/server/migrations/0001_init.sql:45-68` defines programs and keys without a participant/grant table.
- **Impact:** A key issued for one program can access another user's private project names and time-of-day activity, and can confirm email/Slack identifiers. This harms participants whose profiles or projects they marked private/hidden, including teenagers whose activity histories reveal work schedules and repositories.
- **How I proved it:** The route gate has no user-program relationship to query; existing `tracker/crates/server/tests/read_api.rs` explicitly expects a program key to read a `users.is_public = false` target and its hidden project. A local loopback HTTP regression using two mock users and a program key is added in `tracker/crates/server/tests/authorization_idor.rs`; its Cargo run is waiting for the mandated shared `C:\ptarget-audit` lock, so runtime result is pending at this checkpoint. No remote service was contacted.
- **Fix:** Pending. Default-deny program-key access to private users, hidden projects, precise spans and identity lookups until there is an explicit per-user grant. Public aggregate reads can continue under the same visibility rules as anonymous callers. Commit hash: pending.
- **Regression test:** `a_program_key_cannot_read_an_unenrolled_private_users_data_over_local_http` (added; not yet run).

## Privacy-promise check

| Promise / decision relevant to HTTP authorization | Status | Evidence |
| --- | --- | --- |
| Project hiding is privacy for the public; only the owner and programs the user joined can see hidden projects. | BROKEN | `api/read.rs:157-160` states the boundary, but `open` grants `program: true` to every valid program key without checking that the user joined it. |
| W6 reviewers receive only the participant-approved derivative and cannot see unrelated private history. | BROKEN / gate still open | W6 is marked Partial and says scoped/expiring reviewer access remains to be implemented. Current `/review/@{username}` handlers accept any username for any reviewer/admin (`web/review.rs:62-94, 932-945`) and load private history. This is noted for a product/access-scope decision; no assignment model exists in this audit scope. |
| Personal settings, device lists, exports and browser sessions are account-scoped. | HELD in reviewed handlers | Queries/writes use `session.user.id` or a credential-derived device/user ID; cross-user local tests are present in `authorization_idor.rs`, pending execution. |
| Page addresses never leave the browser. | Not exercised by these authorization routes | No page-address field or endpoint was found in the reviewed route inputs. Capture/adapter flows are out of scope. |

## Out of area

- W6's broader reviewer assignment/consent model needs a product decision and likely a separate access-grant mechanism. Current reviewer and admin role gates are enforced, but reviewer access is global across usernames.
- Capture/adapters, retention/deletion beyond the account-scoped export/delete routes, and outbound data flows were not audited here.

## Not verified

- The new local integration tests have not completed because Cargo is queued on the shared target directory lock. No claim of a passing regression or full server test suite is made yet.
- I did not launch a standalone server binary; the regression uses `TestApp`, which starts a local loopback Axum listener with mock auth.
- HCA production OIDC, deployed proxy behavior, external program-key consumers and live data were not tested.
