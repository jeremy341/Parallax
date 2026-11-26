---
title: "Known limitations"
description: "What is wrong or missing today."
---

These are known problems. Most were found while auditing the Kairos code that Parallax is built on.

## Counting

| Problem | What happens |
| --- | --- |
| Languages without spaces | Words are counted by splitting on spaces. A Japanese or Chinese prompt counts as one word, which is under the three-word minimum, so it gets no typing time. This was confirmed with a test. |
| Long prompts | A prompt with more than 15 line breaks, more than 5 log-like lines, or more than 250 words is treated as pasted. Its typing time is then capped at 60 words, however much you really typed. |
| Unmeasured speeds | Typing and reading time assume 35 and 230 words a minute. Nobody has measured either for this tool. |
| Mouse counts as input | One idle timer covers keyboard and mouse, so moving the mouse looks the same as typing. |
| Joined gaps | Gaps of up to 3 minutes between two moments in the same project can be counted, subject to [conditions](/docs/counting-rule/#bridging). |
| Unfinished agent turns | A turn with no reply is closed after at most 4 hours in the rule's agent turns. We have not checked every path from there to the total. |
| One number | The report gives single totals. It has no lower and upper bound and no amount of unknown time. |

## Product

- There is no installer, hosted service, account system or dashboard app.
- The upload code is still in the tracker, but there is no server. Its default address, `parallax.example`, is a placeholder.
- `parallax login` and `parallax update` need a server, so they do not work with the default address.
- The renamed build has not been run from start to finish. macOS and Linux are untested.
- The browser extension is not published.
