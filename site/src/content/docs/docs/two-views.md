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

The home page draws one real day as a column for each hour: how many of its 60 minutes were **counted** as your work,
under the older V8 rule. Beside it are two figures, your counted time and the agent's running time. They are never
added.

- A column is numbered from the day's first counted minute. The exported day has no clock times.
- The agent's figure counts the time between an agent starting and that session's reply finishing. A turn with no reply
  is left out, and parallel sessions count once.

These numbers come from [the website's export script](/docs/site/).

## Where this is going

| Idea | State |
| --- | --- |
| Show both views side by side | The [dashboard](/app/) shows counted time and agent runtime separately. If a breakdown is not available, it is marked **Not reported** |
| Report a lower and an upper bound | Early prototype in `tracker/crates/core/src/struggle.rs`, with known faults. Nothing in the app uses it |
| Report unknown time as its own amount | Not working. The same prototype calculates a figure, but it can report none for hours with no signal |

The prototype's constants are placeholders and have not been validated. Both bounds start from seconds with keyboard
or mouse input, so reading with still hands is in neither. One of its exclusion rules can also remove long stretches of
real input between three quick approvals.
