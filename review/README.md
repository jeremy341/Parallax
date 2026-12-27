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

## Production

```sh
bun run build
PORT=3100 HOSTNAME=127.0.0.1 bun run start
```

Set `PARALLAX_REVIEW_APP=http://127.0.0.1:3100` on the server, which then passes `/review` to this app.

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
| `lib/fields.ts`, `stats.ts`, `developers.ts`, `queueInfo.ts` | What the pages work out before showing or sending |
| `components/ui.tsx` | Buttons, badges, cards, tables, pages |
| `lib/api.ts` | The only thing that talks to the server, and the one demo switch |
| `lib/actions/` | Server actions; each takes the `csrf` value from the page |
| `lib/nav.ts` | Every page's link, and which roles get it |
| `lib/demo/` | The made-up server |
| `styles/` | Parallax's tokens and the desk's parts |

Checks: `bun run typecheck`, `bun test`, `bun run build`.

Licences and what was taken from where: [NOTICE.md](NOTICE.md).
