# Parallax site

A landing page, the docs, public profiles, and the signed-in pages under `/app/` (`src/app/`, in progress).

The look: a warm light canvas, white rounded cards, the logo's orange as the one accent, grey hatching for agent
runtime, and Geist. It follows the system's light or dark setting. There is no theme switch.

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
  because Bklit uses `--muted` for a surface. The exceptions are the mirror chart (plain elements, as in the app), the
  home page's figures, and in the app Today's hour chart (`today/HourChart.tsx`) and the leaderboard's top three.

## Docs

`/docs/` is [Astro Starlight](https://starlight.astro.build/), which Orchard's docs also use. Pages are Markdown files in
`src/content/docs/docs/`; the sidebar is in `astro.config.mjs`. The theme is `src/styles/docs.css`, and our versions of
the header, sidebar, site title and page title are in `src/components/docs/`. The docs home is `src/pages/docs/index.astro`.
They are modelled on Orchard's docs layout. The code is our own. Code blocks use `github-light` or `github-dark` with the
system setting. The rules for copy below apply to the docs too.

## The home page

`src/pages/index.astro` renders `src/components/home/`. In order: an orange hero, "How it works", one real day seen
twice, what goes in the log, questions, and install and sign-in. `Homepage.astro` and its sections are the previous
page, kept for the development-only `/hero-preview/` routes.

Below the hero, each section is one flat field with one headline, at most one short line, and something to do, joined
by dithered pixel edges (`PixelEdge.tsx`, styles in `sections.css`, behaviour in `landing/sections.ts`). Keep the words
few: detail waits for hover, focus, a tap, a disclosure or the docs.

| Section | Field | What the visitor does |
| --- | --- | --- |
| How an hour gets counted | canvas | Repaints a made-up hour in five-minute blocks and switches the agent on and off; picks an agent by name |
| One day, seen twice | dark in both themes | Drags the real day's two views apart and together, and reads any half hour |
| What it writes down | card | Types in a box and sees which seconds would be logged, never the words |
| Questions | canvas | Opens the large questions |
| End and footer | the hero's orange | Turns the pixel wordmark with the pointer or arrow keys |

Every control works with mouse, touch and keyboard. The HTML alone is a complete, correct picture, and nothing moves
by itself under reduced motion. The log demo never reads the box's text, and sends and stores nothing.

**Hero:** one flat field of the logo's orange in both themes (`hero.css`). Headline, one line, the install command (the
same as `docs/install.md`), and the logo drawn huge in big pixels with an ordered dither (`landing/dither.ts`, a small
2D canvas, no 3D library). The logo is four slabs with its two rows at different depths, so moving the pointer or
scrolling shifts one view against the other. The pointer stirs the field, a click sends a ring through it, and the
bottom edge is a dithered wave. Reduced motion gets one still frame. Without scripts, the flat logo and a static edge show.
White is for large type on the orange; small type is ink.

## References

[Orchard](https://orchard.hackclub.com/) for the warm canvas, rounded cards and pill buttons, and on the home page the
solid-colour hero, the install command in it, the oversized mark running off one side, the pill over its bottom edge
and a different flat field for each section. Layout patterns are borrowed. Their art, mascots, copy and branding are not.

## Personality: the parallax

**Two views of the same thing.** It lives in the hero mark, so that it stays special. Do not add the effect to buttons,
lists, progress bars or other sections. No mascot.

The two views are drawn again under "One day, seen twice." (`home/DayTwice.tsx`): you grow up from the clock, the
agent grows down, never added. Each column is a half hour and each slice about a minute. The part of your time during
which the agent ran too is dithered orange and deep orange. A handle lays the agent's view over yours (overlapped,
never stacked). Hover, drag or the arrow keys read one half hour.

## System

- **Grounds:** one `--canvas` for the whole page. The home page is the exception: each of its sections is a flat field.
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
  On the home page a square or slice may be drawn only if it stands for a real or clearly illustrative unit of time.
- **Type:** Geist for app text, heavy (800) and tightly tracked for page titles and headline figures; Geist Mono for
  data and commands.
- **Shape:** controls 10 px, cards 16 px, buttons and filters are pills.
- **Motion:** on the home page, the hero's canvas and the answers to what the visitor does. It stops off screen and
  under reduced motion.

## The dashboard (`/app/`)

A sidebar docked to the left edge (a drawer on narrow windows) holds Today, Insights, Projects, Computers and
Leaderboard, then Settings and Docs. Insights holds Trends, Habits, Languages & tools and Prompts. On a wide window
there is no top bar: each page has its own heading.

### Counted time and exact timeline (Today)

Today opens on the orange field: the date, the counted total, agent runtime marked "not added" with the time both
overlapped, the streak and usual-day pills, and the hour chart. A horizontal stacked bar of the credited categories
follows. Category durations are visible below the bar; hovering, tapping or focusing a category shows what it includes. Agent runtime is separate
and is never a share of the credited bar. The bar does not show gaps or unobserved time.

The activity timeline groups precise intervals on one local clock: orange Human work, deeper orange AI-assisted human
work, and hatched grey Agent runtime. Each lane also has its own marker shape. AI-assisted segments use agent-linked
credit classes, not overlap with agent runtime. Only the server's credited time contributes to the total; agent runtime
can overlap either work lane and never adds to it. The timeline opens around counted work and agent runs; Full day
includes the edges. Select by hover, tap or keyboard to see a minute-level range, actual reported duration and known
overlap. Nearby intervals in the same lane may share one bar at the current zoom without filling gaps in the totals.
Show tracking evidence restores individual segments, exact timestamps, raw input and uncredited input. Missing
timestamps are indicated rather than rendered as zero work.

The hour chart (`today/HourChart.tsx`) has counted time growing up in paper bars and agent runtime growing down,
hatched: two views on one clock, never stacked or totalled. Point at it, or focus it and use the arrow keys, to read one
hour. It only presents `today_spans` and `today_detail.agent`, and is not drawn when nothing has a time.

### Shared look

The app carries the home page's identity into a page used every day: one bold moment, then quiet surfaces that are easy
to read. **Another client (the desktop app) can copy from this table.**

| Pattern | Rule | Where |
| --- | --- | --- |
| Hero tokens | `--hero` #d9702f, `--hero-deep` #8f4312, `--hero-ink` #111111, `--hero-paper` #fffaf6; the same in light and dark. Paper is for large type only, small type is ink | `styles/tokens.css` |
| Orange hero | At most one per page: Today, a project, the leaderboard, the profile, and a page that cannot load. Flat fill, rounded top, a pixel edge into the canvas | `PageHero`, `ui/hero.css` |
| Page heading | Every other page: the same heavy type on the canvas, clamp(34px, 4.4vw, 52px), 800, -.045em | `PageHead` |
| Dither | 8×8 Bayer. A pixel edge under a hero and over an empty state, a checkerboard on skeletons and nav hover. Never behind text being read | `ui/dither.tsx` |
| Pointer field | Behind a hero only: the pointer stirs it, a press sends a ring. Stops when nothing moves; off for touch and reduced motion | `DitherField` |
| Large logo | Must read as the logo (`brand/parallax-mark.svg`): small ink block, gap, long bar; long bar, gap, fainter small block. Long bars aligned, real proportions (bars 24×13, blocks 12×13, gap 2, row gap 6), whole mark visible, solid faces, dither only on the extrusion, a slight tilt at most. The home hero keeps its own drawing | `HeroMark` |
| Slabs | Solid blocks with a deep-orange (or darker own colour) side: bars, the current nav row, the one featured tile, the avatar | `.ui-slab`, `.ui-tile-feature` |
| Stat tiles | Open on the canvas under a 6px rule: ink, orange for counted, hatched for agent. One per row may be a solid orange slab | `ui/StatTile.tsx` |
| Choices | The chosen segment or tab is ink with canvas text, over a 2px ink rule for page tabs. On orange, the chosen one is paper | `SegmentedControl`, `.hero-switch` |
| Buttons | Pills, 700. On orange: ink first, paper second | `.ui-btn`, `.hero-btn` |
| Tables | 2px ink rule under the head, accent-tint row hover, no zebra | `.ui-table` |
| Donuts | Slice and legend row light up together | `ui/DonutShare.tsx` |

Motion: bars grow from their baseline once (300 to 450ms, `cubic-bezier(.23, 1, .32, 1)`), a press scales to .97, the
drawer slides in 260ms. Under reduced motion nothing slides or grows (popovers only fade). Under forced colours the field and edges are removed and
slabs keep a border or system fill.

### The three-category summaries

The landing page uses the two-view `Mirror` chart. The three-category Bklit bars belong to the dashboard's “Day by day”
and “Week by week” views. Bottom to top:

| Category | Meaning | Colour | Counts? |
|---|---|---|---|
| You, no agent | counted while no agent turn was running | orange (`--you`) | yes |
| You, agent running | counted while an agent turn was running | deep orange (`--accent-deep`) | yes |
| Agent only | an agent turn ran and none of that time was counted for you | hatched grey | no |

- Counted = the first two. Agent ran = the last two. The three are never totalled.
- Deep orange only means the two happened at the same time. Never call it "worked with the agent".
- The legend is grouped "Counts" and "Doesn't count", with totals. Pressing an item shows only that category.
- Input that was not counted is not a category. Today may mention it in a note under the graph, when reported.
- If the split is not reported, the dashboard's day charts show counted time and agent runtime side by side. `together_s`
  is not sent for historic daily totals yet. The landing page's `Mirror` chart is separate from this fallback.

### Pages

- **The other analytics pages** share a date range and filters for project, language, editor and system, kept in the address.
  The range's arrows move by its own length and are kept as a custom range.
- **Filters take several choices** (`ui/MultiSelect.tsx`: a Radix Popover with a search box, real checkbox rows and Clear). Choices
  inside one filter are OR, between filters AND, and none ticked means All. The address repeats the parameter
  (`project=a&project=b`); `project=` is the value "no project", and an old single-value link still works.
- **Weeks by project** (Trends) stacks counted time per Monday-start week for the five projects with the most counted time,
  and the rest as grey "Other". Colours come from `colourMap` over the whole history: the first eight names keep a stable colour;
  later names can use an unused colour from the visible set. It says when the first or last week is only partly in the range.
- **When you work** (Habits) is Bklit's heatmap with the hours as columns and weekdays Monday to Sunday as rows. Its date axis and
  ghost cells are not used (the dates in it are placeholders). Where 24 columns would make cells under 16px, each column is two hours
  and the card says so. Hours are in the user's timezone.
- **Compared with a usual weekday** (Today) is two bars on one scale: today so far, and the average of up to 8 previous
  same weekdays in available history, counting zero-time days after the first observed activity. Older servers without detailed
  history use recent daily totals and may provide fewer weeks. It says how many weeks were used, and that today isn't over.
- With detailed history, the activity calendar is Bklit's heatmap, with Sunday-first weeks. It follows the filters but not the
  date range. It shows the last 12 months, or only the newest weeks where cells would get too small, and says which date it starts on.
  Without detailed history, it shows an interactive strip for the most recent 30 days of daily totals.
- **Counted and agent time are never added.** Shares (donuts) are of counted time only.
- **Languages, editors and systems** use their familiar colours (`brand.ts`), in donuts, top cards and language lists.
- **Other donut slices** use the eight `CATEGORY` colours in `analytics.ts` (oranges, greys and browns), with "Other" in
  light grey. Names among the first eight in whole-history order keep their colour when filters change. Later names take an
  unused colour from the visible set, so their colour can change with the filters. These colours only tell names apart: here
  grey does not mean the agent. The calendar stays one orange ramp, because it shows how much.
- **Not reported is not zero.** A figure the server does not send says "Not reported".
- Standard analytics cards and notices have no coloured edges or warning notices. The Review audit notice and Settings danger
  section use semantic accents. A small colour square beside a label says which side a number belongs to.

### Parts and measures

The geometry follows Orchard's dashboard, in our colours. Tokens are in `src/styles/tokens.css`, part styles in
`src/app/app-ui.css`, under `.app-ui` (the Shell root, and portalled popovers) or `ui-` classes. They must not change the
landing page or docs. The parts are in `src/app/ui/`: Widget, StatTile, Button, MultiSelect and DateRange (Radix),
SegmentedControl, DataTable, EmptyState and Skeleton.

| | |
|---|---|
| Radius | control 10, card and widget 16, buttons and filters pill |
| Height | control 32 (28, 40), nav row 36, table row 44 (dense 36), table header 36. At least 40 for controls on touch and phones |
| Spacing | base widget padding `clamp(18px, 2vw, 24px)` and gap 20; Settings and Review override it; popover padding 6; page gaps vary by view |
| Fills | mixes of `--ink` into the surface, so they work in light and dark |
| Type | page title 800, widget title 18/23 750, body 14/20 450, labels 550, caption 12/16, tile figure clamp(27px, 7.6vw, 34px) 800 tabular |
| Motion | popover in 250ms, out 110ms; button press scales to .97; see "Shared look". Reduced motion: popovers only fade |
| Focus | 2px visible outline; standard controls use the accent, with ink outlines on selected Settings controls |

The home page's “One day, seen twice” chart uses aggregate data from
`src/data/day.json`.

## Rules for copy

1. Every claim matches something the code does today, or it is labelled prototype or planned.
2. Numbers in the one-day chart come from `src/data/day.json` or a real log line. The only made-up figures on the home
   page are in "How an hour gets counted", which says it is made up; keep it true to `docs/counting-rule.md`, including
   the ten minutes one prompt and the twenty minutes one reply can earn.
   Signed-in `?demo=1` views use `src/app/sample.ts` and show the Sample data
   banner; keep invented dashboard values in that file.
3. No install command or download button until there is something to install.
4. Do not reuse another product's headlines or product rules.

## Data

`src/data/day.json` holds one real day as totals, the `rule` used for its counted total, 10-minute bins, and the two views
as minutes per half hour. It has no project names, clock times or text.
The one exception on the page is the sample log line in the privacy section, which shows a real timestamp.

To regenerate it, run this on a copy of the log folder:

    python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN

"Nothing in the log" is computed by that script (more than 5 minutes with no event). The tracker does not report it.
