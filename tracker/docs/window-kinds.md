# What a window is for

An optional event, `window_kind`, says which of a fixed list of uses the window in front has: `video`, `social`, `game`,
`chat`, `debugging`, `code_review`, `deploying`, `planning`, `design`, `meeting` or `mail`. It gives totals of the counted time
by kind of window. **It changes no total.**

## Why an event and not a field on `focus`

Going from a documentation tab to a video changes neither the project nor the class, so no `focus` is written. Writing one
would start a new stretch in front and cut the seconds after input, so the same day would count differently with the setting
on. `window_kind` is an event the rule does not read (`Kind::is_aside`), so a log with and without it counts the same.

## Where it is decided

- On the person's computer only, by fixed lists: the program, the end of a window title (`... - YouTube - Google Chrome`), or,
  with the browser extension, the site's host name. No model.
- Only the category is written. The title, address, host name and program name are not written or uploaded.
- What is not on a list has no category. A private or incognito window the tracker can recognise has none. Chrome's window
  titles do not say, so a title alone can give an Incognito window a category. The lists are in
  `crates/agent/src/window_kind.rs` and `extension/src/classify.js`.
- **Off until the person turns it on** in the tracker's settings, because it says something new about them. Off, nothing is
  looked up or written.
- Nothing is written while paused, with tracking off, or for an excluded folder's window.

It holds from its event until the next `window_kind`, the next `focus`, `idle`, a pause or tracking going off, so after each
`focus` the tracker writes it again when it is known. Missing always means not known.

## Totals by kind

Counted time (`parallax_1`, after everything else is settled) with a window of some kind in front is added up by that
kind, next to the kinds of work there are already. For `video`, `social`, `game` and `chat`, only time in a minute that
also had input is added. Unknown windows and idle time never are.

- It decides nothing: no total, goal, streak or approval reads it. Time that did not count before still does not.
- The person sees it per day and per kind. A program allowed to review their work sees only a summary for the dates and
  projects it asks about: seconds per kind, and how much of the counted time had a window of any kind known. Never when,
  or which site. Nothing records whether the setting was on, so "off" and "on, but on no list" both read as not known.
- Consent text says that programs get it. A connection approved on a page without that text reads nothing until the person
  approves again (`app_grants.review_terms`).

## How it is worked out

`parallax_core::window_time` reads the computer's own log beside the counted time the server already stored. "A minute
that had input" is the 60 seconds before a presence report with any input. The server reads the events when asked
(`crates/server/src/window_kinds.rs`), looks back at most 6 hours for a category still in front, and stores nothing.
