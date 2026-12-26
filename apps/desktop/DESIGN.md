# Parallax desktop: design

The website's look (`site/DESIGN.md`), made for an app that is open all day: a warm canvas, white square-cut cards, one
flat field of the logo's orange where it matters, heavy tight headlines, hard pixel edges and an ordered dither. The
identity sits in a few places; tables, forms and settings stay quiet and readable. Behaviour, IPC and data seams are in
`CONTRACT.md`.

## The system

- **Canvas and cards.** The page is `--bg` (warm off-white). Cards and the sidebar are `--surface` (white): no border, no
  soft shadow, 6 px corners, 24 px padding, 16 px between cards. A card's title is just its first line: no header strip,
  no rule under it, no footer strip.
- **The orange field.** One flat field of `--hero`, edge to edge, the same in both themes: Today (`lib/pages/today/
  TodayHero.svelte`), the tray while time is being tracked, and the not-found page. It carries the logo in big dithered
  pixels and ends in a dithered edge into the canvas. `--hero-paper` (white) is for large type only; small type is
  `--hero-ink`. No other page gets one: the orange means "today".
- **The dark field.** `.box.ink-field` redefines the tokens for a dark ground in both themes. One per page at most, for
  the chart that is the point of it (Trends day by day, a project's last 30 days). The recorder panel, the indicator and
  toasts use `--field`.
- **Wells.** Inputs, tracks and secondary buttons have no border; they are a fill that steps away from what they sit on:
  white on the canvas, warm grey inside a card. `app.css` sets this with `--well`, `--well-on` (the chosen part) and
  `--control-bg`, per scope, so components use the tokens and never pick a colour for their parent. Overlays that open
  from inside a card take the `.on-page` class.
- **Ink frames.** Segmented controls are a 2 px frame with the chosen part in solid ink. Underline tabs sit on a 2 px ink
  rule with a 5 px orange bar. Filter menus take an ink border and an orange block when pointed at or open.
- **Depth is a hard block.** Overlays (dialogs, popovers, menus, the palette) have a 2 px ink border and an offset block
  shadow. No blur, glow or gradients. The current page in the sidebar is a slab: orange with a deep-orange side.
- **Dark** is the same system: canvas, card and well step up in lightness.
- **Hierarchy.** Page title `--text-title` (40 to 56 px) at 800 with tight tracking; big figures 800; card titles 20 px at
  700; secondary text small and muted. Today's counted total is the biggest type in the app. The page title, filters
  and notices sit on the canvas itself.
- **Fewer lines.** No chart gridlines or dividers that carry no information. Lines that stay: table and list row
  separators, a chart's baseline, time markers, the hairline beside the sidebar.
- **Explanations are asked for.** "How to read this", unit notes and hover hints go behind an info button, not under the
  chart. Sample-data notices, errors, "not reported" and anything that changes what a number means stay visible.
- **Shape.** Cards 6 px, controls 4 px, bars, marks, avatars and the switch square. Buttons are pills.
- **Seen twice.** A parallax is one thing seen from two places. The signature chart (`lib/charts/Mirror.svelte`) draws
  counted time above a centre line and agent runtime below it, on the same scale, so they can be compared and are never
  stacked or added. Its columns are cut into slices of a real unit of time (five hours, one hour or ten minutes, said in
  the info button), and left whole when a slice would be under 6 px. It is used on Today (last seven days), Trends and a
  project (last 30 days).

## The dither (`lib/ui/dither.ts`)

A small 2D canvas with the website's drawing: put `{@attach dither(...)}` on a `<canvas>` inside an element marked
`data-dither-host`, with an empty box marked `data-dither-mark` where the logo goes.

- It only draws while something moves (first appearance, pointer, click ring, the trail dying away). No idle loop.
- The mark is `brand/parallax-mark.svg` seen straight on: solid faces at its exact proportions, the two long bars lined
  up, both gaps open, the lower small block fainter. Only the extrusion behind it is dithered, and it is whole inside its
  box (56 by 36 logo units). Never turn the faces, crop the mark or draw its two rows at different depths.
- The pointer stirs the field and tilts the extrusion a little; a click on empty field sends a ring. Buttons and links keep their click.
- The intro plays once per run of the app. Reduced motion: one still frame, no pointer effect. Forced colours: nothing.
- Text over the field must be above the canvas, and a control next to very large type needs `position: relative;
  z-index: 1`: the letters' own boxes reach past a tight line height and take its clicks.

## Tokens

Defined in `src/app.css`; components only use them. The colours are the website's (`site/src/styles/tokens.css`).

- **Accent = logo orange** (`--accent #d9702f`, dark `#e8854a`): counted time, the primary action and the active item
  (current page, focus ring, a switch that is on), and the orange field. Links are ink and underlined. Text on the
  accent is `--accent-ink` (near black). Orange text uses `--accent-text`.
- **Deep orange** (`--accent-deep #8f4312`, dark `#a9582a`): the side of a raised block, and AI-assisted time in the
  timeline. AI-assisted time is counted time; the lane labels name it, so colour is not the only key.
- **Ink** (`--ink #17191d`, the logo's ink): text, rules and your own effort.
- **Hatched grey** (`--hatch-fill`, lines of `--hatch` over `--faint`): agent runtime. Never a colour, never credit.
  The lines, not the pale ground, carry the 3:1 contrast, so do not lighten `--hatch`.
- **Names in a share or weekly bar:** `--cat-1` (the orange), `--cat-2` to `--cat-5` (black through greys), `--cat-other`.
  The largest item takes the orange (`colourMap` in `lib/data/analytics.ts`). Always with a legend.
- `--ok`, `--off`, `--warn`: square marks, words and the tinted square behind an error icon.
- A `var()` inside a custom property is resolved where the property is declared. `--dither` and `--hatch-fill` set on
  `:root` do not follow a colour overridden further down: redeclare them there, as `.ink-field` does.
- Type: Geist for everything, Geist Mono for ids, paths and versions. Weights 400 to 600 for text, 700 to 800 for titles
  and big figures. Figures are tabular. Body 15, captions 12.5 to 13.
- Spacing from the `--s-*` scale. Page column `--page-w`, its side padding `--page-pad` (40, 24 under 900 px).
- Motion: feedback in `--m-in` (150 ms), out `--m-out` (120), press `--m-press` (90), things that open `--m-pop` (140),
  all on `--ease`. Charts draw in once within half a second and Today fades its cards up once. None under
  `prefers-reduced-motion`. The busy ring in a button is the one loop.
- Card info and table buttons show on hover, keyboard focus or while open, and always on touch screens.

## Layout

- Frameless window with its own thin title bar, laid over the top of the content column so the orange field runs to the
  top of the window. Its buttons are in the field's ink while the field is under them; once the page scrolls, or a
  notice is showing, it is a solid bar. The window itself never scrolls; the content column does, and is positioned so
  hidden text cannot stretch the document.
- Docked left sidebar, full window height with a hairline on its right: logo and name, nav items with icon and label,
  theme switch and account at the bottom. Pointing at a page lays the dither under it. Under 900 px it is icons only,
  and a problem shows as a red mark on the avatar; under 640 and 520 px of height its rows close up. Its empty areas drag
  the window. `Ctrl`/`Cmd` + `1`–`9` opens the pages in sidebar order, `Ctrl`/`Cmd` + `K` the command palette.
- Content: one centred column, max 1040 px. Sample data is one quiet line under the title.
- Tray window 360 × 460: status and today's time on an edge-to-edge field, orange with the logo while tracking, ink when
  paused, off, unreachable or out of date. Plain buttons below.
- Recording indicator 380 × 56: the dark field colour, a square, the time that can be saved and two small buttons. For
  six seconds after a save it says how that went. Red is on, amber is paused or no picture. The same mark is on the
  Recording page, in the sidebar and on the tray icon, always next to a word.

## Components

- Buttons: primary = accent fill, ghost = text only. Secondary buttons and selects are a well with no border. Focus is a
  2 px `--accent` ring, 2 px offset (ink on the orange field).
- Status: a square mark and a word. No bordered capsules.
- Loading: dithered blocks in the shape of the page; Today shows its field at once. Empty: an orange block with the icon,
  title, one sentence, the next action. Error: a framed panel with a red block, what happened and "Try again" when trying
  again can help.
- Tables: hairline row separators, right-aligned tabular numbers, row hover `--hover`.
- Pick the chart by the question: ranked bars to compare names, one stacked bar for a few parts of a total, columns
  for up to a month of days, an area line past that, a running line (`PaceLine`) for today against a usual day, a
  heatmap for when. A ring (`DonutList`) only for four parts or fewer. Light, dark and match-the-system sit in the
  sidebar (`lib/shell/ThemeSwitch.svelte`) and in Settings.
- Charts: flat or dithered fills, square ends, print the numbers or label the scale, give a keyboard reading and a table
  alternative. A card holds one chart frame (`lib/charts/ChartFrame.svelte`): title on the left; on the right its
  controls, the info button and a table button ("Show these numbers as a table", with `aria-expanded`). The table opens
  inside the card. Counted and agent time are never summed, and "Agent only" is not part of the credited bar. Agent
  runtime is hatched in every chart. Narrow cards reflow (container queries) instead of shrinking the bars.
- Copy: short and plain. No claim of success that did not happen.

## Done when

`npm run check` has 0 errors and 0 warnings, `npm run build` passes, the changed pages are looked at in light and dark,
text contrast is at least 4.5:1, focus is visible and reduced motion is respected.
