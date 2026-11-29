# Tracking, counting and dashboard specification

**Recommendation:** keep the Rust tracker and restored Axum/PostgreSQL server. Make one real recording flow through the current React dashboard before changing the whole scoring engine or adding more integrations. Keep the current V8 calculation as a versioned comparison baseline, not as independently validated truth.

## What is known at the merged PR baseline

The [feature inventory](https://github.com/jeremy341/Parallax/blob/main/FEATURES.md) documents foreground/project signals, a 60-bit-per-minute presence mask, append-only local events, readable harness lifecycle metadata, batch upload, Git evidence, and pause/exclusions. [PR #1](https://github.com/jeremy341/Parallax/pull/1) says the restored PostgreSQL-backed server tests were not run and the dashboard has shown sample data, without live history or overlap splits. These are baseline observations, not claims about an uninspected local checkout.

## Processing contract

1. **Capture locally:** for each adapter, record event ID, schema version, pseudonymous device/project IDs, observed time, event type, coarse confidence/coverage and harness category when relevant. Use focus, presence and harness lifecycle to build intervals. Do not capture prompt text, input characters, body text, window names or raw paths in routine upload. Git/test/editor metadata corroborates activity; a large diff can never earn time by itself.
2. **Normalize intervals:** use integer seconds and half-open intervals [start, end). Keep UTC for storage and an explicit timezone for day buckets. Align on a replayable wall-clock mapping, detect skew/sleep, and split across date/project/category boundaries. An open agent event gets a bounded expiry, then uncertainty, not an endless interval.
3. **Compute disjoint categories:** human-only, human + agent, agent-only, and unknown where attribution or coverage is insufficient. Human counted time = human-only + overlap. Unknown and agent-only never add to the displayed counted total. Cap total human time at elapsed wall-clock time across devices; ambiguous simultaneous projects remain unassigned rather than being counted twice.
4. **Sync and aggregate:** retain the existing authenticated events endpoint where compatible. Replay the same batch twice and require identical totals; tolerate retries and gaps without advancing silently across missing data. Deduplicate by device/event ID, use explicit cursor acknowledgments, and recompute affected buckets for late data. Keep formula version and input provenance so a reviewer can reproduce a total. A local hash chain detects some changes but does not prove inputs are genuine.
5. **Serve the React views:** extend existing /api/app/me, /api/app/dashboard and /api/app/project contracts. Return range and timezone, project/date/category totals, last updated time, coverage status and rule version. Distinguish genuine zero from missing/not-yet-supported data. Return the three category totals plus unknown; close the same range totals between Today, Trends, Projects and export.

## First vertical slice

- Restore/build in the actual repo root, provision a disposable PostgreSQL instance, run migrations and execute the restored server integration suite. Record commands, commit, exit status and failures in the run record.
- Push a known mixed human/agent fixture through the real ingest and API. Compare exact fixture results with API and dashboard totals. Exercise filters, past days, the calendar, empty accounts, reconnect and day boundaries without demo flags.
- Shadow-run an evidence-led rule against V8. Do not change payout-affecting totals without a tracked comparison and validation. Keep active reading or thinking without strong signals as unknown, then test whether safe signals can reduce it.
- Document adapter capability fields, fixtures, schema compatibility, and fallback for unsupported harnesses or OS inputs. Choose pilot integrations based on observed demand rather than adding every adapter before launch.

[Relevant baseline audit](https://github.com/jeremy341/Parallax/blob/main/KAIROS_AUDIT.md): prompt-length estimates, non-space scripts, paste cutoffs, mouse-only activity and focus bridging are known sources of bias to test or remove.
