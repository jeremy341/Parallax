# Parallax site

One page, dark only. Only the logo and the name carry over from the earlier designs.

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
| Taken from it | Product cards in the hero, the dashboard window, the closing button and giant name | The drifting wave, "Scroll to learn more", the floating section nav, the step player, the bento grid, the bold words in headlines |

Both are hosted behind Cloudflare. Layout patterns are borrowed. Their art, mascots, copy and branding are not.

## Personality: the parallax

**Two views that line up when you interact.** It appears in two places only, so that it stays special:

- **Hero graph:** the agent's view in cyan and yours in magenta. Split, they are two charts on one shared scale, and the pointer nudges them apart. The button puts both on one chart, with their shared time in white.
- **Footer name:** a cyan and a magenta copy that snap into one white word at the pointer's middle, or on a click or tap.

Do not add the effect to headings, buttons, lists, progress bars or section edges. The rest of the personality is voice: the hero asks “Did you?”, and “What we can't tell” lists the blind spots. No mascot.

## System

- **Grounds:** `--black` and `--coal` alternate down the page. `Wave.tsx` joins them and takes the neighbour's colour.
- **Surfaces:** `--card`, `--card-2`, hairline `--line`, one soft shadow.
- **Colour:** white is the action, and in the hero graph it means both. Cyan is the machine's side (agent running, counted time). Magenta is yours (input).
- **Charts:** Bklit components with plain totals. Step curves for binned data. No hatching, pixel grids or ASCII-style art.
- **Type:** Plus Jakarta Sans for everything, Geist Mono for data and commands.
- **Shape:** 10 px buttons, 18 px cards.
- **Motion:** waves, the tool marquee, and the step player. All stop under reduced motion.

All tokens are at the top of `src/styles/app.css`.

## Rules for copy

1. Every claim matches something the code does today, or it is labelled prototype or planned.
2. Every number comes from `src/data/day.json` or a real log line.
3. No install command or download button until there is something to install.
4. Do not reuse another product's headlines or product rules.

## Data

`src/data/day.json` holds one real day as totals, 10-minute bins, and the two views as minutes per half hour. It has no project names, clock times or text.
The one exception on the page is the sample log line in the privacy section, which shows a real timestamp.

To regenerate it, run this on a copy of the log folder:

    python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN

"Nothing in the log" is computed by that script (more than 5 minutes with no event). The tracker does not report it.
