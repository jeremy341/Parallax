---
title: "Two views"
description: "What the agent did, what you did, and what is planned."
---

Parallax is named after the shift you see when you look at one thing from two places.

| View | Comes from |
| --- | --- |
| The agent's | Its own log: when a turn started and when the reply finished |
| Yours | The input record: which seconds had keyboard or mouse input |

## The graph on the home page

The home page draws both views for one real day. It shows **running time** and **input time**, not hours of work.

- "Agent running" counts the time between an agent starting and that session's reply finishing. A turn with no reply is left out, and parallel sessions count once.
- "You active" counts seconds with keyboard or mouse input. It does not prove that you were watching.
- "Both at once" counts the exact seconds in both.

These numbers come from [the website's export script](/docs/site/), not from the counting rule, so they differ from the rule's total.

## Where this is going

| Idea | State |
| --- | --- |
| Show both views side by side | Partly built: the log holds both |
| Report a lower and an upper bound | Prototype, in `crates/core/src/struggle.rs` |
| Report unknown time as its own amount | Prototype in the same file. The command line does not show it |

The prototype's constants are placeholders and have not been validated.
