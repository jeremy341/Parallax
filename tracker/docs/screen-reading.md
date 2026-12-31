# Reading files and docs pages

How `parallax_1` counts reading something that is not an agent's reply, and reading that is completely still. The rule as a
whole is in [parallax-1.md](parallax-1.md).

## What is recorded

Two event kinds. Neither holds text, a path, a title or an address. Both are `is_aside`: they never make a computer's log go
further, and a version that doesn't know them reads them as `unknown` and counts as before.

`screen_text`: what text is in front, written when it changes.

- `place`: `editor` or `docs`, the kind of window it is in.
- `blocks`: the parts on screen now, each `{ key, words }`. A block is a fixed part of a file (10 lines) or page (an element's
  text, cut into parts of about 50 words). `key` is 16 hex digits of a salted hash of the file or page and the block's number.
  The same part has the same key every time it is shown on that computer.
- No blocks: that text is no longer in front (another tab or file, a window in the background, nothing to read).

`back`: input returned after the computer had gone idle. `since` is the last input before that. It is written only when the
screen was seen to be unlocked and the computer awake the whole time. Where the tracker cannot tell, it is not written and
nothing is counted across idle.

## How the tracker takes it

The editor plugin sends this over the signed local API, `POST /v1/evidence`:

```json
{ "event": "text", "editor": "vscode", "folder": "/work/app", "file": "/work/app/src/a.rs", "blocks": [{ "at": 3, "words": 40 }] }
```

The browser extension sends `POST /v1/browser/text`, with the origin, size and content type rules of `/v1/browser/tab`:

```json
{ "browser": "firefox", "blocks": [{ "key": "0123456789abcdef", "words": 50 }] }
```

- `file: null` or `blocks: []` means nothing readable is in front any more.
- `at` is the block's number in the file. The file's path finds the project and the key, and goes no further. An
  excluded, unsaved or unknown file reads as nothing in front.
- A docs page is taken only while that browser's own latest tab report, at most 90 s old, says docs. Otherwise it reads
  as nothing in front, so the extension sends the tab first.
- Keys are hashed with a salt kept in the data folder (`screen-text.salt`), which is never uploaded, logged or shown.
  Without it no text is recorded. A new salt gives every part a new key.
- Each block counts once per report. A block with 0 words and any past the 64th are dropped, and more than 400 words
  are cut to 400.
- Only a change is written. Past 30 changes at once, then one every 2 s, a change is written as nothing in front.
- A pause or Off writes "no blocks" for text in front first, so the same text is written again when next reported.

## When `back` is written

`parallaxd` looks every half second at whether the screen is locked, and writes `back` only when every look since before
the last input, up to one after the input that ended the idle stretch, found it unlocked. A pause, Off, losing the idle
source, a restart, a gap in the looks or a clock jump of more than 3 s drops it.

| System | Lock state | Idle after |
| --- | --- | --- |
| Windows | The session's lock flag (`WTSSessionInfoEx`); a session not at the screen counts as locked. An elevated prompt is not a lock | 60 s |
| macOS | The session dictionary (`CGSSessionScreenIsLocked`, `kCGSSessionOnConsoleKey`) | 60 s |
| Linux | Locked if logind's `LockedHint` or the desktop's screen saver says so; unlocked only if a screen saver says it is not active; otherwise unknown | 60 s |

## What counts

- A block **pays once**: only when no `screen_text` of that computer named its key in the 24 hours before. It pays its words at
  230 a minute.
- It pays only when shown by the person: that computer had input from 5 s before to 1 s after the event, and no agent was
  running in the project. Shown any other way, it is spent and pays nothing.
- Its time is used up by every second it is on screen in that window, whatever else claims the second, for at most 15
  minutes after it was first shown. When several blocks can pay, the one shown last pays first. What one event shows lasts
  an hour at most, so nothing hangs on an older event.
- It never adds time while an agent runs in the project.
- **A quiet stretch** is the time between two inputs on a computer. Past the normal 30 s after input it counts only if input
  came back with the same text and window in front, within the time the blocks on screen had left when it began, plus 30 s. If
  it went past idle, a `back` must say so as well. A pause or an agent starting ends the stretch there; otherwise it keeps
  only its normal 30 s. The same text means the same parts.
- It ranks after reading replies and before a moment switched away, and shows as reading.
- A docs window that borrowed its project keeps it while it stays in front and shows page text, at most an hour after the work
  it came from.
- A computer that cannot report single seconds of input has no screen reading.

**Replies** follow the same rule across idle: a quiet stretch on a window where the reply could be read, that a `back` ends
within the reply's remaining reading time plus 30 s, counts from the reply on. Anything longer counts nothing of it.

## Known limits

- The number of words is what the plugin or extension says. A program that fakes input and scrolls looks like reading.
- The same text on two computers, or in the browser and the editor, pays on each. Seconds still count once.
- A lock that lasted under half a second can be missed. On Linux, a desktop with no screen saver service never gets
  `back`, and one whose service is not the thing that locks can be believed wrongly.
- Two editor windows share one "what is in front", and so do two browsers, so the last report wins: an empty one from
  either takes the other's text back.
- After a pause, Off or the rate limit, text comes back only when the plugin or extension reports it again.
- The editor plugin leaves out lines something other than your typing changed while the editor was open. It cannot know about
  changes made before it started.
