# Parallax site

A landing page, the docs, and the signed-in pages under `/app/` (`src/app/`, in progress). Dark only. Only the logo and the name carry over from the earlier designs.

## Stack

- **React with Tailwind CSS** for every section (`src/components/*.tsx`). Shared class strings are in `ui.tsx`.
- **Astro** is only the build shell (`src/pages/index.astro`). It writes the page as static HTML. A component ships
  JavaScript only where it has a `client:` directive: the nav, the step player, the giant name and the two charts.
- **One stylesheet,** `src/styles/app.css`: Tailwind, the tokens (exposed as utilities such as `bg-coal` and `text-dim`),
  and the section wave, which needs a mask that utilities can't express.
- **Charts use Bklit UI** (React and d3, source copied into `src/components/charts/` through the `@bklit` registry).
  Add charts with `npx shadcn@latest add @bklit/<name>`; do not hand-draw them. Our grey text token is `--dim`
  because Bklit uses `--muted` for a surface.

## Docs

`/docs/` is [Astro Starlight](https://starlight.astro.build/), which Orchard's docs also use. Pages are Markdown files in
`src/content/docs/docs/`; the sidebar is in `astro.config.mjs`. The theme is `src/styles/docs.css`, and our versions of
the header, sidebar, site title and page title are in `src/components/docs/`. The docs home is `src/pages/docs/index.astro`.
They are modelled on Orchard's docs layout. The code is our own. The rules for copy below apply to the docs too.

## References

| | [Hindsight](https://hindsight.mixidthesilly.dev/) | [Orchard](https://orchard.hackclub.com/) |
|---|---|---|
| Built with | Hand-written static HTML, CSS and JavaScript | SvelteKit, Tailwind CSS 4.3.3 |
| Fonts | Geist, Geist Mono | Plus Jakarta Sans, Space Mono |
| Edge between sections | One smooth inline SVG curve | A 213×35 wave tile, repeated, drifting over 9 s |
| Taken from it | the closing button and giant name | The oversized logo beside the headline, the drifting wave, "Scroll to learn more", the floating section nav, the step player, the bento grid, the bold words in headlines |

Both are hosted behind Cloudflare. Layout patterns are borrowed. Their art, mascots, copy and branding are not.

"What is Parallax?" follows Orchard: three steps beside a screen built from the real dashboard components with the sample
data, labelled as sample. Do not turn it into a sidebar window with one big-number card (that was Hindsight's dashboard)
or into a data report.

## Personality: the parallax

**Two views that line up when you interact.** It appears in two places only, so that it stays special:

- **Hero mark:** the logo, drawn as large as the right side and running off the edge, as Orchard does with its logo. Its two rows slide apart only while the pointer is over the mark.
- **Footer name:** a cyan and a magenta copy that snap into one white word at the pointer's middle, or on a click or tap.

The two-views chart (agent in cyan, you in magenta, with a button that puts both on one chart) sits under "One hour, seen twice." It does not follow the pointer.

Do not add the effect to headings, buttons, lists, progress bars or section edges. The rest of the personality is voice: the hero asks “Did you?”, and “What we can't tell” lists the blind spots. No mascot.

## System

- **Grounds:** `--black` and `--coal` alternate down the page. `Wave.tsx` joins them and takes the neighbour's colour.
- **Surfaces:** `--card`, `--card-2`, hairline `--line`, one soft shadow.
- **Colour:** white is the action, and in the two-views chart it means both. Cyan is the agent, magenta is you (input), and amber
  (`--counted`) is time the rule counted. Outside donuts and the ranked list of kinds, kinds of counted time share amber. The signed-in activity timeline uses pink and cyan to distinguish human and agent signals.
- **Charts:** Bklit components with plain totals, and a hover reading on each. Step curves for binned data. No hatching, no
  decorative pixel grids and no ASCII-style art. A calendar of days is allowed, because every square is a real value.
- **Type:** Plus Jakarta Sans for everything, Geist Mono for data and commands.
- **Shape:** 10 px buttons, 18 px cards.
- **Motion:** waves, the tool marquee, and the step player. All stop under reduced motion.

All tokens are at the top of `src/styles/app.css`.

## The dashboard (`/app/`)

A floating left sidebar (a scrolling row on phones) holds Today, Trends, Projects, Languages & tools, Habits and Computers.

### Counted time and exact timeline (Today)

Today opens on the counted total and a horizontal stacked bar of the credited categories. Category durations are
visible below the bar; hovering, tapping or focusing a category shows what it includes. Agent runtime is separate
and is never a share of the credited bar. The bar does not show gaps or unobserved time.

The activity timeline groups precise intervals on one local clock: pink Human work, amber AI-assisted human work, and
cyan Agent runtime. AI-assisted segments use agent-linked credit classes, not overlap with agent runtime. Only the
server's credited time contributes to the total; agent runtime can overlap either work lane and never adds to it.
The timeline opens around counted work and agent runs; Full day includes the edges. Select by hover, tap or keyboard
to see a minute-level range, actual reported duration and known overlap. Nearby intervals in the same lane may share
one bar at the current zoom without filling gaps in the totals. Show tracking evidence restores individual segments,
exact timestamps, raw input and uncredited input. Missing timestamps are indicated rather than rendered as zero work.

### The three-category summaries

The stacked Bklit bars still appear in the landing page sample and in “Day by day” / “Week by week”. Bottom to top:

| Category | Meaning | Colour | Counts? |
|---|---|---|---|
| You, no agent | counted while no agent turn was running | magenta (`COLOURS.you`) | yes |
| You, agent running | counted while an agent turn was running | white (`--ink`) | yes |
| Agent only | an agent turn ran and none of that time was counted for you | solid cyan mixed 40% into the card | no |

- **In this graph, and in the tiles and legend that go with it, counted time is magenta plus white.** Everywhere else amber
  still means counted: the Counted tile, donuts, the calendar, ranked bars and the other charts of counted time.
- Counted = the first two. Agent ran = the last two. The three are never totalled.
- White here only means the two happened at the same time. Never call it "worked with the agent".
- The legend is grouped "Counts" and "Doesn't count", with totals. Pressing an item shows only that category.
- Input that was not counted is not a category. Today may mention it in a note under the graph, when reported.
- If the split is not reported, the day charts show counted time and agent runtime side by side. `together_s` is not sent
  for historic daily totals yet. The landing page sample uses `DayGraph` without changing its presentation.

### Pages

- **The other analytics pages** share a date range and filters for project, language, editor and system, kept in the address.
  The range's arrows move by its own length and are kept as a custom range.
- **Filters take several choices** (`ui/MultiSelect.tsx`: a Radix Popover with a search box, real checkbox rows and Clear). Choices
  inside one filter are OR, between filters AND, and none ticked means All. The address repeats the parameter
  (`project=a&project=b`); `project=` is the value "no project", and an old single-value link still works.
- **Weeks by project** (Trends) stacks counted time per Monday-start week for the five projects with the most counted time,
  and the rest as grey "Other". Colours come from `colourMap` over the whole history, so a project keeps its donut colour. It says
  when the first or last week is only partly in the range.
- **When you work** (Habits) is Bklit's heatmap with the hours as columns and weekdays Monday to Sunday as rows. Its date axis and
  ghost cells are not used (the dates in it are placeholders). Where 24 columns would make cells under 16px, each column is two hours
  and the card says so. Hours are in the user's timezone.
- **Compared with a usual weekday** (Today) is two bars on one scale: today so far, and the average of the previous 8 same
  weekdays, from the earliest history date on and counting days with none. It says how many weeks were used, and that today isn't over.
- The activity calendar is Bklit's heatmap, with Sunday-first weeks. It follows the filters but not the date range. It shows
  the last 12 months, or only the newest weeks where cells would get too small, and says which date it starts on.
- **Counted and agent time are never added.** Shares (donuts) are of counted time only.
- **Languages, editors and systems** use their familiar colours (`brand.ts`), in donuts, top cards and language lists.
- **Other donut slices** use the eight `CATEGORY` colours in `analytics.ts`, with "Other" in grey. A name keeps its colour
  when filters change, and each kind of counted time has the same colour on Trends. These colours only tell names apart:
  here blue or pink does not mean the agent or you. The calendar stays one amber ramp, because it shows how much.
- **Not reported is not zero.** A figure the server does not send says "Not reported".
- No coloured edges on cards or notices, and no warning notices. A small colour square beside a label says which side it is.

### Parts and measures

The geometry follows Orchard's dashboard, in our colours. Tokens and part styles are in `src/app/app-ui.css`, under
`.app-ui` (the Shell root, and portalled popovers) or `ui-` classes. They must not change the landing page or docs. The
parts are in `src/app/ui/`: Widget, StatTile, Button, MultiSelect and DateRange (Radix), SegmentedControl, DataTable,
EmptyState and Skeleton.

| | |
|---|---|
| Radius | control 10 (9 small, 12 large), card 14, widget 22, popover 18 (items 12), pill 999 |
| Height | control 32 (28, 40), nav row 36, table row 44 (dense 36), table header 36. At least 40 for controls on touch and phones |
| Spacing | widget padding 16 and gap 16, popover padding 6, page gap 12 |
| Fills (white) | control 6%, hover 8%, quiet button 7% (11%), row hover 6%, selected 10% |
| Type | page title 17/22 700, widget title 15/20 550, body 14/20 450, labels 550, caption 12/16, big figure 24 650 tabular |
| Motion | popover in 250ms, out 110ms; button press scales to .96. Reduced motion: opacity only |
| Focus | 2px ink outline, not cyan (cyan means the agent). Controls use a 1px inset ring with a soft glow |

The landing page's sample screen still uses `Panel`, `Figure`, `BarList`, `DaysChart` and `DeviceList`. Change those only
when the landing page should change.

## Rules for copy

1. Every claim matches something the code does today, or it is labelled prototype or planned.
2. Every number comes from `src/data/day.json` or a real log line. The one exception is the screen in "What is Parallax?",
   which uses invented sample data and says so on the screen and under it.
3. No install command or download button until there is something to install.
4. Do not reuse another product's headlines or product rules.

## Data

`src/data/day.json` holds one real day as totals, 10-minute bins, and the two views as minutes per half hour. It has no project names, clock times or text.
The one exception on the page is the sample log line in the privacy section, which shows a real timestamp.

To regenerate it, run this on a copy of the log folder:

    python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN

"Nothing in the log" is computed by that script (more than 5 minutes with no event). The tracker does not report it.
