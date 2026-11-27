# Parallax

Parallax is a passive tracker for people building with AI. It separates human work, human/agent overlap, unattended agent runtime and uncertain recorded activity. An hour in the tracker is an estimate supported by observations; it is not an automatic verdict that someone learned or earned a program award.

The active implementation is **`parallax-kairos/`** (Rust client, replay engine and Axum/PostgreSQL service) and **`site/`** (Astro/React dashboard). `kairos/` preserves the upstream snapshot and is not the development workspace.

## Build and run locally

Requirements: a current stable Rust toolchain, Node.js 24 or newer, npm, and PostgreSQL 17. Dependency versions are retained in the lockfiles. Use an isolated development database, never a live participant database for tests.

```sh
git clone https://github.com/jeremy341/Parallax.git
cd Parallax
docker compose -f deploy/compose.dev.yml up -d --wait
export DATABASE_URL=postgres://parallax:parallax_local_only@127.0.0.1:55432/parallax
export PARALLAX_AUTH=mock
export PARALLAX_SELF_DELETE=1
export PUBLIC_URL=http://localhost:4321
cd parallax-kairos
cargo run --locked -p parallax-server -- migrate
cargo run --locked -p parallax-server -- serve
```

In another terminal, run `npm ci && npm run dev` in `site/`. Follow [local development](docs/development.md) for same-origin auth and dashboard configuration. Mock sign-in is exclusively for isolated local accounts: anyone can sign in as anyone.

Build the desktop client from the active workspace:

```sh
cd parallax-kairos
cargo build --locked --release -p parallax-cli -p parallax-agent
./target/release/parallax --version
./target/release/parallax login --server http://localhost:4321
```

Read the [installation guide](site/src/content/docs/docs/install.md) before installing: installation can change startup, PATH and editor integration. There is no verified public production URL or supported binary release recorded here; `parallax.example` is a placeholder, not a download service.

## Verification

```sh
export PARALLAX_TEST_DATABASE_URL=postgres://parallax:parallax_local_only@127.0.0.1:55432/parallax
cd parallax-kairos
cargo test --locked --workspace
cd ../site
npm ci
npm run check
npm test
npm run build
cd ..
python3 -m unittest discover -s scripts/tests -v
```

Server tests create isolated schemas and need a database role that can create/drop them. Root GitHub Actions run these checks, build the client on Linux/Windows/macOS and verify test-signed artifacts. CI builds do not establish physical-device capture accuracy, battery usage, notarization or a production release.

## Privacy and review

Routine observations describe timing, bounded signal counts and project/tool metadata. Prompt/reply text, source contents, screenshots, keystrokes, window titles and browsing URLs are not routine upload fields. Metadata can still identify a project; inspect the [data map](docs/data-map.md) and [privacy guide](site/src/content/docs/docs/privacy.md). Pause and exclusions affect future capture, not data already recorded.

Submitted evidence is a separate immutable project/date snapshot. The owner previews it and chooses its recipient; reviewers must not gain access to unrelated routine history. Reviewer decisions and externally confirmed accepted-project records are separate from the measured claim. Deletion, retention, grant expiry and backup behavior are documented explicitly.

## Delivery and operation

- [Complete implementation plan](plan.md): requirements, architecture, acceptance tests, decisions and progress.
- [Contribution](CONTRIBUTING.md), [security](SECURITY.md), [adapter contract](docs/adapters.md).
- [Production operations](docs/operations.md): same-origin deployment, backup/restore, monitoring and incidents.
- [Capacity and cost](docs/capacity.md): workload runner and a complete monthly cost model.
- [Release validation](docs/release.md): build/sign/install checks and physical-machine evidence.
- [Pilot protocol](docs/pilot.md), [submission checklist](docs/submission.md): consent, calibration, review and confirmed adoption.

The Hack Club bounty requires organizer confirmation, real pilot validation, accepted Unified Projects DB records, and measured platform/cost results. Weighted projects and accepted hours are independent totals. Neither local logs nor installs establish either target.

## License and provenance

Parallax is available under **AGPL-3.0-or-later**, except separately identified third-party assets. See [LICENSE](LICENSE), [upstream notice](parallax-kairos/NOTICE.md), [changes](parallax-kairos/CHANGES.md) and [license inventory](docs/licenses.md). Preserve upstream copyright and dependency notices. Operators must provide users the corresponding source for the deployed version, including their modifications. A private repository alone does not provide a public-source bounty deliverable.
