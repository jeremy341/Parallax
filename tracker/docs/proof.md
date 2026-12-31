# Picture checks

The server can ask an account for the pictures of a few short stretches of its counted time, and reviewers can look at
what is sent. Nothing here changes counted time or trust levels.

**It is off** unless the server has `PARALLAX_PROOF_DIR`, and then only for accounts that turned it on from a computer.
The desktop app uses it through the daemon, which keeps the device token (see "Checks" in `apps/desktop/CONTRACT.md`).
It sends JPEG pictures from recordings the person kept, after they have seen them and pressed send, and it keeps a project
session 30 minutes past a week so that it is still there on the due day. The privacy page, the landing page and the device
sign-in page say that pictures leave a computer only this way.

## What is asked for

At most 30 minutes, on one computer, chosen by the server:

| `reason` | When |
| --- | --- |
| `unbroken_input` | input without a break for 4 hours or more |
| `dense_input` | input in nearly every second for 20 minutes or more |
| `regular_input` | input at an even beat for an hour or more |
| `overlap` | more than 10 minutes a day counted on two computers at once |
| `no_output` | 5 hours or more on a project in 4 days with no commits or saved files, at most once a week |
| `random` | drawn on about one day in three from the last three days, at most twice a week |

Only time after picture checks were turned on is asked about. No more than two flagged requests are made for one day and six
are open at once. A request is due 7 days after the minutes it asks for, which is how long the recorder keeps a
session. An account is looked at about once an hour.

## Computer endpoints

All take the device token.

| Request | Effect |
| --- | --- |
| `GET /api/v1/proof` | `{ "on", "requests": [...] }` for this computer. `status` is `open`, `sent`, `ok`, `not_ok`, `missed` or `not_reviewed` |
| `PUT /api/v1/proof` `{ "on": true }` | Turns picture checks on or off for the account. Off stops new requests; open ones stay |
| `PUT /api/v1/proof/{id}/pictures/{at_ms}` | One PNG or JPEG taken at `at_ms`, at most 4 MiB |
| `POST /api/v1/proof/{id}/send` `{ "terms": 1 }` | Hands the pictures to reviewers. Needs at least two. `terms` says which Send text the person saw; without it a program's server cannot fetch them ([program-api.md](program-api.md)) |
| `DELETE /api/v1/proof/{id}/pictures` | Takes them back, until a reviewer has answered |

A program's reviewers may answer a request too ([review.md](review.md#picture-checks)). `status` is then the newest
answer; their notes are not sent to the computer.

Cuts and covered areas are made on the computer: what is cut is not uploaded.

## Reviewer endpoints

Staff only, with the web session.

| Request | Effect |
| --- | --- |
| `GET /api/app/review/@{username}/proof` | The account's requests; picture times only for sent ones |
| `GET /api/app/review/proof/{id}/pictures/{at_ms}` | One picture. The account's activity log says it was looked at |
| `POST /api/app/review/proof/{id}/decision` | Form: `csrf`, `decision` (`ok` or `not_ok`), `note` |

## Keeping and deleting

Pictures are files in `PARALLAX_PROOF_DIR/<request>/`, not in the database, so database dumps do not hold them. They
are not encrypted by the server. They are deleted 30 days after a decision, 60 days after sending if nobody decided,
and at the due time if never sent. Deleting an account deletes them within a few minutes. `PARALLAX_PROOF_MAX_BYTES`
(default 2 GiB) limits all of them together, and one account may have 512 MiB waiting for a reviewer.

## Rolling back

The server adds this with migration 0028, and an older server refuses to start on a database that has it. To go back
without restoring a backup, run this before the lines for older migrations, then delete the picture folder:

```sql
DROP TABLE proof_pictures, proof_requests;
ALTER TABLE users DROP COLUMN proof_since, DROP COLUMN proof_checked, DROP COLUMN proof_drawn;
DELETE FROM schema_migrations WHERE version = 28;
```
