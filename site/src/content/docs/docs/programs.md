---
title: "For programs"
description: "Connect participants, read their hours, send submissions in for review and get the answer."
---

This page is for the developer of a program's site. You keep your own site and your own submission form. Parallax
gives you three things: participants connect to you with OAuth, you read their hours, and, if you want, your people
check a submission in [Parallax Review](/review/) and the decision comes back to you.

If you only want hours and a review page on your form, a [submit link](#the-quick-way-a-submit-link) does that with no
code at all.

The repository has a small program that does all of it, in one Node file: `examples/program`.

## Make a program

1. Open [/review/](/review/), sign in with Hack Club and press **Make program**. Anybody signed in can make up to
   five. You are its first lead.
2. Under **Developers**, add your return addresses and make a client secret. The secret is shown once.
3. To read public profiles or send submissions, make a program key there too.

The client id is your program's short name. Keep the secret and keys on your server. They start with `pls_` and `kp_`.

### Verification

A new program is **not verified**, and the consent page says so. Its keys read participants who connected it; for
everyone else they get what anybody without a key gets. A Parallax admin marks a program verified. Then its keys read
public profiles too. Ask whoever runs your Parallax server.

## The quick way: a submit link

Link to this from your form, your site or your Slack channel:

```text
https://parallax.dino.icu/submit/my-program
```

The person signs in with Hack Club, picks the project, adds a demo link and a few words, and lands on your form with
their hours and a review page filled in. You approve, cut or reject on that review page. No app, secret or key.

To turn it on, open **Developers** in [/review/](/review/) and save your form's address. Put these names where each
value belongs, after the `?`. This one fills an Airtable form:

```text
https://airtable.com/appXXXXXXXX/shrXXXXXXXX?prefill_Hours={hours}&prefill_Review={review_url}&prefill_Code={repo_url}
```

| Name | What is filled in |
| --- | --- |
| `{hours}` | Hours asked for, like `12.50` |
| `{review_url}` | The review page, for your reviewers only |
| `{submission_id}` | The id to use with the API |
| `{project}` | The project's name |
| `{title}`, `{description}` | What the person wrote |
| `{repo_url}`, `{demo_url}` | Their links |
| `{username}` | Their Parallax username |

The address is `https` with a domain name, or `http` on your own computer while you develop.

- **A person can edit what is filled into a form.** Decide from the review page, or read the submission with
  `GET /api/v1/program/submissions/{submission_id}`, not from the hours in your sheet.
- All free time of the project in the chosen days is asked for, at most the last 92 days. Add `?from=2026-12-01` to the
  link to start the days at your program's first day.
- Using the link lets your reviewers see that submission's evidence. It does not let your keys send other work for the
  person, or read their hours. They can remove your program in Settings, which closes the review.
- Sending a project again before it is approved is a new round of the same submission. After approval it is a new one
  with only the new time.
- The decision reaches you as any other does: on the review page, by webhook and by API.

## Connect a participant

It is the OAuth authorization code flow, in the shape Hackatime uses. Send the person here:

```text
https://parallax.dino.icu/oauth/authorize?client_id=my-program&redirect_uri=https%3A%2F%2Fexample.org%2Fcallback&response_type=code&scope=profile+read+review&state=RANDOM
```

| Scope | What you get |
| --- | --- |
| `profile` | Account id, username, name, email, Slack ID and trust level |
| `read` | Every stretch of counted time with its start and end, projects with their repository and languages, kinds of work, agent runtime, the streak and the trust level, also of a private profile. Hidden projects are not named |
| `review` | For the projects and dates the person ticks: [their record](#read-a-persons-record). For a submission you send: what the review page shows |

Without `scope` you get `profile`. `state` can be up to 1,024 characters and comes back unchanged; check it. The person
is asked every time, and connecting again adds to what they allowed before. There is one token per person and program:
connecting again ends the earlier one once you trade the new code.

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
{ "access_token": "app_...", "token_type": "Bearer", "scope": "profile read review", "created_at": 1798000000 }
```

The body can also be JSON, and the client id and secret can go in HTTP Basic. An app that cannot keep a secret uses
PKCE (`S256`) instead: send a `code_challenge` when you ask, and the `code_verifier` with the code. The verifier is 43 to
128 letters, digits, `-`, `.`, `_` or `~`. A code works once, within 60 seconds.

There is no refresh token and no `expires_in`. Each read renews the token, and it ends after 90 days without one. To
give it up yourself, `POST /oauth/revoke` with `token` and the same client proof. The person can remove your program in
their settings at any time, and that ends everything on the next request.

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

With the participant's token:

| Request | Scope | Answer |
| --- | --- | --- |
| `GET /api/v1/authenticated/me` | profile | Who they are |
| `GET /api/v1/authenticated/hours?start_date=&end_date=` | read | All counted time over whole UTC days, both included. Takes dates or full timestamps (a timestamp counts as its whole day). Without them, the last 7 days to today |
| `GET /api/v1/authenticated/projects?start=&end=&projects=a,b&include_archived=` | read | Time per project, most first. Without dates, the last year |
| `GET /api/v1/authenticated/streak` | read | Days in a row |
| `GET /api/v1/users/my/...` | read | The routes below, for this person |

`authenticated/projects` takes `start` and `end`, or `start_date` and `end_date`. A date alone means its midnight UTC: to
include the whole last day, send `end=2026-12-07T23:59:59Z`.

- A window is at most 366 days. An older start is moved forward, and where the answer has a start, it says so.
- `stats` counts time that has a project. `authenticated/hours` counts all counted time.
- `filter_by_project` with a hidden project gives 0.
- A banned participant looks like one who is not connected (`404`, or `401` for their token). You never see `red`.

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

With your program key, as a bearer token or `?api_key=`:

| Request | Answer |
| --- | --- |
| `GET /api/v1/users/{who}/stats?start_date=&end_date=` | Totals and languages; with `features=projects`, projects instead (`features=languages,projects` for both). `end_date` is not included |
| `GET /api/v1/users/{who}/projects` | Project names, of the last 30 days unless you send `start` and `end` |
| `GET /api/v1/users/{who}/projects/details` | Time, languages and repository per project |
| `GET /api/v1/users/{who}/project/{name}` | One project |
| `GET /api/v1/users/{who}/heartbeats/spans` | Each stretch of counted time |
| `GET /api/v1/users/{who}/trust_factor` | Trust level |
| `GET /api/v1/users/lookup_email/{email}`, `lookup_slack_uid/{id}` | The account id of a participant who allowed `profile` |

`{who}` is the account id or username, or the Slack ID of a participant who allowed `profile`. For a participant who
allowed `read`, the key sees what the token sees. Without that, only public profiles answer, `heartbeats/spans` does
not, and an unverified key sees whole days only.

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

### Read many participants

Loop with your key, one request at a time, and wait when told to:

```js
async function read(who) {
  for (;;) {
    const res = await fetch(`https://parallax.dino.icu/api/v1/users/${encodeURIComponent(who)}/stats?start_date=2026-12-01&end_date=2026-12-08`,
      { headers: { authorization: `Bearer ${process.env.PARALLAX_KEY}` } });
    if (res.status === 404) return null; // private and not connected, or no such account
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

The repository has a client for everything on this page, in `tracker/sdk/typescript`: the read routes, submissions, the
connect flow with PKCE, and webhook checks. It has no runtime dependencies and runs on Node 20 or newer and in edge
runtimes. It is not published to a package registry, so build it from the repository. It has been tested against a local
stand-in, not yet against a running Parallax server. Its README lists what a browser on another origin cannot call.

```ts
import { ProgramClient, verifyWebhook } from "@parallax/sdk";

const parallax = new ProgramClient({ baseUrl: "https://parallax.dino.icu", key: process.env.PARALLAX_KEY! });

const stats = await parallax.user("sample-sam").stats({ features: ["projects"] });
const { submission, repeat } = await parallax.submissions.send(entry);
const delivery = await verifyWebhook({ secret: process.env.PARALLAX_WEBHOOK_SECRET!, headers: req.headers, body: rawBody });
```

## Coming from Hackatime

| The same | Change | Different |
| --- | --- | --- |
| OAuth code flow and endpoints | Base URL: `https://parallax.dino.icu` | The person is asked for consent every time |
| `authenticated/me`, `hours`, `projects`, `streak` | Client id and secret | No `expires_in` and no refresh token |
| `/users/{who}/stats` and the project routes | Key, for server reads | No `authenticated/api_keys`, `heartbeats/latest` or admin API |
| Scopes `profile`, `read` | Add `review` if you send submissions | Hidden projects are never named; in `stats` their time is `Private projects` |

Dates work as on Hackatime: `end_date` is left out on `/users/.../stats` and included on `authenticated/hours`.

## Read a person's record

**Proposed, to be agreed.** You review in your own tool: fetch the evidence, decide there, and tell the person there.
Nothing comes back to Parallax. Commits are not included; read your repositories yourself.

The person allows `review` and ticks projects and a date range on the consent page. Everything below is limited to that,
and stops the moment they remove your program. Send your key in the header.

| Request | Answer |
| --- | --- |
| `GET /api/v1/program/key` | What your key is, what it reads and its rate limit |
| `POST /api/v1/program/people/lookup` | Send `{ "id" }`, `{ "username" }`, `{ "email" }` or `{ "slack_id" }`: who it is and what they ticked. Email and Slack ID need `profile` |
| `GET /api/v1/program/people/{id}/time?start=&end=&projects=a,b` | Time per project and `final` |
| `GET /api/v1/program/people/{id}/timeline?...` | Each stretch: times, project, kind, agent and input seconds. No text of prompts, notes or check-ins |
| `GET /api/v1/program/people/{id}/checks?...` | What the checks noticed. For information only |
| `GET /api/v1/program/people/{id}/pictures?...` | Pictures they sent, then `.../pictures/{request}/{at_ms}` for one |
| `POST /api/v1/program/claims` | `{ "user", "projects", "start", "end", "external_ref", "hours_claimed" }`: a signed copy of the record |
| `GET /api/v1/program/claims/{id}` | The claim, and `still_matches`: whether the figures are the same today |

`start` and `end` are days in the person's time zone. Leave `projects` out for everything ticked for those days.
`final` is true when every computer has sent well past the end of the dates; while a computer is silent it is false.
The same `external_ref` with the same content returns the claim you have, other content is `409 conflict`. Outside what
was ticked is `403 not_allowed`; a person who did not allow you is `404 not_found`, the same as nobody.

## Send a submission

The participant must have allowed `review`. Send with your key in the header:

```sh
curl https://parallax.dino.icu/api/v1/program/submissions \
  -H "Authorization: Bearer $PARALLAX_KEY" -H "Content-Type: application/json" \
  -d '{ "external_id": "entry-17", "participant": "sample-sam", "title": "Habit garden",
        "description": "A small habit tracker.", "repo_url": "https://github.com/example/habit-garden",
        "demo_url": "https://example.org/garden", "projects": ["habit-garden"],
        "from": "2026-12-01", "to": "2026-12-14" }'
```

| Field | Meaning |
| --- | --- |
| `external_id` | Your own id for it, 1 to 100 characters, not beginning with `link-` (your submit link's) |
| `participant` | Account id, username or Slack ID |
| `title`, `description`, `repo_url`, `demo_url` | What the reviewer reads and opens |
| `projects` | 1 to 20 project names |
| `from`, `to` | Days in the participant's time zone, at most 92 |
| `claimed_secs` | Time you ask for. Left out: everything that is free |

The answer is `201`, or `200` for a repeat:

```json
{ "id": 9, "external_id": "entry-17", "participant": { "id": 42, "username": "sample-sam" }, "title": "Habit garden",
  "repo_url": "https://github.com/example/habit-garden", "demo_url": "https://example.org/garden",
  "projects": ["habit-garden"], "from": "2026-12-01", "to": "2026-12-14", "status": "waiting", "round": 1,
  "claimed_secs": 30000, "counted_secs": 30000, "approved_secs": null, "submitted_ms": 1798000000000,
  "updated_ms": 1798000000000, "decision": null, "appeal": null, "appeal_until_ms": null,
  "review_url": "https://parallax.dino.icu/review/my-program/s/9" }
```

| Request | Effect |
| --- | --- |
| `GET /api/v1/program/submissions?status=&since_ms=&after_id=&external_id=` | `{ "submissions": [..] }`, at most 500, oldest id first |
| `GET /api/v1/program/submissions/{id}` | One submission |
| `GET /api/v1/program/submissions/{id}/claim` | [What stood behind it when you sent it](#the-signed-claim), signed by the server |
| `POST /api/v1/program/submissions/{id}/withdraw` | Body `{}`. Takes back one that is not decided. If the reviewers are still looking at it, sending the same `external_id` again can answer `busy` for a while |
| `POST /api/v1/program/submissions/{id}/appeal` | Body `{ "text": ".." }`. See [Appeals](#appeals) |

- Sending the same `external_id` with the same content while it waits changes nothing. After changes asked, not accepted
  or withdrawn it starts a new round.
- Inside your program, one stretch of time counts once. Time in a submission that waits, is appealed or is approved is
  left out of the next; `counted_secs` says what was free.
- Times, checks and commits stop at the moment you send.

### The signed claim

`GET /api/v1/program/submissions/{id}/claim` (with `?round=` for an earlier round) answers
`{ round, claim, hash, key_id, signature }`. `claim` is JSON text, signed exactly as written: the counted stretches with
their projects, the counting rules, totals per day, how much was uploaded more than 48 hours late (`written`), and
`chains_hash`, which commits to each computer's log head and latest upload receipt without showing them. Check it with `parallax verify-claim` and the keys from
`GET /api/v1/keys`, or check the ed25519 `signature` over the bytes of `claim` yourself. It never changes, so keep it
beside what you pay out. It stops being served when the participant removes your program. This interface is still a
proposal and may change.

## Get the decision

`status` is `waiting`, `approved`, `rejected`, `changes` or `withdrawn`. A decision has these parts:

```json
{ "at_ms": 1798100000000, "outcome": "approved", "approved_secs": 28000,
  "reasons": [ { "code": "time_not_shown", "text": "Some time is not shown by the record" } ],
  "message": "Nice work. We left out one stretch.",
  "cuts": [ { "start_ms": 1797600000000, "end_ms": 1797602000000, "reason": "time_not_shown",
              "text": "Some time is not shown by the record" } ],
  "checks": [ { "id": "dense_input", "title": "Input in nearly every second", "explanation": "..", "honest": ".." } ] }
```

`checks` holds only the ones the reviewer relied on. A fraud score, notes, answers to your review fields and reviewers'
names are never in the API or a webhook. You can poll the list with `since_ms`, or use webhooks.

A submission that is on hold, waits for a second look or has a proposed ban reads as `waiting`.

### Bans

Your program's reviewers can ban a participant from your program only. It reaches you as an ordinary decision:
`rejected`, with the reason `banned`:

```json
{ "code": "banned", "text": "Banned from this program only" }
```

While the ban lasts, a new submission or a new round for that person is refused with `403`
`{ "error": "banned", "code": "banned" }`, and other waiting ones cannot be approved. It ends by itself if it was given a
number of days, or when a lead lifts it. An approved appeal does not lift it.

### Webhooks

Add up to three addresses under **Developers**. Each gets every event. An address is `https` on a public domain name,
on port 443.

| Event | When | `data` |
| --- | --- | --- |
| `submission.decided` | A decision is final, appeals too | The submission and `kind`: `decision` or `appeal` |
| `submission.reopened` | A lead reopened it | The submission and `reason` |
| `submission.closed` | The participant removed your program while it waited | The submission |
| `webhook.test` | A lead pressed Test | `message` |

The body is `{ "event": "..", "created_at": "..", "data": { .. } }`. Check every request before you trust it. This
example needs the raw body, not parsed JSON:

```js
import { createHmac, timingSafeEqual } from "node:crypto";

const seen = new Set(); // use your database

export function receive(headers, rawBody) {
  const timestamp = headers["parallax-timestamp"];
  const id = headers["parallax-delivery"];
  const expected = "v2=" + createHmac("sha256", process.env.PARALLAX_WEBHOOK_SECRET)
    .update(`v2.${id}.${timestamp}.`).update(rawBody).digest("hex");
  const given = Buffer.from(headers["parallax-signature-v2"] ?? "");
  if (given.length !== expected.length || !timingSafeEqual(given, Buffer.from(expected))) return 401;
  if (!(Math.abs(Date.now() / 1000 - Number(timestamp)) <= 300)) return 401;
  if (seen.has(id)) return 200;
  handle(JSON.parse(rawBody));
  seen.add(id); // only once it worked, so a failure is tried again
  return 200;
}
```

Answer with a `2xx` status within 10 seconds. Deliveries can arrive out of order: keep the one with the newest
`data.updated_ms`. A failed delivery is tried 6 times over about 9 hours, and an address is switched off after
10 failures in a row. Deliveries are listed for seven days and can be sent again with the same id.

## Appeals

The submission is yours, so a participant asks you, in your own way. If you agree to look again, send their words with
`POST .../appeal`. It works once for each decision that did not approve everything claimed, within your appeal days (30
unless a lead changed it; `appeal_until_ms` says when). Someone who took no part in that decision answers, and the
answer is final.

## Limits and errors

| What | Limit |
| --- | --- |
| Title | 120 characters |
| Description | 4,000 |
| Appeal text | 2,000 |
| Links | 500 |
| Waiting submissions for one participant | 100 |
| Requests with a program key | 20 a second, bursts of 400 |
| Requests with a participant's token | one every 10 seconds, bursts of 30 |
| All requests from one address | 20 a second, bursts of 600 |

Too many requests are answered with `429`; wait as long as `Retry-After` says, when it is there. Submission errors are
`{ "error": "A sentence.", "code": "word" }`:

| `code` | Status | Meaning |
| --- | --- | --- |
| `unauthorized` | 401 | The program key is missing or wrong. It goes in the header |
| `not_connected` | 403 | They did not allow `review`, or there is no such participant |
| `banned` | 403 | Your program banned this participant |
| `not_found` | 404 | Your program has no submission with this id |
| `invalid` | 400 | Something in the request is wrong |
| `no_time` | 422 | Less free time than you claimed, or under a minute; `available_secs` says how much |
| `busy` | 409 | This `external_id` is being reviewed with other content |
| `decided` | 409 | It was approved (use a new `external_id`), or it can no longer be appealed or withdrawn |
| `rate_limited` | 429 | Too many requests |

The token endpoint answers with OAuth's words: `invalid_client` (401), `invalid_grant`, `invalid_request` and
`unsupported_grant_type` (400).
