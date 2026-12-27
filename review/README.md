# Parallax Review

The desk a program's reviewers work in, served under `/review`. It keeps nothing and decides nothing: every read and
change goes to the Rust server. The contract is [`tracker/docs/review-desk.md`](../tracker/docs/review-desk.md).

## Demo mode (made-up data, no server)

```sh
bun install
REVIEW_DEMO=1 bun run dev          # http://localhost:3000/review
```

Changes stay in memory until the app restarts. In PowerShell, set `$env:REVIEW_DEMO = "1"` first.

## Against a local server

Start the server as in [review.md, "Try it locally"](../tracker/docs/review.md#try-it-locally), but with
`PUBLIC_URL=http://localhost:3000`: the server only takes writes whose `Origin` is its public address, and in dev that
is this app. Then `bun run dev`. Dev passes `/api`, `/auth` and `/mock-auth` on to the server.

## End to end

`e2e/desk.mjs` makes a fresh database, starts the server, the built desk and a headless Chrome or Edge, and walks the
main path at the server's address: send by API, first pass with a cut, second look, signed webhook, ban, appeal, and
that another program's member sees none of it. It takes about a minute, stops what it started and drops the database.
It needs no package, only Node 22 or newer.

```sh
bun run build
cargo build -p parallax-server      # in ../tracker
node e2e/desk.mjs --db postgres://postgres:test@127.0.0.1:5432/postgres --server ../tracker/target/debug/parallax-server
```

`--psql "docker exec -i <container> psql -U postgres"` is for a computer without `psql`, `--browser <path>` for a
browser it does not find, `--desk <folder>` to try a copied standalone folder.

## Production

`bun run build` makes `.next/standalone/`, which holds all the desk needs. Copy that folder anywhere and start it with
plain Node (20.9 or newer):

```sh
PORT=3100 HOSTNAME=127.0.0.1 PARALLAX_SERVER_URL=http://127.0.0.1:8787 node server.js
```

Set `PARALLAX_REVIEW_APP=http://127.0.0.1:3100` on the server, which then passes `/review` to this app. Keep the port
on loopback: only the server should reach it. Build on the same system and processor as the one that runs it. Steps
for Nest: [`tracker/deploy/nest/README.md`](../tracker/deploy/nest/README.md#review-desk).

| Setting | Meaning |
| --- | --- |
| `PARALLAX_SERVER_URL` | Where the server is. Default `http://127.0.0.1:8787` |
| `REVIEW_DEMO` | `1` turns on demo mode. Anything else does not |
| `REVIEW_ALLOWED_ORIGINS` | Extra hosts server actions may come from, comma separated. Read at build time |

## Where things are

| | |
| --- | --- |
| `app/` | Pages. `[program]/(tabs)/` share the heading and tab row |
| `components/shell/` | Top bar, sidebar, search, theme |
| `components/queue/` | The queue: table, filters, pages, review next |
| `components/desk/` | One submission: evidence on the left, the decision on the right |
| `components/records/` | Stats, the reviewer log and the guidelines |
| `components/program/` | Team, settings, review fields, saved replies, bans and developers |
| `lib/desk/` | The page's own rules: hours after cuts, what a verdict still needs, drafts, saved replies |
| `lib/fields.ts`, `stats.ts`, `developers.ts` | What the pages work out before showing or sending |
| `components/ui.tsx` | Buttons, badges, cards, tables, pages |
| `lib/api.ts` | The only thing that talks to the server, and the one demo switch |
| `lib/actions/` | Server actions; each takes the `csrf` value from the page |
| `lib/nav.ts` | Every page's link, and which roles get it |
| `lib/demo/` | The made-up server |
| `styles/` | Parallax's tokens and the desk's parts |

Checks: `bun run typecheck`, `bun test`, `bun run build`.

Licences and what was taken from where: [NOTICE.md](NOTICE.md).
