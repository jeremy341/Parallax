# @parallax/sdk

A TypeScript client for what Parallax offers to programs and scripts: the read API, the program API, connecting an
account, and webhooks. No runtime dependencies. ESM, for Node 20 or newer, browsers and edge runtimes (it uses `fetch`
and WebCrypto).

It is **private and not published**, and it has **not been run against a running Parallax server**. Its tests use a
local fake with answer shapes and signatures taken from the server's source and tests.

```sh
npm install   # TypeScript, the one development dependency
npm test      # builds into dist/ and runs the tests
```

## Example: connect a participant, then read their week

```ts
import { AppClient, OAuthClient, ParallaxApiError, readCallback } from "@parallax/sdk";

const baseUrl = "https://parallax.example";
const redirectUri = "https://games.example/callback";
const oauth = new OAuthClient({ baseUrl, clientId: "games", clientSecret: process.env.PARALLAX_SECRET! });

// 1. Send the person to `url`. Keep `state` and `codeVerifier` in their session.
export const start = () => oauth.authorize({ redirectUri, scopes: ["profile", "read"] });

// 2. They come back to your callback address.
export async function finish(callbackUrl: string, session: { state: string; codeVerifier: string }) {
  const code = readCallback(callbackUrl, session.state); // throws if they pressed Deny
  const token = await oauth.exchangeCode({ code, redirectUri, codeVerifier: session.codeVerifier });
  const app = new AppClient({ baseUrl, token: token.access_token });
  try {
    const me = await app.me();
    const week = await app.hours({ start_date: "2026-12-01", end_date: "2026-12-07" });
    return { username: me.username, seconds: week.total_seconds };
  } catch (e) {
    if (e instanceof ParallaxApiError && e.status === 401) return null; // they removed your program
    throw e;
  }
}
```

[`examples/program`](../../../examples/program) is a whole program written without this package.

## Clients

| Client | Credential | What it does |
| --- | --- | --- |
| `PublicClient` | none | `user(who)` for public profiles (whole days, no `spans`), `leaderboard` |
| `PersonalClient` | `pat_` token | `my`: your own stats, projects and spans |
| `AppClient` | `app_` token | `me`, `hours`, `projects`, `streak`, and `my` |
| `ProgramClient` | `kp_` key | `key()`, `people`, `claims` ([program-api.md](../../docs/program-api.md), proposed), `user(who)`, `lookupEmail`, `lookupSlackId`, `leaderboard`, `submissions` |
| `OAuthClient` | client id, and `pls_` secret on a server | `authorize`, `exchangeCode`, `revoke` |

`verifyWebhook` checks a delivery. Give it the raw body:

```ts
const delivery = await verifyWebhook({ secret: process.env.PARALLAX_WEBHOOK_SECRET!, headers: req.headers, body: rawBody });
if (delivery.known && delivery.event === "submission.decided") store(delivery.data);
```

It checks `Parallax-Signature-V2`, which covers the delivery id, and throws `ParallaxWebhookError` for a missing header,
a wrong signature, or a timestamp more than 300 seconds away.
Drop repeats by `delivery.delivery`, and keep the submission with the newest `updated_ms`.

Field names in results and query objects are the server's own (`total_seconds`, `start_date`). The full list of routes,
scopes and limits is in [For programs](../../../site/src/content/docs/docs/programs.md).

## Errors, timeouts and retries

- `ParallaxApiError` has `status`, `route`, the server's `error`, and `code` and `availableSecs` where the program API
  sends them. `429` is a `ParallaxRateLimitError` with `retryAfter` in seconds, when the server says.
- `ParallaxTimeoutError` (default 30 s, `timeoutMs`), `ParallaxNetworkError`, and your own `signal`'s reason when you
  abort.
- **Nothing is retried**, reads or writes. A write that timed out may have happened. Before you send a submission again,
  look with `submissions.list({ external_id })`: the same content changes nothing only while it still waits; after
  `changes`, `rejected` or `withdrawn` it starts a new round, and after `approved` it is refused with `decided`.
  Never trade an OAuth code twice.
- Redirects are not followed, and `baseUrl` must be `https` except on `localhost`, `127.0.0.1` or `[::1]`.
- Keys and tokens travel in the `Authorization` header, and errors and printed clients do not hold them. Two requests
  have to put a secret in the form body because the server reads it there: the code and verifier in `exchangeCode`, and
  the token in `revoke`.

## In a browser

Only the read API (`/api/v1/users/...`, `/authenticated/...`, the leaderboard) sends CORS headers. `exchangeCode`,
`revoke` and `ProgramClient.submissions` need a server, or a page on the same origin as Parallax. From another origin
the browser hides `Retry-After`, so `retryAfter` is `undefined`. Never ship a program key or client secret to a browser.

## What the API does not offer

- A program cannot read the evidence behind a submission or its checks, or decide one. Reviewers do that in Parallax
  Review, signed in.
- No route creates or lists personal tokens, program keys, client secrets or webhooks with a token: they are managed in
  the browser.
- No refresh token and no expiry date for an app token, and no route that tells an existing token its scopes.
- `trust_factor` does not resolve `my`.
- A list filter cannot name a project that holds a comma (`spans` with one project can).

The routes a tracker or an editor add-on uses (devices, events, heartbeats, proof pictures, token counts) are left out.

## Licence

AGPL-3.0-or-later, as the rest of the tracker: see [LICENSE](../../LICENSE).
