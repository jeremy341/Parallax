---
title: "Two views"
description: "Human work, overlap, agent runtime and unknown recorded coverage."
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

## The live dashboard

The live dashboard uses shared, versioned accounting over the account's recorded history:

| Bucket | Meaning |
| --- | --- |
| Human only | Counted human intervals without an agent running |
| Human + agent | Counted human intervals overlapping an agent; counted once |
| Agent only | Agent runtime without counted human work; excluded from counted time |
| Unknown | Recorded coverage with insufficient support for either measured category |

Counted time is human-only plus overlap. Overlapping devices cannot multiply a person's second of human time. Unknown does not mean fraud and does not include every disconnected or overnight hour. The older home-page illustration above uses input seconds, so it must not be read as the same metric as the live credit rule.

## Experimental bounds

| Idea | State |
| --- | --- |
| Show both views side by side | Live dashboard categories use shared accounting |
| Report a lower and an upper bound | Early prototype in `crates/core/src/struggle.rs`, with known faults. Nothing in the app uses it |
| Report unknown recorded coverage | Separate from the experimental learning/struggle bounds; does not credit unobserved time |

The prototype's constants are placeholders and have not been validated. Both bounds start from seconds with keyboard
or mouse input, so reading with still hands is in neither. One of its exclusion rules can also remove long stretches of
real input between three quick approvals.
