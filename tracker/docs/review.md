# Submissions and review

How a project gets from a participant to a decision, and how time that does not hold up is noticed.

**It is off** until an admin opens a program for submissions. Nothing here changes counted time or trust levels, no
check decides anything by itself, and no check uses a model: each is a fixed rule with a fixed limit that anyone can
read in the code. A person decides, says why, and can be asked to look again.

## The flow

| Step | Who | What happens |
| --- | --- | --- |
| 1. Submit | Participant | Picks an open program, the projects, the dates, a repository, a demo, and how much of the counted time to claim. The page says what reviewers will see before it is sent |
| 2. Triage | Server | Freezes what was counted, leaves out time another live submission already uses, runs the checks, asks GitHub about the commits |
| 3. Queue | Reviewer | Oldest first. Opening the next one claims it for 30 minutes, renewed while the page is in use, so two people never judge the same one |
| 4. Look | Reviewer | One screen: links, claimed against counted time, what the checks found with the exact times, days, commits, pictures sent for picture checks, other submissions, notes |
| 5. Decide | Reviewer | Approve, ask for changes, or do not accept. Stretches can be left out, each with a reason. A message to the participant is required unless everything claimed is approved |
| 6. Second look | Another reviewer | Holds every "not accepted", every approval of 40 hours or more or for an account marked suspicious, and one in ten other approvals. The second reviewer confirms, or sends it back with a note. After one was sent back, every later decision but "ask for changes" in that round is held again |
| 7. Result | Participant | The outcome, the hours, the reasons, the stretches left out, and each check the reviewer relied on |
| 8. Ask again | Participant | After changes: edit and send again (a new round). After "not accepted" or fewer hours: one appeal within 30 days, answered by someone who neither decided nor confirmed anything in that round |

```
waiting -> second_look -> approved | rejected
   ^  \________________-> approved | rejected | changes -> waiting (next round)
   |______ sent back        |            |
                            +-- appeal --+-> approved | rejected | changes
waiting | second_look | changes -> withdrawn
```

The participant is told `waiting` while a decision is held ("in review" on the page), because the first opinion is not a
decision yet. The same goes for the program API. A program with the second look switched off holds nothing. The answer
to an appeal is not held: it is already a second person. An appealed submission keeps its status (approved or rejected)
until it is answered, and time another submission took in the meantime stays with that one. An admin can reopen
a decision made by mistake; that is on the timeline with a reason.

**Up to the moment of sending.** Counted time, the checks, the commits and the picture checks a reviewer sees stop when
the submission was sent. A picture check that starts before then is included, even if it ends later; one that starts
afterwards is not.

**Audit.** Every step is an event that is never edited: who, when, what, and the figures at that moment. A decision keeps
the counted stretches and the check results it was based on. Opening a submission and looking at pictures is written to
the participant's account activity.

**One stretch, one submission.** Time in a submission that is waiting, held, appealed or approved cannot be claimed again in
another, in any program on this server. It is left out before the claim is made and the form says so, instead of
being flagged afterwards.

**What an approval holds.** Stretches left out with the reason `other_work` are released when the approval is final:
they are no longer held and can be sent again. Everything else stays held, even when less was approved or claimed than
counted, and the form says so. The decision keeps its own copy of all of it. An appeal or a reopening takes the released
stretches back, except what another submission has taken since.

## Who may do what

| | Own submissions | Submissions of a program | All programs, people pages, trust | Open a program, name its reviewers |
| --- | --- | --- | --- | --- |
| Participant | yes | | | |
| Program reviewer | yes | that program only | | |
| Reviewer (site role) | yes | all | yes | |
| Admin | yes | all | yes | yes |

Nobody can claim, decide, confirm, or answer an appeal on their own submission. The person who confirms is not the
person who decided. An appeal is answered by someone who neither decided nor confirmed any decision of that round, the
ones sent back or reopened included. Banned accounts can neither submit nor review, and a submission of an account banned after sending
it cannot be approved.

A program reviewer is not shown the person's trust level. Other submissions, and what `repo_elsewhere`, `repo_again` and
`earlier_decision` point at, are limited to the programs they review; so are the queue's counts of checks. A check with
nothing left that they may see is listed as clear, the same as one that found nothing.

## What can go wrong, and what notices it

"Wrongly flagged" is how often the check would point at an honest person. It is a judgement from how the data is made,
not a measurement: there has been no pilot. Codes are the check ids. `notice` checks are shown first.

### Making time that was not worked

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

### Making up the record

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Upload an invented log | the hash chain catches editing after the upload, not inventing. `late_upload`; the shape checks above; picture checks | upload times | partly | late uploads: common after travel |
| Copy a friend's log | `copied_record`: the same counted stretches, to the millisecond, in another account | counted stretches of all accounts | yes, not used before | almost never, except one person with two accounts |
| Backdate commits | `commit_dates` | git dates against when they were seen | yes | rare: rebases |
| Commit someone else's work | `shared_commits`: the same commits in another account; `repo_other_people`: most commits on the branch in these dates were not seen by this person's computers | commits, GitHub | yes | common for teams. It says "ask who did what" |
| Submit a fork or a tutorial as new | `repo_fork`, `repo_older`: the repository was made well before the first counted time | GitHub | new question to GitHub | common for real contributions |
| Paste in a large body of code | `large_commit`: one commit has most of the added lines and more than 3,000 | commits | yes | common: lock files, generated code, first commits |
| Commits that never reached GitHub | `repo_missing`, `repo_unreadable` | GitHub | yes | sometimes: unpushed or squashed work |

### Getting paid twice

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Same time to two programs here | cannot happen: see "One stretch, one submission" | submissions | new | never |
| Same repository from two accounts | `repo_elsewhere` | submissions | new | common for teams |
| Same repository again later | `repo_again`: an earlier submission by the same person | submissions | new | common: an update to a project. It is a note |
| Try again after "not accepted" | `earlier_decision` | submissions | new | never wrong, not an accusation |
| Same time to a program that does not use Parallax | nothing. Only a shared list between programs could | | no | |
| Two accounts for one person | `copied_record`, `shared_commits`. Addresses and hardware are not compared: families and schools share both | | partly | |

### Showing the wrong thing

| What someone does | What notices it | Data it needs | Have it? | Wrongly flagged |
| --- | --- | --- | --- | --- |
| Ignore picture checks | `proof_missed` | picture checks | yes | sometimes: away for the week |
| Send pictures that show something else | a reviewer answers "doesn't match": `proof_not_ok` | pictures | yes | decided by a person |
| Record a staged screen | a person looking at pictures of minutes the server chose | | partly | |
| Claim work on another project | the time belongs to a project; only the chosen projects count | | yes | |
| Change the record after sending | `time_changed`: the counted time up to the moment of sending now differs from the frozen figure | frozen figure | new | sometimes: a late upload |
| Demo that does not exist | the reviewer opens it. The server never fetches a link a participant typed | | person | |

### What stays hard

Input made by software cannot be told from a keyboard without reading key events, which the
[privacy page](https://parallax.dino.icu/docs/privacy/) rules out, and a careful invented log with random gaps looks like a real one. The answer to both is a person looking at pictures of minutes nobody could choose
beforehand ([proof.md](proof.md)), and a second person looking at one approval in ten.

**No new tracking was needed.** A count of software-made input was considered for Windows and turned down: it needs a
system-wide keyboard hook, which sees every key, slows a small computer and is what antivirus software looks for.

## Endpoints

All `/api/app` ones use the web session, answer JSON and are never cached. Writes are JSON with a `csrf` field. Times
are `_ms` since 1970; lengths are `_secs`. Errors are `{ "error": "sentence" }`. A person without access gets 404.

### Participant

| Request | Effect |
| --- | --- |
| `GET /api/app/submissions` | `{ enabled, programs: [Program], projects: [{ id, last_ms, repo_url }], submissions: [Row] }`. `enabled` is false when no program is open and the person has none |
| `GET /api/app/submissions/preview?projects=a&projects=b&from=2026-12-01&to=2026-12-20[&id=7]` | `{ counted_secs, used_secs, available_secs, days: [{ day, secs }] }`; `id` is the submission being edited |
| `POST /api/app/submissions` | `{ csrf, program, title, description, repo_url, demo_url, projects, from, to, claimed_secs, agree: true }` gives `{ id }` |
| `GET /api/app/submissions/{id}` | `Mine` |
| `POST /api/app/submissions/{id}/resubmit` | The same fields without `program`, after changes were asked for |
| `POST /api/app/submissions/{id}/withdraw` | `{ csrf }` |
| `POST /api/app/submissions/{id}/appeal` | `{ csrf, text }` |

### Reviewer

| Request | Effect |
| --- | --- |
| `GET /api/app/review/queue?program=&show=waiting\|second_look\|appeal\|mine\|done` | `{ programs: [{ slug, name }], counts: { waiting, second_look, appeal, mine }, oldest_ms, rows: [QueueRow] }` |
| `POST /api/app/review/next` | `{ csrf, program?, show? }` claims the oldest free one: `{ id }`, or `{ id: null }` |
| `GET /api/app/review/submissions/{id}` | `Workspace` |
| `POST /api/app/review/submissions/{id}/claim` | `{ csrf, take_over?: true }`. Also renews. 409 with `{ error, by }` when someone else has it |
| `POST /api/app/review/submissions/{id}/release` | `{ csrf }` |
| `POST /api/app/review/submissions/{id}/decision` | `{ csrf, outcome: approved\|changes\|rejected, approved_secs?, cuts: [{ start_ms, end_ms, reason }], reasons: [code], checks: [id], message, note, version }`; answers an appeal too |
| `POST /api/app/review/submissions/{id}/second` | `{ csrf, agree: bool, note, version }` |
| `POST /api/app/review/submissions/{id}/notes` | `{ csrf, body }`, seen by reviewers only |
| `POST /api/app/review/submissions/{id}/recheck` | `{ csrf }` runs the checks and the GitHub questions again; the last GitHub answer stays until the next one |
| `POST /api/app/review/submissions/{id}/reopen` | `{ csrf, reason }`, admins only |
| `GET /api/app/review/submissions/{id}/pictures/{request}/{at_ms}` | One picture from a picture check, if its minutes overlap the submission's dates, start before it was sent, and it was not withdrawn |
| `POST /api/app/review/submissions/{id}/proof/{request}` | `{ csrf, decision: ok\|not_ok, note }`, while the submission waits for an answer. 409 if someone else already answered. The checks run again at once, so `version` moves on |
| `GET /api/app/review/programs`, `POST .../programs/{slug}`, `POST .../programs/{slug}/reviewers` | Admins: `{ csrf, open, second_look, about }`, and `{ csrf, username, add: bool }` |

### Program

`GET /api/v1/program/submissions?status=&since_ms=&after_id=` with the program's `kp_` key as a bearer token answers
`{ "submissions": [{ id, username, title, repo_url, demo_url, status, claimed_secs, counted_secs, approved_secs,
submitted_ms, updated_ms }] }`, at most 500, oldest `id` first. `since_ms` keeps those changed since then. For the next
page send the last `id` as `after_id`, until fewer than 500 come back. No notes, checks or pictures.
Each read is written to the participant's account activity, at most once an hour.

`/api/app/me` also answers `submissions` and `reviews`, which say whether the site shows those pages.

### Answers to writes

`POST /api/app/submissions` and `.../resubmit` answer `{ id }`. `.../claim` answers `{ claim }`, `.../decision` and
`.../second` answer `{ saved: true, status }`, and every other write `{ saved: true }`. `GET /api/app/review/programs`
answers `{ programs: [{ slug, name, about, open, second_look, reviewers: [{ username, name }] }] }`. An admin-only
request by anyone else is 404.

### Limits

Dates cover at most 92 days, with 1 to 20 projects, at least one minute claimed and at most 20 open submissions a
person. Title 120 characters, description and message 4,000, notes and appeals 2,000, links 500 (http or https without
a user name or password), a program's `about` 1,000. A decision leaves out at most 200 stretches.

### Shapes

```
Program    { slug, name, about }
Row        { id, program: { slug, name }, title, status, claimed_secs, approved_secs, submitted_ms, updated_ms }
Mine       Row + { description, repo_url, demo_url, projects, from, to, counted_secs, round,
             decision: { at_ms, outcome, approved_secs, reasons: [{ code, text }], message,
                         cuts: [{ start_ms, end_ms, reason, text }], checks: [Check] } | null,
             appeal: { at_ms, text, answered_ms } | null,
             can: { edit, withdraw, appeal }, appeal_until_ms,
             timeline: [{ at_ms, by: you|reviewer|server, text }] }
QueueRow   Row + { username, name, round, notices, infos, claim: { by, mine, until_ms } | null, appeal: bool }
Check      { id, level: notice|info, title, explanation, honest, evidence: [{ text, day, start_ms, end_ms }], more }
Workspace  Row + { description, repo_url, demo_url, projects, from, to, start_ms, end_ms, round, version,
             person: { username, name, trust | null, timezone, joined_ms, computers, site_reviewer_link: bool },
             claim, counted_secs, counted_now_secs, agent_secs, input_secs,
             kinds: [{ kind, secs }], days: [{ day, secs, kinds: [{ kind, secs }] }],
             stretches: [{ start_ms, end_ms, kind, project }], stretches_more,
             commits: [{ sha, at_ms, project, files, added, removed, url, github: match|differ|missing|null }], commits_more,
             github: { state: waiting|done|off|failed, repos: [{ url, error, fork_of, created_ms, readme, matched, differ, missing, unseen }] },
             checks: [Check], clear: [{ id, title }], checked_ms,
             proof: { on, requests: [{ id, why, start_ms, end_ms, status, note, covered_secs, pictures: [at_ms] }] },
             others: [{ id, program, title, status, submitted_ms, approved_secs, same_repo: bool, username }],
             notes: [{ at_ms, by, text }], history: [{ at_ms, by, text, detail }],
             decision, held: { by, at_ms, outcome, approved_secs, reasons, message, cuts, checks, note } | null,
             appeal: { at_ms, text } | null, second_look: bool,
             can: { claim, decide, second, reopen } }
```

`covered_secs` is the time the pictures of a request show, not time left out.

Reasons to give, by outcome. Fewer hours: `time_not_shown`, `already_counted`, `other_work`, `other`. Changes:
`demo_missing`, `repo_unreadable`, `readme_missing`, `unfinished`, `wrong_dates`, `other`. Not accepted: `time_not_shown`,
`not_own_work`, `already_counted`, `outside_rules`, `other`. `other` needs the message to say what it is.

`version` goes up with every change; a decision on an old version is refused with 409, so nobody decides on a page
that has moved on. `approved_secs` is at most the claimed time and at most the counted time outside the cuts.

## What this asks of people

Submitting shows reviewers of that program the project's times, kinds of work, commit sizes, file counts, checks, and
any pictures sent for those dates. It does not show other projects by name. The
form says this before it is sent. Deleting an account deletes its submissions.

## Checks and GitHub

The checks run when a submission is sent, again on request, and after an answer about its pictures; none runs inside a
decision. GitHub is asked by its own background task (every 30 seconds, five submissions, three side by side), at most
three times each, and only public repositories are read. Without `PARALLAX_GITHUB_TOKEN` the state is `off`.

A GitHub address is read with or without `www.`, `.git`, a trailing slash or `/tree/...`. Another GitHub link is
reported as `repo_unreadable`. A link to another host is listed with the note that GitHub was not asked, and none of the
GitHub checks is then shown as clear. Commits that only arrived on a computer (pulled or cloned) do not count as work
seen there, for `repo_other_people` or as the other account's side of `shared_commits`. Projects merged after sending
are read under their new id. `repo_older` means the repository was made more than 30 days before the
first counted time. `regular_input` compares gaps of two seconds or more in blocks of ten minutes and needs six even
blocks in a row. Only site reviewers are told which other account a check points at; the evidence stores its id, and a
deleted account is shown as such.

## Try it locally

This starts a server with made-up accounts and records. It needs Docker, Node and Rust. Run it in a POSIX shell (Git
Bash on Windows) from the repository root.

```sh
docker run -d --name parallax-try -e POSTGRES_PASSWORD=test -p 127.0.0.1:55450:5432 postgres:16

(cd site && npm install && npm run build)
(cd tracker && CARGO_TARGET_DIR=target cargo build -p parallax-server)
rm -rf tracker/target/debug/site && cp -r site/dist tracker/target/debug/site

export DATABASE_URL=postgres://postgres:test@127.0.0.1:55450/postgres
export BIND=127.0.0.1:8787 PUBLIC_URL=http://127.0.0.1:8787 PARALLAX_AUTH=mock
export PARALLAX_PROOF_DIR="$(cygpath -m "$PWD" 2>/dev/null || echo "$PWD")/tracker/target/try-proof"
tracker/target/debug/parallax-server migrate
node tracker/crates/server/tests/seed/review_demo.mjs "$PARALLAX_PROOF_DIR" \
    | docker exec -i parallax-try psql -q -v ON_ERROR_STOP=1 -U postgres
tracker/target/debug/parallax-server
```

The seed goes into an empty database once. Open http://127.0.0.1:8787/auth/login and sign in with a name and
`name@demo.test`:

| Sign in as | Can do |
| --- | --- |
| `Boss` | admin |
| `Rev`, `Kim` | site reviewers |
| `Pat` | no role at first: add `@pat` as a program reviewer |
| `Ada`, `Bo`, `Cy`, `Dee` | participants with recorded time; Ada has nothing flagged |

First sign in as `Boss` and, under Admin, Programs, tick "Open for submissions" for both programs and press Save
on each, then add `@pat` to Summer Games. Then send a project as each participant under Submissions, and review them under Review. Sign out
between people, or use a separate browser profile for each (private windows of one browser share the sign-in). `docker rm -f parallax-try` removes the database.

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
without restoring a backup, run this before the lines for older migrations:

```sql
DROP TABLE submission_notes, submission_appeals, submission_decisions, submission_events, submissions, program_reviewers;
ALTER TABLE programs DROP COLUMN open, DROP COLUMN second_look, DROP COLUMN about;
DROP INDEX spans_twins, commits_sha;
DELETE FROM proof_requests WHERE reason = 'regular_input';
ALTER TABLE proof_requests DROP CONSTRAINT proof_requests_reason_check;
ALTER TABLE proof_requests ADD CONSTRAINT proof_requests_reason_check
    CHECK (reason IN ('unbroken_input', 'dense_input', 'overlap', 'no_output', 'random'));
DELETE FROM schema_migrations WHERE version = 29;
```
