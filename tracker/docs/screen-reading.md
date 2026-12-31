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
- The editor plugin leaves out lines something other than your typing changed while the editor was open. It cannot know about
  changes made before it started.
