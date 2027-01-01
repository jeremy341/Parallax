# Parallax server

## Programs and OAuth

A program plugs in much as it would with Hackatime: it registers return addresses, gets a client secret and keys, sends
participants through OAuth and reads, with their consent, their hours and their record. It reviews in its own tool;
Parallax makes no decision. One program never sees anything of another. [`docs/review.md`](../../docs/review.md) says
what there is, and how to upgrade from the review desk.

Anyone signed in can make a program; staff verify it on `/admin`. An unverified one reads only the people who connected
to it, and gets no `review` scope, program API or claims. Return addresses are `https` with a domain name, or `http` on this computer, matched character for character.

### OAuth

`GET /oauth/authorize` (authorization code, optional PKCE `S256`, scopes `profile`, `read`, `review`), `POST /oauth/token`,
`POST /oauth/revoke`, `GET /oauth/token/info` and `POST /oauth/introspect`, answering as Hackatime's do. Clients use HTTP
Basic or `client_id` and `client_secret` in the body; PKCE clients may leave the secret out.

Signing in again gives a new `app_` token. Up to 20 earlier ones for the same return address keep working
(`app_grants.older_token_hashes`), and whatever ends the connection ends them all. `expires_in` says 16 years, but a
connection ends after 90 days without use, when the participant removes the app, when any of its tokens is revoked, when
the account is banned (`authenticated/me` still answers), or when the address is removed.

The approval page is skipped for a program the person is connected to at the same address, asking for no more than they
allowed. A `review` approved on an older text is asked again.

### Read API

The routes are Hackatime's, under `/api/v1` and `/api/summary`, with its WakaTime reads under `/api/hackatime/v1`. A token
reads `/api/v1/authenticated/{me,hours,projects,project_time,streak,heartbeats/latest}`, `/api/v1/my/heartbeats` and
`/api/v1/users/my/...`. A hidden project is never named to a program. A read covers at most 731 days, `project_time` 366.
Time is counted by `parallax_1`. [For programs](../../../site/src/content/docs/docs/programs.md#coming-from-hackatime)
lists what differs from Hackatime. The code is in `src/api/`, the contract tests in `tests/hackatime_reads.rs`,
`tests/wakatime_routes.rs` and `tests/read_api.rs`.

The approval page lists permissions only. There are no projects or dates to pick, and no submit link: a program takes
submissions on its own site. `review` opens every project that isn't hidden, on any date. A connection approved before the
page said so (`app_grants.review_terms`) opens none of it until the person approves again.

### Program API

With the program's key (`kp_`) as a bearer token: `/api/v1/program/key`, `.../people/*` and `.../claims`, in
[`docs/program-api.md`](../../docs/program-api.md). The code is in `src/submissions/` and `src/web/programs.rs`, the
tests in `tests/program_api.rs`, `tests/programs.rs` and `tests/connections.rs`. Nothing there
changes counted time or trust levels. A server run with `PARALLAX_AUTH=mock` and `PARALLAX_LOCAL_WEBHOOKS=1` also takes
`http` webhook addresses on `localhost`; no other server does.

## Dashboard routes

JSON for the site, by session cookie; writes carry the session's `csrf`. Only the signed-in person's own data unless said.

| Method and path | What it answers |
| --- | --- |
| `GET /api/app/ai-usage?from=&to=` | Tokens and list-price cost by day, model, tool and project, with counted time (`tests/ai_usage.rs`) |
| `POST /api/app/ai-usage/plan` | `{"month_cents", "csrf"}`: what the person pays a month for AI plans; `null` forgets it |
| `GET`, `POST /api/app/boards` | Your friend boards; make one (`{"name", "csrf"}`). 10 made, 30 joined, 50 members |
| `GET /api/app/boards/board?id=` | Members' names, today, 7 days, month and streak, by the leaderboard's days; the invite code for its maker |
| `GET /api/app/boards/invite?code=` | What joining would show: name, maker, member count. Rate limited |
| `POST /api/app/boards/{join,leave,remove,rename,renew,delete}` | `join` takes `code`, the others `id` (`tests/boards.rs`) |
| `GET`, `POST /api/app/goals`, `POST /api/app/goals/delete` | Daily, weekly and monthly goals, optionally one project, some languages, days off (`tests/goals.rs`) |
| `GET /api/app/goals/history` | Hits, misses and days off for the last 30 days, 12 weeks or 12 months |
| `GET /api/app/recap?month=YYYY-MM` or `?year=YYYY` | A month or year looked back on, beside the one before (`tests/recap.rs`) |
| `GET /api/app/levels` | Levels (n at n x n counted hours, overall and per language) and milestones, with the day each was reached (`tests/levels.rs`) |
| `GET /api/app/leaderboard?period=today\|week\|month&language=&find=` | Public profiles, top 100; one language for the week or month; find a person at their rank (`tests/leaderboard.rs`) |
| `GET /api/app/leaderboard/languages?period=week\|month` | The languages that have a board |
| `GET /api/app/computers/time?from=&to=` | Counted time by computer and day; time two computers had at once is once in the total (`tests/computers.rs`) |
| `GET /api/app/history/preview?from=&to=` or `?project=` | What deleting those days, or that project, would remove: counted and agent time, days, events, commits, heartbeats (`tests/history.rs`) |
| `POST /api/app/history/delete` | `{"from","to"}` or `{"project"}`, with `confirm` (`delete`, or the project's name) and `csrf`. No undo. See below |
| `GET /api/app/computers/status` | Per computer, agent and editor when last heard from, and findings: clock ahead, nothing sent, uploads stuck, a home folder or drive as a project |
| `GET /api/app/focus?from=&to=` | The longest counted stretches (gaps under 2 minutes don't break one) and how many pass 25 minutes (`tests/focus.rs`) |
| `POST /api/app/projects/labels` | `{"name", "color", "description", "tags", "csrf"}`: the owner's colour, description and tags for a project (`tests/project_labels.rs`) |
| `GET /api/app/projects/tags?from=&to=` | Counted time by tag, and time with no tag |
| `GET /api/app/project/commits?name=` | Counted time before each of the last 50 commits, at most a week back (`tests/project_work.rs`) |
| `GET /api/app/project/branches?name=&from=&to=` | Counted time by the branch an editor plugin reported, and time with no branch |
| `GET`, `POST /api/app/sharing` | What the public profile shows (`projects`, `languages`, `activity`, `streak`, `ai_tools`, `project_details`) and up to 5 `https` links (`tests/sharing.rs`) |
| `GET`, `POST /api/app/shares`, `POST /api/app/shares/delete` | Show one project by link; `renew` gives a new address |
| `GET /api/app/share?p=` | Open to whoever has the address: name, counted total, time by day, languages, last active day. `noindex` |
| `GET /card/{username}/{totals,languages,year}.svg?theme=` | README cards for a public profile, by its switches; `theme` is `light`, `dark` or left out to follow the reader (`tests/cards.rs`) |

### Deleting history

A deletion removes the events, stretches, daily totals, editor heartbeats, commits, token counts, Hackatime imports and
pictures of those days or that project, and for a project also its goals, badge, share link and label. Totals, streaks,
boards and goals follow. `deleted_history` keeps only times and project ids, so a later upload, a plugin or an import
cannot bring it back, and credit worked out again is not given to another project. Work done on a deleted project
afterwards counts as new. Claims and submissions already given to programs are left as they were, and a picture
request a reviewer decided keeps the decision without the pictures. The account log records only that days or a project
were deleted. Backups made by whoever runs the server are not touched.

### What the switches cover

The profile's switches apply wherever a stranger is answered: the profile and project JSON, the language boards (off
them with `languages` off), `streak_days` on the leaderboard (null), `/api/summary`, the Hackatime-shaped public reads
and badge paths. With `projects` off those name every project "Private projects" or not at all. Their shape has no room
for some of it: `streak` off reads as 0 there, and `activity` off can't stop someone asking them for one day's total. A
connected program, a badge address and a project link were each allowed by name, so they don't follow the switches. A
hidden project stops all of them.

## A computer's preferences

`GET /api/v1/device/tracking-preferences` (device token) answers `markdown_reading` and `hidden_projects`: every name of
the owner's hidden projects, which the tracker keeps out of the tray, popup and status line (`tests/tracker_preferences.rs`).
A project made since the last upload is not known here yet. Older trackers ignore the list.

## Signed webhooks

A person can register up to three HTTPS URLs to receive signed JSON `POST`s for these events:

- `device.connected`: a computer signed in. Data: `device.name`, `device.os`.
- `device.retired`: a computer was signed out: unlinked or signed out by you, or retired because the account went over its device limit. Same data.
- `day.summary`: once per local day, after 06:00 in the account's timezone, for yesterday. Data: `date`,
  `counted_seconds` (every class except agent runtime) and `agent_seconds`. Agent runtime is never added to counted time.

Endpoints are managed from the dashboard (session and CSRF checked):

| Method and path | Body | Result |
| --- | --- | --- |
| `GET /api/app/webhooks` | | Your endpoints (no secrets), the limit, and the event names |
| `POST /api/app/webhooks` | `{"url", "events", "csrf"}` | `201` with the signing `secret`. It is shown once. |
| `POST /api/app/webhooks/delete` | `{"id", "csrf"}` | Deletes the endpoint and its pending deliveries |
| `POST /api/app/webhooks/test` | `{"id", "csrf"}` | `202`. Queues a `webhook.test` event; the result shows in the list |

Creating and deleting are recorded in the audit log as `webhook.create` and `webhook.delete`, with the endpoint id and host only.

### Request

```
POST <your URL>
Content-Type: application/json
Parallax-Event: device.connected
Parallax-Delivery: 1234          (unique per delivery; use it to ignore repeats)
Parallax-Timestamp: 1800000000   (Unix seconds)
Parallax-Signature-V2: v2=<hex>
Parallax-Signature: v1=<hex>     (older, does not cover the delivery id)

{"event":"device.connected","created_at":"2027-01-01T07:00:00Z","data":{...}}
```

### Verifying a signature

Check `Parallax-Signature-V2`: `v2=` and the lowercase hex HMAC-SHA256, keyed with the endpoint's `whsec_` secret, over
`v2.`, the delivery id, a `.`, the timestamp, a `.`, and the exact body bytes:

```python
import hashlib, hmac, time

def verify(secret: str, headers: dict, body: bytes) -> bool:
    timestamp = headers["Parallax-Timestamp"]
    if abs(time.time() - int(timestamp)) > 300:   # refuse replays older than five minutes
        return False
    signed = f"v2.{headers['Parallax-Delivery']}.{timestamp}.".encode() + body
    mac = hmac.new(secret.encode(), signed, hashlib.sha256).hexdigest()
    return hmac.compare_digest("v2=" + mac, headers.get("Parallax-Signature-V2", ""))
```

Check the signature over the raw body before parsing it. Deliveries are retried, so store `Parallax-Delivery` and ignore one you have already handled.

`Parallax-Signature` (`v1=`, over `<timestamp>.<body>`) is still sent for receivers written before v2. It does not cover
the delivery id, so a captured request passes it again under a new id until the timestamp is too old. Don't fall back to it
when v2 is missing.

### Delivery

- Events are queued in the transaction that caused them, so a sign-in that fails leaves no event behind.
- A background loop sends them, a few at a time, with a lease on each row so several servers can share the work.
  Nothing is sent from a request.
- Up to six attempts, waiting 1, 5, 30, 120 and 360 minutes between them. Any non-2xx response counts as a failure.
  Responses are never read beyond their status, and never shown.
- Ten failed attempts in a row switch the endpoint off. Its pending deliveries are dropped. Delete it and add it again to resume.
- A pending delivery is dropped after a week. The owner's account being banned or deleted stops all sends.

### Where a URL may point

Each registration and each delivery checks the target. It must be `https://` on port 443 (or no port), with no user name, password
or fragment, and a public domain name (IP literals and single-label or `.local`/`.internal` names are refused). Every address the
name resolves to must be public: loopback, private, link-local (including the cloud metadata address), CGNAT, multicast, unspecified,
reserved, documentation, NAT64, IPv4-mapped and all non-global IPv6 are refused. The request is pinned to the address that was
checked, uses no redirects and no environment proxy, and has a 5 s connect and 10 s total timeout. The rules are in `src/outbound.rs`.

### Operating notes

- The signing secret is stored in the database, because every delivery must be signed with it. It is only ever returned by create.
- Tests for the address rules and signature are unit tests in `src/outbound.rs` and `src/webhooks.rs`; endpoint behavior is in
  `tests/webhooks.rs`. The integration tests do not reach a real public host, so a successful registration and a pinned send to a
  public address are not exercised there.
