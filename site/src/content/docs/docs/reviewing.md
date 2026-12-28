---
title: "Reviewing"
description: "How a program's reviewers and leads check submissions in Parallax Review."
---

[Parallax Review](/review/) is the desk for a program's own people. You get in by being a member: a lead sends you an
invite link, you sign in with Hack Club and press **Join**. The link works once, for seven days. A server only has the
desk if whoever runs it installed it.

## Who can do what

| Role | Can do |
| --- | --- |
| Reviewer | Queue, first pass, reviewed list, own stats, guidelines, notes, picture answers, put on hold, ask for a fraud review, propose a ban |
| Final reviewer | All of that, and second looks (**Spot check**), sending back to first pass, fraud reviews |
| Fraud reviewer | Only fraud reviews: opens submissions, gives a score and a note, picture answers and notes. No decisions |
| Lead | Everything a final reviewer can, and: decides proposed bans, reopens, team, settings, review fields, bans, audit and developers |

A lead makes a reviewer final. A lead can also mark a reviewer or lead as **no review**: they keep their other rights but
can no longer take or decide anything. A program always keeps one lead. Nobody decides, confirms, holds or scores their
own submission.

## The queue

| List | Holds | Who sees it |
| --- | --- | --- |
| Needs review | Waiting for a first answer | All but fraud reviewers |
| Reviewed | Decided | All but fraud reviewers |
| Fraud reviews | Waiting ones that are flagged, have a request or have a score | Fraud reviewers, final reviewers, leads |
| Proposed bans | Waiting for a lead | Leads |
| Spot check | Waiting for a second look | Final reviewers, leads |
| Appeals | Appeals not answered yet | All but fraud reviewers |

Search by title, username or your program's own id, sort, or filter by flag and date. **Review next** takes the oldest
free one. A submission you start is held for you for 30 minutes, longer while you work; someone else can take it over.

## Guidelines

Leads can write guidelines for the team. If there are any, read them before you claim or decide. When a lead changes them
and ticks "read again", you read them again.

## One submission

You see what was sent and who sent it: name, username, timezone, the date they joined and how many computers they use.
For its projects and dates only, you see counted time by day and kind, each stretch, agent runtime, input seen, commits
and whether GitHub has them, what the checks found, and pictures the participant sent. You also see their other
submissions to your program, and others there with the same repository. You do not see code, prompts or other projects.

Checks only inform. Each says what was seen and the usual harmless reason. A person decides and says why. No check uses
a model.

## Deciding

- **Approve**, **request changes** or **do not accept**.
- You can approve less than was claimed, and leave out stretches, each with a reason.
- Write a message unless you approve everything claimed. A private note is for your team only.
- **Saved replies** can be put into the message: the program's, and up to 20 of your own that only you see.
- **Review fields** are the lead's own questions: checkbox, text, number or choice. Required ones must be answered to
  approve. Answers are for your team only.
- After you press a verdict you have five seconds to undo it.

If the program uses a **second look**, every "not accepted", large approvals and one in so many of the others wait in
Spot check. A lead or final reviewer who did not make the first decision confirms it or sends it back with a note. After
it is sent back, every decision of that round except "changes" is confirmed again.

An **appeal** is answered by someone who neither decided nor confirmed anything in that round. A lead can **reopen** a
decision and says why.

If a participant removed your program, their times, commits, checks and pictures are closed to you. The submission cannot
be approved or reopened, and an open appeal is closed: the decision before it stands.

## Holds

Any reviewer can put a waiting submission on hold, with a reason for the team. Nothing can be decided or claimed until
the person who set it, or a lead, releases it.

## Fraud reviews

Ask for one and say what looks wrong. A fraud reviewer, final reviewer or lead answers with a score from 0 (nothing
wrong) to 100 (the time is not real) and a note. The score is that person's opinion; no code sets or suggests it. Only
leads, final reviewers and fraud reviewers see scores and their notes. A score moves nothing by itself. While a request is
open, an approval waits for a second look.

## Bans

In the first pass you can propose a ban, with a message for the participant and a note for the team. A lead other than
you confirms or overturns it, with a note. Until then the program sees the submission as waiting.

A confirmed ban counts **only for your program**. The submission ends as not accepted, the participant sees your message,
and the program cannot send in more from them. Their Parallax account and other programs are not touched. A ban can end
after a number of days, and a lead can lift it with a reason.

## Records

- **Reviewer log**: what was decided. Leads see everyone's; you see your own.
- **Stats**: the program's totals and your own row. Leads see each reviewer's.
- **Audit** (leads): changes to the team, settings, fields, guidelines, bans, holds, keys, addresses and webhooks.

The desk records whether you opened the repository and demo links from it, and how long the submission was open in front
of you. It is kept with your decision. You see it in your own log, leads see it for everyone.

## Keys

| Key | Does |
| --- | --- |
| `n` | Review next, on a list |
| `[` `]` | Previous or next submission |
| `r` `d` | Open the repository or demo |
| `Ctrl` or `⌘` + `Enter` | Approve |
| `Ctrl` or `⌘` + `Shift` + `Enter` | Request changes |
| `Ctrl` or `⌘` + `K`, or `/` | Search |
| `?` | List the keys |
| `Esc` | Undo a verdict that is waiting, or close |

Letter keys do nothing while you type.

## Pictures

Look only at what you need for the decision. The participant's account activity says when you opened them, and they are
deleted 30 days after the first answer.
