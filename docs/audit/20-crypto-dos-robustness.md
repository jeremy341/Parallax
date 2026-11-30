# Cross-cutting robustness and cryptography

Scope: Reviewed bearer/session/device/program token generation and validation in tracker/crates/server/src/util.rs, auth/{mod,oidc,mock}.rs, accounts.rs, programs.rs, security.rs and api/device.rs; event ingestion and credit rebuilds in api/events.rs and server/src/credit.rs; core event hashing, credit rules and interval union; local agent API request bounds; and CLI OAuth loopback and agent-hook input. Reviewed selected source readers for file bounds. Did not review the browser extension's URL handling, every local source adapter, deployment proxy settings, or production traffic.

## Summary: counts by severity

Medium: 3. Low: 2. Critical: 0. High: 0. Info: 0. Five findings are fixed and have passing regression checks. An unauthenticated caller could previously allocate a limiter entry for every made-up device poll token; a paired device could overflow a prompt-word rollup; and fragmented daily spans could make credit rebuilding quadratic. Mock authentication also used a 40-bit identity suffix, and the CLI Stop hook read an entire transcript file into memory.

Cryptographic inventory: 32-byte getrandom bearer/session/state/verifier values, UUIDv4 editor keys, 16-byte CSP nonces, RFC 7636 S256 challenges, and 32-byte program/poll tokens. Bearer/session/API tokens are stored as full BLAKE3 digests; CSRF is a context-specific BLAKE3 derive_key from the session token. Short-lived OAuth flow rows keep the nonce and PKCE verifier needed for the token exchange. The 8-character device confirmation code is not itself a bearer token; the paired flow has a separate 32-byte poll token. Other shortened hashes are asset cache-busters or displayed key prefixes, not authentication values; key revocation refuses ambiguous prefixes. No practical timing oracle was confirmed in the scoped secret comparisons.

## Findings table

| ID | Severity | Type | Confidence | Status | Title |
|---|---|---|---|---|---|
| 20-01 | Medium | security | High | FIXED | Arbitrary device poll tokens grew the rate-limit map |
| 20-02 | Medium | bug | High | FIXED | Prompt word aggregation overflowed on hostile counts |
| 20-03 | Medium | security | High | FIXED | Credit carving rescanned fragmented coverage quadratically |
| 20-04 | Low | security | High | FIXED | Mock identity subjects used only 40 hash bits |
| 20-05 | Low | security | High | FIXED | CLI hook read unbounded transcript files |

## Details

### 20-01 — Arbitrary device poll tokens grew the rate-limit map

**What:** The unauthenticated poll route hashed any nonempty token up to 128 characters and inserted that hash into a process-wide HashMap before checking for a live device-code row. The route had no IP-keyed limit. Cleanup ran every five minutes, and each miss also performed a database delete and lookup.

**Where:** tracker/crates/server/src/api/device.rs:139-170; tracker/crates/server/src/limits.rs:16-84; tracker/crates/server/src/jobs.rs:5-15, 31-36; route limits in tracker/crates/server/src/lib.rs:169-182.

**Impact:** A remote caller without a device token could grow server memory with unique poll_token values and consume database work and connection capacity. Rotating the token bypassed the per-token rate limit.

**How I proved it:** On the pre-fix code, the local integration test failed with “unknown tokens allocated rate-limit keys: 0 -> 128”. After the fix the same test passed. The full local devices integration suite passed 19/19.

**Fix:** Commit 8d2d8d2 adds a per-IP poll guard and only applies the per-token limiter after the token matches a live flow.

**Regression test:** unknown_poll_tokens_do_not_add_entries_to_the_per_token_limiter.

### 20-02 — Prompt word aggregation overflowed on hostile counts

**What:** Prompt.words is supplied by the paired device. The daily rollup parsed each count as i64 and used unchecked sum + words. Two valid same-day prompt events with i64::MAX and 1 panicked in a debug server; release builds could wrap and store a false negative total.

**Where:** tracker/crates/server/src/credit.rs:439-470; input shape in tracker/crates/core/src/event.rs:98-129; upload persistence in tracker/crates/server/src/api/events.rs:103-127, 208-235.

**Impact:** A paired device could make its upload fail while the daily rollup ran or store a corrupt prompt-word statistic. This did not alter V10 credited seconds.

**How I proved it:** On pre-fix code the local tools integration test failed with “attempt to add with overflow” at the unchecked sum. After the fix the same upload succeeded and the unrepresentable total stayed NULL. The tools integration suite passed 6/6; the server unit suite passed 104/104.

**Fix:** Commit 42b440e uses checked_add and leaves an overflowing total unknown, matching the existing behavior for absent or invalid word counts.

**Regression test:** overflowing_prompt_word_totals_are_omitted_instead_of_wrapping; prompt_word_totals_become_unknown_on_overflow_or_missing_input.

### 20-03 — Credit carving rescanned fragmented coverage quadratically

**What:** The previous carve implementation stored coverage in a Vec without merging adjacent intervals. High-priority disjoint spans followed by broad lower-priority spans inserted every gap into the middle of the Vec; each later broad span rescanned the growing list.

**Where:** tracker/crates/server/src/credit.rs:292-321 in the pre-fix baseline; rebuild_days calls carve for counted and agent spans at tracker/crates/server/src/credit.rs:349-369.

**Impact:** An account with many fragmented spans could make each upload's same-day rebuild burn increasing CPU while holding a transaction and the per-user rebuild lock, delaying later uploads for that user and occupying pool connections.

**How I proved it:** Source tracing showed a full covered[first..] scan and vector insert for each uncovered gap. The replacement passed a deterministic 128-case comparison against the former algorithm and an adversarial test with 2,500 disjoint spans followed by 2,500 covering spans. Both passed in the 104-test server unit suite.

**Fix:** Commit 42b440e stores coalesced coverage in an ordered map and emits only the uncovered gaps, preserving the previous interval results while avoiding repeated scans of adjacent coverage.

**Regression tests:** carving_matches_the_reference_for_generated_interval_sets; repeated_covering_spans_over_disjoint_intervals.

### 20-04 — Mock identity subjects used only 40 hash bits

**What:** Mock login derived hca_sub from the first ten hexadecimal characters of BLAKE3(email-or-name). Distinct mock identities with the same 40-bit prefix map to the same users.hca_sub; accounts::upsert then refreshes that existing account.

**Where:** tracker/crates/server/src/auth/mock.rs:66, 217; tracker/crates/server/src/accounts.rs:94-124.

**Impact:** In a server explicitly configured for mock auth, colliding identities could share an account and its profile/statistics. This path is not used by HCA production auth; the finding is limited to opt-in mock deployments.

**How I proved it:** Traced mock subject construction through the unique hca_sub lookup/insert path. The unit test verifies mock subjects retain all 64 hexadecimal digest characters and distinct fixture seeds remain distinct.

**Fix:** Commit 8ea4ad3 uses the complete BLAKE3 digest for mock subjects.

**Regression test:** auth::mock::tests::mock_identity_uses_the_full_digest.

### 20-05 — CLI hook read unbounded transcript files

**What:** A Stop hook's JSON input was capped at 16 MiB, but its transcript_path was passed to fs::read with no size limit before parsing the final turn.

**Where:** tracker/crates/cli/src/hook.rs:12, 72; bounded reader in tracker/crates/cli/src/hook_io.rs:4-20.

**Impact:** A local agent hook or malformed transcript path could force the CLI to allocate and scan a file of arbitrary size. An oversized transcript now produces empty reply statistics while still emitting ReplyDone, so it does not leave agent runtime open.

**How I proved it:** The bounded-reader regression test checks exact-limit and over-limit inputs, and that an oversized transcript returns empty reply statistics so the Stop event still closes the agent turn. It passed within the full CLI suite (35/35) on the Windows host-target build; at most 16 MiB plus one byte is read.

**Fix:** Commits 2e39e01 and 7b1a063 cap the read at 16 MiB and preserve the Stop close event for oversized transcripts. Commits 3d58a51, a139b0f and 0a03f89 make the regression helper portable and warning-free.

**Regression test:** hook_io::tests::transcript_reader_stops_after_the_configured_limit.

## Privacy-promise check

- Count overlapping human activity once and keep agent runtime separate: HELD. Server recomputation locks the user row, carves overlaps once, and stores agent spans separately. The concurrent overlapping-device test and retry test both pass.
- Do not retain or upload prompt text: HELD for the reviewed CLI hook path. The hook reads a transcript to derive word/tool/file counts and emits summary fields only; raw transcript text is not part of the Event payload.
- Page addresses never leave the browser: NOT VERIFIED. Browser extension collection and transport were not in this review's files.
- Product has no AI model or inference dependency: NOT VERIFIED across the full site and extension workspace; no inference client was in the reviewed server/core paths.

## Out of area

- The browser extension page-address flow belongs to the extension auditor and remains unverified here.
- tracker/crates/core/src/sources/claude_history.rs:58 reads the entire appended byte range between polls. A very large local log append could allocate memory proportional to that delta. This belongs to the agent source-reader review; no change was made in this worktree.

## Not verified

- No production service, third party, real account or non-disposable user data was used. Tests used the disposable local audit_20 database; it was removed after testing.
- The server pool is capped at 16 connections with a 10-second acquisition wait. No explicit SQL statement_timeout was found, but long-query exhaustion was not reproduced.
- Slow network clients, deployment proxy timeouts, the full local API socket behavior, all agent source readers, and browser extension privacy flows were not exhaustively tested.
- Secret timing was reviewed statically. Bearer tokens are high-entropy values, are stored as full BLAKE3 digests, and no practical remote timing oracle was confirmed for the scoped token/nonce comparisons.
- Rust tests used the required shared CARGO_TARGET_DIR with the Windows host target triple, because the default shared-target output had stale generated paths from another worktree.
