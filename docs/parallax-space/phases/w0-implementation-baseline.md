# W0 Implementation Baseline

[Source in Parallax Space](https://chatgpt.com/space/page_707ad8b0d6448191bacdde15129a7eea)

**Partial · 29 November 2026.** PR #10 merged and its checks passed; integration reconciliation and a physical trace are still open.

Settle on one reproducible candidate for the recorded-evidence product. The V10 time-tracking merge is a strong baseline, not completion of the wider integration.

[Back to the phase checklist](../checklist.md) · [Implementation documents](../implementation.md)

# What is in place

- [x] [PR #10](https://github.com/jeremy341/Parallax/pull/10) merged to `main` at `1ec917e`. [Rust, site and extension CI](https://github.com/jeremy341/Parallax/actions/runs/46282126083) and the [Nest artifact build](https://github.com/jeremy341/Parallax/actions/runs/46282731673) passed.

- [x] The upgrade fixture preserves earlier totals, exercises new activity across the cutoff, and keeps old event data available for replay.

# Work still open

- [ ] Inventory the unmerged integration work, retain unique behavior and attribution, and land the intended pieces without blindly merging the old branch. The [branch comparison](https://github.com/jeremy341/Parallax/compare/main...395271c4cd77be161a259f7ff261b0a7142f8fb4) still shows divergence.

- [ ] Run PostgreSQL, API, dashboard, and native builds on the same recorded-evidence candidate.

- [ ] Port the consent/evidence packet, project label and retention changes onto live `tracker/` with new, forward-only migration numbers. The old integration migrations 11–13 reuse IDs already assigned on main. The [migration runner](https://github.com/jeremy341/Parallax/blob/1ec917e9905f394093a9e7c31205e66e3b834d32/tracker/crates/server/src/db.rs#L53) skips by number; do not renumber or overwrite applied history.

- [ ] Test upgrade from a disposable copy of the migration-19 schema as well as the [fresh-database browser smoke](https://github.com/jeremy341/Parallax/blob/395271c4cd77be161a259f7ff261b0a7142f8fb4/site/tests/live-smoke.ts). Seed a past V10-counted day and a private project. Assert old totals and visibility survive; create a packet, verify reviewer access and revoke it.

- [ ] Rehearse recovery after the candidate commits its new migration but fails health checks. The current [Nest rollback](https://github.com/jeremy341/Parallax/blob/1ec917e9905f394093a9e7c31205e66e3b834d32/tracker/deploy/nest/deploy_from_main.py#L200) restores the launcher only. In a disposable database, the migration-19 build rejected an additive migration-20 schema. Choose and test a known-good binary that understands the new schema or a verified restore under a controlled write window. Do not release the integration until this works.

- [ ] Trace one real session from a linked device into Today, Trends and Projects. Verify timezone boundaries, project selection, filters and empty states.

# Done when

Record the candidate SHA, reproducible checks, one real activity trace, and a passed established-database upgrade and rollback rehearsal. A fresh-database pass alone does not close W0.

# Sources

[Consolidated plan, workstream W0](../archive/plan-2026-11-28/01-consolidated-implementation-plan.md) · [PR #10](https://github.com/jeremy341/Parallax/pull/10) · [PR validation](https://github.com/jeremy341/Parallax/actions/runs/46282126083) · [Nest artifact build](https://github.com/jeremy341/Parallax/actions/runs/46282731673) · [Integration branch comparison](https://github.com/jeremy341/Parallax/compare/main...395271c4cd77be161a259f7ff261b0a7142f8fb4)
