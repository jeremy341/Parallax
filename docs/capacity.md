# Capacity and all-in cost validation

Target: **15,488 monthly active users**, **109,759 logged hours/month**, **at most $500/month**. These requirements do not specify event frequency or concurrency. About 7.09 logged hours/user/month is arithmetic, not a workload distribution. Capture measurements must supply events/hour, bytes/event with indexes, peak devices, read/review/export mix, retry bursts and retention.

## Reproducible synthetic load

The Rust fixture generator seals content-free events with the same implementation as the client; it makes historical batches and one ordered stream per synthetic device. It never invents real users or accepted hours. Pair fresh test devices in an isolated service and pass each test token through the corresponding environment variable (`PARALLAX_LOAD_TOKEN_0`, etc.). Use one fresh token/device per generated stream so all chains begin at genesis. Do not reuse a personal capture token.

```sh
cd parallax-kairos
cargo run --locked -p parallax-core --example load_fixture -- --output ../artifacts/load-001 --minutes 60 --devices 8 --batch-size 240
cd ..
# Set PARALLAX_LOAD_TOKEN_0 through PARALLAX_LOAD_TOKEN_7 securely.
python3 scripts/load.py --base-url http://localhost:8787 --workload artifacts/load-001/workload.json --concurrency 8 --rate 10 --output artifacts/load-001/result.json
```

The runner preserves each device's batch order, limits concurrency/rate/request count, avoids redirects, records latency and accepted-event counts, and stops a stream when a request fails. Different devices can upload concurrently. Its JSON output contains status/size/latency, not request headers or bodies. `--allow-remote` is an explicit choice for an authorized staging target. A successful replay accepting zero events tests idempotency, not write throughput.

Add read/review/export sessions to `workload.json` using actual test-account paths and environment-backed cookies. Each session has `id` and ordered `requests`; request fields are `name`, `method` (`GET`/`POST`), `path`, `headers`, optional `body_file`, `expected_status`, `repeat` and `interval_ms`. Bodies must stay inside the workload directory. Cookie example:

```json
{"id":"dashboard-reader-0","requests":[{"name":"dashboard","method":"GET","path":"/api/app/dashboard","headers":{"Cookie":{"env":"PARALLAX_LOAD_COOKIE"}},"expected_status":[200],"repeat":20,"interval_ms":2000}]}
```

A redirected sign-in page is a failed read, not dashboard success. For mutation endpoints include the release's actual CSRF/recipient fields and synthetic accounts. Do not put secrets into the workload JSON. Each run must report fixture/workload hash, commit, rule versions, configuration, hardware, database size, retained horizon and whether writes were new or duplicates.

Run steady-state, school/program peak, post-outage upload, large-history dashboard, multi-device and concurrent review/export scenarios. Measure server/database CPU, memory, pool wait, I/O, storage growth and egress alongside HTTP results. A short localhost run cannot establish month-scale retention or hosted capacity. Rate limiting is part of the observed behavior: report 429s rather than disabling protection to obtain a passing number.

## Forecast with explicit assumptions

```sh
python3 scripts/cost.py docs/cost-input.example.json --output artifacts/cost-estimate.json
```

The checked-in file is an illustrative workload with **no price claims**. Missing prices produce `incomplete_prices` and a null budget verdict, not a free-hosting assumption. Replace all workload numbers with pilot measurements and fill dated provider quotes, region, currency/tax basis and source. The tool includes compute, DB compute, retention plus replay context, derived/evidence storage, free-space headroom, backups, egress, monitoring, other costs and a cost buffer. Its result always says capacity has not been independently validated.

Monthly events = logged hours × measured events/hour. Storage uses bytes including index overhead, visible retention + two-day raw context, derived/evidence bytes, and headroom. For backups use measured effective full-copy equivalents, not a count of incremental filenames. Measure post-compression/replication reality rather than multiplying idealized JSON sizes.

For a bundled server price, set component prices already included in the bundle to zero **and explain the inclusion**. Include spare restore capacity, storage growth, optional authentication/observability charges and applicable taxes. Free/subsidized hosting still needs an honest resource allocation and an approved interpretation of the cost cap.

## Sign-off record

| Evidence | Required record |
| --- | --- |
| Workload | Pilot distribution, seed/fixtures, request mix, freshness and burst assumptions |
| Resource run | Commit, machine/container limits, DB bytes, p50/p95/p99, errors, CPU/RAM/I/O/network |
| Recovery | Backup/restore test, measured elapsed time and acknowledged-data reconciliation |
| Prices | Provider quote/invoice date, region, tax/currency basis, all line items and headroom |
| Result | All-in total, load limitations, reviewer and next re-test trigger |

Rerun after material changes to capture frequency, retention, evidence storage or queries. A computed total below $500 is an estimate until the representative workload and current prices are independently reviewed.
