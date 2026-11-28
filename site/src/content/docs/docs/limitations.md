---
title: "Known limitations"
description: "What is wrong or missing today."
---

These are known problems. Most were found while auditing the upstream code that Parallax is built on.

## Counting

| Problem | What happens |
| --- | --- |
| Languages without spaces | Words are counted by splitting on spaces. A Japanese or Chinese prompt counts as one word, which is under the three-word minimum, so it gets no typing time. This was confirmed with a test. |
| Long prompts | A prompt with more than 15 line breaks, more than 5 log-like lines, or more than 250 words is treated as pasted. Its typing time is then capped at 60 words, however much you really typed. |
| Unmeasured speeds | Typing and reading time assume 35 and 230 words a minute. Nobody has measured either for this tool. |
| Mouse counts as input | One idle timer covers keyboard and mouse, so moving the mouse looks the same as typing. |
| Joined gaps | Gaps of up to 3 minutes between two moments in the same project can be counted, subject to [conditions](/docs/counting-rule/#bridging). |
| Reading with still hands | Presence ends 60 seconds after your last input, so reading a long reply without touching anything earns no reading time. |
| Coding beside an agent | While an agent turn is open, hand coding in an editor counts only if a WakaTime plugin shows your edits. A turn with no reply stays open for up to 4 hours. |
| One number | The report gives single totals. It has no lower and upper bound and no amount of unknown time. |

## Product

- The website and setup scripts are hosted. A native installer still needs a signed release for the relevant platform. See [current availability](https://parallax.dino.icu/install).
- The [dashboard](/app/) reads your linked account’s synced activity. Some charts need fields or history the server does not yet send; the app marks these **Not reported**, not zero. The [demo](/app/?demo=1) is labeled sample data.
- A source build without a configured public URL falls back to a placeholder. To link it to the hosted service, run `parallax login --server https://parallax.dino.icu`.
- The tracker has backends for Windows, macOS, and Linux. Build success and package availability do not establish that all tracking backends work in every environment. The browser extension is not published.
