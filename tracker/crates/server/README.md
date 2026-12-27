# Parallax server

## Submissions and review

A participant sends a project and part of its counted time to a program an admin has opened; reviewers decide, and some
decisions are confirmed by a second reviewer. The flow, roles, checks, endpoints and the rollback SQL are in
[`docs/review.md`](../../docs/review.md). The code is in `src/submissions/`, the tests in `tests/submissions.rs`. Nothing
there changes counted time or trust levels. Set `PARALLAX_GITHUB_TOKEN` to have commits and repositories checked.

## Connected apps

An app asks to connect to a participant's account and read their counted time. The participant sees the app's name and
what it will read, then presses Authorize or Cancel. It is the OAuth 2.0 authorization code flow with PKCE (`S256`), in
the shape of Hackatime's, with one read-only endpoint.

**Registering an app is for admins only**, on `/admin` under Programs: create the program, then give it its return
addresses (https, a domain name, no query, matched character for character). No address means nobody can connect.
Removing an address disconnects everyone who connected through it.

Send the participant's browser to:

```
/oauth/authorize?response_type=code&client_id=<program slug>&redirect_uri=<a registered address>
        &state=<16 to 128 random characters>&code_challenge=<S256>&code_challenge_method=S256&scope=read
```

`scope` can be left out; `read` is the only one. The browser comes back to `redirect_uri` with `code` and `state`, or
with `error=access_denied`. A link that fails a check goes nowhere. Then, from the app's server:

| Method and path | Send | Result |
| --- | --- | --- |
| `POST /oauth/token` | form: `grant_type=authorization_code`, `code`, `client_id`, `redirect_uri`, `code_verifier` | `access_token`, `token_type`, `scope` |
| `GET /api/v1/authenticated/hours` | `Authorization: Bearer app_…` | `id`, `username`, `total_seconds`, `projects[{name, total_seconds}]` |
| `POST /oauth/revoke` | form: `token`, `client_id` | `{}`; the token stops working |

A code lasts 60 seconds and works once. Presenting a used code again with its verifier ends the connection. There are no
refresh tokens and no `expires_in`: each read renews access, and it ends once the token hasn't been used for 90 days,
after which the app asks again. Counted time never includes agent runtime. A hidden
project's time is in the total and its name is not listed.

Access stops on the next request once the participant removes the app (Settings, or `POST /api/app/apps/disconnect`), it
runs out, the account is banned, or staff remove the address. Everything is in the account's activity log; reads are
logged once an hour. Program keys (`kp_`) are unchanged and still read public profiles only.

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
Parallax-Signature: v1=<hex>

{"event":"device.connected","created_at":"2027-01-01T07:00:00Z","data":{...}}
```

### Verifying a signature

The signature is the lowercase hex HMAC-SHA256, keyed with the endpoint's `whsec_` secret, over the timestamp, a `.`, and
the exact body bytes:

```python
import hashlib, hmac, time

def verify(secret: str, headers: dict, body: bytes) -> bool:
    timestamp = headers["Parallax-Timestamp"]
    if abs(time.time() - int(timestamp)) > 300:   # refuse replays older than five minutes
        return False
    mac = hmac.new(secret.encode(), timestamp.encode() + b"." + body, hashlib.sha256).hexdigest()
    return hmac.compare_digest("v1=" + mac, headers["Parallax-Signature"])
```

Check the signature over the raw body before parsing it. Deliveries are retried, so store `Parallax-Delivery` and ignore one you have already handled.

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
