# The program data API

**Proposed, to be agreed** with the programs that would use it. Names, shapes and limits can still change.

Parallax is a data source here. A program asks about a person who allowed it, reviews in its own tool, and decides and
shows results there. Nothing comes back to Parallax. Commits are not part of it: a program reads repositories itself.

Code: `crates/server/src/submissions/data.rs`, the TypeScript SDK's `people` and `claims`.

## Which programs

Only a program a Parallax admin has marked verified (on the admin page; ask the people who run the server).

- A `review` link from an unverified program gets an error page, `403`, "Only verified programs can request the review
  scope.", and no approval is shown.
- Every `/api/v1/program/*` route except `GET /api/v1/program/key` checks this on each request. An unverified program's
  key gets `403` `{ "error", "code": "not_verified" }`. `program/key` answers with `verified: false` and an empty `reads`.
- Taking verification away stops access at once, also for existing connections. Verifying again opens what people had
  approved.

`profile`, `read` and the Hackatime routes work for unverified programs.

## Who can be read

A person connects a verified program ([programs.md](../../site/src/content/docs/docs/programs.md)) and allows `review` on the
approval page. That page lists the permissions only: no projects, no dates. Which project a person sends in, the
submission form, the review and the decision are in the program's own site. Parallax has no submission form.

- `review` covers all the person's projects except hidden ones, for any dates, past ones and later ones while connected:
  counted time, timeline, checks, window-kind totals and the pictures the person sent, which the program can keep.
- A connection approved before the page said this opens none of the record: time, timeline, checks, windows, pictures and
  claims answer `403 not_allowed`. The person approves again on the same page: send them through `/oauth/authorize` with
  the `review` scope. `app_grants.review_terms` is 0 for the old text and 1 for this one.
- Taking the program off under Settings → Connected apps stops every read at once, claims included. What the program
  already fetched stays with it, and the consent page says so.
- Every read is in the person's account activity, once an hour for each kind of read.

Each request takes the key as `Authorization: Bearer kp_…`. Days are `YYYY-MM-DD` in the person's time zone.

## Requests

| Request | Answer |
| --- | --- |
| `GET /api/v1/program/key` | What the key is, its program, what it reads and the rate limit |
| `POST /api/v1/program/people/lookup` | `{ id }`, `{ username }`, `{ email }` or `{ slack_id }` → `{ id, username, timezone, scopes, record_open }` |
| `GET /api/v1/program/people/{id}/time` | Seconds by project, the total, and `final` |
| `GET /api/v1/program/people/{id}/timeline` | Counted stretches: times, project, kind, rule, computer number, agent seconds, seconds with input on any of their computers, late-upload seconds |
| `GET /api/v1/program/people/{id}/checks` | What the checks noticed and what was clear |
| `GET /api/v1/program/people/{id}/pictures` | The pictures the person sent |
| `GET /api/v1/program/people/{id}/pictures/{request}/{at_ms}` | One picture |
| `GET /api/v1/program/people/{id}/windows` | Totals of counted time by what kind of window was in front |
| `POST /api/v1/program/claims` | Freezes and signs the record of some projects and dates |
| `GET /api/v1/program/claims/{id}` | The claim, and how the record stands today |

The reads of one person after `lookup` take `start`, `end` and optionally `projects` (comma-separated, at most 50). One
request covers at most 366 days. Without `projects` they cover every project that isn't hidden.

`record_open` says whether the record can be read. An email or Slack ID finds only a person who also allowed `profile`.

`GET .../time` without `projects` lists every project that isn't hidden with its counted seconds for the dates, also those
with zero.

**Errors** are `{ "error", "code" }`. A person who did not allow the program and a person who does not exist give the same
`404 not_found`. A project that is hidden and one that does not exist give the same `403 not_allowed`, and so does a
record that is not open. An unverified program's key gives `403 not_verified`. A picture that was not sent, was deleted, or falls outside the request is `404`. The rate limit is
20 requests a second with bursts of 400, then `429`.

### `windows`

```json
{ "user_id": 42, "start": "2026-12-01", "end": "2026-12-14", "projects": ["game"], "total_seconds": 36000,
  "known_seconds": 21000, "seconds": { "video": 720, "social": 0, "game": 0, "chat": 180 } }
```

- `total_seconds` is the counted time of the answered projects and dates.
- `known_seconds` is how much of it had a window of a known kind in front ([window-kinds.md](window-kinds.md)). The rest
  is not known: the person had the setting off, or the window is on no list. **The two cannot be told apart, and unknown
  never means focused.**
- `seconds` is counted time with a video, social, game or chat window in front, only in a minute that also had input. A
  video can be a tutorial and a chat can be about the work. It is not a decision, not part of any score and no check.
- One figure for all that was asked: no times, no days, no sites, nothing minute by minute, and none of the finer kinds.
  Asking for one day answers for that day.
- `projects` in the answer says what was covered.

### `final`

True when the last day is over and every computer still signed in has sent something that happened at least
4 hours 30 seconds after it. Uploads go in order, and an event can change credit that far back. A computer that stays
silent keeps it false. A computer signed out is not waited for. A late upload of old work can still change a final
figure, which is what a claim's `still_matches` reports.

### Checks

They inform. None of them adds, removes or blocks time, and none touches trust. `large_commit`, `shared_commits` and
`commit_dates` come without their evidence, which would list commits.

### Pictures

Listed only if the person pressed Send in an app whose text said programs can fetch them, the server has not deleted
them, and each was taken while that computer was counting a project that isn't hidden. Pictures sent from an older app
are not listed. There are pictures only where Parallax asked for them: the server asks, a program cannot.

### Claims

Only a verified program makes a claim. `projects` is required here. The claim can be read while the program is verified,
the person stays connected, their record is open and none of its projects is hidden.

```json
{ "user": "ada", "projects": ["game"], "start": "2026-12-01", "end": "2026-12-14",
  "external_ref": "ship-17", "hours_claimed": 12.5 }
```

The answer holds the signed text (`claim`), `hash`, `key_id`, `signature`, `counted_secs`, `counted_now_secs`,
`still_matches`, `final` and `overlaps`. It is the `parallax-claim-v2` of [claims.md](claims.md) with `external_ref` in
place of a submission, so `parallax verify-claim` checks it.

- `201` for a new claim. The same request under the same `external_ref` answers `200` with the claim already held. Other
  content under it is `409 conflict`. The ref is unique for each program and person.
- A claim is made as the record stands. If `final` is false, later uploads are likely to stop it matching.
- `overlaps` names the program's **own** claims for that person that share minutes with this one. Claims of other
  programs are never looked at.

## What is not here

- No way to read someone who did not allow the program, whatever the key.
- No decisions, approved hours, bans or appeals. Those live in the program's own tool.
- No text of prompts, notes or check-ins, no file contents, no commits.
- No webhook for this API. Poll.

The older `/api/v1/program/submissions` routes are gone ([review.md](review.md#the-review-desk-that-was-here)).
