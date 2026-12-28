# The review desk

The desk is the tool a program's reviewers work in. It is its own app in [`review/`](../../review/), started from the
review desk of Loadout (MIT) and, through it, Pixl's dashboard. The Rust server stays the only place anything is kept or
decided: the desk has no database, asks the server for everything and sends every change to it. A rule the desk shows is
a rule the server enforces.

This file is the contract for what the desk needs on top of [review.md](review.md). Everything there still holds:
membership is the only way in, one program never sees another's rows (an id of another program is a plain 404), nothing
changes counted time or trust, no check or flag decides anything, and there is no model anywhere.

## Where it runs

The desk is a Next.js app under the path `/review` (`basePath`), so it shares the server's address, sign-in and session
cookie, and needs nothing new registered at Hack Club Auth.

- `PARALLAX_REVIEW_APP=http://127.0.0.1:3100` makes the Rust server pass `/review` and everything below it on to the
  Node app, unchanged, with `X-Forwarded-Host`, `-Proto` and `-For` set by the server. Without the setting `/review`
  is a 404 page that says the desk is not installed. When the app does not answer: 502 with a plain sentence. The desk's
  own security headers are kept on these answers; its Content-Security-Policy uses a nonce. Of the cookies it sets, only
  `theme` is passed on: it shares the server's origin.
- The app calls the server at `PARALLAX_SERVER_URL` and forwards only the visitor's session cookie. Sign-in and sign-out
  are the server's own (`/auth/login?next=/review/...`).
- Requests from the app arrive from the server's own machine. For those (a loopback peer, `/api/programs...`), the rate
  limit counts by session instead of by address. A request that carries `X-Forwarded-For` came through a proxy and is
  counted by address. A reverse proxy on the server's machine must send that header.
- The server reads a request to the desk whole, up to 1 MB, streams the answer back, waits 3 seconds to connect and 60
  for an answer, follows no redirect and uses no proxy. It drops hop-by-hop headers and every `X-Forwarded-*`,
  `Forwarded`, `X-Real-IP` and `X-Middleware-*` the visitor sent.
- Parallax staff's own review pages, which were at `/review`, are at `/staff/review`.
- `REVIEW_DEMO=1` runs the desk on made-up data with no server. Every page then says so. Without it nothing on any
  screen is sample data.

## Roles

| Role | Can do |
| --- | --- |
| `lead` | Everything a final reviewer can, and: confirm or overturn proposed bans, reopen, team, settings, log, audit, bans, developers |
| `reviewer` | Queue, first pass, reviewed list, own stats, guidelines, notes, picture checks, propose a ban, hold |
| `reviewer` with the marker `final` | Also second looks (Spot check), send back to first pass, fraud reviews |
| `fraud` | Only fraud reviews: opens submissions, writes a fraud score and note, picture checks and notes. No claims, no decisions |

The marker `no_review` on a lead or reviewer takes claims and every kind of decision away, and leaves the rest. Markers
are set by leads. A `no_review` member can still hold and ask for a fraud review. The `fraud` role gets 403 on the log,
the stats and every list but fraud reviews. Anybody may remove themself from a team, except the last lead. Nobody decides, confirms, holds or scores their own submission, or confirms their own pass or their
own ban proposal, leads included.

## New rules

**Second look.** Confirmed or sent back by a lead or a `final` reviewer who did not make the first decision.

**Who may answer when nobody else can.** One rule, never for someone's own submission. Members who take part are those
who may review (not `fraud`, not `no_review`, account not banned); the first of these that anybody is, may:

- second look: a lead or `final` reviewer who did not make the first decision; else the one who did; else any reviewer.
- appeal: a reviewer who took no part in the round; else the one who confirmed; else the one who decided; else any.

When a decision would be held and no other lead or `final` reviewer could confirm it, it is not held: it is final, and
the history says "No second reviewer in this program, so nobody confirmed this." The same line is written when the
first decider confirms their own after members left. An appeal answered by somebody who took part has the line
"Nobody uninvolved could answer this appeal, so someone who took part did." `can` and the claim follow the same rule,
so `can.second` may be true for a plain reviewer. While such a second look
waits, `can.final` is true for every reviewer, so they get the list to find it in; who may confirm stays the rule above.

**Hold.** Any reviewer may hold a submission that waits in any stage, with a reason. While held, nothing can be decided,
confirmed or claimed (409 `held`). The one who set it, or a lead, releases it.

**Fraud review.** A reviewer may ask for one, with a note. The request is open only for the round it was asked in; a new
round or a reopening closes it. Someone who may do fraud reviews answers with a score from 0
(nothing wrong) to 100 (the time is not real) and a note. The score is a person's opinion: no code sets or suggests it.
Scores are kept, newest last. Scores and their notes are shown only to leads, `final` and `fraud`. Neither a score nor a flag moves a
submission. One thing follows from an open request: an approval given meanwhile waits for a second look, whatever
the settings say. The fraud reviews list has every waiting submission with a `notice` check, an open request, or a score;
`counts.fraud` counts only the open requests.

**Proposed ban.** In the first pass a reviewer may propose a ban, with a message for the participant and an internal
note. The submission goes to `ban_proposed`; the program sees `waiting`. A lead other than the proposer either confirms
or overturns it with a note, which puts it back to `waiting`. Confirming ends the submission as `rejected` with the
reason `banned`, which goes out like any other decision, and bans that person **from this program only**: a later
submission or a changed round is refused with 403 `{ "error": "banned" }`, and other waiting ones cannot be approved. It
never touches the Parallax account, the connection, or another program, and no other program is told. A ban may end by itself after
a number of days. A lead can lift it with a reason. The participant sees the message, and that it is only this program.
They may appeal as after any decision; an answer that approves does not lift the ban.

A withdrawal does not close an open proposal. The program may still withdraw the submission, which then reads as
withdrawn to it and frees its time, but the proposal stays in the proposed bans list for a lead. Until a lead has decided,
sending the same `external_id` again is refused with 409 `busy`. Overturned, the submission stays withdrawn and can be
sent again. Confirmed, it ends as `rejected` with the reason `banned`, as any other. Only leads and the proposer are shown
the proposal, its message and note, and who made it, also after it is closed; the rest of the team sees in the history
that one was proposed (or taken back), and a confirmed ban's `decision.by`, `earlier.by` and `decided.by` are null for them.

The proposer may take their own open proposal back (`can.ban_drop`, not while held). The submission goes back to
`waiting`, or stays `withdrawn`, and the history says "Took back the ban proposal".

**Review fields.** A lead can add up to 20 questions to the review form: checkbox, text, number or choice, with help
text, required or not. A required one must be answered to approve. Answers are kept with the decision under the label as
it read then, are for the program's team only, and are not sent to the program's webhook. An archived field is not asked.

**Guidelines.** Markdown written by the leads, up to 20,000 characters. A change with "read again" raises the version, and each
reviewer has to say they have read that version before they can claim or decide (409 `guidelines`). Empty means no gate.

**Saved replies.** The program's, as before, plus each member's own (20 at most), which only they see.

**What the reviewer opened.** The desk notes whether the repository and demo links were opened from it and how long the
submission was open in front of the reviewer. It is stored with the decision, shown to leads in the reviewer log and to the reviewer in their own list, and the desk says so.

**Audit log.** Append-only: team and marker changes, invites, settings, fields, guidelines, bans and lifts, holds,
keys, secret, addresses, webhooks. Never a secret, an invite code or a private reply. Kept with the program. A lead who
is also a participant is not shown the lines about their own submissions or bans, and `total` leaves them out.

**Numbers.** `days` counts whole UTC dates, today included. `approved_secs` and `claimed_secs` count each submission
once, by its latest final decision.

## Data

Migration 0029 (not released) gains:

- `program_members.role` also `fraud`; `markers TEXT[]` within `{final, no_review}`; `guidelines_read INT`; `replies JSONB`
- `programs.fields JSONB`, `guidelines TEXT`, `guidelines_version INT`
- `submissions.status` also `ban_proposed`; `held_by`, `held_at`, `held_reason`
- `submission_decisions.outcome` also `ban`; `answers JSONB`; `opened JSONB` (`{ repo, demo, secs }`)
- `submission_fraud (id, submission_id, round, kind ask|score, score, note, by_id, at)`
- `program_bans (id, program_id, user_id, submission_id, message, note, proposed_by, confirmed_by, at, until, lifted_at, lifted_by, lifted_reason)`, one live ban a person and program
- `program_events (id, program_id, at, actor_id, subject_id, text, detail)`; `submission_fraud` also `closed`

## Endpoints

As in review.md: web session, `csrf` in writes, `_ms` and `_secs`, `{ "error": "sentence" }`, plus `code` where the desk must
tell cases apart (`held`, `guidelines`, `claimed`, `changed`). Existing endpoints keep their shapes; new fields are added.

| Request | Answer or body |
| --- | --- |
| `GET /api/programs/{p}` | `Desk`, the shell of every page |
| `GET /api/programs/{p}/queue?show=&q=&sort=oldest\|newest\|hours&flag=notice\|fraud\|held&from=&to=&page=&size=` | `show` also `ban_proposed`, `fraud`. `page` from 1, `size` 15, at most 100. `{ counts, oldest_ms, total, page, size, rows }` |
| `GET .../submissions/{id}?show=&q=&sort=&flag=&from=&to=` | `Workspace`, with `around: { prev, next, at, total }` in that list, filtered and sorted as the queue |
| `POST .../submissions/{id}/decision` | outcome also `ban` with `days` (null for no end); plus `answers: { field_id: value }`, `opened: { repo, demo, secs }` |
| `POST .../submissions/{id}/ban` | leads: `{ csrf, confirm: bool, note, version }` |
| `POST .../submissions/{id}/ban/drop` | the proposer: `{ csrf, version }`, answers `{ saved, status: waiting\|withdrawn }` |
| `POST .../submissions/{id}/hold`, `.../unhold` | `{ csrf, reason }`, `{ csrf }` |
| `POST .../submissions/{id}/fraud` | `{ csrf, ask: true, note }` or `{ csrf, score, note }` |
| `GET /api/programs/{p}/log?reviewer=&outcome=&q=&page=&size=` | `{ total, page, size, reviewers: [{ username, name }], rows: [LogRow] }`; a non-lead gets only their own rows |
| `GET /api/programs/{p}/stats?days=7\|30\|0&reviewer=` | `Stats`; a non-lead gets the program's totals and their own row |
| `GET /api/programs/{p}/audit?page=&size=` | leads: `{ total, page, size, rows: [{ at_ms, by, text, detail }] }` |
| `GET /api/programs/{p}/bans` | leads: `{ rows: [{ id, username, message, note, proposed_by, confirmed_by, at_ms, until_ms, lifted: { at_ms, by, reason } \| null, submission_id }] }` |
| `POST /api/programs/{p}/bans/lift` | leads: `{ csrf, id, reason }` |
| `GET /api/programs/{p}/guidelines` | `{ text, version, read }` |
| `POST .../guidelines`, `.../guidelines/read` | leads: `{ csrf, text, read_again }`; `{ csrf, version }` |
| `POST /api/programs/{p}/fields` | leads: `{ csrf, fields: [Field] }` replaces the list in order; an id that is missing is archived |
| `GET /api/programs/{p}/replies` | `{ team: [{ name, text }], mine: [{ name, text }] }` |
| `POST /api/programs/{p}/replies/mine` | `{ csrf, replies: [{ name, text }] }` |
| `GET /api/programs/{p}/team` | members gain `markers`, `decided`, `last_ms` |
| `POST .../team/markers` | leads: `{ csrf, username, markers }` |

```
Desk      { slug, name, verified, you: { username, name, role, markers, can: { review, final, fraud, lead } },
            csrf, programs: [{ slug, name }], counts: { waiting, second_look, ban_proposed, fraud, appeal, mine },
            guidelines: { version, read }, second_look, members }      counts only of lists you may open, else null
QueueRow  + { appealed_ms: number|null, held: bool, fraud: asked|scored|null, banned: bool, first_by: username|null,
              decided: { by, outcome, approved_secs, at_ms } | null,   newest first-pass or final decision of this round
              ban: { by, message, note, days, at_ms } | null,          open proposal: leads and its proposer. Kept when withdrawn
              fraud_ask: { by, note } | null,                          open request: who may see scores, and who asked
              fraud_score: number|null, fraud_note: string|null }      newest score: who may see scores
Workspace + { hold: { by, at_ms, reason, mine } | null, fraud: { asked: { by, at_ms, note } | null, scores: [{ score, note, by, at_ms, round }] } | null,
              ban: { message, note, days, by, at_ms } | null   the open proposal,
              fields: [Field], first_answers: [{ id, label, value }], my_replies: [{ name, text }], around,
              can + { hold, unhold, fraud_ask, fraud_score, ban_propose, ban_decide, ban_drop } }
decision  + { answers: [{ id, label, value }] }      team only, never in `Out`
Field     { id, label, help, kind: checkbox|text|number|select, options: [text], required, archived }
LogRow    { id, submission_id, title, username, reviewer, outcome, kind, state, round, claimed_secs, approved_secs,
            message, note, opened: { repo, demo, secs } | null, at_ms }
Stats     { days, totals: { approved, changes, rejected, waiting, approved_secs, claimed_secs, median_wait_secs, oldest_ms },
            by_day: [{ day, approved, changes, rejected }], reviewers: [{ username, name, approved, changes, rejected,
            confirmed, sent_back, median_secs, last_ms }] }
```

`Settings` gains `fields: [Field]`, archived ones too. Invite links are `/review/join/{code}`, and `join` cannot be a program's
slug. Writes need an `Origin` equal to the server's public address, so the desk forwards the browser's.

An `approved_secs` at most 1 second above the most that can be approved is taken as the most; left out, it is the most.

`decided` leaves out an open ban proposal; a confirmed ban reads there as `ban`. A fraud request needs a note.

`fraud` in the workspace is null for people who may not see scores, except `asked` when they asked themselves.
