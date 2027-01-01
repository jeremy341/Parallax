# Parallax site

A landing page, the docs, public profiles, and the signed-in pages under `/app/` (`src/app/`, in progress).

The look: a warm light canvas, white rounded cards, the logo's orange as the one accent, grey hatching for agent
runtime, and Geist. It follows the system's light or dark setting unless the person picks one with the
System, Light, Dark control at the foot of the sidebar, kept in that browser. A browser without `light-dark()` (before
Chrome 123, Safari 17.5, Firefox 120) gets the light palette, written out by `src/build/light-fallback.mjs`, and no control. The signed-in pages use the calm system below.

## Stack

- **React with Tailwind CSS** for every section (`src/components/*.tsx`). Shared class strings are in `ui.tsx`.
- **Astro** builds the landing page and docs to static HTML. The landing page sends no React: its components are
  rendered at build time, and the hero drawing, install command and the sections' small movements come from the plain
  scripts in `src/components/landing/`. Keep it that way; add no `client:` directive to it.
- **Do not import from `@astrojs/starlight/components` outside `/docs/`.** It brings the docs stylesheet with it.
- **Tokens** are in `src/styles/tokens.css`, shared by every page. `src/styles/app.css` exposes them as utilities such
  as `bg-card` and `text-dim`.
- **Charts use Bklit UI** (React and d3, source copied into `src/components/charts/` through the `@bklit` registry).
  Add charts with `npx shadcn@latest add @bklit/<name>`; do not hand-draw them in the app. Our grey text token is `--dim`
  because Bklit uses `--muted` for a surface. The exceptions are the hour-by-hour day graph (`app/ui/HourColumns.tsx`,
  dashboard and home page) and in the app the split bars, lists and day columns, which are plain elements.

## Docs

`/docs/` is [Astro Starlight](https://starlight.astro.build/), which Orchard's docs also use. Pages are Markdown files in
`src/content/docs/docs/`; the sidebar is in `astro.config.mjs`. The theme is `src/styles/docs.css`, and our versions of
the header, sidebar, site title and page title are in `src/components/docs/`. The docs home is `src/pages/docs/index.astro`.
They are modelled on Orchard's docs layout. The code is our own. Code blocks use `github-light` or `github-dark` with the
system setting. The rules for copy below apply to the docs too.

## The home page

`src/pages/index.astro` renders `src/components/home/`: the orange hero (`Hero.tsx`), a floating bar (`Topbar.tsx`), and
the sections under the hero (`Below.tsx`, `below.css`). `Homepage.astro` and its sections are the previous page, kept
for the development-only `/hero-preview/` routes.

The whole page has the hero's size. `--s` (on `body`, in `Home.astro`) is 1px up to a 1440 by 860 window and grows
with bigger ones, up to 1.8px, so type, controls and cards keep their proportions on large screens. Big headings, few
words, one wide thing under each. Orange bands alternate with the quiet ground and dissolve into it through the hero's
ordered dither (`Dither.tsx`). No pointer effects below the hero, no typing demos or wordmarks.

| Part | What is there |
| --- | --- |
| How it counts | One sentence and one still example of a turn: what counts and what doesn't |
| Your time beside the agent's (orange) | The two figures, huge and never added, and the dashboard's hourly columns, for an example day labelled as one |
| Privacy | What goes into the log, beside what never does |
| Questions | Four disclosures and a link to the FAQ |
| Start counting (orange) | The install command again, then one small line of links |

**Floating bar:** the orange bar from the hero's colours, centred at the top once the hero has scrolled away
(`landing/topbar.ts`): the mark, the sections, Docs, Sign in and Install, with the section in view marked. Narrow
windows keep the mark, Sign in and Install.

The day graph is the one thing that answers the pointer (`landing/day.ts`): point, tap or use the arrow keys to read an
hour. Without scripts the columns and both figures are all there, and the bar stays hidden.

**Hero:** one flat field of the logo's orange in both themes (`hero.css`), always at least the full height of the window. Headline, one line, the install command (the
same as `docs/install.md`), and the logo drawn huge in big pixels with an ordered dither (`landing/dither.ts`, a small
2D canvas, no 3D library). The logo is four slabs with its two rows at different depths, so moving the pointer or
scrolling shifts one view against the other. The pointer stirs the field, a click sends a ring through it, and the
bottom edge is a dithered wave. Reduced motion gets one still frame. Without scripts, the flat logo and a static edge show.
White is for large type on the orange; small type is ink.

**Installed app:** `public/manifest.webmanifest` with icons drawn from `brand/parallax-favicon.svg`, the same tile
as the desktop app. There is no service worker: nothing of a person's data is kept for offline use.

## References

[Orchard](https://orchard.hackclub.com/) for the warm canvas, rounded cards and pill buttons, and on the home page the
solid-colour hero, the install command in it, the oversized mark running off one side and the pill over its bottom edge.
Layout patterns are borrowed. Their art, mascots, copy and branding are not.

## Personality: the parallax

**Two views of the same thing.** It lives in the hero mark, so that it stays special. Do not add the effect to buttons,
lists, progress bars or other sections. No mascot.

## System (home page and docs)

- **Grounds:** one `--canvas` for the whole page. The home page's hero is the exception: a flat orange field.
- **Surfaces:** white `--card` with a 1px `--line` border; `--card-2` for insets. Not everything sits in a card:
  headline figures rest open on the canvas, and cards group charts, lists and tables.
- **Colour:** orange is the action, counted time, and you. Grey is agent runtime, and it is hatched wherever it is a
  fill, so it does not rely on colour: `--hatch-fill` in HTML, `url(#px-hatch)` in SVG (`HatchDefs.tsx`, which every
  page frame that draws a chart must render). `--ok` and `--off` are states only. The accent as small text is
  `--accent-text`.
- **Kinds of counted time** are shades of the accent (`activity.ts`). The lightest ones are faint on white, so every
  shade is also named with its time next to it.
- **Charts:** Bklit components with plain totals, and a hover reading on each. Step curves for binned data. No
  decorative pixel grids and no ASCII-style art in charts. A calendar of days is allowed, because every square is a real value.
  On the home page a drawing is either real data or says it is an example.
- **Type:** Geist for app text, heavy (800) and tightly tracked for page titles and headline figures; Geist Mono for
  data and commands.
- **Shape:** controls 10 px, cards 16 px, buttons and filters are pills.
- **Motion:** on the home page, the hero's canvas (it stops off screen) and the day's columns growing once. Neither
  moves under reduced motion.

## The calm system (signed-in web and desktop)

One design for the signed-in website (`/app/`, public profiles) and the desktop app. It replaces the orange field, the
large logo art, the dither, hard block shadows, ink frames and heavy headings in both. Those stay in the home page's hero,
the docs header art and the signing-in and first-run screens.

**Rules**

- Neutral surfaces, flat rounded cards: no border, no shadow. Only popovers and dialogs cast one.
- One big number with one split bar. Up to four plain facts beside it (under it on narrow windows).
- Projects and lists reuse that split-bar language. A list of one measure (editors, tools) is neutral grey. Languages take the
  colour they are known by (`app/language-colours.ts`, as on the desktop), shaded where needed to show on the track.
- Colour is only for data, plus the accent for the primary action and focus.
- Cards sit two to a row where both halves have something to say; one column under 900 px or so.
- Little text. Explanations are behind an info button; sample data, errors, "not reported" and anything that changes what
  a number means stay visible.

**The split.** Counted time only, from the server's counted kinds, in this order. The parts add up to the counted total.

| Group | Kinds | Dark | Light |
|---|---|---|---|
| Editing | `editing` | #e8813f | #d9702f |
| Agents, reading | `interaction`, `typing`, `reading`, `docs` | #f3b58a | #f0b083 |
| Terminal, testing | `terminal`, `testing` | #8f4a22 | #8f4a22 |
| Short gaps | `bridge`, `trip` | #55555c | #b6b2ac |
| Other (only when not zero) | anything else | #85838a | #7f7b75 |
| Striped | agent runtime, or an agent working alone: never counted | #6a6a72 | #a29e97 |

A split per project comes from the history entries and is drawn only when they account for the project's total (within
the larger of a minute and 2%). Otherwise the bar is one neutral piece. Agent runtime is never added to counted time.

**Tokens** (web `app/app-ui.css` under `.app-ui`, desktop `apps/desktop/src/app.css`; `styles/tokens.css` is not changed)

| | Dark | Light |
|---|---|---|
| Canvas | #0e0e0f | #f5f4f2 |
| Card | #19191b | #ffffff |
| Raised (inputs, segmented controls) | #232326 | #efedea |
| Bar track | #121214 | #f0eeeb |
| Line | #29292d | #e7e4e0 |
| Ink / muted | #f4f2ee / #9b9993 | #1b1a18 / #66635e |

- Radius: card 16, control 10, block 6, bar 3. Spacing from 4, 8, 12, 16, 24, 32, 48; cards are 12 apart.
- Type: Geist, body 13; page title 24 at 650; card title 14 at 600; big number 56 at 600, tracking
  -0.04em; a fact 20 at 600. Geist Mono for dates and small numbers. Figures are tabular.
- Motion: 90 to 150 ms transitions on `cubic-bezier(.23, 1, .32, 1)`; bars grow once (700 ms, 12 ms stagger); pointing at
  a row, block or column dims the others. Under reduced motion nothing grows or slides. Forced colours outline every mark.
- Theme: web and desktop both offer System, Light and Dark. Same layout in both. Write a themed colour as
  `light-dark(light, dark)`, not as a `prefers-color-scheme` query, or the choice is missed.

**Parts** (web `app/ui/calm.tsx`, `ui/DayColumns.tsx`, `ui/HourColumns.tsx`, `today/DayStrip.tsx`, rules in `split.ts`; desktop `lib/calm/`,
`lib/data/split.ts`)

| Part | Rule |
|---|---|
| Hero card | Label, the number, the split bar and a key with each group's time; facts on the other side |
| Split rows | Name, split bar (its length is the time), time |
| Series list | Name, neutral bar on a track, value |
| Day columns | One per day or week: counted groups stacked, agent runtime striped beside them on the same scale |
| Your day | One column per hour, from the first counted hour to the last (at least six). A column's height is its counted minutes and the faint track behind it is the whole hour. One solid orange: no kinds, no agent, no stripes. Counted intervals are split at the hour, so the columns add up to the counted total. The line above reads an hour on hover, tap or focus (arrow keys move) |
| Page heading | A mono line (date or range) over a quiet title; status on the right |
| States | Loading: flat blocks in the page's shape. Empty: title, a sentence, the next action. Error: a card saying what failed, with "Try again" |

## The dashboard (`/app/`)

A sidebar docked to the left edge (a drawer on narrow windows) holds Today, Insights, Projects, Computers and
Leaderboard, then Settings and Docs. Insights holds Trends, Habits, Languages & tools, Prompts and AI usage. On a wide window
there is no top bar: each page has its own heading.

**Keys** (`app/Keys.tsx`, rules in `shortcuts.ts`): Ctrl/Cmd+K opens a palette of pages and actions, G then a letter
opens a page, ? lists them. Never while in a field or dialog. The single-key ones can be switched off in that list.

**Settings** opens with sample data at `?demo=1` (`settings-sample.ts`, `?demo=empty` for an empty account) and sends
nothing there. Webhooks, API tokens and the account log are sections of it; a new secret or token is shown once.

### Today and the exact timeline

Today: the hero card for today (agent runtime marked "not added", the usual same weekday, last seven days, days in a
row), your day by the hour, then Projects beside "What it was". The columns present only `today_spans`; agent runtime
is the one figure on the hero card.

"Exact timeline and evidence" opens the precise view: intervals on one local clock in lanes for human work, AI-assisted
human work and hatched agent runtime, each with its own marker shape. AI-assisted segments use agent-linked credit
classes, not overlap with agent runtime. Only the server's credited time contributes to the total; agent runtime can
overlap either work lane and never adds to it. The timeline opens around counted work and agent runs; Full day includes
the edges. Select by hover, tap or keyboard to see a minute-level range, actual reported duration and known overlap.
Nearby intervals in the same lane may share one bar at the current zoom without filling gaps in the totals. Show
tracking evidence restores individual segments, exact timestamps, raw input and uncredited input. Missing timestamps are
indicated rather than rendered as zero work.

### Pages

- **Recap** (`/app/recap/`, beside Week) is a month or a year. "Save picture" draws a PNG on a canvas in the browser,
  always in the light colours, with the mark from `brand/parallax-mark.svg`. Project names are off unless ticked, and
  hidden projects are never offered.
- **Habits** also has the longest focus stretches in the range, and levels with dated milestones over all time. They are
  plain lists, with no badges or celebration.
- **Goals** (on Today) are daily, weekly or monthly. History is behind a button: one square a past period, with a sign
  for reached, missed and day off, so colour is not the only mark.
- **Leaderboard** has today, 7 days and the month, a language for the last two, and a search by name that shows true
  ranks.
- **Friend boards** (`/app/boards/`) are the second tab of Leaderboard. An invite page says what members will see before
  anyone joins. Removing, renewing, leaving and deleting ask once more in place.
- **AI usage** (`AiUsageView.tsx`) has the date range but no filters. Costs are labelled estimates at public list
  prices. A model without a price says "No price", never $0. Cache reads are numbers and a view of their own on the
  per-day chart, because on one scale they flatten everything else.
- **The analytics pages** share a date range and filters for project, language, editor and system, kept in the address.
  The range's arrows move by its own length and are kept as a custom range.
- **Filters take several choices** (`ui/MultiSelect.tsx`: a Radix Popover with a search box, real checkbox rows and
  Clear). Choices inside one filter are OR, between filters AND, and none ticked means All. The address repeats the
  parameter (`project=a&project=b`); `project=` is the value "no project", and an old single-value link still works.
- **Against the period before** (Trends) sets counted time beside the same number of days just before, per project, as
  the desktop app does. If history doesn't reach back that far it compares the last 7 days with the 7 before, says so,
  or shows nothing to compare. The line under the total only ever compares the whole range.
- **Weeks by project** (Trends) stacks counted time per Monday-start week for the five projects with the most counted
  time, and the rest as grey "Other". Colours come from `colourMap` over the whole history (`CATEGORY` in
  `analytics.ts`); they only tell names apart, and grey here does not mean the agent. It says when the first or last week
  is only partly in the range.
- **When you work** (Habits) is Bklit's heatmap with the hours as columns and weekdays Monday to Sunday as rows. Where 24
  columns would make cells under 16px, each column is two hours and the card says so. Hours are in the user's timezone.
- With detailed history, the activity calendar is Bklit's heatmap, with Sunday-first weeks. It follows the filters but
  not the date range, shows the last 12 months or only the newest weeks where cells would get too small, and says which
  date it starts on. Without detailed history, it shows a strip for the most recent 30 days of daily totals.
- **Counted and agent time are never added.** Shares are of counted time only.
- **Not reported is not zero.** A figure the server does not send says "Not reported".
- The server does not send `together_s` for daily totals, so there is no chart splitting a day into "you", "both" and
  "agent only".

## Rules for copy

1. Every claim matches something the code does today, or it is labelled prototype or planned.
2. The home page's day graph and figures are a made-up day (`src/lib/example-day.ts`) and say so beside the figures and
   under the graph. The "How it counts" drawing is an example and says so; keep it true to `docs/counting-rule.md`.
   Signed-in `?demo=1` views use `src/app/sample.ts` and show the Sample data
   banner; keep invented dashboard values in that file.
3. No install command or download button until there is something to install.
4. Do not reuse another product's headlines or product rules.

## Data

`src/lib/example-day.ts` is the home page's example: counted minutes per clock hour and one agent figure. It is invented.

`src/data/day.json` holds one real day as totals, the `rule` used for its counted total, 10-minute bins, and the two
views as minutes per half hour. It has no project names, clock times or text. Only the previous home page, on the
development-only `/hero-preview/` routes, draws it.

To regenerate it, run this on a copy of the log folder:

    python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN

"Nothing in the log" is computed by that script (more than 5 minutes with no event). The tracker does not report it.
