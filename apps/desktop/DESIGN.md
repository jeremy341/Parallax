# Parallax desktop: design

The calm system, shared with the signed-in website. **`site/DESIGN.md`, "The calm system", is binding here too:** its
rules, the split and its colours, the tokens, type, motion and parts. This file is what is particular to the app.
Behaviour, IPC and data seams are in `CONTRACT.md`.

## Tokens

Defined in `src/app.css`; components only use them. The names differ from the website's: `--surface` is its card,
`--raised` its raised surface, `--muted` its muted text.

- **Accent** (`--accent`, dark `#e8813f`): the primary action, focus and a switch that is on. Text on it is
  `--accent-ink`; orange text uses `--accent-text`. Links are ink and underlined.
- **The split:** `--edit`, `--write`, `--read`, `--term`, `--gap`, `--other`. `--series` is a list of one measure. `--stripe` and
  `--hatch-fill` are agent runtime.
- **Languages, apps, editors and systems** are drawn in their own colours (`lib/data/brand.ts`): Python blue, CSS
  purple, Claude its terracotta. Black or white text, whichever reads better (`inkOn`). The accent stays for the app
  itself.
- **Stacked columns** (apps over time, prompts per day) use the same colours, always with a legend. "Other" is
  `--cat-other`; time with no name is a darker neutral (`lib/data/parts.ts`), so the two can be told apart.
- `--ok`, `--off`, `--warn`: dots, words and the tinted square behind an error icon.
- **Wells.** Inputs, tracks and secondary buttons have no border; they are a fill that steps away from what they sit on.
  `app.css` sets `--well`, `--well-on` (the chosen part) and `--control-bg` per scope, so components never pick a colour
  for their parent. Overlays that open from inside a card take the `.on-page` class.
- A `var()` inside a custom property is resolved where the property is declared: redeclare it in a scope that overrides
  what it points at.

## First run keeps the bold look

`routes/welcome` puts `data-look="bold"` on its frame. That scope in `app.css` holds the tokens the screens were drawn
with (warm cards, square bars, pill buttons, hard shadows, heavy headings, 15 px body). Shared parts read
`--r-button`, `--lift`, `--r-toggle`, `--r-knob` and `--r-dot` with the calm value as their fallback. Do not use the
scope anywhere else.

## Layout

- Frameless window with its own thin title bar over the content column; it gets a solid bar and a rule once the page
  scrolls or a notice is showing. The window itself never scrolls; the content column does, and is positioned so hidden
  text cannot stretch the document.
- Docked left sidebar, full window height with a hairline on its right: logo and name, nav items with icon and label,
  theme switch and account at the bottom. The current page is a card. Under 900 px it is icons only, and a problem shows
  as a red mark on the avatar; under 640 and 520 px of height its rows close up. Its empty areas drag the window.
  `Ctrl`/`Cmd` + `1` to `9` opens the pages in sidebar order, `Ctrl`/`Cmd` + `K` the command palette.
- Content: one centred column, max `--page-w`, 12 px between cards. Sample data is one quiet line under the title. At the
  smallest window (760 wide) the facts go under the big number and pairs of cards stack.
- Tray window: status and today's time on one card, a dot for the state, plain controls below.
- Recording indicator: a plain surface, a square, the time that can be saved and two small buttons. For six seconds after
  a save it says how that went. Red is on, amber is paused or no picture. The same mark is on the Recording page, in the
  sidebar and on the tray icon, always next to a word.
- The not-found page is one small card with a way back to Today.

## Components

- `lib/ui`: the primitives (see its README). `lib/calm`: the split bar, key, rows, series list, facts and day columns.
  `lib/charts`: the chart frame, calendar, exact timeline and:
  - `HourColumns.svelte`: your day on Today, a column of counted time per hour, stacked by app where the report names
    apps and solid orange where it doesn't. The axis is scaled to the busiest hour, not to 60 minutes, because a day of
    short pieces would otherwise be a row of slivers (the website's "Your day" keeps the whole hour).
  - `RunningTotal.svelte`: today's counted time added up, up to now, against the usual same weekday. Today's line is
    exact; the usual one is known by the hour, so it is a dashed stair.
  - `ProjectBars.svelte`: a project per wide bar, split by app, with the apps and their times written under it.
  - `StackedBars.svelte`: a column per day or week, split by name.
  - `Donut.svelte`: at most five names and "Other" around a total, with a key that carries the numbers.
  - `Treemap.svelte`: long lists such as languages; the biggest seven and "Other".
  - `Columns.svelte` and `BarList.svelte`: plain columns, and plain or stacked horizontal bars on one scale.
  - Trends: `TrendColumns` (by activity or app, by day or week, with the average), `PeriodTotal` (the running total
    against the period before), `ProjectTrends` (a small chart per project), `ChangeBars` (the last seven days beside
    the seven before). Languages week by week is `StackedBars`.
  - Habits: `DayStrip`, `HourTotals` (24 columns, also on a project's page), `WeekdayColumns`, `DayBands` (four bars),
    `DayLengths`.
  Use ordinary shapes: columns, bars, stacked bars, a ring, a calendar. No radar, dial, arcs, dot matrices or
  dumbbells: they were tried and read badly. The calendar starts at the month the history starts in.
- Parts one page owns sit beside it in `lib/pages`:
  - `projects/Lanes`: a lane per project, a square per day (per week past 62 days), stronger accent for more time.
  - `projects/Shares`: each project's share of the range as a bar.
  - `languages/AppLanguages`: a bar per app, split by language, the durations written under it.
  - `languages/OnlyOne`: a comparison of one thing is written as a sentence, not drawn.
  - `prompts/`: share by app, average length by app, weekday columns and words per day. A chart of one measure is ink.
- Today, under its top card: your day by the hour with the exact timeline behind a disclosure, then pairs of cards, the
  running total beside the apps' ring and the projects beside the languages' treemap. A pair stacks under 1060 px. A part
  whose numbers can't be told (no app names, one app, a split that doesn't add up to the counted time) is left out.
- Every chart page opens with a summary card (the total, then up to four facts) and builds its charts under it. Paired
  cards stack under 1060 px. A day before the history starts is never drawn or averaged.
- Settings has a section list beside the content, a row of it at 960 px and below. The appearance previews write out
  both themes' colours: change them with the tokens.
- Recording: the recorder card carries the buffer meter and the current settings.
- Computers: a summary card for this computer, then a grid of cards for the linked ones.
- Buttons: primary = accent fill, secondary = a well, ghost = text only. Focus is a 2 px `--accent` ring, 2 px offset.
- Status: a dot and a word. No bordered capsules.
- Tables: hairline row separators, right-aligned tabular numbers, row hover `--hover`.
- Charts: flat fills, print the numbers or label the scale, give a keyboard reading; framed charts also give a table
  (`ChartFrame`, "Show these numbers as a table"). Agent runtime is striped in every chart and never summed.
- Card info and table buttons show on hover, keyboard focus or while open, and always on touch screens.
- Copy: short and plain. No claim of success that did not happen.

## Done when

`npm run check` has 0 errors and 0 warnings, `npm run build` passes, the changed pages are looked at in light and dark,
text contrast is at least 4.5:1, focus is visible and reduced motion is respected.
