---
title: "Known limitations"
description: "What Parallax observes, what it infers, and what remains unmeasured."
---

## Current counting rule (`parallax_1`)

| Limitation | Consequence |
| --- | --- |
| Keyboard and mouse are combined | The input mask says someone interacted, not whether they typed, clicked, scrolled or moved the pointer. No real WPM can be derived. |
| Fake input | A program that fakes input, such as a mouse jiggler, looks like hands. Review checks have to catch it. |
| Fixed speeds | Typing counts at 35 words a minute and reading at 230 plus 60 seconds to decide. Real speeds differ, so both can be too high or too low. |
| Words split by spaces | Prompts under three words earn nothing, so languages written without spaces are undercounted. |
| Quiet work | After 30 seconds without input only an agent's reply or question still counts. Long reading of a file or a docs page, planning and thinking are missed. That is **unsupported**, not proof of absence or fraud. |
| Command line prompts over SSH | A prompt typed from a computer without Parallax earns nothing. |
| Missing input backend | A computer that cannot report single seconds counts whole minutes, and nothing while an agent works in the project except your own changes. |
| Dictation | Dictation with no key presses earns only the prompt's words. |
| Agent attribution | Tool logs and window focus can be stale, incomplete or mismatched across projects. Model labels and actor origins are observations, not proof. |
| Agents that never report an end | If an agent crashes or its log never says it finished, the rule takes it as working for up to four hours. |
| Foreground only | Background videos or music and second monitors may not tell us what someone is concentrating on. |
| Browser context | The extension reports localhost testing by default. Optional [documentation context](/docs/privacy/#optional-documentation-context) is off by default and reports the coarse docs class and, if you allow access to the listed sites, how many words are on screen. Browsing history, full URLs and page titles are not collected. |
| Text on screen | The word counts are what the plugin or extension says; a program that fakes input and scrolls looks like reading. The editor cannot tell its own scroll from yours, and does not know of changes made before it started. |
| What windows are for | Off by default, and only from fixed lists, so most windows have none. A chat or video can be about the work. By title alone, only YouTube, Twitch, Dailymotion, Hacker News and GitHub or GitLab pull and merge requests are known, in Chrome, Chromium, Brave and Firefox with English titles; other sites need the browser extension. Edge, Opera, Vivaldi and others get nothing by title. A site's host does not say which part of it you are on. Chrome and Chromium Incognito titles cannot be told apart. macOS and Linux have not been tried on real windows. |
| Computer clocks | No second counts twice, but badly wrong clocks can put time in the wrong place. |
| External tracking | Hackatime applies its own heartbeat time calculation; its displayed duration can differ. |

The rule has not been calibrated against real people.

## Earlier rules

Days counted before your account switched keep their count. Use the read-only [Settings comparison](/app/settings/#tracking) for one day of synced activity, or `parallax report --rule v11` and other [older rules](/docs/counting-rule/#older-rules) locally. A report under an older rule keeps giving the same result.

## Product and rollout

- The website and setup scripts are hosted. Native installers require trustworthy signing and physical device testing. See [current availability](/docs/install/).
- Some charts depend on fields the server does not yet send; the UI marks these **Not reported**, not zero. The [demo](/app/?demo=1) uses sample data.
- The tracker has Windows/macOS/Linux backends, but backend presence and build success do not prove real-device coverage. The browser extension is not published.
- Checks on a [submission](/docs/submissions/) are fixed rules that can flag honest work, and they cannot tell software-made input from a keyboard. A person decides.
- A new recorded-evidence submission policy, opt-in richer browser telemetry, an independent-review range ledger, and recording itself are separate milestones. The counting rule alone does not supply those.
