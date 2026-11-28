---
title: "The counting rule"
description: "credit_v9, what it counts, and which inputs are estimates."
---

The current rule is `credit_v9`, in `tracker/crates/core/src/credit.rs`. It can associate a prompt and its replies with the agent app window that was in front, even when that window shows several projects. It needs the agent log to identify where the prompt was typed and recent input in that app. Entries without that evidence use the existing attribution.

Older rules are kept so that you can count the same day again and compare:

```sh
parallax report --date 2026-11-25 --rule v7
```

The rules you can pick are `v1`, `v3`, `v4`, `v5`, `v6`, `v7`, `v8` and `v9`.

## From log to time

1. **The window in front.** The tracker notes its class and the project. The window's title is not written to the log.
   The classes are `editor`, `terminal`, `agent_terminal`, `agent_app`, `web_agent`, `testing`, `docs`,
   `browser_unknown` and `other`.
2. **Which seconds had input.** One line a minute, one bit per second. Keyboard and mouse both count, so it means
   someone was there, not that they were typing.
3. **Counts from your agents' own logs.** When a prompt was sent, how many words it had and how it was laid out, and
   when the reply finished. The text is not copied.
4. **The rule.** It turns those notes into time, as described below.

## What the report calls each kind of time

| Name in the report | Roughly |
| --- | --- |
| typing | Time estimated for writing prompts and typed answers |
| reading/thinking | Time estimated for reading what the agent showed you |
| editing | Time with evidence that you edited files yourself |
| terminal, testing, docs, web agent | Time in those kinds of window |
| bridging time | Short gaps joined between two moments in one project |
| trips | Short visits to another window inside a joined gap |

## Typing and reading are estimates

The rule does not time you while you type or read. It works out a budget from word counts.

- **Typing:** the words in a prompt divided by an assumed 35 words a minute. Prompts under 3 words get none.
- **Reading:** the words the agent showed divided by an assumed 230 words a minute.

:::caution
Both speeds are assumptions. They have not been measured, and people differ widely.
:::

## Constants

| Constant | Value | Used for |
| --- | --- | --- |
| `TYPE_WPM` | 35 | Typing budget |
| `READ_WPM` | 230 | Reading budget |
| `MIN_PROMPT_WORDS` | 3 | Shortest prompt that earns typing time |
| `PASTE_TYPED_WORDS_CAP` | 60 words | Most typed words credited for a pasted prompt |
| `THINK_SECS` | 120 s | Thinking allowance |
| `ANSWER_THINK_SECS` | 30 s | Extra time for answering a question from the agent |
| `ANSWER_MAX_SECS` | 600 s | Most time for one answer |
| `PRESENT_SECS` | 60 s | Length of one input record |
| `BRIDGE_MAX_SECS` | 180 s | Longest gap that can be joined |
| `TRIP_MAX_SECS` | 30 s | Longest trip away inside a joined gap |
| `BRIDGE_ANCHOR_SECS` | 5 s | Activity needed on each side of a joined gap |
| `BRIDGE_WAIT_SECS` | 30 s | While an agent runs, how far past your last input a gap counts |
| `TURN_MAX_SECS` | 4 h | How long a turn with no reply stays open. Turns never add time |
| `PAUSE_MAX_SECS` | 25 h | Longest pause |

## What counts today

These scenarios in `tracker/crates/core/tests/what_counts.rs` have no app attribution hints and use the V8 counting behavior. Each starts with a 60-word prompt typed over two minutes unless it says otherwise. That prompt alone counts 103 seconds.

| Scenario | Counted |
| --- | --- |
| Walk away while the agent works for an hour | 103 s: only the prompt |
| The agent never replies; you return 3 hours later for a minute | 103 s |
| A 2000-word reply; you only nudge the mouse every 30 s for 20 minutes | 775 s |
| The same, with a non-work window in front | 103 s |
| Read the reply for 5 minutes without touching anything | 103 s |
| Read for 10 minutes, one scroll every 50 s | 693 s |
| Read for 10 minutes, one scroll every 70 s | 153 s |
| No agent: terminal work, a silent 170 s gap, more work (no prompt) | 410 s, including the whole gap |
| The same gap while an agent turn is open | 270 s |
| 12 minutes typing a 400-word prompt that is marked as pasted | 103 s |
| 10 minutes of hand coding, no agent (no prompt) | 600 s |
| The same while an agent turn is open, with no editor plugin | 5 s |

An agent turn never creates time. It only limits bridging and editor time.

## Bridging

A gap of at most 3 minutes between two moments credited to the same project can be joined. The rule asks for at least 5 seconds of activity in that project's windows both before and after. While an agent turn is running in the project, the gap only counts up to 30 seconds after your last input.

## Try other values

With `--json --spans`, you can override constants to see how the result changes:

```sh
parallax report --date 2026-11-25 --json --spans --tune KEY=VALUE
```
