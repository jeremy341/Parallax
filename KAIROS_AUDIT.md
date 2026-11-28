# Kairos audit

Scope: the pristine copy in `upstream-reference/` at 500b7cf (the handoff audited 07507fe, so findings here may differ from the handoff's). Nothing in `upstream-reference/` was edited.

Verification: `tracker/` core tests pass (185 ok, 0 failed). The CJK word-count bug was reproduced with a standalone rustc test (`scratchpad/cjk/`). Everything else below is from reading the code; nothing was run against real hours yet.

## 1. What Kairos does

Passive tracker. An agent watches the foreground window and its child processes, and it records events into a hash-chained log per device. The upload sends hash-chained batches to a server (Axum + Postgres). The server checks the chain against `devices.head`, stores heartbeats, and runs signals.

- **Focus** (`agent/src/focus.rs`): classifies the foreground window every 15s, or every 3s when a terminal or editor may be launching agents. It emits a `Focus` event only when the class or project changes.
- **Presence** (`agent/src/recorder.rs`, `platform/windows.rs`): one `Present` event every 60s. Each carries a 60-bit mask, one bit per second, set from `GetLastInputInfo` (idle threshold 60s, poll 1s).
- **Prompts and replies** (`core/src/parse.rs`, `shape.rs`): prompts are reduced to counts (words, shape). Text is not kept.
- **Credit** (`core/src/credit.rs`, rule V8): a per-turn budget model. Typing is `60 * typed_words / TYPE_WPM` (TYPE_WPM 35), reading is derived from shown words at READ_WPM 230, answering is `shown/READ + answer/TYPE + think`, capped. Bridging lets focus-only middle time count up to BRIDGE_MAX 180s per gap, anchored by 5s on each side. Agent turns never create credit: they only limit bridging and editor time. A turn with no `ReplyDone` stays open for up to TURN_MAX 4h.
- **Server** (`server/src/signals.rs`, `credit.rs`, `limits.rs`): signals (LONG_DAY 12h, UNBROKEN_INPUT 4h, OVERLAP_PER_DAY 10min, LATE_UPLOAD 48h, NO_OUTPUT 5h, DATED_BEHIND 1h, DATED_AHEAD 10min) annotate records and never change credit. Rate limits are per IP for web/auth, per key for events and heartbeats. `X-Forwarded-For` is trusted only from configured proxies, and that logic is tested.
- **Path privacy** (`server/src/api/events.rs` ~line 261, `util.rs`): project entity hash = `blake3(project || path)`, unsalted.

## 2. What is wrong or weak

Ordered by how much each one changes the number a person sees.

1. **CJK and other non-space scripts count as 1 word.** `split_whitespace` is used at parse.rs lines 102, 134, 164, 213. An English prompt of 17 words gets its typing credit. The same sentence in Japanese or Chinese is 1 word, below MIN_PROMPT_WORDS 3, so it gets zero typing credit and the reply budgets collapse. This is a bias against non-English and non-space writers, and the bounty's own reviewers would hit it. **Confirmed by test.**
2. **Paste cliff.** `is_paste` (parse.rs:321) is true at more than 15 newlines, more than 5 log-ish hits, or more than 250 words. A prompt just over 250 words is capped at PASTE_TYPED_WORDS_CAP 60 (about 103s of typing) no matter how long the person actually typed. The threshold is a hard edge, not a graded one.
3. **Typing and reading credit are budgets, not measurements.** They are ceilings derived from length: TYPE_WPM 35, READ_WPM 230, THINK_SECS 120. None of them has been validated on real people. The output presents them as time spent. Nothing in the code says "this constant is an assumption".
4. **Presence counts mouse movement.** `GetLastInputInfo` covers mouse and keyboard together, so a person who only moves the mouse looks like they are typing or present. `EDITOR_PROJECT` and `PRESENT_SECS` inherit the same bias.
5. **Bridging credits focus-only time.** `bridged()` lets up to 180s of focus-only middle time count per gap. Each gap is credited from the window, not from input or output. This is the one place credit comes from attention on a window, not from evidence of work, and it conflicts with the handoff's "claims vs evidence" rule.
6. **An open agent turn removes time you really worked.** (Corrected: an earlier version of this audit said a turn with no reply could produce hours of credit. That was wrong; no code path creates credit from a turn.) While a turn is open, hand coding in an editor counts only if an editor plugin's heartbeats show hand edits. Ten minutes of coding beside a running agent counted 5 s in a scenario test. A turn with no reply stays open for up to 4h.
11. **Reading without touching anything earns nothing.** Reading time needs presence, and presence ends 60 s after the last input; the unfinished last minute is never written. With one scroll every 50 s, a 10 minute read counted 590 s; with one every 70 s, it counted 50 s. A mouse nudge every 30 s earned the whole reading budget.
7. **Output has no range and no "unknown".** Credit is a single number. The gaps (silent time, dropped uploads, excluded folders) are not shown as unknown, and "unknown" is not separated from "zero". This is the handoff's central rule and Kairos does not follow it.
8. **Path hash is unsalted.** `blake3(project || path)` is guessable for any known path (for example `~/code/<name>`), so a server operator can confirm which projects a person works on.
9. **Logs are shipped as-is.** `core/src/upload.rs` batches and sends the logged events without a redaction pass of its own. The event model is already shaped (no prompt text), but there is no test that asserts no prompt text, path or title reaches the upload body.
10. **Signals are advisory only, and nothing shows them to the user.** The server marks records but the agent output and the chart do not say where the number is weak.

## 3. What Kairos does well (keep)

- Hash-chained events with continuity checks against the device head. Gaps and rewrites are visible.
- Presence is a bitmask per second, not a boolean per minute, so partial presence is representable.
- Signals never change credit or trust. This separation is correct.
- Rate limits are per IP with a documented reason, and forwarded-address trust is explicit and tested.
- Classification of terminals, editors, browsers and agent apps is well tested (`classify.rs` has about 40 tests).

## 4. How to improve it

In priority order, each one checkable.

1. **Word counting by script.** Count CJK/Kana/Hangul characters as words (or per character with a fixed factor), and treat space-free runs as words. Add tests for English, Japanese, Chinese and mixed text. Fixes item 2.1 directly.
2. **Measure the constants.** Build a small harness: a person types a fixed set of prompts and reads fixed texts while the agent logs. Fit TYPE_WPM and READ_WPM per person, report the spread, and keep the defaults only as priors. This makes item 2.3 checkable.
3. **Replace the paste cliff with a graded rule.** Credit the typed part of a long prompt by its estimated typed share (for example, by its line and shape signals) rather than a hard 60-word cap.
4. **Separate keyboard from mouse.** Read keyboard-only idle from raw input (`GetLastInputInfo` cannot do this alone). Until then, label presence as "input" not "typing".
5. **Drop focus-only bridging, or label it.** Either credit bridged time as a separate, lower class with its own line in the output, or stop crediting it.
6. **Stop open turns from erasing hand work.** Count editor time with input beside a running agent when there is evidence of hand work that does not depend on a WakaTime plugin.
7. **Range plus unknown in the output.** Every total should come with a low and high bound and an explicit unknown amount. This is the largest change and matches the handoff.
8. **Salt the path hash.** Use a per-device or per-user HMAC key for the entity hash. The key stays on the device and the server stores only the HMAC.
9. **A test that the upload body contains no prompt text, path or title.** Assert it on a fixture of a real session.
10. **Show signals to the user.** A signal that fires should appear next to the number it changes.

## 5. Open questions

- Whether the bounty reviewers measure English-only sessions. If so, item 1 is still a correctness fix but not a bounty blocker.
- Whether to build on Kairos (its credit core is the most careful part we have) or to take only its event model and classifiers. The user chose building on Kairos; this audit assumes that.
- The handoff audited 07507fe. Re-check items 2.1 to 2.7 against that commit before publishing anything.

## 6. Scenario tests

`tracker/crates/core/tests/what_counts.rs` builds events the way the app writes them and pins what `credit_v8` counts in 15 scenarios. Items 4, 5, 6 and 11 above, the CJK fault and the paste cap are confirmed there.

