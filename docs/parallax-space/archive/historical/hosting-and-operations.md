# Hosting, performance and operations

**Cap:** $500/month for 15,488 monthly active users and 109,759 logged hours/month. This is an all-in budget target, not a forecast. No live costs or capacity have been measured in this planning pass.

## Workload assumptions and measurement

- Logged time is not the same as online time or number of events. At the required scale, logged time averages about **7.1 hours per active user per month**. Measure uploaded bytes per logged hour, events/batch, active devices, duplicate retries, late replay, reads per visit, peak traffic and retention from the pilot; put those inputs on the load-run record.
- Generate synthetic loads from the measured distribution and add an explicit burst case for school/program peaks and post-outage retries. Exercise writes, dashboard reads, reviewer packets and exports together. Capture request p50/p95/p99, errors, DB connections/CPU/storage, delayed data, queue lag and egress.
- Preserve compact batches/idempotency, indexed project/time queries, and daily rollups for normal dashboard views. Add caches, background queues or replicas only where observed bottlenecks justify them. Do not use unbounded raw event retention to meet UI requirements.
- Proposed operational starting goals: no loss of acknowledged records, visible staleness when behind, and dashboard updates within 10 seconds of a typical successful sync. Measure and revise these project targets before claiming “real time.”

## Monthly budget worksheet

| Line | Usage assumption | Unit cost and date verified | Forecast |
|---|---|---|---|
| App compute | | | |
| PostgreSQL compute and storage | | | |
| Backups and restore storage | | | |
| Review packet/object storage | | | |
| Bandwidth and egress | | | |
| Logs, metrics, domains and other tooling | | | |
| Headroom / expected growth buffer | | | |
| **All-in monthly total** | | | **Must be ≤ $500** |

## Operating checklist

- Cut a staging deployment from a tagged commit; verify encrypted transport, environment-only credentials, reversible migrations, observability and alert thresholds.
- Test backup restore, device revocation, dependency/rule rollback, batch replay and database timeouts. Give every failure a user-visible state and document which recovery action is safe to repeat.
- Run the required load scenario and retain version, setup, seed, raw measurements and pricing evidence. Sign off only after the $500 target includes storage, backups, review data and bandwidth. Re-run after major capture, retention or query changes.
