# The `parallax_1` counting rule

Parallax's own rule, designed from what a person does at a computer. It replaces `credit_v11`, which carried over Kairos's logic. V1 to V11 stay in the code so old days can be replayed.

The idea in one line: **your hands count first, and words only add what your hands cannot show.**

A second counts when you were doing something for a project and the log shows what. An agent running is never proof. No second counts twice, on one computer or across several.

## What counts

| What you did | What proves it | What it earns |
| --- | --- | --- |
| Worked with your hands | Keyboard or mouse input with an editor, terminal, test, docs or agent window in front | Each second with input, and the 30 s after it while that window stays in front |
| Changed code yourself | An editor plugin or a saved file that no agent explains (see below) | The 30 s before and after, while some computer of yours is not idle |
| Wrote a prompt | A prompt in an agent's log | 35 words a minute. A pasted prompt counts at most 60 words |
| Read a reply | The reply's length, and you there or answering it | 230 words a minute, plus 60 s to decide what next if you are at the computer, at most 15 minutes, within 2 hours of the reply and before your next prompt there |
| Read a file or a docs page without touching anything | The parts of text on screen, shown by your input | Their words at 230 a minute, once a day for each part (see below) |
| Answered a question or plan | The question, the answer and their times | Reading it, writing the answer and 15 s to choose, at most 10 minutes |
| Switched away for a moment | Counted time for the same project on both sides, and a window that isn't that project's in front in between, on the computer whose input or own change is beside the gap | Gaps of 30 s or less |

An event written only for review (a kind the rule doesn't know, an upload receipt, a note, a test run) never makes a computer's log go further.

## Still reading

The editor plugin and the browser extension say which parts of a file or page are on screen, as salted keys and word counts, never the text (design: [screen-reading.md](screen-reading.md)).

- A part **pays once**: only when no such event of that computer named it in the 24 hours before. It is worth its words at 230 a minute, at most 400 words.
- It pays only when you showed it: that computer had input from 5 s before to 1 s after the event, a window of the same kind was in front (its own event may come up to 5 s later) and no agent ran in the project. Shown any other way it is spent and pays nothing.
- Its time is used up by every second it is in front, at most for 15 minutes after it was first shown, the part shown last first.
- **A quiet stretch**, between two inputs, counts past the normal 30 s only when input came back with the same text in the same window, no later than the time the parts on screen had left plus 30 s. It then counts whole. If the computer went idle in it, a `back` must say the screen stayed on and unlocked. A pause, tracking switched off or an agent starting ends it there. Another window or other text means it keeps only the 30 s.
- A docs window with a borrowed project keeps it while it shows page text, at most an hour after the work it came from.
- What an event says is on screen lasts an hour at most.
- A computer that reports whole minutes of input has none of this.

A **reply** can be read the same way: a quiet stretch across idle that a `back` ends, on an unchanged window where the reply could be read, counts from the reply on when the whole stretch, from the last input, is at most the reading time the reply had left plus 30 s. It counts no more than that reading time. A longer stretch counts nothing of it, and neither does one with a pause or another window in it.

The 30 s after input stay in the same front window and end at idle or a pause. They go past the computer's last event only when its log goes on within an hour of the input.

## While an agent is running

This applies to the project the agent is working in.

- **In the agent's own window, input counts nothing.** That is watching. A prompt you type there still counts through its words.
- **In your editor, terminal, tests or docs, input counts, with 5 s after it instead of 30.** You are working alongside it.
- Changes you make yourself count in full.

A turn runs from its prompt, or the agent starting, to its reply. So does one no prompt of yours began (a scheduled task, a delegated task, a headless run): it earns nothing, and watching it earns nothing either. It is not running during the last 10 minutes it waited on a question you then answered. One with no reply yet, or none within 4 hours of its last start, runs as far as that computer's log goes within those 4 hours, so nothing later reaches further back. A turn whose project nothing shows is taken to run in all of them, so it can only lower the count.

## Prompts, and where you typed them

- If the agent app's log says a person typed the prompt there (Claude desktop, Codex app, OpenCode desktop, T3 Code on the web, desktop or phone), its words count even when none of your computers saw input. This covers the phone.
- Otherwise (a command line agent) the words are placed only on seconds where the computer that logged the prompt had input in an agent, terminal or editor window that shows the prompt's project or none, at most 10 minutes back and not past the prompt before it in that session.
- A prompt another program sent (a scheduled task, a delegated task's wake-up, an agent messaging an agent, a headless run) is not a prompt.

A reply is read while you are not idle with one of these in front: an agent, terminal or editor window that shows its project, or the app its prompt was typed in. What that doesn't cover counts only when you answered the reply with a prompt the app says a person typed: the reading time, without the 60 s, just before you began typing. This covers the phone.

- The 60 s come once for each prompt of yours. A reply that follows another, such as after a background command, gets its reading time only.
- A reply counts only in a session you wrote to in the 4 hours before it. Agents that other agents started don't earn reading time.
- Two replies read in the same time share it. Nothing is added up.

An answered question works the same way: placed on the time you were there before the answer, or straight before it when the session's prompts are typed in such an app.

## Your own changes

- An editor plugin's save counts unless the plugin puts the new lines down to AI, or an agent edited that file within 2 minutes. If an agent that writes through the editor (Cursor, Copilot, Cline, Roo Code, Kilo) is running there, the plugin must have seen you type.
- A saved file with no plugin behind it could come from any program, so it counts only when no agent ran in the project in the 2 minutes before, that computer had input in the 30 s before, and the window in front is not a browser.

## Which project

- A window shows its own project.
- A terminal or agent window that shows none takes the project of the prompt you sent from it.
- An editor window takes the project its plugin names, where it has one.
- A terminal or agent window without a project takes it from your next prompt there, at most 10 minutes ahead, or else from the last one, at most 2 hours back. A plain terminal takes the last one only if you sent it no more than a minute before the window came to the front. So does any window whose prompt another computer logged.
- A docs window takes the project you were working in during the 5 minutes before.
- A prompt or reply from an agent started outside a project takes the one project its session edited.
- Anything still without a project is not counted.

## Several computers

One person, one timeline. The rule reads all your computers' logs together.

- Time is credited once, however many computers saw it.
- A window on one computer takes a project from another computer's prompt only when the log says the prompt was typed in the same app (for example T3 Code connected to a server), the window has no project of its own, and the prompt was sent from 60 s before the window came to the front to 10 minutes after it left.
- A timed pause on any computer pauses all of them. `parallax resume` on any of them ends it for counting: the first one asked for after the pause began. The computer where the pause was set still records nothing until its own pause ends or you resume there.
- Switching tracking off stops only that computer, so an old one left switched off doesn't stop the rest. Switching it on again doesn't end another computer's pause.
- Agents are followed on whatever computer they run on: your editor on a laptop counts as working alongside an agent on a server.

## Never counted

Agent runtime, watching, idle time, paused time, prompts no person wrote, an unknown browser tab.

## When two things explain the same second

One second goes to one project and one kind of work, in this order:

1. input in an editor, terminal, test or docs window
2. input in an agent window
3. the seconds after input
4. your own changes
5. words: writing, then answering, then reading a reply
6. reading a file or page without input
7. a moment switched away

So hands win over words, also across projects. Input in an agent window that a prompt, answer or reply of the same project explains is shown as writing or reading, not as input. A tie between two computers goes to the one added first.

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| After input | 30 s | A pause to think between two keystrokes or scrolls |
| After input, agent running | 5 s | Keeps a nudge now and then from turning watching into work |
| Typing speed | 35 words a minute | Writing while composing, slower than copying |
| Reading speed | 230 words a minute | A common adult silent reading figure |
| Decide what next | 60 s | |
| One reply | 15 minutes | |
| Answer: choose | 15 s | |
| Written before a prompt | 10 minutes | |
| Reply stays readable | 2 hours | |
| A part of text pays again | after 24 hours | Going back over the same code or page is not new reading |
| A part of text pays | within 15 minutes | |
| Input that shows a part | 5 s before to 1 s after | A scroll and the screen catching up |
| Quiet stretch past the reading time | 30 s | The same pause the rule already allows after input |
| Borrowed project while reading a page | 1 hour | |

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

Rows A to L have no screen text and no `back`, so none of them changes. The new ones, with the editor in front unless said, and "2 min of text" meaning two parts of 230 words:

| | Scenario | `parallax_1` |
| --- | --- | --- |
| M | 20 s of input, still for 100 s with 2 min of text, then one scroll | 2m31, without the text 1m21 |
| N | 2 min of text, away 30 min | the input and the 30 s after it |
| O | Idle 50 s into a 90 s quiet stretch, with a `back` and without one | 2m00, 1m00 |
| P | One part of a minute's text, a second of input every 40 s for 10 min | at most 1 min more than without the text |
| Q | Scrolling to and fro between two parts, 100 s at each | each pays its first minute's worth only; the stretches are too long to count |
| R | Looked at another window and back, 4 min of text | what was left still pays |
| S | M with an agent running in the project, in another project | 0m31, as without the text; 2m31 |
| T | Text scrolled by something else (no input) | as without the text |
| U | A docs page of 16 min of text, read in four screens of 3 min with a scroll between | all 12 min, in the editor's project |
| V | A 400 word reply read still, input back after 140 s, with a `back` | 2m44, the whole reading time, without one 2m00 |
| W | The same, input back after 340 s | 2m00, as without a `back` |

## What it cannot see

- A program that fakes input (a mouse jiggler) looks like hands. The review checks have to catch it.
- A command line prompt typed over SSH from a computer without Parallax earns nothing.
- A computer that cannot report single seconds of input counts whole minutes, and nothing while an agent runs except your own changes.
- Dictation with no key presses earns only the prompt's words.
- A computer that reports no presence at all counts only through prompts its agent apps say a person typed.
- Reading anything with no screen text: a PDF viewer, an app without a plugin, a browser without the extension, a computer that reports whole minutes. After 30 s without input it stops counting.
- Whether the words on screen were read. A program that fakes input and scrolls looks like reading, and the word counts are what the plugin or extension says.
- The same text on two computers, or in the editor and the browser, pays on each. Seconds still count once.
- A still reader with less reading time left than they need, for example on a second look at the same page within a day.
