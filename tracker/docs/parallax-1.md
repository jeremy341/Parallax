# The `parallax_1` counting rule

Parallax's own rule, designed from what a person does at a computer. It replaces `credit_v11`, which carried over Kairos's logic. V1 to V11 stay in the code so old days can be replayed.

The idea in one line: **your hands count first, and words only add what your hands cannot show.**

A second counts when you were doing something for a project and the log shows what. An agent running is never proof. No second counts twice, on one computer or across several.

## What counts

| What you did | What proves it | What it earns |
| --- | --- | --- |
| Worked with your hands | Keyboard or mouse input with an editor, terminal, test, docs or agent window in front | Each second with input, and the 30 s after it |
| Changed code yourself | An editor plugin or a saved file that no agent edit explains | The 30 s before and after |
| Wrote a prompt | A prompt in an agent's log | 35 words a minute. A pasted prompt counts at most 60 words |
| Read a reply | The reply's length, and you there or answering it | 230 words a minute, plus 60 s to decide what next if you are at the computer, at most 15 minutes, within 2 hours of the reply |
| Answered a question or plan | The question, the answer and their times | Reading it, writing the answer and 15 s to choose, at most 10 minutes |
| Switched away for a moment | Counted time for the same project on both sides | Gaps of 30 s or less |

## While an agent is running

This applies to the project the agent is working in.

- **In the agent's own window, input counts nothing.** That is watching. A prompt you type there still counts through its words.
- **In your editor, terminal, tests or docs, input counts, with 5 s after it instead of 30.** You are working alongside it.
- Changes you make yourself count in full.

## Prompts, and where you typed them

- If the agent app's log says a person typed the prompt there (Claude desktop, Codex app, OpenCode desktop, T3 Code on the web, desktop or phone), its words count even when none of your computers saw input. This covers the phone.
- Otherwise (a command line agent) the words are placed only on seconds where a computer of yours had input, at most 10 minutes back.
- A prompt another program sent (a scheduled task, a delegated task's wake-up, an agent messaging an agent, a headless run) is not a prompt.

A reply read with no computer on counts only when you answered it with a person-typed prompt: the reading time, without the 60 s, just before that answer.

## Which project

- A window shows its own project.
- A terminal or agent window that shows none takes the project of the prompt you sent from it.
- A docs window takes the project you were working in during the 5 minutes before.
- A prompt or reply from an agent started outside a project takes the one project its session edited.
- Anything still without a project is not counted.

## Several computers

One person, one timeline. The rule reads all your computers' logs together.

- Time is credited once, however many computers saw it.
- A window on one computer takes a project from another computer's prompt only when the log says the prompt was typed in the same app (for example T3 Code connected to a server), the window has no project of its own, and the prompt was sent from 60 s before the window came to the front to 10 minutes after it left.
- A pause on any computer pauses all of them.

## Never counted

Agent runtime, watching, idle time, paused time, prompts no person wrote, an unknown browser tab.

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| After input | 30 s | A pause to think between two keystrokes or scrolls |
| After input, agent running | 5 s | Keeps a nudge now and then from turning watching into work |
| Typing speed | 35 words a minute | Writing while composing, slower than copying |
| Reading speed | 230 words a minute | A common adult silent reading figure |
| Decide what next | 60 s | |
| One reply | 15 minutes | |

These are choices, not measurements. They should be checked against a real pilot.

## Scenarios

These become the rule's tests. Unless said otherwise a prompt has 150 words (4m17 of typing), a reply 400 words (1m44 of reading), and "input" means input every second.

| | Scenario | `credit_v11` | `parallax_1` |
| --- | --- | --- | --- |
| A | Input for 5 min, send, walk away while the agent runs 20 min, come back and read with input for 5 min | 8m01 | 10m00 |
| B | The same, but sit and scroll the agent window all 30 min | 8m01 | 10m00, as A: watching adds nothing |
| C | B with two agents on the same turn | 9m17 | 10m00 |
| D | T3 Code on a laptop, agent on a server, input for 30 min, both joined | 0 | 10m00 |
| D1 | D, the server's log alone | 0 | 4m17 |
| D0 | D, the laptop's log alone | 0 | 0 |
| D3 | D with the laptop in a different app's window that has no project | 0 | 4m17: no join |
| E | 10 min of editing by hand | 10m00 | 10m00 |
| F | One prompt from the phone, no computer on | 0 | 4m17 |
| F2 | Phone prompt, reply, second phone prompt 10 min later | 0 | 10m19 |
| G | Editor in front, one mouse nudge a minute for 10 min | 10m00 | 5m10 |
| H | Agent window, agent running 20 min, a nudge every 30 s | 0 | 0 |
| I | Editor, typing 10 min while an agent works in the project, nothing saved | 0 | 10m00 |
| J | Unknown browser tab, input 10 min | 0 | 0 |
| K | Paused for the whole of E | 0 | 0 |
| L | E on two computers at the same time | 10m00 | 10m00 |

## What it cannot see

- A program that fakes input (a mouse jiggler) looks like hands. The review checks have to catch it.
- A command line prompt typed over SSH from a computer without Parallax earns nothing.
- A computer that cannot report single seconds of input counts whole minutes, and nothing while an agent runs except your own changes.
- Dictation with no key presses earns only the prompt's words.
