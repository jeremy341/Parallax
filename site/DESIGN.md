# Parallax site

## Landing page redesign

Provisional direction based on the product brief. Applies to the Astro landing route at `/`. The existing site contract below continues to govern docs and dashboard.

## Purpose

Parallax is a privacy-first activity tracker for people who work with AI tools and delegate tasks to agents. Within the first screen, readers should understand that a person and an agent can be working at the same time. The first interaction should let them inspect that overlap. The primary conversion is the project's verified installation or getting-started flow.

## Directions explored

| Direction | Composition, type, and behavior | Tradeoff |
| --- | --- | --- |
| The activity observatory | A warm, editorial headline sits above an instrument panel. A shared ruler and three textured tracks show simultaneous activity. A scrubber exposes one moment at a time. | Resolves the product's core distinction in a single view. The time scale and detail readout must stay legible on mobile. |
| Registration print | A broadsheet layout opens with huge, type-led headlines and offset fields of ink. Tapping a layer pulls it out of the overprint to reveal a narrative about who did the work. | Strong physical identity. Overprinting hides the precise timing and makes overlap harder to read. |
| The work ledger | An off-center margin index pairs with a tall, monospace-led list of timestamped events. Selecting an event reveals its origin and related work. | Good for auditing individual events. Concurrent work is harder to see in a sequential list. |

Choose the activity observatory provisionally. Geometry, textures, and the moving cursor come from the demo's data. The same marks can carry through to the privacy explanation and wordmark.

## Research ledger

| Source | Observed | Decision |
| --- | --- | --- |
| [Zed](https://zed.dev/) | A working sample of editor content appears immediately. | Put the timeline in the opening composition and use a concrete work session. |
| [Raycast](https://www.raycast.com/) | The page uses the keyboard as a visual explanation for the launcher. | Make the shared time ruler the visual identity and the core demo control. |
| [ActivityWatch](https://activitywatch.net/) | The page names tracking inputs and states where data is stored. | Cite the actual capture fields, storage behavior, and settings using the project’s privacy and event-log docs. |
| [Pentagram's MIT Media Lab identity](https://www.pentagram.com/news/mit-media-lab) | The wordmark and a family of related forms come from the same underlying grid. | Develop a small set of registration marks from timeline geometry. |
| [Bartosz Ciechanowski's Mechanical Watch](https://ciechanow.ski/mechanical-watch/) | Interactive diagrams let readers inspect a mechanism one step at a time. | Tie cursor position directly to activity and explain only the selected moment. |

## Composition and visual system

Start with a compact wordmark and navigation, a left-aligned display headline, and a brief product definition. Follow with the wide timeline, then explain the categories using the same marks. Close with specific privacy details and the existing build-from-source guide. Every section answers a question raised by the preceding section.

Keep the site dark and set the single timeline instrument on warm paper. Preserve the existing two-bar mark, human magenta, and agent cyan. Use amber for assisted human work in this illustration. Use the existing Plus Jakarta Sans for display and body, with Geist Mono for the instrument labels. Use thin rules, alignment, and white space to group information. Avoid decorative cards, glow, stock visuals, and copied interface chrome.

The schematic distinguishes solo human activity, prompting or reviewing, and agent runtime with text, color, and marks. These are example actions. The actual tracker can estimate prompting and reading but cannot infer collaboration from overlap alone. The illustration uses a native HTML ruler with positioned activity bands. Bklit remains the chart system for the dashboard. A single timestamp runs vertically across all three. Use one example whose overlap has an immediate explanation, such as an agent running a test suite while a person edits a file.

## Interaction and responsive behavior

Keep the example visibly labeled. The initial timestamp shows overlap. A native range input supports touch, click and drag, arrow keys, and Home and End. Display the time and active work together. Keep the details panel height stable and the full example usable without any remote request. With JavaScript disabled, preserve the initial moment and its explanation.

At 390px and below, stack hero copy and actions. Preserve the complete time scale within the viewport and shorten the ruler's visible labels while keeping all three named tracks and the full selected time. Allow text to wrap at zoom. Use visible keyboard focus. Use short cursor and control-state transitions. Under reduced motion, render updates immediately. Keep scroll-triggered effects decorative so content stays available when scripts or animation are disabled.

## Acceptance

- Inspect the rendered first viewport and full page at 320, 390, 768, 1024, and 1440 CSS pixels.
- Verify keyboard and pointer scrubbing, an overlap timestamp, a single-category timestamp, an idle timestamp, and reduced motion.
- Check keyboard navigation, focus order, text contrast, layout overflow, and browser errors.
- Verify the build-from-source destination and privacy copy against the repository. Use the project's existing frontend stack and check that the change is limited to the landing page.
- Capture a baseline render, identify an observable design weakness, fix it, and repeat the same view and interaction.

## Render review

The initial desktop and mobile renders showed crowded headings and a dense mobile readout. The revision loosened tracking, simplified the counting headline, and put concurrent activities on separate lines on small screens. The static timeline preserves the initial reading and disables the slider until its script runs.

## Previous landing design and shared site conventions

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
  (`--counted`) is time the rule counted. Outside donuts and the ranked list of kinds, kinds of counted time share amber. The one exception to
  amber is the dashboard's three-category time graph, described under "The dashboard".
- **Charts:** Bklit components with plain totals, and a hover reading on each. Step curves for binned data. No hatching, no
  decorative pixel grids and no ASCII-style art. A calendar of days is allowed, because every square is a real value.
- **Type:** Plus Jakarta Sans for everything, Geist Mono for data and commands.
- **Shape:** 10 px buttons, 18 px cards.
- **Motion:** waves, the tool marquee, and the step player. All stop under reduced motion.

All tokens are at the top of `src/styles/app.css`.

## The dashboard (`/app/`)

A floating left sidebar (a scrolling row on phones) holds Today, Trends, Projects, Languages & tools, Habits and Computers.

### The three-category time graph

One stacked Bklit bar chart, used by Today and by "Day by day" / "Week by week". Bottom to top:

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
- If the split is not reported, Today shows one amber "Counted" series, and the day charts show counted time and agent
  runtime side by side. Both say why. `together_s` is not sent by the server yet.
- Today's bars are 15 minutes (30 under 640px). The landing page's sample screen uses a shorter version (`DayGraph`).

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
