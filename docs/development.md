# Local development

Develop `parallax-kairos/`, not the preserved `kairos/` snapshot. Use stable Rust, PostgreSQL 17 and Node.js 24 or newer with the committed lockfiles. Root CI is the executable check list; [plan.md](../plan.md) records unresolved field/release evidence.

## Database and server

From the repository root:

```sh
docker compose -f deploy/compose.dev.yml up -d --wait
export DATABASE_URL=postgres://parallax:parallax_local_only@127.0.0.1:55432/parallax
export PARALLAX_AUTH=mock
export PARALLAX_SELF_DELETE=1
export PUBLIC_URL=http://localhost:4321
export BIND=127.0.0.1:8787
cd parallax-kairos
cargo run --locked -p parallax-server -- migrate
cargo run --locked -p parallax-server -- serve
```

Run `npm ci && npm run dev` from `site/` in another terminal. Open `http://localhost:4321/app/`. The browser-facing origin must equal `PUBLIC_URL`, including the port; the API listener is a different local port behind Astro's proxy. Keep the same hostname throughout sign-in (`localhost` and `127.0.0.1` are different origins). If Astro selects another port, restart with the matching public URL. A standalone server without Astro can instead use `PUBLIC_URL=http://localhost:8787` and its server-rendered pages.

Mock auth is only for isolated local synthetic accounts. The production container refuses it. To try the actual HCA flow locally, register a suitable callback and supply HCA credentials; do not put them in commits or browser code.

`PARALLAX_SELF_DELETE=1` enables the same owner deletion controls as the production Compose configuration. In `/settings`, the signed-in owner must type their username exactly and submit the CSRF-protected form. Use only disposable development accounts when exercising deletion; the live account and its tracked activity/evidence are removed. Local logs and backup copies have separate lifecycles.

## Capture and migration

Build `cargo build --locked -p parallax-cli -p parallax-agent`. Run the resulting CLI with `login --server http://localhost:4321`; pairing opens the same-origin browser flow. Keep both binaries together. Read the installation guide before `install`: it changes startup and may configure editor integrations.

New clients transform file paths and project names into keyed `file:v1:` and `project:v1:` identities before sealing the event log. Friendly project names stay in a private local map; `parallax projects [--json]` displays that map locally. Existing sealed logs must not be rewritten. If upgrading from a build whose local events contain raw paths or project names, use `parallax login --from-now --server URL` to revoke the previous device, retain the old local log and pair a fresh device without uploading the old history. A failed revocation must leave the existing account/cursor unchanged; retry after resolving the connection. Previously uploaded history requires the account's retention/deletion controls; this migration does not erase it. Local logs and the private identity map remain sensitive.

## Tests and artifacts

```sh
export PARALLAX_TEST_DATABASE_URL=postgres://parallax:parallax_local_only@127.0.0.1:55432/parallax
cd parallax-kairos
cargo test --locked --workspace
cd ../site
npm run check
npm test
npm run build
npx playwright install --with-deps chromium
npm run test:browser
cd ..
python3 -m unittest discover -s scripts/tests -v
python3 scripts/check-database-recovery.py
```

Integration tests need schema privileges; the recovery test additionally creates two temporary databases. It drops only those randomly named databases. Desktop tests requiring physical capture, inaccessible display servers or credentials must be listed as unrun, not called passing by implication.

Operational output goes under ignored `artifacts/` and `backups/`. Keep release evidence only after checking it contains no tokens, private capture or participant identifiers. `docker compose -f deploy/compose.dev.yml down` stops development while retaining the volume; remove that volume only when intentionally discarding the local data.
