---
title: "For programs"
description: "Connect participants and read their hours and record. You take submissions and review in your own site."
---

This page is for the developer of a program's site. You keep your own site, form and review tool. Parallax is where the
data comes from: participants allow you, and you read their hours, their timeline, what the checks noticed and the
pictures they sent. Parallax makes no decision and hears none back.

**Parallax has no submission form.** It has no page where a person picks projects or dates for you, or sends work in.
You do that on your own site and ask Parallax's API for the figures.

## Make a program

1. Open [/app/programs/](/app/programs/), sign in with Hack Club and make a program. Anybody signed in can make up to
   five. You are its lead.
2. Add your return addresses and make a client secret. The secret is shown once.
3. To read what people allowed, make a program key there too.

The client id is your program's short name. Keep the secret and keys on your server. They start with `pls_` and `kp_`.

### Verification

A new program is **not verified**, and the approval page says so. Connecting, `profile`, `read` and all of Hackatime's
routes work for it. Its keys read participants who connected it; for everyone else they get what anybody without a key
gets.

The review features need a verified program:

- the `review` scope. A link that asks for it gets an error page (`403`, "Only verified programs can request the review
  scope.") and no approval is shown;
- every `/api/v1/program/` route except `GET /api/v1/program/key`, claims included. Others answer `403 not_verified`.

A Parallax admin marks a program verified on the admin page. Ask the people who run your Parallax server. A verified
program's keys also get times to the second on public profiles, not only whole days. Verification is checked on every
request: taking it away stops the record reads at once, also for people already connected, and verifying again opens
what they had approved.

## How a submission works

1. [Connect the participant](#connect-a-participant) with OAuth, asking for `read`.
2. List their projects with `GET /api/v1/authenticated/projects` and their token.
3. Take the submission in your own form: the project, the dates and whatever else you ask for.
4. [Read their hours](#read-hours) with the same token, usually `GET /api/v1/authenticated/project_time`.
5. Decide, and tell them, on your site.

Parallax also has an extra for reviewing, for [verified programs](#verification): ask for `review`, then [read their record](#read-a-persons-record) with your
program key and, if you want to keep exactly what you saw, [freeze a claim](#the-signed-claim).

## Connect a participant

It is the OAuth authorization code flow, as on Hackatime. Send the person here:

```text
https://parallax.dino.icu/oauth/authorize?client_id=my-program&redirect_uri=https%3A%2F%2Fexample.org%2Fcallback&response_type=code&scope=profile+read&state=RANDOM
```

| Scope | What you get |
| --- | --- |
| `profile` | Account id, username, name, email, Slack ID and trust level |
| `read` | Every stretch of counted time with its start and end, the heartbeats their editor plugins sent (time, project, language, editor, kind), projects with their repository and languages, kinds of work, agent runtime, the streak and the trust level, also of a private profile. Hidden projects are not named |
| `review` | [Their whole record](#read-a-persons-record): all their projects except hidden ones, for any dates. [Verified programs](#verification) only |

The page lists the permissions you ask for, with **Authorize** and **Cancel**. There is nothing to pick on it. Without
`scope` you get `profile`. Any other scope is refused. `state` can be up to 1,024 characters and comes back unchanged;
check it. Signing in again adds to the scopes they allowed before.

The page is skipped, and you get a code at once, when all of this is true: they are connected to your program now, at the
same return address, and they allowed everything you ask for. A `review` approved on an older text of the page asks
again. This lasts until they remove your program or the connection ends.

A return address must match the registered one character for character, port included: `https` with a domain name, or
`http` on `localhost`, `127.0.0.1` or `[::1]` while you develop. No query or fragment, at most five.

Trade the code for a token on your server:

```sh
curl https://parallax.dino.icu/oauth/token \
  -d grant_type=authorization_code -d code=THE_CODE \
  -d redirect_uri=https://example.org/callback \
  -d client_id=my-program -d client_secret="$PARALLAX_SECRET"
```

```js
const res = await fetch("https://parallax.dino.icu/oauth/token", {
  method: "POST",
  body: new URLSearchParams({
    grant_type: "authorization_code",
    code,
    redirect_uri: "https://example.org/callback",
    client_id: "my-program",
    client_secret: process.env.PARALLAX_SECRET,
  }),
});
if (!res.ok) throw new Error((await res.json()).error);
const { access_token, scope } = await res.json();
```

```json
{ "access_token": "app_...", "token_type": "Bearer", "expires_in": 504911232, "scope": "profile read", "created_at": 1798000000 }
```

The body can also be JSON, and the client id and secret can go in HTTP Basic. An app that cannot keep a secret uses
PKCE (`S256`) instead: send a `code_challenge` when you ask, and the `code_verifier` with the code. The verifier is 43 to
128 letters, digits, `-`, `.`, `_` or `~`. A code works once, within 60 seconds.

`expires_in` says 16 years, as on Hackatime. A connection still ends after 90 days without use, so treat a `401` as
"connect again". Each read renews the connection. There is no refresh token.

Signing in again gives a new token. The earlier ones keep working, up to 20 of them, if they were made for the same
return address. Signing in at another of your addresses ends them.

| Request | What it does |
| --- | --- |
| `GET /oauth/token/info` | With the token as bearer: `resource_owner_id`, `scope` (a list), `expires_in`, `application.uid`, `created_at` |
| `POST /oauth/introspect` | With `token` and your client secret (or another of your tokens as bearer): `active`, and for a working token `scope`, `client_id`, `token_type`, `iat`, `exp` |
| `POST /oauth/revoke` | With `token` and your `client_id`, plus your secret if you have one: ends the connection |

Revoking any one token ends all of that connection's tokens. A token that belongs to another program, or a wrong client,
is refused with `403 unauthorized_client`. The person can remove your program in their settings at any time, and that ends
everything on the next request.

### With Auth.js (NextAuth)

A custom OAuth provider, written from Auth.js' provider shape. **We have not tested it.** Register
`https://your-program.example/api/auth/callback/parallax` as a return address.

```js
const parallax = {
  id: "parallax",
  name: "Parallax",
  type: "oauth",
  clientId: "my-program",
  clientSecret: process.env.PARALLAX_SECRET,
  checks: ["pkce", "state"],
  authorization: { url: "https://parallax.dino.icu/oauth/authorize", params: { scope: "profile read" } },
  token: "https://parallax.dino.icu/oauth/token",
  userinfo: "https://parallax.dino.icu/api/v1/authenticated/me",
  profile: (me) => ({ id: String(me.id), name: me.display_name ?? me.username, email: me.emails[0] ?? null }),
};
```

## Read hours

The routes are Hackatime's. With the participant's token:

| Request | Scope | Answer |
| --- | --- | --- |
| `GET /api/v1/authenticated/me` | profile | Who they are |
| `GET /api/v1/authenticated/project_time?projects=a,b&start_date=&end_date=` | read | [Time on the projects you name](#time-on-named-projects) |
| `GET /api/v1/authenticated/hours?start_date=&end_date=` | read | All counted time over whole UTC days, both included. Takes dates or full timestamps (a timestamp counts as its whole day). Without them, the last 7 days to today |
| `GET /api/v1/authenticated/projects?start=&end=&projects=a,b&include_archived=` | read | Time per project, most first. Without dates, all time, which here means the last two years |
| `GET /api/v1/authenticated/streak` | read | Days in a row |
| `GET /api/v1/authenticated/heartbeats/latest` | read | Their newest heartbeat |
| `GET /api/v1/my/heartbeats?start_time=&end_time=` | read | Editor heartbeats, today without times, with `total_seconds` |
| `GET /api/v1/my/heartbeats/most_recent?editor=` | read | The newest editor heartbeat |
| `GET /api/v1/users/my/...` | read | The `/users/{who}/...` routes below, for this person |

`authenticated/projects` takes `start` and `end`, or `start_date` and `end_date`. A date alone means its midnight UTC: to
include the whole last day, send `end=2026-12-07T23:59:59Z`.

`heartbeats/latest` answers with the newest editor heartbeat. If the newest counted time ended later than that, it
answers with that end time instead, with `language`, `editor`, `operating_system`, `machine` and `entity` as `null`.
With nothing at all it is `{ "heartbeat": null }`.

The `my/heartbeats` routes also take the person's own editor key or personal token. With it they name hidden projects.
With your token they leave them out, and `branch` is `null`. Parallax keeps no file names, machines or line counts, so those fields are `null`.
An answer of more than 100,000 heartbeats is refused with `422`.

- A window is at most two years (731 days). An older start is moved forward, and where the answer has a start, it says so.
  `project_time` is limited to 366 days.
- `stats` counts time that has a project. `authenticated/hours` counts all counted time.
- `filter_by_project` with a hidden project gives 0.

```sh
curl "https://parallax.dino.icu/api/v1/authenticated/hours?start_date=2026-12-01&end_date=2026-12-07" \
  -H "Authorization: Bearer $TOKEN"
```

```json
{ "start_date": "2026-12-01", "end_date": "2026-12-07", "total_seconds": 48600 }
```

```json
{ "id": 42, "username": "sample-sam", "display_name": "Sam Sample", "emails": ["sam@example.org"],
  "slack_id": "U000000000", "github_username": null, "trust_factor": { "trust_level": "blue", "trust_value": 0 } }
```

```json
{ "projects": [ { "name": "habit-garden", "total_seconds": 30000, "most_recent_heartbeat": "2026-12-07T18:02:11Z",
                  "languages": ["TypeScript"], "archived": false } ] }
```

```json
{ "streak_days": 4 }
```

### Time on named projects

`projects` is 1 to 50 names, comma separated or as `projects[]=a&projects[]=b`. `start_date` and `end_date` are both
required: a `YYYY-MM-DD` day in UTC (the end day is included) or epoch seconds (the end is not). The range is at most 366
days. A name that is hidden or doesn't exist answers with 0.

```sh
curl "https://parallax.dino.icu/api/v1/authenticated/project_time?projects=habit-garden&start_date=2026-12-01&end_date=2026-12-07" \
  -H "Authorization: Bearer $TOKEN"
```

```json
{ "user_id": 42, "banned": false, "start_time": "2026-12-01T00:00:00Z", "end_time": "2026-12-08T00:00:00Z",
  "total_seconds": 30000, "ai_seconds": 12000, "lapse_seconds": 0,
  "projects": [ { "name": "habit-garden", "total_seconds": 30000, "ai_seconds": 12000, "lapse_seconds": 0, "lapse_clips": [] } ] }
```

`lapse_seconds` is always 0 and `lapse_clips` always empty: Parallax has no lapses. A wrong request is `400` with
Hackatime's `{ "error": "..." }`.

### Server reads

With your program key, as a bearer token or `?api_key=`:

| Request | Answer |
| --- | --- |
| `GET /api/v1/users/{who}/stats?start_date=&end_date=` | Totals and languages; with `features=projects`, projects instead (`features=languages,projects` for both). `end_date` is not included |
| `GET /api/v1/users/{who}/projects` | Project names, of the last 30 days unless you send `start` and `end` |
| `GET /api/v1/users/{who}/projects/details` | Time, languages and repository per project, of the last year without dates |
| `GET /api/v1/users/{who}/project/{name}` | One project |
| `GET /api/v1/users/{who}/heartbeats/spans` | Each stretch of counted time |
| `GET /api/v1/users/{who}/trust_factor` | Trust level |
| `GET /api/v1/users/lookup_email/{email}`, `lookup_slack_uid/{id}` | The account id of a participant who allowed `profile` |

`{who}` is the account id or username, or the Slack ID of a participant who allowed `profile`. For a participant who
allowed `read`, the key sees what the token sees here. Without that, only public profiles answer, `heartbeats/spans` does
not, and an unverified key sees whole days only. A private profile is `403` `user has disabled public stats`. An account
that doesn't exist is `404`.

```sh
curl "https://parallax.dino.icu/api/v1/users/sample-sam/stats?start_date=2026-12-01&end_date=2026-12-08&features=projects" \
  -H "Authorization: Bearer $PARALLAX_KEY"
```

```json
{ "data": { "username": "Sam Sample", "user_id": "42", "start": "2026-12-01T00:00:00Z", "end": "2026-12-08T00:00:00Z",
            "total_seconds": 48600, "human_readable_total": "13h 30m",
            "projects": [ { "name": "habit-garden", "total_seconds": 30000, "percent": 61.73 } ] },
  "trust_factor": { "trust_level": "blue", "trust_value": 0 } }
```

The answer has more fields than shown: the ones Hackatime sends, and a `parallax` block with time by kind.

### Other Hackatime routes

| Request | Who | Answer |
| --- | --- | --- |
| `GET /api/v1/leaderboard`, `/daily`, `/weekly` | Anyone | Public accounts by counted time |
| `GET /api/summary?user_id=` | Anyone, public profiles | Projects and languages over a range |
| `GET /api/v1/badge/{who}/{project}`, also `.../project/{project}` and `.../repo/{owner}/{name}` | Anyone, public profiles | An SVG with the project's hours |
| `GET /api/hackatime/v1/users/{id}`, `.../summaries`, `.../statusbar/today`, `.../users/current/stats/last_7_days` | The person's editor key | WakaTime's reads of their own time |
| `POST /api/hackatime/v1/users/{id}/heartbeats`, `.../heartbeats.bulk`, also under `/api/v1/users/current/` | The person's editor key | One heartbeat answers `202`, bulk `201` |
| `GET /api/v1/stats`, `/api/v1/banned_users/counts` | Signed-in staff | Site totals |
| `GET /api/v1/currently_hacking` | Anyone | Always empty for now |

### Read many participants

Loop with your key, one request at a time, and wait when told to:

```js
async function read(who) {
  for (;;) {
    const res = await fetch(`https://parallax.dino.icu/api/v1/users/${encodeURIComponent(who)}/stats?start_date=2026-12-01&end_date=2026-12-08`,
      { headers: { authorization: `Bearer ${process.env.PARALLAX_KEY}` } });
    if (res.status === 403 || res.status === 404) return null; // private and not connected, or no such account
    if (res.status === 429) {
      await new Promise((done) => setTimeout(done, 1000 * Number(res.headers.get("retry-after") || 1)));
      continue;
    }
    if (!res.ok) throw new Error(`${res.status} for ${who}`);
    return (await res.json()).data;
  }
}

for (const who of participants) save(who, await read(who));
```

## TypeScript SDK

The repository has a client for the program's routes, in `tracker/sdk/typescript`: the read routes with `project_time`, a person's record
and claims, and the connect flow with PKCE. It has no runtime dependencies and runs on Node 20 or newer and in edge
runtimes. It is not published to a package registry, so build it from the repository. It has been tested against a local
stand-in, not yet against a running Parallax server. Its README lists what a browser on another origin cannot call.

```ts
import { ProgramClient } from "@parallax/sdk";

const parallax = new ProgramClient({ baseUrl: "https://parallax.dino.icu", key: process.env.PARALLAX_KEY! });

const stats = await parallax.user("sample-sam").stats({ features: ["projects"] });
// `people` and `claims` need a verified program.
const who = await parallax.people.lookup({ username: "sample-sam" });
const claim = await parallax.claims.get(8);
```

## Coming from Hackatime

A program that works against Hackatime changes only the base URL (`https://parallax.dino.icu`), the client id and secret,
and the server key. Paths, parameters, status codes, error bodies and field names are Hackatime's. Some answers have more
fields.

What still differs:

| Subject | On Parallax |
| --- | --- |
| Counted time | Follows Parallax's own rule, `parallax_1`, so totals differ from Hackatime's |
| Hidden projects | Never named to a program. A request for one is answered like one that doesn't exist. In public project lists with time, their time is `Private projects` |
| Times of day | Heartbeats and `heartbeats/spans` are only for the person and a program they connected with `read`. Others see whole days; a verified program also gets times to the second in figures for public profiles |
| Lookups | `lookup_email` and `lookup_slack_uid` find only people who allowed your program `profile`. A Slack ID as `{who}` works only for them |
| Tokens | Signing in again gives a new token, not the same one. Earlier ones (up to 20, same return address) keep working. `expires_in` says 16 years, but a connection unused for 90 days ends. Any revoke ends all of a connection's tokens |
| Approval page | Skipped when they are connected at the same return address and allowed everything you ask for. `review` approved on an older text asks again |
| Date ranges | At most two years (731 days), where Hackatime reaches 10 years or all time. `project_time` is 366 days, as on Hackatime. `/api/v1/stats` is not limited this way |
| `heartbeats/latest` | Gives the end of the newest counted time when no editor plugin reported anything later |
| Empty fields | What Parallax doesn't keep is `null`, 0 or empty: file names, machines, line counts, lapses, GitHub username. A heartbeat's `branch` is `null` for your token |
| Badges | Drawn by Parallax, not redirected to shields.io. Find people by username or number, not Slack ID. `style` and `logo` are ignored |
| Bulk heartbeats | Up to 1,000 at once, not 100 |
| Site routes | `/api/v1/stats` and `banned_users/counts` need a signed-in staff session. `currently_hacking` is always empty for now |
| Not there | The `api_keys` and `admin` scopes, `authenticated/api_keys`, admin and internal routes, `client_credentials`, the out-of-band code page |
| Banned people | `trust_factor` and public stats show `red`. `authenticated/me` answers; other `authenticated` routes are `401`. Their heartbeats are refused |
| Suspicion (`yellow`) | Told only to verified programs with a client secret, in `authenticated/me`. Others see `blue` |

Dates work as on Hackatime: `end_date` is left out on `/users/.../stats` and included on `authenticated/hours`.

## Read a person's record

**Proposed, to be agreed.** You review in your own tool: fetch the evidence, decide there, and tell the person there.
Nothing comes back to Parallax. Commits are not included; read your repositories yourself.

Only a [verified program](#verification) can do this. Without verification you can't ask for `review`, and every request
below except `GET /api/v1/program/key` is `403 not_verified`.

The person allows `review`. That covers all their projects except hidden ones, for any dates: past ones, and later ones
while they stay connected. It is their counted time, timeline, checks, window-kind totals and the pictures they sent,
which you can keep. It stops the moment they remove your program. Send your key in the header.

A connection approved before `review` covered the whole record opens none of it: time, timeline, checks, windows,
pictures and claims answer `403 not_allowed`, and `lookup` says `record_open: false`. Send the person through
[`/oauth/authorize`](#connect-a-participant) with the `review` scope again.

| Request | Answer |
| --- | --- |
| `GET /api/v1/program/key` | What your key is, what it reads and its rate limit. Answers without verification too, with `verified: false` and an empty `reads` |
| `POST /api/v1/program/people/lookup` | Send `{ "id" }`, `{ "username" }`, `{ "email" }` or `{ "slack_id" }`: `{ id, username, timezone, scopes, record_open }`. Email and Slack ID need `profile` |
| `GET /api/v1/program/people/{id}/time?start=&end=&projects=a,b` | Time per project and `final` |
| `GET /api/v1/program/people/{id}/timeline?...` | Each stretch: times, project, kind, agent and input seconds. No text of prompts, notes or check-ins |
| `GET /api/v1/program/people/{id}/checks?...` | What the checks noticed. For information only |
| `GET /api/v1/program/people/{id}/pictures?...` | Pictures they sent, then `.../pictures/{request}/{at_ms}` for one |
| `GET /api/v1/program/people/{id}/windows?...` | Seconds of counted time with a video, social, game or chat window in front, and how much had any known window kind. Totals only |
| `POST /api/v1/program/claims` | `{ "user", "projects", "start", "end", "external_ref", "hours_claimed" }`: a signed copy of the record |
| `GET /api/v1/program/claims/{id}` | The claim, and `still_matches`: whether the figures are the same today |

- `start` and `end` are days in the person's time zone. A request covers at most 366 days.
- `projects` is comma separated, at most 50. Left out, it means all projects that aren't hidden. A claim must name its
  projects.
- A project that is hidden or doesn't exist is `403 not_allowed`, the same for both. A person who did not allow you is
  `404 not_found`, the same as nobody.
- Only pictures the person pressed Send on are there, taken while that computer was counting a project that isn't hidden.
- `final` is true when every computer has sent well past the end of the dates; while a computer is silent it is false.
- The same `external_ref` with the same content returns the claim you have, other content is `409 conflict`.

### The signed claim

A claim answers with `claim`, `hash`, `key_id` and `signature`, and `still_matches`. `claim` is JSON text, signed
exactly as written: the counted stretches with their projects, the counting rules, totals per day, how much was uploaded
more than 48 hours late (`written`), and `chains_hash`, which commits to each computer's log head and latest upload
receipt without showing them. Check it with `parallax verify-claim` and the keys from `GET /api/v1/keys`, or check the
ed25519 `signature` over the bytes of `claim` yourself. It never changes, so keep it beside what you pay out. It is served
while your program is verified, the participant stays connected, their record is open to you and none of its projects is hidden. `overlaps` names your own claims for the same person that share
time. Parallax does not tell you what another program holds.

## Limits and errors

| What | Limit |
| --- | --- |
| Requests with a program key | 20 a second, bursts of 400 |
| Requests with a participant's token (per connection), or a person's key or personal token | 5 a second (300 a minute), bursts of 300 |
| Requests without a key, per address | 2 a second, bursts of 60 |
| All API requests from one address | 20 a second, bursts of 600 |

Too many requests are answered with `429`; wait as long as `Retry-After` says, when it is there. Errors on Hackatime's
routes are `{ "error": "..." }`, as on Hackatime. Errors on
`/api/v1/program/` routes are `{ "error": "A sentence.", "code": "word" }`:

| `code` | Status | Meaning |
| --- | --- | --- |
| `unauthorized` | 401 | The program key is missing or wrong. It goes in the header |
| `not_allowed` | 403 | Their record is not open to you, or a project is hidden or doesn't exist |
| `not_verified` | 403 | Your program is not [verified](#verification) |
| `not_found` | 404 | No such person connected to you, claim or picture |
| `invalid` | 400 | Something in the request is wrong |
| `conflict` | 409 | This `external_ref` has a claim with other content |
| `rate_limited` | 429 | Too many requests |

The OAuth endpoints answer with OAuth's words: `invalid_client` (401), `invalid_token` (401), `invalid_grant`,
`invalid_request` and `unsupported_grant_type` (400), and `unauthorized_client` (403, from `revoke`).
