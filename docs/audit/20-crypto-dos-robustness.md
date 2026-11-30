# Cross-cutting robustness and cryptography

Scope: In progress. Reviewed Rust server token/session/device-code generation and validation in `server/src/{util,auth,accounts,programs,api/device}.rs`; event ingestion in `server/src/api/events.rs`; per-request rate limiting and DB pool bounds in `server/src/{limits,db,jobs,lib}.rs`; credit rebuild and interval carving in `server/src/credit.rs`; core event hashing, time validation and credit inputs in `core/src/{event,credit,lib}.rs`. The `tracker/extension`, agent source readers, CLI parsers, local API, and full deployment/network behavior remain to be reviewed.

## Summary: counts by severity

Medium: 3 (2 security/resource-exhaustion, 1 data-integrity/availability). Critical: 0. High: 0. Low: 0. Info: 0. Two confirmed input-handling defects let an unauthenticated caller grow the server's limiter map with arbitrary device poll tokens and let a paired device overflow daily prompt-word aggregation. A third confirmed algorithmic DoS affects credit rebuilds for accounts with many fragmented spans. A coalescing-map fix and regression cases are in progress; no test has passed yet, so all findings remain OPEN in this checkpoint.

## Findings table

| ID | Severity | Type | Confidence | Status | Title |
|---|---|---|---|---|---|
| 20-01 | Medium | security | High | OPEN | Arbitrary device poll tokens allocate unbounded limiter entries |
| 20-02 | Medium | bug | High | OPEN | Prompt word aggregation overflows on hostile counts |
| 20-03 | Medium | security | High | OPEN | Credit carving rescans fragmented coverage quadratically |

## Details

### 20-01 — Arbitrary device poll tokens allocate unbounded limiter entries

**What:** The unauthenticated poll handler hashes any nonempty token up to 128 characters and inserts that hash into a process-wide `HashMap` rate limiter before checking whether a device-code row exists. The public poll route has a 4 KiB body limit but no IP-keyed rate limit. Cleanup runs every five minutes, so each distinct invalid token can retain another map entry until cleanup; each request also performs a delete and follow-up lookup against Postgres.

**Where:** `tracker/crates/server/src/api/device.rs:139-164`; `tracker/crates/server/src/limits.rs:49-84, 129-137`; `tracker/crates/server/src/jobs.rs:5-15, 31-36`; route setup in `tracker/crates/server/src/lib.rs:169-182`.

**Impact:** An unauthenticated remote caller can send many unique `poll_token` values to consume server memory, rate-limit lock time, DB work, and pool capacity. The per-token limiter does not throttle a caller that changes the token on every request.

**How I proved it:** Traced the public route to `poll()`: `limits::check(DevicePoll, hash(token))` precedes the DB lookup, while `Limiter::check` inserts every first-seen key and `cleanup()` is scheduled every 300 seconds. Added `unknown_poll_tokens_do_not_add_entries_to_the_per_token_limiter` to send 128 distinct invalid tokens and assert limiter growth is bounded. The regression test is pending; the shared Cargo target was locked by parallel audit builds before this checkpoint.

**Fix:** None committed yet. Planned fix: add a per-IP poll guard and apply per-token rate limiting only after confirming the poll token belongs to a live flow.

**Regression test:** `unknown_poll_tokens_do_not_add_entries_to_the_per_token_limiter` (pending).

### 20-02 — Prompt word aggregation overflows on hostile counts

**What:** `Prompt.words` is supplied by the paired device. Daily aggregation parses each value as `i64` and adds it with unchecked `sum + w`. Two accepted prompt events with `words = i64::MAX` and `words = 1` overflow. Debug builds panic while rebuilding the daily rollup; release builds can wrap the stored aggregate to a negative value.

**Where:** `tracker/crates/server/src/credit.rs:400-430` (prompt-word rollup); input type in `tracker/crates/core/src/event.rs:99-129`; upload persistence in `tracker/crates/server/src/api/events.rs:103-127, 208-235`.

**Impact:** A paired device can make its event upload fail during credit/rollup rebuild or persist a false daily word total. This does not directly change V10 credited seconds, but it breaks ingestion and the integrity of prompt statistics.

**How I proved it:** Followed `events` JSON through the accepted upload and `rebuild_tools`; the test fixture constructs two same-day prompts whose individually representable counts overflow only when summed. Added `overflowing_prompt_word_totals_are_omitted_instead_of_wrapping`; the regression test is pending because the shared Cargo target is still locked.

**Fix:** None committed yet. Planned fix: use `checked_add` and leave the aggregate unknown on overflow, matching the existing behavior for missing or unparseable word counts.

**Regression test:** `overflowing_prompt_word_totals_are_omitted_instead_of_wrapping` (pending).

### 20-03 — Credit carving rescans fragmented coverage quadratically

**What:** `carve()` stores covered intervals in a sorted `Vec` without merging adjacent intervals. After high-priority disjoint spans are followed by a broad lower-priority span, it inserts every uncovered gap into the middle of that vector. Further broad spans scan all those adjacent entries again. Both scanning and middle insertion grow quadratically with the number of fragments.

**Where:** `tracker/crates/server/src/credit.rs:291-350`; `rebuild_days()` calls `carve()` for both counted and agent spans at `tracker/crates/server/src/credit.rs:349-364`.

**Impact:** A participant can accumulate fragmented spans through uploads that make each subsequent same-day rebuild burn increasing CPU while holding a DB transaction and the per-user rebuild lock. A sufficiently large account can cause long uploads and stall other work for that user.

**How I proved it:** The former loop scans `covered[first..]` for every piece and inserts each new gap into the vector. Added `repeated_covering_spans_over_disjoint_intervals` with 3,500 disjoint intervals and 3,500 covering spans. Its timing and output are pending local test execution.

**Fix:** A work-in-progress coalesced `BTreeMap` coverage set is included in this checkpoint; it is not yet validated and the finding remains OPEN.

**Regression test:** `repeated_covering_spans_over_disjoint_intervals` (pending).

## Privacy-promise check

- Secret handling relevant to this area: HELD on source inspection. Session, device, program and poll tokens use OS randomness; bearer values are stored as full BLAKE3 hashes. No real credentials were read or copied.
- V10 counted-time boundary: HELD on source inspection. Event timestamps are finite, positive and capped at five minutes into the future in `server/src/api/events.rs`; V10 observed-time credit is separate from agent runtime. This audit has not yet run the accounting integration suite.
- “Page addresses never leave the browser”: NOT VERIFIED here; extension collection/transmission is outside this checkpoint's reviewed files.

## Out of area

None confirmed yet. The browser extension and adapter privacy flows remain to be reviewed in the remaining scope.

## Not verified

- No regression test has completed yet; Cargo is waiting on the audit-shared `C:\ptarget-audit` build lock.
- Mock auth, CSP nonce, CSRF, PKCE, editor-key and program-key paths were traced statically, but no collision/timing test was run.
- Agent, CLI, extension, Rust source-reader, full SQL statement-timeout and slow-client behavior remain outstanding.
- No test used the live service, any third party, or non-disposable user data. The disposable `audit_20` database has been created but has not yet been used.
