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
| Show both views side by side | The [dashboard](/app/) shows counted time and agent runtime separately. If a breakdown is not available, it is marked **Not reported** |
| Report a lower and an upper bound | Early prototype in `tracker/crates/core/src/struggle.rs`, with known faults. Nothing in the app uses it |
| Report unknown time as its own amount | Not working. The same prototype calculates a figure, but it can report none for hours with no signal |

The prototype's constants are placeholders and have not been validated. Both bounds start from seconds with keyboard
or mouse input, so reading with still hands is in neither. One of its exclusion rules can also remove long stretches of
real input between three quick approvals.
