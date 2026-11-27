# Integrated verification: 2026-11-28

Date is recorded in Asia/Kolkata. This report combines the final local integration checks with the earlier operations measurements actually performed in the Linux development workspace. The combined Rust, PostgreSQL, frontend and browser checks passed as recorded below. Remote GitHub Actions started for the published implementation. Their live results are available on [operations PR #6](https://github.com/jeremy341/Parallax/pull/6) and [final integration PR #7](https://github.com/jeremy341/Parallax/pull/7); the local results below remain independently reproducible.

The evidence covers software behavior with synthetic records and disposable databases. Production capacity, physical capture on all three operating systems, participant experience, deployment cost and bounty adoption remain separate validation gates.

## Final combined results

| Check | Observed result | Scope and limits |
| --- | --- | --- |
| Complete active Rust workspace | **37 suites; 878 passed, 0 failed, 14 existing ignored tests** | Ran the combined `parallax-kairos/` workspace with PostgreSQL 17. Counts include the unit, integration and documentation-test suites reported by Cargo; the preserved `kairos/` snapshot is outside this active workspace |
| Ignored Rust tests | 12 graphical/session integration tests and 2 official WakaTime download checks remain ignored | The graphical cases need a suitable display server, compositor, extension or session bus. The download cases execute the official WakaTime CLI or verify its published archives. Ignored tests are not counted as passing |
| Fresh frontend dependency install and type checking | `npm ci` and `npm run check` passed | `check` runs Astro synchronization and TypeScript without emitting output; uses the committed npm lockfile |
| Frontend unit tests | **7 Node tests passed** | Covers the implemented frontend contracts and transformations; included separately from the Rust total |
| Frontend production build | **26 pages built successfully** | Validates the Astro build and generated assets; this does not establish an operational production deployment |
| Synthetic Chromium browser smoke | Desktop and mobile flows passed | Exercises the application presentation and interactions using synthetic API fixtures; separate from the real-server test below |
| Real HTTP, PostgreSQL and Chromium smoke | **Passed against PostgreSQL 17, the Rust server and built Astro pages** | Uses local mock OIDC, a fresh disposable database, synthetic users and sealed fixture activity. No real HCA account, participant recording or external acceptance is involved |
| Operations Python suite | **10 tests passed** | Cost completeness and invalid values; retained storage, backups, egress and buffer calculations; local-only load defaults; request ordering and failure stop; no redirect following; body/header validation; backup checksum corruption; URI credential handling; production mock/plain-HTTP rejection; CPU-time parsing |
| Deployment static checks | Workflow and Compose YAML parsed; entrypoint passed `sh -n`; changed files passed `git diff --check` | Docker execution is unavailable in this local workspace. No local image build, Compose startup or Caddy runtime validation is claimed |

The final Cargo log was `runtime/final-workspace-tests.log`; its summary lines total 878 passing tests and 14 ignored tests across 37 suites. The real integration result was recorded in `runtime/final-live-smoke.log`. These are local run records, not remote CI result links.

### What the real browser integration established

The runnable [live smoke test](../site/tests/live-smoke.ts) exercised the complete local HTTP path, including real database writes and independent browser sessions:

1. The owner and reviewer signed in through the server's local mock OIDC flow.
2. The owner approved a device, and the device obtained an upload token through the normal pairing endpoints.
3. The fixture generator produced **14 sealed synthetic events**, which were uploaded verbatim so their hashes remained valid. The dashboard then returned and displayed stored activity under an opaque project ID.
4. The owner used the UI to explicitly save a readable project label and GitHub repository URL. Those values appeared in the selected draft snapshot.
5. The named reviewer received **404 before submission**. The UI kept submission disabled until the owner checked the explicit snapshot-review confirmation; submission used the preview digest.
6. A separate reviewer browser session opened the scoped inbox and recorded an accepted assessment with supported time reduced to **0.01 hours, or 36 seconds**. The stored snapshot hash remained unchanged.
7. The owner explicitly revoked the grant through the UI. The recipient immediately received **404** on the packet endpoint.
8. No browser page errors were reported. The test shut down its server and removed its randomly named temporary database and fixture directory.

This validates the implemented ingestion, owner context, consent and review flow using synthetic activity. The 36-second assessment is a test assertion, not a verified participant contribution or a Unified Projects DB acceptance record. The browser fixture does not measure the accuracy of actual desktop capture.

The combined PostgreSQL suite also covers the separate acceptance ledger, optimistic revision checks and duplicate prevention; raw metadata rejection; private/public permissions; retained-history deletion; full rebuild across the retention boundary; and immutable packet context after settings change. The [retention boundary tests](../parallax-kairos/crates/server/tests/retention_boundaries.rs) specifically verify that an expired focus event can be deleted while a minimal derived checkpoint preserves retained credit, and that expired replay-context prompts do not recreate old tool rollups.

## Earlier measured operations evidence retained

| Check | Observed result | Scope and limits |
| --- | --- | --- |
| Project label/repository validators | 2 Rust unit tests passed; now included in the combined workspace gate | Optional bounded Unicode labels, control-character rejection, strict GitHub links and malformed/credentialed/query/fragment/subpath rejection |
| Project-settings API | 4 PostgreSQL 17 integration tests passed; now included in the combined workspace gate | Owner vs unrelated account, CSRF, private defaults, invalid updates do not mutate, explicit clearing, stable opaque identity, dashboard/project/export labels, alias-wide visibility, anonymous public-view scope and audit |
| Packet project context | Covered by the fourth project-settings integration test and the combined gate | Legacy automatically inferred repository URLs are excluded until an explicit owner save; only selected project metadata enters a preview; later settings edits leave its stored snapshot and digest unchanged; the recipient sees the frozen values |
| Synthetic load fixture generator | 28 sealed events generated for two devices over five minutes | Opaque project identities and synthetic completed activity only. Generation is not an ingestion-throughput measurement or real human effort |
| Backup/restore | Two synthetic rows survived PostgreSQL 17 custom-format dump/checksum/restore; an occupied restore target was refused | Two randomly named temporary databases were removed afterward. No participant database was used. This does not establish production RPO/RTO, encryption, off-host durability or full application restore readiness |
| Client package tooling | Linux x86-64 debug binaries version 0.1.19 packaged; manifest signed and verified with a throwaway key | Tool smoke only, before final release-version changes. No production trusted key, OS signing, notarization, publication or physical capture test is established |
| License inventory | 344 Rust and 507 npm dependency entries; no missing license declarations in the generated inventory | Declaration inventory at the time of that check. License compatibility, notices, corresponding source and the final deployed version still require release review |
| Footprint sampler | Linux `/proc` sampling completed against a small Python process | Scenario explicitly recorded as `tool-self-check-not-tracker`; these numbers are not tracker resource measurements. Battery and disk I/O were not measured |
| Cost calculator example | Returned `incomplete_prices`, `total_usd: null`, `within_budget: null`, `capacity_validated: false` | Unknown hosting prices correctly prevent a budget-pass claim. Example event-density and storage assumptions are not field measurements |

The owner-settings implementation originated in commit `fe744a9`. Its behavior, later strict-ingestion changes and the retention checkpoints are now covered by the final combined local run above. Individual component test totals in this section are included in the Rust aggregate, rather than additional independent passing tests.

## Reproduce the combined checks

Use the active `parallax-kairos/` workspace, stable Rust, Node.js 24 or newer, the committed lockfiles, and an isolated PostgreSQL 17 cluster. Follow [development.md](development.md) for local setup. The database role needs schema privileges for the API suites and permission to create and remove temporary databases for the live-browser and recovery checks. Keep a matching PostgreSQL 17 `psql` and backup client on `PATH`.

From the repository root, set `PARALLAX_TEST_DATABASE_URL` to that disposable cluster, then run:

```sh
cargo test --manifest-path parallax-kairos/Cargo.toml --locked --workspace -- --test-threads=4
cargo build --manifest-path parallax-kairos/Cargo.toml --locked -p parallax-server
cargo build --manifest-path parallax-kairos/Cargo.toml --locked -p parallax-core --example load_fixture

export PARALLAX_TEST_SERVER_BIN="$PWD/parallax-kairos/target/debug/parallax-server"
export PARALLAX_TEST_FIXTURE_BIN="$PWD/parallax-kairos/target/debug/examples/load_fixture"

cd site
npm ci
npm run check
npm test
npm run build
npx playwright install --with-deps chromium
npm run test:browser
npm run test:live
cd ..

python3 -m unittest discover -s scripts/tests -v
sh -n deploy/entrypoint.sh
```

The binary paths above assume Cargo's default target directory. If `CARGO_TARGET_DIR` is configured, point the two `PARALLAX_TEST_*_BIN` variables at the resulting server and example binaries instead. If Chromium is already installed separately, the test also accepts an absolute `PLAYWRIGHT_EXECUTABLE_PATH`.

`test:live` must run from `site/` after `npm run build`, because it serves that directory's generated `dist/` assets. It starts the Rust server and a local HTTP proxy itself, allocates local ports, uses two independent Chromium contexts and creates its own fresh database. It does not need a separately running Astro development server or HCA credentials. Always point it at a disposable test cluster: the supplied role is intentionally able to create and remove the test's randomly named database.

### Operations reproduction

With the same disposable PostgreSQL cluster configured:

```sh
cargo run --manifest-path parallax-kairos/Cargo.toml --locked -p parallax-core --example load_fixture -- \
  --output artifacts/load-fixture --minutes 5 --devices 2
python3 scripts/check-database-recovery.py --output artifacts/recovery-smoke.json
```

Use an empty fixture output directory. An older `pg_dump` cannot dump a newer major server; CI installs PostgreSQL 17 clients using the [PostgreSQL project's Ubuntu repository instructions](https://www.postgresql.org/download/linux/ubuntu/).

The package smoke can be repeated after a native build with `scripts/package-client.py --target linux-x86_64 --binaries PATH_TO_NATIVE_BINARIES --test-key --output artifacts/client-smoke`. Use the correct target for the host; the script executes each native binary to check its version. A throwaway-key artifact must never be promoted as a production release.

Local reports and binary outputs are intentionally ignored under `artifacts/`; they contain only synthetic/tool checks here. Record final release inputs and approved, scrubbed evidence in the submission ledger. Keep participant records, credentials, private logs and database backups outside source control.

## CI coverage and remaining external evidence

The [root CI workflow](../.github/workflows/ci.yml) now includes the real `npm run test:live` gate in its Rust/PostgreSQL job. It provisions PostgreSQL 17, builds the Rust server and fixture generator, installs Node/Chromium, builds the Astro site, and runs the same real HTTP ingestion-and-consent test. Separate workflow steps cover the complete Rust suite, migrations, synthetic fixture generation, backup recovery, frontend checks, synthetic browser flows and operations checks. **This records configured coverage; a remote GitHub Actions run result has not yet been observed.**

The [pilot protocol](pilot.md), [capacity procedure](capacity.md), [release checklist](release.md) and [submission ledger](submission.md) define the remaining checks that require participants, intended hardware, operator accounts or organizer confirmation. Outstanding evidence includes:

- Docker image execution, Compose startup and runtime reverse-proxy behavior in the intended deployment environment.
- Real capture, installation and resource/battery impact on physical Windows, macOS and Linux systems, including the relevant graphical-session integrations.
- Independent pilot accuracy, reviewer usefulness, beginner comprehension and user trust.
- Real ingestion load and storage growth, actual all-in hosting costs, and a measured budget/capacity result.
- Production signing/notarization, trusted update delivery, release publication and public repository status.
- Verified Unified Projects DB acceptance and the separate weighted-project and accepted-hour adoption thresholds.

None of these external results is supplied by the local synthetic checks in this report.

## Final configuration and review handoff

The full proposed tracker is available through the ordered open PR stack: [plan #2](https://github.com/jeremy341/Parallax/pull/2), [accounting #3](https://github.com/jeremy341/Parallax/pull/3), [privacy and review #4](https://github.com/jeremy341/Parallax/pull/4), [product #5](https://github.com/jeremy341/Parallax/pull/5), [operations #6](https://github.com/jeremy341/Parallax/pull/6), and [integration #7](https://github.com/jeremy341/Parallax/pull/7). Main remains at `0a144a6db89c9063e6dbc4964eddc4fed2f1ae9a`; no merge or deployment was performed.

Final configuration review also corrected the proxy's address reservation and graceful shutdown signal. The production preset and local quickstart explicitly enable the existing self-service deletion flow with `PARALLAX_SELF_DELETE=1`; owner authentication, same-origin/CSRF checks and exact username confirmation remain enforced. This fixes an otherwise hidden deletion form without changing deletion authorization. Compose YAML and the relevant documentation diff were checked.

The completed [plan](../plan.md) contains the actual API contract, implementation map, recorded organizer conditions, privacy/retention semantics and all remaining external release/bounty gates. Remote CI conclusions should be read from the linked run/check records, rather than inferred from these local measurements.
