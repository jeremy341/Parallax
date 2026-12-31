# Programs: connecting, sending submissions, review

Parallax is the tracker a program plugs into. A **program** runs its own site and its own submission form. It connects a
participant with OAuth, reads their hours, and, if it wants, sends a submission in to have it reviewed here. Reviewers
work in a separate tool, the [review desk](review-desk.md), at `/review/`. The decision goes back by signed webhook and by API.

Nothing here changes counted time or trust levels. No check decides anything by itself, and no check uses a model: each
is a fixed rule with a fixed limit that anyone can read in the code. A person decides and says why.

The guide for a program's developer is the docs page `site/src/content/docs/docs/programs.md`. This file is the
contract between the parts of this repository.

This file is what the desk was first built on. Its roles, holds, fraud reviews, bans, review questions, guidelines, logs
and the `/review` setting are in [review-desk.md](review-desk.md), which wins where the two differ.

## A program

One row in `programs` is at once an OAuth app, a set of keys and a review workspace. Anybody signed in may make one, up
to five. The maker is its first **lead**.

| | Reviewer | Lead | Parallax admin |
| --- | --- | --- | --- |
| See the queue, decide, second look, notes, answer pictures | yes | yes | only as a member |
| Name, checks, second look, saved replies | | yes | |
| Return addresses, client secret, keys, webhooks | | yes | on `/admin`, as before |
| Invite, remove, change a role | | yes | adds a lead by username on `/admin` |
| Reopen a decision | | yes | |
| Mark a program verified | | | yes, on `/admin` |

- **Membership is the only way in.** Site reviewers and admins have no way into a workspace without being a member. Somebody
  who is not a member gets the same 404 as for a program that does not exist.
- **Invites** are links a lead makes: one use, seven days, for one role. The person opens it, signs in with Hack Club
  and presses Join. Banned accounts cannot join or review. A program always keeps one lead.
- **Unverified.** A new program is unverified and the consent page says so. Its keys read connected participants only;
  for everyone else they get what anybody without a key gets. Verified programs' keys read public profiles as before.
  Programs that existed before this were made by staff and count as verified.

## What a program may see

| Data | Needs |
| --- | --- |
| Public profiles: hours, projects | a verified program's key (as before), or nothing at all for whole days |
| `profile`: account id, username, name, email, Slack ID, trust level | the participant pressed Authorize for `profile` |
| `read`: counted hours, projects and their times, also of a private profile | the participant pressed Authorize for `read` |
| `review`: what the review page shows, for the projects and dates of a submission | the participant pressed Authorize for `review` and the program sent that submission, or the participant sent it on the program's submit link |

- A project the participant hid stays hidden: its time is in totals, its name is never given, and it cannot be submitted
  (the answer is the same as for a project that does not exist).
- Removing the app in Settings ends everything on the next request. A submission's evidence (times, commits, checks,
  pictures) is then closed to the reviewers too. What stays is what the program sent, the figures, and the decisions. It can
  no longer be approved, an open appeal is closed and the decision before it stands, and nothing can be reopened.
- Connecting again never takes away what was allowed before: the consent page lists the sum of both. The earlier token
  works until the new code is traded in, and then ends: one token a person and program. Disconnecting ends unused codes
  too.
- Reading hours is in the participant's account activity, named by program, at most once an hour; a refused request is
  not. A reviewer opening a submission is logged as looking at it, and renews the connection like a read.

**Between programs.** Nothing about another program's submissions, notes, reviewers, picture answers, keys or webhooks is
ever sent, also not that they exist. The same time sent to two programs is noted for Parallax staff only, on the person's
review page (`two_programs`).

## OAuth

The authorization code flow, in the shape Hackatime uses (Doorkeeper).

| | |
| --- | --- |
| Authorize | `GET /oauth/authorize?client_id=&redirect_uri=&response_type=code&scope=profile+read+review&state=` |
| Token | `POST /oauth/token`, form or JSON. The client proves itself with HTTP Basic, with `client_id` and `client_secret` in the body, or with PKCE and no secret |
| Revoke | `POST /oauth/revoke`, `token` and the client as above |

- `client_id` is the program's slug. The secret starts with `pls_`, is shown once and stored hashed; making a new one ends the old one.
  In HTTP Basic the id and secret may be form-encoded, as RFC 6749 says, or sent as they are.
- PKCE is `S256`. Without a `code_challenge` the token request must carry the secret. With one, the verifier must match,
  and a secret that is sent must be right as well.
- Scopes are `profile`, `read` and `review`. Left out means `profile`, as on Hackatime. An unknown scope is an error.
- `state` is optional, up to 1,024 visible characters, and comes back unchanged.
- Return addresses are matched character for character: `https` with a domain name, or `http` on `localhost`,
  `127.0.0.1` or `[::1]` with any port for development. No query or fragment, at most five. None means nobody can connect.
- Token answer: `{ access_token, token_type: "Bearer", scope: "profile read", created_at }`. No refresh token and no
  `expires_in`: each read renews access, and it ends after 90 days without one.
- Errors are OAuth's: `invalid_client` (401), `invalid_grant`, `invalid_request`, `unsupported_grant_type` (400). A 401
  from the routes below and from the program routes carries `WWW-Authenticate: Bearer`.

## Reading hours

With the participant's token (`app_`):

| Request | Scope | Answer |
| --- | --- | --- |
| `GET /api/v1/authenticated/me` | profile | `{ id, username, display_name, emails: [..], slack_id, github_username: null, trust_factor }` |
| `GET /api/v1/authenticated/hours?start_date=&end_date=` | read | `{ start_date, end_date, total_seconds }`. Whole UTC days, both included; a full timestamp counts as its UTC day. Default the last 7 days to today |
| `GET /api/v1/authenticated/projects?start=&end=&projects=a,b&include_archived=` (`start_date`, `end_date` work too; the end is not included) | read | `{ projects: [{ name, total_seconds, most_recent_heartbeat, languages, archived }] }`, most time first |
| `GET /api/v1/authenticated/streak` | read | `{ streak_days }` |
| `GET /api/v1/users/my/...` | read | the routes below for the token's own person |

With a program key (`kp_`), as a bearer token or `?api_key=`: `/api/v1/users/{who}/stats`, `/projects`,
`/projects/details`, `/project/{name}`, `/heartbeats/spans`, `/trust_factor`. `{who}` is the account id or username, and
the Slack ID of a participant who allowed `profile`. For a participant who allowed `read` the key works as the token does:
exact times, spans, and private profiles. `lookup_email/{email}` and `lookup_slack_uid/{id}` find only participants who
allowed `profile`; everybody else is the same 404 `{ "error": "User not found", "email" | "slack_uid": .. }`.

Not offered, on purpose: `authenticated/api_keys` (it would hand over a key that can write time),
`authenticated/heartbeats/latest` (it names the open file), Hackatime's admin API.

## Submit link

`GET /submit/{slug}` is a server page for a program that has a `form_url` (migration 0030), and a 404 without one.
Signed out, it goes to Hack Club sign-in and back. The person picks one project, the days (the last 92, or from the
link's `?from=`), a demo link and a description; title and repository link stand in from the project when left empty.
`POST /submit/{slug}` makes the submission by the same code as the API, asking for all the free time, and then moves on
to `form_url` with its names replaced, percent-encoded, once. The names: `hours`, `review_url`, `submission_id`,
`project`, `title`, `repo_url`, `demo_url`, `description`, `username`, only after the `?`. The address comes from the
program's settings, never from the link.

- **Permission.** Send adds `review` to the person's connection, or makes one whose `redirect_uri` is `submit-link` and
  whose token nobody holds. That one lets the program review what was sent and nothing else: its keys cannot send
  (`not_connected`), read hours or read the trust level with it. It shows in Settings, and removing it closes the review.
  Changing the return addresses does not end it.
- **external_id** is `link-{user}-{project hash}`, with a number after approval. A program cannot send ids beginning
  `link-`. Sending a waiting one again changes nothing; after changes asked, not accepted or withdrawn it is a new round.
- A refused send stores nothing, the connection included.

## Sending submissions

All take the program's key as `Authorization: Bearer kp_...`, in the header only. Errors are `{ "error": "sentence", "code": "word" }`.
A key may make 20 requests a second, in bursts of 400; past that the answer is 429 with `Retry-After`. A participant the
program banned is refused with 403 `banned`; repeating one that is already in is still 200.

| Request | Effect |
| --- | --- |
| `POST /api/v1/program/submissions` | Sends one in. 201, or 200 when it is a repeat |
| `GET /api/v1/program/submissions?status=&since_ms=&after_id=&external_id=` | `{ submissions: [Out] }`, at most 500, oldest id first |
| `GET /api/v1/program/submissions/{id}` | `Out` |
| `POST /api/v1/program/submissions/{id}/withdraw` | `{}`. Takes back one that waits or was sent back for changes, and closes an open appeal. Repeating it is 200. A ban the team proposed on it stays for a lead to decide ([review-desk.md](review-desk.md)) |
| `POST /api/v1/program/submissions/{id}/appeal` | `{ text }`. See Appeals |
| `GET /api/v1/program/submissions/{id}/claim?round=` | The [signed claim](claims.md): `{ round, claim, hash, key_id, signature }`. `not_connected` once the participant removes the program; 404 for a submission sent before claims were kept. Proposed, to be agreed with Joel |

```
In   { external_id,              the program's own id, 1 to 100 characters
       participant,              account id (number or string), username or Slack ID
       title, description, repo_url, demo_url,
       projects: [name],         1 to 20
       from, to,                 days like 2026-12-01 in the participant's time zone, at most 92
       claimed_secs? }           left out: everything that is free
Out  { id, external_id, participant: { id, username }, title, repo_url, demo_url, projects, from, to,
       status: waiting|approved|rejected|changes|withdrawn, round,
       claimed_secs, counted_secs, approved_secs, submitted_ms, updated_ms,
       decision: { at_ms, outcome, approved_secs, reasons: [{ code, text }], message,
                   cuts: [{ start_ms, end_ms, reason, text }], checks: [{ id, title, explanation, honest }] } | null,
       appeal: { at_ms, text, answered_ms } | null, appeal_until_ms | null, review_url }
```

- `code`: `not_connected` (403: this participant did not allow `review`, or does not exist; the same answer for both),
  `invalid` (400), `no_time` (422: fewer free seconds than claimed, with `available_secs`), `busy` (409: this `external_id` is already being
  reviewed with other content), `decided` (409: it is decided; after an approval use a new `external_id`),
  `unauthorized` (401), `not_found` (404), `rate_limited` (429), `internal` (5xx).
- **The same `external_id`.** Same content while it waits: the same answer again, nothing new. After `changes`, `rejected`
  or `withdrawn`: a new round of the same submission. Two requests at once make one submission.
- **One stretch, one submission.** Inside a program, time in a submission that waits, is held, appealed or approved is
  left out of the next one: `counted_secs` says what was free. Time let go with the reason `other_work` is free again.
- `counted_secs`, the checks and the commits stop at the moment of sending.
- A held first opinion reads as `waiting`. Notes, reviewers' names and checks nobody cited are never in an answer.

## Webhooks

A lead adds up to three addresses. Signing, retries (6 attempts over about 9 hours), and switching off after 10 failures
in a row are the ones of the account webhooks: `Parallax-Signature-V2: v2=` and the hex HMAC-SHA256 of
`v2.<Parallax-Delivery>.<Parallax-Timestamp>.<raw body>`, plus `Parallax-Event`. The older `Parallax-Signature: v1=`
(no delivery id in it) is still sent; see [the server README](../crates/server/README.md#signed-webhooks).

| Event | When | `data` |
| --- | --- | --- |
| `submission.decided` | a decision is final, answers to appeals too | `Out` + `{ kind: decision|appeal }` |
| `submission.reopened` | a lead reopened it | `Out` + `{ reason }` |
| `submission.closed` | the participant removed the app while it waited or had an open appeal; sent within about 15 seconds | `Out` |
| `webhook.test` | a lead pressed Test | `{ message }` |

`Out` is written when the event happens, so a retry or Send again carries the same decision. Deliveries are listed for
seven days and can be sent again, with the same id and body, so a receiver can drop repeats. Send again starts the
attempts over, and is refused while the address is switched off or the delivery is already waiting.

## The flow

```
waiting -> second_look -> approved | rejected
   ^  \________________-> approved | rejected | changes -> waiting (next round)
   |______ sent back        |            |
                            +-- appeal --+-> approved | rejected | changes
```

1. The program sends a submission. The server freezes what was counted, runs the checks and asks GitHub about the commits.
2. A reviewer opens the next one, oldest first, and holds it for 30 minutes, renewed while the page is in use.
3. They approve, ask for changes, or do not accept. Stretches can be left out, each with a reason. A message to the
   participant is required unless everything claimed is approved.
4. **Second look**, when the program has it on: every "not accepted", approvals from a number of hours (40 unless changed), and one
   in so many of the others (10 unless changed, 0 for none) wait for a second reviewer. They confirm, or send it back
   with a note; from then on every decision of that round but "changes" is held again. They are a lead or a reviewer
   marked `final`, and an open request for a fraud review holds an approval for them whatever the settings say.
5. The final decision goes out by webhook. The participant reads it in Parallax too, under Settings, Connected apps.

Nobody decides on their own submission. The second reviewer is not the first, unless the team has nobody else left who
could confirm: then a decision is final at once, or the first reviewer finishes it, and the history says so (the rule is in
[review-desk.md](review-desk.md)). A submission of an account that was banned cannot be approved.

## Appeals

The program owns the submission, so a participant appeals to the program, in the program's own way. If the program agrees
to look again it sends the participant's words with `POST .../appeal`: once for each decision that did not approve
everything claimed, within the program's appeal days (30 unless changed). It lands in the Appeals list and is answered by
someone who neither decided nor confirmed anything in that round, or, when the team has no such person, by the one who
confirmed or else who decided, and the history says so. The answer is final and not held. If the participant
removes the program while it is open, it closes and the decision before it stands. A ban from the program is appealed
like any other decision; an answer that approves approves the submission and leaves the ban, which only a lead lifts. Parallax tells the
participant what was decided, why, which checks the reviewer relied on, and which program to ask.

Deleting a Parallax account also removes the program bans tied to it, with its submissions: Parallax keeps nothing about
deleted people, so the same person can come back under a new account. A program for which that matters should keep its
own list.

## Checks

A lead can switch off single checks for the program; a switched-off one is not run, shown or listed as clear. The
defaults are all on. The catalogue, with what notices what, is below.

### What can go wrong, and what notices it

"Wrongly flagged" is how often the check would point at an honest person. It is a judgement from how the data is made,
not a measurement: there has been no pilot. Codes are the check ids. `notice` checks are shown first.

#### Making time that was not worked

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Mouse jiggler or key repeater on a timer | `regular_input`: an hour or more where nearly every gap between seconds with input is the same length | second-by-second input marks | yes, not used before | very rare |
| Jiggler that never stops | `dense_input`, `unbroken_input` | same | yes | sometimes: games, drawing, long typing |
| Jiggler with random gaps | nothing on its own. `no_output`, `little_output`, picture checks | | partly | |
| Machine left running for days | `long_day`, `no_long_break`: 24 hours without 3 hours in a row uncounted | counted time | yes | rare: hackathons |
| Scripted prompts to an agent | `regular_prompts`: 20 or more prompts at an even beat, or nearly all of one length of five words or more | prompt times and word counts | yes, not used before | very rare |
| Agent works, person is away | not counted in the first place: agent time is separate | | yes | |
| Two computers at once | `overlap`. The time is only counted once | devices | yes | sometimes: a test machine beside a laptop |
| Two people on one account | `overlap`, `no_long_break` | | partly | |
| Long time with nothing to show | `no_output`; `little_output`: 5 hours or more for each commit or saved file | commits, saves | yes | sometimes: research, planning, an editor without the add-on |
| A tracker that cannot see input or the front window | `blind_device`, `missing_input` | platform backends | yes | common on some Linux desktops; says so |

#### Making up the record

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Upload an invented log | the hash chain catches editing after the upload, not inventing. `late_upload`, which also says where no [upload receipt](receipts.md) from around then precedes the time; the shape checks above; picture checks | upload times and receipts | partly | late uploads: common after travel |
| Copy a friend's log | `copied_record`: the same counted stretches, to the millisecond, in another account | counted stretches of all accounts | yes, not used before | almost never, except one person with two accounts |
| Backdate commits | `commit_dates` | git dates against when they were seen | yes | rare: rebases |
| Commit someone else's work | `shared_commits`: the same commits in another account; `repo_other_people`: most commits on the branch in these dates were not seen by this person's computers | commits, GitHub | yes | common for teams. It says "ask who did what" |
| Submit a fork or a tutorial as new | `repo_fork`, `repo_older`: the repository was made well before the first counted time | GitHub | new question to GitHub | common for real contributions |
| Paste in a large body of code | `large_commit`: one commit has most of the added lines and more than 3,000 | commits | yes | common: lock files, generated code, first commits |
| Commits that never reached GitHub | `repo_missing`, `repo_unreadable` | GitHub | yes | sometimes: unpushed or squashed work |

#### Getting paid twice

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Same time twice in one program | cannot happen: see "One stretch, one submission" | submissions | new | never |
| Same time to two programs here | `two_programs`, for Parallax staff only | submissions | new | sometimes: two programs may allow it |
| Same repository from two accounts | `repo_elsewhere` | submissions | new | common for teams |
| Same repository again later | `repo_again`: an earlier submission by the same person | submissions | new | common: an update to a project. It is a note |
| Try again after "not accepted" | `earlier_decision` | submissions | new | never wrong, not an accusation |
| Same time to a program that does not use Parallax | nothing. Only a shared list between programs could | | no | |
| Two accounts for one person | `copied_record`, `shared_commits`. Addresses and hardware are not compared: families and schools share both | | partly | |

#### Showing the wrong thing

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Ignore picture checks | `proof_missed` | picture checks | yes | sometimes: away for the week |
| Send pictures that show something else | a reviewer answers "doesn't match": `proof_not_ok` | pictures | yes | decided by a person |
| Record a staged screen | a person looking at pictures of minutes the server chose | | partly | |
| Claim work on another project | the time belongs to a project; only the chosen projects count | | yes | |
| Change the record after sending | `time_changed`: the counted time up to the moment of sending now differs from the frozen figure | frozen figure | new | sometimes: a late upload |
| Demo that does not exist | the reviewer opens it. The server never fetches a link a participant typed | | person | |

#### What stays hard

Input made by software cannot be told from a keyboard without reading key events, which the
[privacy page](https://parallax.dino.icu/docs/privacy/) rules out, and a careful invented log with random gaps looks like a real one. The answer to both is a person looking at pictures of minutes nobody could choose
beforehand ([proof.md](proof.md)), and a second person looking at one approval in ten.

**No new tracking was needed.** A count of software-made input was considered for Windows and turned down: it needs a
system-wide keyboard hook, which sees every key, slows a small computer and is what antivirus software looks for.

## Picture checks

A reviewer sees the picture requests ([proof.md](proof.md)) that overlap the counted time of the submission itself, not
only its dates, start before it was sent, and belong to a live connection. Each program gives its own answer (`ok`,
`not_ok`, a note); another program never sees it or that there is one. A missed or `not_ok` request
counts for the checks by the same rule. The pictures are deleted 30 days after the first answer anyone gave. A program's
note stays with its reviewers: the participant's computer gets only `ok` or `not_ok`.

## The dashboard's endpoints

Web session, JSON, never cached. Writes carry a `csrf` field. Times are `_ms` since 1970, lengths `_secs`. Errors are
`{ "error": "sentence" }`. `{p}` is the slug. Lead-only ones answer a reviewer with 403. What the desk added to them is in
[review-desk.md](review-desk.md#endpoints).

| Request | Answer or body |
| --- | --- |
| `GET /api/programs` | `{ user: { username, name }, csrf, programs: [{ slug, name, role: lead\|reviewer, verified, waiting }], can_create }`; 401 when signed out |
| `POST /api/programs` | `{ csrf, slug, name }` gives `{ slug }` |
| `GET /api/programs/invites/{code}` | `{ program: { slug, name }, role, expires_ms, member: bool }`, 404 when used, run out or unknown |
| `POST /api/programs/invites/{code}` | `{ csrf }` joins: `{ slug }` |
| `GET /api/programs/{p}/queue?show=waiting\|second_look\|appeal\|mine\|done&q=` | `{ counts: { waiting, second_look, appeal, mine }, oldest_ms, rows: [QueueRow] }`. `q` searches title, username and external id |
| `POST /api/programs/{p}/next` | `{ csrf, show? }` claims the oldest free one: `{ id }` or `{ id: null }` |
| `GET /api/programs/{p}/submissions/{id}` | `Workspace` |
| `POST .../submissions/{id}/claim` | `{ csrf, take_over?: true }` gives `{ claim }`; 409 `{ error, by }` when someone else has it |
| `POST .../submissions/{id}/release` | `{ csrf }` |
| `POST .../submissions/{id}/decision` | `{ csrf, outcome: approved\|changes\|rejected, approved_secs?, cuts: [{ start_ms, end_ms, reason }], reasons: [code], checks: [id], message, note, version }` gives `{ saved, status }`; answers an appeal too |
| `POST .../submissions/{id}/second` | `{ csrf, agree, note, version }` gives `{ saved, status }` |
| `POST .../submissions/{id}/notes` | `{ csrf, body }` |
| `POST .../submissions/{id}/recheck` | `{ csrf }` |
| `POST .../submissions/{id}/reopen` | `{ csrf, reason }`, leads |
| `GET .../submissions/{id}/pictures/{request}/{at_ms}` | one picture |
| `POST .../submissions/{id}/proof/{request}` | `{ csrf, decision: ok\|not_ok, note }` |
| `GET /api/programs/{p}/settings` | leads: `Settings` |
| `POST /api/programs/{p}/settings` | leads: `{ csrf, name, about, second_look, second_look_hours, second_look_one_in, appeal_days, checks_off: [id], replies: [{ name, text }] }` |
| `GET /api/programs/{p}/team` | `{ members: [{ username, name, role, since_ms, you }], invites: [{ id, role, by, expires_ms }], reviewed: [{ username, decided, last_ms }] }`; invites for leads only |
| `POST .../team/invite`, `.../team/uninvite` | leads: `{ csrf, role }` gives `{ url }`, shown once; `{ csrf, id }` |
| `POST .../team/role`, `.../team/remove` | leads: `{ csrf, username, role }`; `{ csrf, username }`, which anybody may do for themselves |
| `GET /api/programs/{p}/developers` | leads: `Developers` |
| `POST .../developers/addresses` | leads: `{ csrf, addresses: [url] }` gives `{ disconnected }` |
| `POST .../developers/form` | leads: `{ csrf, url }` gives `{ form_url }`; an empty `url` turns the submit link off |
| `POST .../developers/secret` | leads: `{ csrf }` gives `{ client_secret }`, shown once |
| `POST .../developers/keys`, `.../keys/revoke` | leads: `{ csrf, name }` gives `{ key, prefix }`, shown once; `{ csrf, prefix }` |
| `POST .../developers/webhooks`, `.../webhooks/delete`, `.../webhooks/test` | leads: `{ csrf, url }` gives `{ id, secret }`, shown once; `{ csrf, id }`. Every endpoint gets every event |
| `POST .../developers/deliveries/resend` | leads: `{ csrf, id }` |

```
QueueRow   { id, external_id, title, username, name, status, claimed_secs, counted_secs, approved_secs, submitted_ms, updated_ms,
             round, notices, infos, claim: { by, mine, until_ms } | null, appeal: bool, connected: bool }
Check      { id, level: notice|info, title, explanation, honest, evidence: [{ text, day, start_ms, end_ms }], more }
Workspace  QueueRow + { program: { slug, name }, description, repo_url, demo_url, projects, from, to, start_ms, end_ms, version,
             person: { username, name, timezone, joined_ms, computers },
             counted_now_secs, agent_secs, input_secs,
             kinds: [{ kind, secs }], days: [{ day, secs, kinds: [{ kind, secs }] }],
             stretches: [{ start_ms, end_ms, kind, project }], stretches_more,
             commits: [{ sha, at_ms, project, files, added, removed, url, github: match|differ|missing|null }], commits_more,
             github: { state: waiting|done|off|failed, repos: [{ url, error, fork_of, created_ms, readme, matched, differ, missing, unseen }] },
             checks: [Check], clear: [{ id, title }], checked_ms,
             proof: { on, requests: [{ id, why, start_ms, end_ms, status, note, covered_secs, pictures: [at_ms] }] },
             others: [{ id, title, status, submitted_ms, approved_secs, same_repo, username }],
             notes: [{ at_ms, by, text }], history: [{ at_ms, by, text, detail }],
             decision: decision + { by } | null, held: decision + { by, note } | null, appeal: { at_ms, text } | null,
             earlier: decision + { by, round } | null       the final decision of the round before this one
             sent_back: { at_ms, by, note } | null          when this round was sent back after a second look and waits again
             second_look: bool, replies: [{ name, text }], can: { claim, decide, second, reopen } }
Settings   { slug, name, about, verified, second_look, second_look_hours, second_look_one_in, appeal_days,
             checks: [{ id, title, explanation, level, on }], replies: [{ name, text }] }
Developers { client_id, has_secret, addresses, connected, form_url, submit_url, keys: [{ prefix, name, created_ms, last_used_ms }],
             webhooks: [{ id, url, created_ms, off_reason, last_status, last_attempt_ms }],
             deliveries: [{ id, webhook_id, event, submission_id, state: pending|sent|failed|dropped, attempts, last_status, last_error, created_ms }] }
```

With `connected: false` the workspace has empty `days`, `stretches`, `commits`, `checks`, `clear`, `others`, no pictures, and `person` without
`computers`, `joined_ms` and `timezone` (null); `proof.on` is false. Connecting again opens the evidence again.

Evidence of input (`unbroken_input`, `dense_input`, `regular_input` and the like) is cut to the time between the first
and the last counted stretch of the submission that the run touches, so it does not tell when the person worked on
other things.

`version` goes up with every change; a decision on an old version is refused with 409. `approved_secs` is at most the
claimed time and at most the counted time outside the cuts.

Reasons, by outcome. Fewer hours: `time_not_shown`, `already_counted`, `other_work`, `other`. Changes: `demo_missing`,
`repo_unreadable`, `readme_missing`, `unfinished`, `wrong_dates`, `other`. Not accepted: `time_not_shown`, `not_own_work`,
`already_counted`, `outside_rules`, `other`. `other` needs the message to say what it is.

Limits: title 120 characters, description and message 4,000, notes, appeals and replies 2,000, 20 replies with names of 40,
links 500, `about` 1,000, 200 cuts, 100 waiting submissions a participant in one program.

### The participant's side

`GET /api/app/apps` (Settings, Connected apps) lists each app with `scopes` and `verified`.
`GET /api/app/apps/reviews` gives `{ reviews: [{ program, title, status, claimed_secs, approved_secs, submitted_ms, decision, appeal }] }`, newest 50,
with the `decision` shape above plus `evidence: [{ text, day, start_ms, end_ms }]` on each check, `connected` and `appeal_until_ms`;
never a reviewer's name, a note, or a held opinion. A check's evidence names no other person, and is empty once the program is removed. The account export has the
decisions without evidence.


## Checks and GitHub

The checks run when a submission is sent, again on request, and after an answer about its pictures; none runs inside a
decision. GitHub is asked by its own background task (every 30 seconds, five submissions, three side by side), at most
three times each, and only public repositories are read. Without `PARALLAX_GITHUB_TOKEN` the state is `off`.

A GitHub address is read with or without `www.`, `.git`, a trailing slash or `/tree/...`. Another GitHub link is
reported as `repo_unreadable`. A link to another host is listed with the note that GitHub was not asked, and none of the
GitHub checks is then shown as clear. Commits that only arrived on a computer (pulled or cloned) do not count as work
seen there, for `repo_other_people` or as the other account's side of `shared_commits`. Projects merged after sending
are read under their new id; one merged into a hidden project keeps the name it was sent with, and the commits of hidden
projects merged into a chosen one are left out. `repo_older` means the repository was made more than 30 days before the
first counted time. `regular_input` compares gaps of two seconds or more in blocks of ten minutes and needs six even
blocks in a row. Only site reviewers are told which other account a check points at; the evidence stores its id, and a
deleted account is shown as such.

## Try it locally

This starts a server with made-up accounts and records. It needs Docker, Node, bun and Rust. Run it in a POSIX shell (Git
Bash on Windows) from the repository root.

```sh
docker run -d --name parallax-try -e POSTGRES_PASSWORD=test -p 127.0.0.1:55450:5432 postgres:16

(cd site && npm install && npm run build)
(cd tracker && CARGO_TARGET_DIR=target cargo build -p parallax-server)
rm -rf tracker/target/debug/site && cp -r site/dist tracker/target/debug/site

export DATABASE_URL=postgres://postgres:test@127.0.0.1:55450/postgres
export BIND=127.0.0.1:8787 PUBLIC_URL=http://127.0.0.1:8787 PARALLAX_AUTH=mock PARALLAX_LOCAL_WEBHOOKS=1
export PARALLAX_PROOF_DIR="$(cygpath -m "$PWD" 2>/dev/null || echo "$PWD")/tracker/target/try-proof"
server=tracker/target/debug/parallax-server
$server migrate
node tracker/crates/server/tests/seed/review_demo.mjs "$PARALLAX_PROOF_DIR" \
    | docker exec -i parallax-try psql -q -v ON_ERROR_STOP=1 -U postgres
games=$($server program key games) tools=$($server program key tools)
# The review desk, a Node app of its own that the server passes /review on to. It needs bun.
(cd review && bun install && bun run build)
(cd review && PORT=3100 HOSTNAME=127.0.0.1 exec bun run start) &
export PARALLAX_REVIEW_APP=http://127.0.0.1:3100
$server &
sleep 3
node tracker/crates/server/tests/seed/review_send.mjs "$PUBLIC_URL" "$games" "$tools"
node tracker/crates/server/tests/seed/review_demo.mjs --marks | docker exec -i parallax-try psql -q -v ON_ERROR_STOP=1 -U postgres
```

The seed goes into an empty database once; `review_send.mjs` then sends the participants' projects in through the
programs' API; `--marks` then puts Cy's on hold, asks for a fraud review of Dee's and proposes a ban for Bo's. Open
http://127.0.0.1:8787/auth/login and sign in with a name and `name@demo.test`:

| Sign in as | Is |
| --- | --- |
| `Boss` | site admin, a member of neither program |
| `Rev`, `Lou` | leads of Summer Games; either confirms what the other proposed |
| `Kim` | reviewer of Summer Games marked `final`, who has not read the guidelines yet |
| `Fay` | does Summer Games' fraud reviews |
| `Pat` | lead of Open Tools |
| `Ada`, `Bo`, `Cy`, `Dee` | participants with recorded time; Ada has nothing flagged |

Review at http://127.0.0.1:8787/review/. Sign out between people, or use a separate browser profile for each (private
windows of one browser share the sign-in). `kill %1 %2` stops the desk and the server and `docker rm -f parallax-try` removes the
database. [examples/program](../../examples/program/README.md) is a small program server that connects, sends and
receives webhooks against this one.

## Upgrading

Migration 0029 adds an index on `spans` and one on `commits`. Each build reads the whole table and blocks writes to it
until the migration commits, and the server serves nothing meanwhile. On a large database, build them beforehand,
outside a transaction, as for [0023](../crates/server/migrations/0023_upload_state_indexes.sql); the migration then
leaves them alone. Drop an index a failed concurrent build left invalid before retrying.

```sql
CREATE INDEX CONCURRENTLY IF NOT EXISTS spans_twins ON spans (start_ts, end_ts) WHERE end_ts - start_ts >= 30;
CREATE INDEX CONCURRENTLY IF NOT EXISTS commits_sha ON commits (sha);
```

## Rolling back

The server adds this with migration 0029, and an older server refuses to start on a database that has it. To go back
without restoring a backup, stop the server and run this before the lines for older migrations. It deletes every
submission, membership and program webhook, and ends the connections an older server would read wrongly.

```sql
BEGIN;
DELETE FROM webhook_endpoints WHERE program_id IS NOT NULL;
ALTER TABLE webhook_deliveries DROP COLUMN submission_id;
ALTER TABLE webhook_deliveries DROP CONSTRAINT webhook_deliveries_event_check;
ALTER TABLE webhook_deliveries ADD CONSTRAINT webhook_deliveries_event_check
    CHECK (event IN ('device.connected', 'device.retired', 'day.summary', 'webhook.test'));
ALTER TABLE webhook_endpoints DROP COLUMN program_id;
ALTER TABLE webhook_endpoints ALTER COLUMN user_id SET NOT NULL;
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_url_check
    CHECK (char_length(url) BETWEEN 8 AND 2048 AND url LIKE 'https://%');
ALTER TABLE webhook_endpoints ADD CONSTRAINT webhook_endpoints_events_check
    CHECK (cardinality(events) BETWEEN 1 AND 3
        AND events <@ ARRAY['device.connected', 'device.retired', 'day.summary']::text[]);

DROP TABLE proof_answers, submission_notes, submission_fraud, submission_appeals, submission_decisions, submission_events,
    program_bans, program_events, submissions, program_invites, program_members;
ALTER TABLE programs DROP COLUMN verified, DROP COLUMN client_secret_hash, DROP COLUMN about, DROP COLUMN second_look,
    DROP COLUMN second_look_hours, DROP COLUMN second_look_one_in, DROP COLUMN appeal_days, DROP COLUMN checks_off,
    DROP COLUMN replies, DROP COLUMN fields, DROP COLUMN guidelines, DROP COLUMN guidelines_version;

UPDATE app_grants SET revoked_at = now() WHERE revoked_at IS NULL AND (token_hash IS NULL OR NOT 'read' = ANY(scopes));
UPDATE app_grants SET code_challenge = '' WHERE code_challenge IS NULL;
ALTER TABLE app_grants ALTER COLUMN code_challenge SET NOT NULL;
ALTER TABLE app_grants DROP COLUMN scopes;
DROP INDEX app_grants_one_token, app_grants_person;
CREATE UNIQUE INDEX app_grants_one_live ON app_grants (user_id, program_id) WHERE revoked_at IS NULL;

DROP INDEX spans_twins, commits_sha;
DELETE FROM proof_requests WHERE reason = 'regular_input';
ALTER TABLE proof_requests DROP CONSTRAINT proof_requests_reason_check;
ALTER TABLE proof_requests ADD CONSTRAINT proof_requests_reason_check
    CHECK (reason IN ('unbroken_input', 'dense_input', 'overlap', 'no_output', 'random'));
DELETE FROM schema_migrations WHERE version = 29;
COMMIT;
```
