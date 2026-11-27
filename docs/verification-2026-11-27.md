# Operations and project-settings verification — 2026-11-27

This is a record of checks actually run in the Linux development workspace. It is not a production capacity report, participant study, native three-OS capture certification, release-signing record or accepted-project/hour total. The final integrated branch must run its full CI gates after combining parallel changes.

## Results

| Check | Observed result | Scope and limits |
| --- | --- | --- |
| Operations Python suite | 10 tests passed | Cost completeness/invalid values, retained storage/backups/egress/buffer calculation, local-only load defaults, request ordering and failure stop, no redirect following, body/header validation, backup checksum corruption, URI credential handling, production mock/plain-HTTP rejection and CPU-time parsing |
| Project label/repository validators | 2 Rust unit tests passed | Optional bounded Unicode labels, control-character rejection, strict GitHub links and malformed/credentialed/query/fragment/subpath rejection |
| Project-settings API | 4 PostgreSQL 17 integration tests passed | Owner vs unrelated account, CSRF, private defaults, invalid updates do not mutate, explicit clearing, stable opaque identity, dashboard/project/export labels, alias-wide visibility, anonymous public-view scope and audit |
| Packet project context | Covered by the fourth integration test | Legacy automatically inferred repository URL is excluded until an explicit owner save; only selected project metadata enters the preview; later settings edits leave the stored snapshot and digest unchanged; the recipient sees the frozen values |
| Synthetic load fixture generator | 28 sealed events generated for two devices over five minutes | Opaque project identities; synthetic completed activity only. Generation is not an ingestion-throughput measurement or real human effort |
| Backup/restore | Two synthetic rows survived PostgreSQL 17 custom-format dump/checksum/restore; occupied restore target was refused | Two randomly named temporary databases, removed afterward. No participant database used. This does not establish production RPO/RTO, encryption, off-host durability or application restore readiness |
| Client package tooling | Linux x86-64 debug binaries version 0.1.19 packaged, manifest signed and verified using a throwaway key | Tool smoke only, before final release-version changes; no production trusted key, OS signing, notarization, publication or physical capture test |
| License inventory | 344 Rust and 507 npm dependency entries; no missing license declarations in the generated inventory | Declaration inventory only. License compatibility, notices, corresponding source and the final deployed version still need release review |
| Footprint sampler | Linux `/proc` sampling completed against a small Python process | Scenario explicitly recorded as `tool-self-check-not-tracker`; the resulting numbers are not tracker resource measurements. Battery and disk I/O were not measured |
| Cost calculator example | Returned `incomplete_prices`, `total_usd: null`, `within_budget: null`, `capacity_validated: false` | Unknown hosting prices correctly prevent a budget-pass claim; example event density/storage assumptions are not field measurements |
| Deployment static checks | Both workflow files and both Compose files parsed; entrypoint passed `sh -n`; changed files passed `git diff --check` | Docker is unavailable in the local workspace. No image build, Compose startup or Caddy runtime validation is claimed; root CI defines those configuration checks |

The owner settings implementation is commit `fe744a9`. Its parent in the operations worktree already included the consent/accounting integration through `e4ea056`; later strict-metadata and retention-checkpoint changes require the final combined regression run. The local worktree integration merge is not a separate product feature.

## Reproduce the substantive checks

From the repository root, with the development toolchains and a disposable PostgreSQL 17 cluster configured as described in [development.md](development.md):

```sh
python3 -m unittest discover -s scripts/tests -v
sh -n deploy/entrypoint.sh
cd parallax-kairos
cargo test --locked -p parallax-server --lib project_settings -- --test-threads=2
cargo test --locked -p parallax-server --test project_settings -- --test-threads=4
cargo run --locked -p parallax-core --example load_fixture -- \
  --output ../artifacts/load-fixture --minutes 5 --devices 2
cd ..
python3 scripts/check-database-recovery.py --output artifacts/recovery-smoke.json
```

Use an empty fixture output directory. The API tests read `PARALLAX_TEST_DATABASE_URL`; recovery additionally requires permission to create and remove its own temporary databases. Keep the matching PostgreSQL client version on `PATH` because an older `pg_dump` cannot dump a newer major server. CI explicitly installs PostgreSQL 17 clients using the [PostgreSQL project's Ubuntu repository instructions](https://www.postgresql.org/download/linux/ubuntu/).

The package smoke can be repeated after a native build with `scripts/package-client.py --target linux-x86_64 --binaries PATH_TO_NATIVE_BINARIES --test-key --output artifacts/client-smoke`. Use the correct target for the host; the script executes each native binary to check its version. A throwaway-key artifact must never be promoted as a production release.

Local reports and binary outputs are intentionally ignored under `artifacts/`; they contain only synthetic/tool checks here. Record final release inputs and approved, scrubbed evidence in the submission ledger. Keep participant records, credentials, private logs and database backups outside source control.

## Remaining external evidence

The [pilot protocol](pilot.md), [capacity procedure](capacity.md), [release checklist](release.md) and [submission ledger](submission.md) identify the checks that require real participants, intended hardware, operator accounts or organizer confirmation. In particular, independent pilot accuracy and beginner trust, actual all-in hosting costs under the target load, physical capture/battery impact, signed releases, public repository status, Unified Projects DB acceptance and the separate weighted-project/accepted-hour thresholds remain externally verifiable gates. None is established by the checks above.
