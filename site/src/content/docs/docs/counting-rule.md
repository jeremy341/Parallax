---
title: "The counting rule"
description: "V10 counts observed work and bounded reading or thinking estimates. Compare older rules without changing your totals."
---

## Will my time still count?

Yes. V10 gives up to one second of credit for each second with recorded keyboard or mouse input in a recognized foreground work window. If you edit for 60 seconds with input recorded in every second while an agent runs, that is **60 seconds of human time**, not zero and not 120. If the only signals in an otherwise quiet minute are two pointer movements in separate seconds, V10 counts **two seconds**. Agent output and waiting do not add human time. Quiet work can also earn a limited estimate when there is evidence of what you were reading or deciding. Other quiet work and some accessibility workflows may still be undercounted.

## What the dashboard calls counted work time

**Counted work time** is the main Today total. The breakdown distinguishes observed work, short work pauses, and capped reading or thinking estimates. Open **See what counted** to inspect a segment and its reason. The separate input row shows raw observed keyboard or mouse seconds, not extra time; the agent lane shows recognized agent runtime, also not credited.

A harness adapter is not required to count your own input in a recognized editor or terminal, or another foreground surface that is explicitly associated with your project. An unknown harness may not report agent start, completion, or usage. Unrelated browser activity and windows without a reliable work context are not silently assigned to a project.

## Manual coding uses the Hackatime heartbeat rule

For timely, project-linked manual editor heartbeats, the first contributes zero. Each subsequent heartbeat contributes the elapsed time since the prior eligible editor heartbeat on that device, capped at **120 seconds**, following the [Hackatime default calculation](https://github.com/hackclub/hackatime/blob/main/ARCHITECTURE.md#3-heartbeat-ingestion-and-duration-semantics). AI-only heartbeats do not earn manual time. Native editor input can still count without a heartbeat, but overlap is never credited twice and pauses are respected. Overall Parallax and Hackatime totals can still differ.

## Compare V10 with earlier rules

When an existing account switches to V10, work before the server's cutover keeps its previously counted totals. V10 applies from the cutover onward. If an offline device syncs older events afterward, those events are preserved for comparisons but do not add or change previously counted time before the cutover.

Open [Settings → Time tracking](/app/settings/#tracking), pick a day and choose **V11**, **V10**, **V9**, or **V8**. Another rule's preview is shown next to V10 for the same day and account timezone. This replays retained, synced events. Unsynced local events are not included. The comparison does not change your dashboard totals, public stats, or submitted hours and is not a copy of a historical report.

## Current policy: `credit_v10`

Parallax V10 starts with manual editor heartbeat evidence and **observed, foreground project interaction** using the one-bit-per-second keyboard-or-mouse presence masks collected by the local tracker. These masks show whether *any* input happened in that second; they **do not identify actual words typed**, the input device, attention, or productive struggle.

- A second with a valid input bit and a recognized foreground editor, terminal, testing window, agent app or documentation window can count **at most once**.
- An agent running, generating text, editing files or sending a reply never creates human time by itself.
- A screenshot, heartbeat, prompt word count, model label or window title does not create additional seconds.
- Unknown windows and absent/malformed input masks do not create automatic counted seconds. This can **undercount** keyboard-free reading, planning, thinking, accessibility workflows and unsupported sensors. Missing evidence is not proof of inactivity.
- Windows and project attribution use existing focus information and editor heartbeats where available; parallel devices are de-duplicated by the server.
- Pausing or switching tracking off excludes that interval. V10 stops holding any pause, tracking off included, 25 hours after it began. The tracker records nothing while it is off, so this matters only for a log that has activity inside the pause. If you shorten a timed pause, V10 still leaves out the time up to the old deadline.
- V10 does not fill general idle gaps or turn prompt length into typing time. It can credit up to **30 seconds** between two input bursts of at least two consecutive seconds each, only with continuous input coverage and the same project and foreground context. Pause or focus changes break the estimate. Longer quiet work requires separate, capped evidence.

The new `interaction` class means a second of keyboard-or-pointer activity while an agent-facing window was in front. It is **not** a measured WPM or a claim that the person was continuously thinking. The dashboard separately labels **estimated reading or thinking**. Neither category is a universal definition of productive effort.

## Kairos-aligned policy: `credit_v11`

V11 counts the way [Kairos](https://github.com/hackclub/kairos) does. Parallax started from Kairos, and V11 carries over the logic of its `credit_v17` (Kairos 0.1.63) for the activity one computer records. V10 is still the current rule; V11 is there to compare.

Unlike V10, V11 does not count every second with input. In an agent's window it counts the prompt you typed and the reply you read, and input past that adds nothing. It **estimates** both from word counts, so it can be too high for some people and too low for others.

| What | How V11 counts it |
| --- | --- |
| Writing a prompt | 35 words per minute, in seconds with input before the prompt was sent, at most 10 minutes. Prompts under three words earn nothing and a pasted prompt counts at most 60 words. |
| Reading a reply | 230 words per minute plus two minutes to think, only while you are at the computer with a fitting window in front. One reply earns at most 20 minutes. A reply that follows another with no prompt between, such as after a background command, gets no thinking time. |
| Answering an agent | The time between its question or plan and your answer, limited by its length. |
| Editing | Editor time in a project while you are present. While an agent works there, only the two minutes around an edit or save of your own count. |
| Terminal and testing | Time with that window in front while you are present. While an agent works in the project, only up to 30 seconds after your last input. |
| Short gaps | Up to three minutes between two counted stretches of the same project when you were active on both sides, and up to 30 seconds in another window. |

- An agent running on its own adds nothing, and no second counts twice.
- A window counts for a prompt or reply when it shows that project, or when the prompt was typed there: in the agent app its log names, or in an agent terminal that shows no project.
- When an agent was started outside a project, V11 puts its prompts and replies in the one project its session edited. If it edited several, they stay without a project. This changes only the label, never the time.
- **Pauses are never counted.** A new pause replaces the one before it, so shortening a pause gives you back the time after the new deadline. Tracking off holds until you turn it on again. Any other pause ends after 25 hours if no resume was recorded.

V11 can still differ from Kairos when the two apps recorded different activity: one was not running, or one missed a prompt or read a window's project differently. Three parts of Kairos's rule are not in V11 because Parallax does not record what they need: when a queued prompt was sent, screenshots of creative work, and the link between a T3 Code window and an agent on another computer.

## Temporary reading and thinking pilot

V10 can estimate the quiet gap between two observed inputs in the same continuous, project-linked foreground context. Both inputs can be ordinary actions when you start and finish; there is no need to scroll while reading.

| Supporting evidence | Maximum estimate per gap |
| --- | --- |
| Completed agent reply | 20, 40 or 60 seconds, depending on whether existing metadata puts the reply at up to 40, up to 150, or over 150 words. Length raises a ceiling; it does not award time. |
| T3 Code completed reply without length metadata | 40 seconds |
| Agent-edited Markdown with matching native foreground evidence | 30 seconds. Enable the dashboard preference. The tracker must see a fresh, unambiguous document change near the first input anchor and no reported change before the second. It does not identify an internal split pane when the app leaves its title unchanged. |
| Answered agent question or plan | 60 seconds of possible reasoning between the question and response |

A single evidence item supports at most twice its per-gap cap. Nearby duplicate reply signals share a budget. Gaps over 10 minutes get no automatic estimate. Excess time in a supported gap is shown in Settings as **Reading or thinking to review** and as a timestamped signal in the existing staff review view. The signal respects the review’s date and project filters. It is not a fraud finding, penalty, or accepted-hours decision. Tracking pauses and changes in foreground context break eligibility.

A future user-authorized, local recording may help a reviewer see what was displayed during a flagged interval. It still cannot establish attention on its own. This release does not activate or upload any recording.

This is not continuous attention detection or a tab history. See [Optional Markdown reading](/docs/privacy/#optional-markdown-reading) for setup. A file created by an agent, a background Markdown tab, and an always-open sidebar do not by themselves count. T3 Code supplies a metadata-only completed-reply signal on supported local database layouts; supported Claude provider logs already supply replies. An open panel does not prove which message is visible.

### Why we changed the legacy rule

`credit_v9` estimates time from prompt word counts assuming **35 WPM typing**, **230 WPM reading**, two minutes of thinking allowance and other heuristic budgets. It rejects prompts under three whitespace-delimited words, limits long/pasted prompt typing credit, and joins some three-minute gaps. Those assumptions cannot distinguish honest slow work, CJK text without spaces, idle mouse nudges or serious silent research. They are preserved **only for historical reproduction and side-by-side comparison**, not inside V10.

Legacy calculations remain selectable:

```sh
parallax report --date 2026-11-25 --rule v9
parallax report --date 2026-11-25 --rule v8
parallax report --date 2026-11-25 --rule v10 --json --spans
parallax report --date 2026-11-25 --rule v11
```

Other available historical rules are `v1`, `v3`, `v4`, `v5`, `v6` and `v7`. Some legacy versions support `--tune KEY=VALUE`; tuning those old assumptions does not turn them into observed data.

:::caution
V10 is a **new policy**, not proof that the number is objectively accurate. It may report **less** than V9, especially for silent work with no corroborating evidence. If you use a program that accepts hours, check the program's evidence policy; Parallax's automatically counted seconds are not independently accepted hours. Keep both versions visible during calibration rather than silently rewriting old reports.
:::

## Review flags without recording

Reviewers can see timed notices for near-continuous input (at least 20 consecutive samples with input in at least 95% of each sample's seconds), missing input coverage, overlapping devices, and supported quiet gaps outside the automatic estimate. A flag preserves context and never changes credit or trust on its own. Missing signals are not proof of inactivity. No recording is required for these notices.

## Other important distinctions

The presence signal combines keyboard and mouse activity, so it cannot calculate measured personal WPM. Direct editor transaction rates would require an explicit, privacy-preserving integration and should be **diagnostic only**, never a time multiplier.

Hackatime uses heartbeat-derived duration, not the same interval union. Forwarding original editor heartbeats preserves compatibility but does not guarantee its totals match Parallax's canonical time. No artificial heartbeat timestamps are added to make totals agree.

Read [Known limitations](/docs/limitations/) and [Privacy](/docs/privacy/).
