# Operating Parallax

This is a deployable configuration and runbook, not evidence that a production service is running. Record the deployed commit, pinned container digests, region, operator and validation result before onboarding participants.

## Same-origin production deployment

`deploy/compose.yml` runs PostgreSQL, the non-root Rust service and Caddy with the built Astro site. Only Caddy publishes ports. Caddy routes auth, device pairing, API, live stream, settings, public profiles, review, downloads and server assets to Axum; static app/docs remain on the same origin. A failed API call never falls back to the dashboard HTML.

1. Choose a domain and configure DNS. Register HCA's callback as `https://DOMAIN/auth/callback`.
2. Copy `deploy/.env.example` to an untracked `deploy/.env`; use restrictive permissions and real HCA credentials. Use a random URL-safe database password (or percent-encode reserved URI characters).
3. Check that the dedicated `172.30.19.0/24` network does not conflict. If changing it, change both the proxy's fixed address and `PARALLAX_TRUSTED_PROXY`; only the proxy is trusted.
4. Create `deploy/downloads/`. Keep it empty until signed manifests and artifacts have been verified; missing binaries must not be advertised as installable.
5. Run the commands below after authorizing the deployment. Startup migrates the database under a lock before opening the service listener.

```sh
docker compose --env-file deploy/.env -f deploy/compose.yml config --quiet
docker compose --env-file deploy/.env -f deploy/compose.yml build
docker compose --env-file deploy/.env -f deploy/compose.yml up -d --wait
```

The production image requires HTTPS and HCA, rejects mock auth even with an override, and never prints credentials. Treat any source-run `PARALLAX_ALLOW_MOCK_AUTH=1` as a test-only escape hatch that must not appear in a production service. The public origin must not contain a path prefix.

The production Compose configuration explicitly sets `PARALLAX_SELF_DELETE=1`, enabling the account-deletion action advertised on the Privacy page. The signed-in owner opens `/settings`, types their username exactly and submits the confirmation form. The existing same-origin and CSRF checks apply; another account cannot use this flow to delete the owner. An alternative deployment must also set this flag to provide the same controls: the server's unset/default value disables the form and returns 404 from the deletion endpoint.

Deletion removes the live account, activity and linked evidence. It does not remove local logs or previously downloaded copies, and backups expire under the operator's stated policy. Previously moderated/banned accounts may retain the disclosed minimal moderation record; ordinary account deletion does not create that exception. Keep these limits and backup expiry visible in the deployed privacy policy.

The provided PostgreSQL connection uses an isolated container network; the current Rust pool uses `NoTls`. Do not point this build at an untrusted remote database network. A managed database requiring TLS needs an explicitly implemented and tested TLS connection configuration before use.

Pin image digests and the exact source commit in the deployment record after validating them. The example major-version tags are maintainable starting points, not immutable build inputs. Provide an accessible corresponding-source link for the deployed version, including modifications and notices.

## Readiness and observation

`/healthz` is a process liveness check, not a database readiness guarantee. Startup waits for migrations, but a later database outage can leave liveness green. Monitor an authenticated synthetic dashboard read and `SELECT 1` from an operator connection as separate readiness signals.

Measure ingest p50/p95/p99, schema/chain rejections, retries, credit/rebuild lag, dashboard age, pool wait/timeouts, active connections, database/index size, disk free space, backup age and retention failures. Keep request bodies, credentials and private project names out of logs and metric labels. SSE reconnect/poll fallback must show staleness rather than replacing failures with zero.

Initial operating targets are proposals: no loss of acknowledged data, visible staleness and typical ingest-to-dashboard freshness within ten seconds. Record measured results before treating these as guarantees. Set alert thresholds from pilot measurements.

## Backup and restore

Install matching PostgreSQL client tools on the backup worker. `scripts/database.py` creates a custom-format dump plus SHA-256/size manifest, verifies it, and restores only into an empty separate database. Connection URIs stay in environment variables, not command arguments. Backups contain private data and are not encrypted by this script: encrypt off-host copies and restrict access. Never commit them.

```sh
# DATABASE_URL is provided securely by the operator's secret environment.
python3 scripts/database.py backup backups/parallax-YYYY-MM-DD.dump
python3 scripts/database.py verify backups/parallax-YYYY-MM-DD.dump
# PARALLAX_RESTORE_DATABASE_URL must identify an empty isolated target.
python3 scripts/database.py restore backups/parallax-YYYY-MM-DD.dump --report artifacts/restore.json
```

Restore refuses an occupied target. Run the app against the isolated restore with mock or test identity configuration, verify migrations, owner totals, packet permissions, expiry/revocation and device upload continuation, and compare the restored point with the backup manifest. Record the actual recovery point and elapsed recovery time. The included `check-database-recovery.py` proves a synthetic row round-trip; it does not establish production recovery objectives.

Proposed backup policy to approve before the pilot: daily encrypted off-host backups retained for 30 days, with a monthly restore drill. This is operator policy, not an automatic deletion scheduler. Configure the storage lifecycle and verify expiry; include retained bytes and restoration storage in cost estimates. Live account deletion does not instantly remove backup copies. After restoring an older snapshot, replay post-snapshot deletion/revocation records before reopening traffic so erased accounts or grants do not reappear.

## Retention and upgrades

The visible activity horizon is selectable at 30, 90, 180 or 365 days (default 365). The server may keep at most 48 additional hours of raw context immediately before that horizon for bounded replay; disclose an N+2-day raw upper bound. A single derived focus checkpoint per device preserves the class/opaque project at the boundary when unchanged focus began earlier; it does not retain the original event timestamp/hash. Account exports include this derived state, and tool rollups are clamped to the retained horizon. These server controls do not prune old local logs. Submitted packet grants expire after 30 days; immutable snapshots and external acceptance history have a separate lifecycle. Document the exact release's pruning behavior and verify it after changes.

Take a backup before migrations or rule changes. The migrator refuses a database newer than the binary, so rolling an old executable onto a newer schema is not a universal rollback. Revert compatible application code, roll forward a corrective migration, or restore a verified database snapshot with explicit accounting for writes since that snapshot. Keep rule/input versions in evidence so later recalculation cannot silently change an already submitted claim.

## Incident actions

| Incident | First action | Recovery evidence |
| --- | --- | --- |
| Exaggerated or changed credit | Pause affected submission acceptance; retain rule/fixture provenance; compare old/new replay | Corrected totals, independent review and affected-record reconciliation |
| Device or program key compromise | Revoke the exact credential; investigate scoped access without copying private content | New credential tested; old credential denied; audit reviewed |
| Packet disclosed to wrong recipient | Revoke access immediately; identify downloads from audit records | Permission regression test, participant/program communication through the authorized channel; downloaded copies cannot be recalled |
| Database down | Stop accepting writes that cannot commit; preserve offline client queue | Restore/readiness verified; duplicate retry does not inflate totals |
| Disk exhausted | Preserve DB/WAL; stop nonessential workloads; expand or expire authorized data safely | Free-space and acknowledgement checks; no manual deletion of live database files |
| Bad release | Stop promotion and use compatible prior client/server version | Versioned regression, signed artifacts and update/rollback smoke test |

Do not send incident or participant messages automatically from these scripts. Assign a named operator and program contact before live use.
