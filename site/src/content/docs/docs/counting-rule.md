---
title: "The counting rule"
description: "parallax_1 counts your hands first and adds words only for what your hands cannot show, across all your computers. Days counted before it keep their old count."
---

## Will my time still count?

Yes, if you did something for a project and the log shows what: you used the keyboard or mouse in an editor, terminal, test, docs or agent window, changed code yourself, wrote a prompt, read a reply, or answered a question. An agent running is never proof. No second counts twice, also when you use several computers.

## Current rule: `parallax_1`

Your hands count first, and words only add what your hands cannot show. The server reads the logs of all your computers together.

| What you did | What proves it | What it earns |
| --- | --- | --- |
| Worked with your hands | Keyboard or mouse input with an editor, terminal, test, docs or agent window in front | Each second with input, and the 30 seconds after it while that window stays in front |
| Changed code yourself | An editor plugin, or a saved file that no agent explains | The 30 seconds before and after, while one of your computers is not idle |
| Wrote a prompt | A prompt in an agent's log | 35 words a minute. A pasted prompt counts at most 60 words, and one prompt at most 10 minutes |
| Read a reply | The reply's length, and you there or answering it | 230 words a minute, plus 60 seconds to decide what next, at most 15 minutes, within 2 hours of the reply |
| Answered a question or plan | The question, the answer and their times | Reading it, writing the answer and 15 seconds to choose, at most 10 minutes |
| Switched away for a moment | Counted time for the same project on both sides | Gaps of 30 seconds or less |

### While an agent is working

This applies to the project the agent is working in.

- In the agent's own window, input counts nothing. That is watching. A prompt you type there still counts through its words.
- In your editor, terminal, tests or docs, input counts, with 5 seconds after it instead of 30.
- Changes you make yourself count in full.

A turn that no person's prompt began, such as a scheduled task or a headless run, earns nothing, and neither does watching it. A turn with no recorded reply is taken to run for at most 4 hours.

### Prompts from a phone or another computer

- If the agent app's log says a person typed the prompt there (Claude desktop, Codex app, OpenCode desktop, T3 Code), its words count even when none of your computers saw input.
- A command line prompt counts only on seconds where the computer that logged it had input in a fitting window.
- A prompt another program sent is not a prompt.

### Several computers

- Time is counted once, however many computers saw it.
- Your editor on a laptop counts as working alongside an agent on a server.
- A window on one computer can take its project from a prompt another computer logged, when both name the same agent app.
- A timed pause on any computer pauses all of them, and `parallax resume` on any of them ends it for counting. The computer where you set it records nothing until its own pause ends or you resume there.
- Switching tracking off stops only that computer. Switching it on again doesn't end a pause set elsewhere.

### Which project

A window shows its own project. A terminal or agent window that shows none takes the project of a prompt you sent from it. An editor window takes the project its plugin names. A docs window takes the project you worked in during the 5 minutes before. Time with no project is not counted.

The [full specification](https://github.com/jeremy341/Parallax/blob/main/tracker/docs/parallax-1.md) has every case and constant.

### What it gets wrong

- The speeds and limits are choices, not measurements. Your real typing and reading speeds differ.
- A program that fakes input looks like hands.
- Quiet reading of anything but an agent's reply stops counting 30 seconds after your last input.

See [Known limitations](/docs/limitations/) for the rest.

## One computer's count can differ

`parallax report` and the desktop app's this-computer screens read the log of one computer. The server reads all of yours together, so its total can differ: a pause or an agent on another computer can take time away, and input on another computer can add it.

## Older rules

Days counted before your account switched to `parallax_1` keep the count they had. A server upgrade does not change them, and events from before the switch that sync late do not change them either. An older account can have days counted under V9, V10, V11 and `parallax_1`.

- **V11** counted each computer alone, the way [Kairos](https://github.com/hackclub/kairos) does: prompts, replies, editing, terminal and testing time, and gaps of up to 3 minutes. Parallax started from Kairos.
- **V10** counted each second with input in a recognized window, with limited estimates for quiet reading.
- **V9 and earlier** estimated typing and reading from word counts in other ways.

## Compare a day

Open [Settings → Time tracking](/app/settings/#tracking), pick a day and choose a rule. An older rule's preview is shown next to `parallax_1` for the same day and account timezone. It replays synced events, and it does not change your dashboard totals, public stats or submitted hours.

Every rule can be replayed from your own log. Without `--rule`, `parallax report` uses `parallax_1` for any day, including days your dashboard counted under an earlier rule.

```sh
parallax report --date 2026-11-25
parallax report --date 2026-11-25 --rule v11
parallax report --date 2026-11-25 --rule v10 --json --spans
```

Other rules are `v1` and `v3` to `v9`. V6 to V9 and V11 support `--tune KEY=VALUE` with `--spans`.

## Review flags without recording

Reviewers can see timed notices for near-continuous input, missing input coverage, two computers in use at once, and quiet stretches that were not counted. A flag never changes credit or trust on its own. Missing signals are not proof of inactivity.

Read [Privacy](/docs/privacy/) for what is recorded.
