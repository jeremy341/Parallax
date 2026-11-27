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
| Reading with still hands | Presence ends 60 seconds after your last input, so reading a long reply without touching anything earns no reading time. |
| Coding beside an agent | While an agent turn is open, hand coding in an editor counts only if a WakaTime plugin shows your edits. A turn with no reply stays open for up to 4 hours. |
| Interpretation | Live buckets explain overlap and unknown recorded coverage, but the underlying human estimate is still a heuristic, not a validated learning score. |

## Product and release evidence

- The active Rust/PostgreSQL server and real dashboard code exist. Their tests and workflow results must be checked for the exact deployed commit.
- A public hosted service, production identity configuration and a signed public release are separate owner-operated release gates. The default `parallax.example` remains a placeholder until configured.
- CI builds and synthetic fixtures do not validate physical Windows/macOS/Linux capture, low-spec hardware, battery drain or participant accuracy.
- The browser extension's source exists; a published store release is not established here.
- The experimental `struggle.rs` bounds are not enabled as a validated productive-struggle verdict.
- Real pilot consent, reviewer acceptance, confirmed database adoption and measured hosting cost remain external evidence. Do not read a working dashboard as a bounty award.

See the repository's `plan.md` and `docs/release.md` for the complete verification gates.
