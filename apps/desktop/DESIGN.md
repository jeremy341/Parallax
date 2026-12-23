# Parallax desktop: design

Flat, roomy and quiet: a white page, flat grey cards, one orange accent. The layout discipline is that of a good desktop
time tracker; code, assets, colours and copy are our own. Behaviour, IPC and data seams are in `CONTRACT.md`.

## The system

- **Page and cards.** The page, sidebar and dialogs are `--bg` (white). Cards are `--surface` (light grey): no border, no
  shadow, 16 px radius, 24 px padding, 16 px between cards. A card's title is just its first line: no header strip, no
  rule under it, no footer strip.
- **Wells.** Inputs, tracks, segmented controls and secondary buttons have no border; they are a fill that steps away
  from what they sit on: grey on the white page, white inside a card. `app.css` sets this with `--well`, `--well-on` (the
  chosen part) and `--control-bg`, per scope, so components use the tokens and never pick a colour for their parent.
  Overlays that open from inside a card take the `.on-page` class.
- **Dark** is the same system: page, card and well step up in lightness.
- **Hierarchy.** Page title 40 px medium with tight tracking; card titles 20 px semibold; secondary text small and muted.
  The page title, filters and notices sit on the page itself.
- **Fewer lines.** No chart gridlines or dividers that carry no information. Lines that stay: table and list row
  separators, a chart's baseline, time markers, the one hairline beside the sidebar.
- **Explanations are asked for.** "How to read this", unit notes and hover hints go behind an info button, not under the
  chart. Sample-data notices, errors, "not reported" and anything that changes what a number means stay visible.
- **Rounded.** Cards 16 px, controls 10 px, bars 5 px (top corners only on upright bars), buttons and toggles are pills.
- **Current page** in the sidebar: orange tint with `--accent-text`. The sidebar is otherwise quiet; space, not a rule,
  separates your time (Today to Prompts) from this computer and the app.
- **Seen twice.** A parallax is one thing seen from two places. The signature chart (`lib/charts/Mirror.svelte`) draws
  counted time above a centre line and agent runtime below it, on the same scale, so they can be compared and are never
  stacked or added. It is used on Today (by hour, last seven days), Trends and a project (last 30 days).

## Tokens

Defined in `src/app.css`; components only use them.

- **Accent = logo orange** (`--accent #d9702f`, dark `#e8854a`): counted time, the primary action and the active item
  (current page, focus ring, a switch that is on). Nothing else: links are ink and underlined. Text on the accent is
  `--accent-ink` (near black). Orange text uses `--accent-text`.
- **Ink** (`--ink #17191d`, the logo's ink): text and your own effort.
- **Hatched grey** (`--hatch-fill`, lines of `--hatch` over `--faint`): agent runtime. Never a colour, never credit.
  The lines, not the pale ground, carry the 3:1 contrast, so do not lighten `--hatch`.
- `--accent-deep` is the same orange as the accent: AI-assisted time is counted time, and the lane labels tell them apart.
- **Names in a share or weekly bar:** `--cat-1` (the orange), `--cat-2` to `--cat-5` (black through greys), `--cat-other`.
  The largest item takes the orange (`colourMap` in `lib/data/analytics.ts`). Always with a legend.
- `--ok`, `--off`, `--warn`: dots, words and the tinted circle behind an error icon. No decorative gradients, glow or
  coloured shadows.
- Type: Geist for everything, Geist Mono for ids, paths and versions. Weights 400/500/600. Figures are tabular.
  Page title `--text-title` (40), card and chart titles `--text-card` (20), body 15, captions 12.5–13.
- Spacing from the `--s-*` scale. Page column `--page-w`, its side padding `--page-pad` (40, 24 under 900 px).
- Motion: feedback in `--m-in` (150 ms), out `--m-out` (120), press `--m-press` (90), things that open `--m-pop` (140).
  Charts draw in once within half a second and Today fades its cards up once. None under `prefers-reduced-motion`.
  The busy ring in a button is the one loop.
- Card info and table buttons show on hover, keyboard focus or while open, and always on touch screens.
- Today opens with one dark panel: the counted total and four facts.

## Layout

- Frameless window with its own thin title bar. The window itself never scrolls; the content column does, and is
  positioned so hidden text cannot stretch the document.
- Docked left sidebar, full window height with a hairline on its right: logo and name, nav items with icon and label,
  account at the bottom. Under 900 px it is icons only, and a problem shows as a red dot on the avatar. Its empty areas
  drag the window. The title bar covers the content column only; a hairline appears under it (or under the notices) once
  the content scrolls. `Ctrl`/`Cmd` + `1`–`9` opens the pages in sidebar order, `Ctrl`/`Cmd` + `K` the command palette.
- Content: one centred column, max 1040 px. Sample data is one quiet line under the title.
- Tray window 360 × 460: one dark `--field` panel with status and today's time, plain buttons below.
- Recording indicator 380 × 56: the dark panel colour, a dot, the time that can be saved and two small buttons. For
  six seconds after a save it says how that went. Red is on, amber is paused or no picture. The same dot is on the
  Recording page, in the sidebar and on the tray icon, always next to a word.

## Components

- Buttons: primary = accent fill, ghost = text only. Secondary buttons and selects are a well with no border. Focus is a
  2 px `--accent` ring, 2 px offset.
- Status: a dot and a word. No bordered capsules.
- Loading: skeleton blocks in the shape of the page. Empty: title, one sentence, the next action. Error: a flat panel
  with what happened and "Try again" when trying again can help.
- Tables: hairline row separators, right-aligned tabular numbers, row hover `--hover`.
- Pick the chart by the question: ranked bars to compare names, one stacked bar for a few parts of a total, columns
  for up to a month of days, an area line past that, a running line (`PaceLine`) for today against a usual day, a
  heatmap for when. A ring (`DonutList`) only for four parts or fewer. Light, dark and match-the-system sit in the
  sidebar (`lib/shell/ThemeSwitch.svelte`) and in Settings.
- Charts: flat fills, print the numbers or label the scale, give a keyboard reading and a table alternative. A card holds
  one chart frame (`lib/charts/ChartFrame.svelte`): title on the left; on the right its controls, the info button and a
  table button ("Show these numbers as a table", with `aria-expanded`). The table opens inside the card. Counted and
  agent time are never summed, and "Agent only" is not part of the credited bar. Agent runtime is hatched in every chart.
  Narrow cards reflow (container queries) instead of shrinking the bars.
- Overlays: `--shadow-pop` is the only raised shadow; dialogs, popovers, toasts and the command palette use it, with a
  `--line-strong` hairline so they stay visible in dark.
- Copy: short and plain. No claim of success that did not happen.

## Done when

`npm run check` has 0 errors and 0 warnings, `npm run build` passes, the changed pages are looked at in light and dark,
text contrast is at least 4.5:1, focus is visible and reduced motion is respected.
