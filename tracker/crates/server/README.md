# Parallax server

## Programs, OAuth and review

A program plugs in much as it would with Hackatime: it registers return addresses, gets a client secret and keys, sends
participants through OAuth, reads their hours with their consent, sends their projects in for review, and hears the
decision by webhook. Its own members review in a workspace of its own, the review desk at `/review/`. One program never sees anything of
another. [`docs/review.md`](../../docs/review.md) is the full contract: roles, scopes, every endpoint, the webhooks, the
checks and the upgrade and rollback SQL.

Anyone signed in can make a program; staff verify it on `/admin`. An unverified one reads only the people who connected
to it. Return addresses are `https` with a domain name, or `http` on this computer, matched character for character.

### OAuth

`GET /oauth/authorize` (authorization code, optional PKCE `S256`, scopes `profile`, `read`, `review`), `POST /oauth/token`
and `POST /oauth/revoke` (HTTP Basic or `client_id` and `client_secret` in the body; PKCE clients may leave the secret
out). The `app_` token reads `/api/v1/authenticated/{me,hours,projects,streak}`. It ends after 90 days without use, when
the participant removes the app, when the account is banned, or when the address is removed. A hidden project's time is
in totals and its name is never given.

### Program API

With the program's key (`kp_`) as a bearer token:

| Method and path | Result |
| --- | --- |
| `POST /api/v1/program/submissions` | Sends a project in; the same `external_id` and content is the same submission |
| `GET /api/v1/program/submissions`, `.../{id}` | What became of them |
| `POST .../{id}/withdraw`, `.../{id}/appeal` | Takes one back; passes on a participant's appeal |

The code is in `src/submissions/` and `src/web/programs.rs`, the tests in `tests/submissions.rs`, `tests/programs.rs` and
`tests/connections.rs`. Nothing there changes counted time or trust levels. Set `PARALLAX_GITHUB_TOKEN` to have commits
and repositories checked. A program's webhooks use the delivery engine below. For trying them out, a server run with
`PARALLAX_AUTH=mock` and `PARALLAX_LOCAL_WEBHOOKS=1` also takes `http` addresses on `localhost`; no other server does.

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
