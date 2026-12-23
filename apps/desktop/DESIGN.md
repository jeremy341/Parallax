# Parallax desktop: design

Soft, rounded and quiet. The shell takes its structure from the app screens of Hack Club's Orchard
(orchard.hackclub.com): a warm canvas, white rounded cards, pill buttons. Learn the system only;
their logo, fonts, colours, copy and name are not ours. Behaviour, IPC and data seams are in `CONTRACT.md`.

## The system

- **Canvas and cards.** The window is `--canvas`; cards are `--bg` with a 1 px `--line` border and a 14 px radius. The
  sidebar is `--bg` too, but it is part of the window frame, not a card.
- **Everything sits in a box.** Charts, tables, forms, filters and each headline number have their own `.box`. A box's
  title is a header strip with a rule under it; a chart's table toggle is a footer strip. Only the page title sits on the
  canvas, closed off by a rule. Related boxes sit two to a row where the window allows.
- **Rounded.** Cards 14 px, controls 10 px, bars 5 px (top corners only on upright bars), buttons and toggles are pills.
- **Current page** in the sidebar: orange tint with `--accent-text`.
- **Seen twice.** A parallax is one thing seen from two places. The signature chart (`lib/charts/Mirror.svelte`) draws
  counted time above a centre line and agent runtime below it, on the same scale, so they can be compared and are never
  stacked or added. It is used on Today (by hour, last seven days), Trends and a project (last 30 days).

## Tokens

Defined in `src/app.css`; components only use them.

- **Accent = logo orange** (`--accent #d9702f`, dark `#e8854a`): counted time, primary action, focus. Text on it is
  `--accent-ink` (near black). Orange text on the page uses `--accent-text`.
- **Ink** (`--ink #17191d`, the logo's ink): text and your own effort.
- **Hatched grey** (`--hatch-fill`, lines of `--hatch` over `--faint`): agent runtime. Never a colour, never credit.
  The lines, not the pale ground, carry the 3:1 contrast, so do not lighten `--hatch`.
- **Deeper orange** (`--accent-deep`): the AI-assisted lane of the timeline, which is counted time.
- `--ok`, `--off`, `--warn`: dots, words and the tinted circle behind an error icon. No decorative gradients, glow or
  coloured shadows.
- Type: Geist for everything, Geist Mono for ids, paths and versions. Weights 400/500/600. Figures are tabular.
  Page title `--text-title` (32), card and chart titles `--text-card` (15), body 14, captions 12–13.
- Spacing from the `--s-*` scale. Page column `--page-w`, its side padding `--page-pad` (40, 24 under 900 px).
- Motion 90–150 ms on feedback only, none under `prefers-reduced-motion`. The busy ring in a button is the one loop.

## Layout

- Frameless window with its own thin title bar. The window itself never scrolls; the content column does, and is
  positioned so hidden text cannot stretch the document.
- Docked left sidebar, full window height with a line on its right: logo and name, nav items with icon and label,
  account at the bottom. A rule separates your time (Today to Prompts) from this computer and the app. Under 900 px it
  is icons only, and a problem shows as a red dot on the avatar. Its empty areas drag the window. The title bar covers
  the content column only; a hairline appears under it (or under the notices) once the content scrolls.
  `Ctrl`/`Cmd` + `1`–`9` opens the pages in sidebar order, `Ctrl`/`Cmd` + `K` the command palette.
- Content: one centred column, max 1040 px. Sample data is one quiet line under the title.
- Tray window 360 × 460: one dark `--field` panel with status and today's time, plain buttons below.

## Components

- Buttons: primary = accent fill, ghost = text only. Secondary buttons and selects share one recipe (`--control-bg`,
  1 px `--control-line`, `--control-hover`), because a `--surface` fill alone disappears on the canvas. Focus is a 2 px
  `--accent` ring, 2 px offset.
- Status: a dot and a word. No bordered capsules.
- Loading: skeleton blocks in the shape of the page. Empty: title, one sentence, the next action. Error: a card with
  what happened and "Try again" when trying again can help.
- Tables: hairline row separators, right-aligned tabular numbers, row hover `--surface`.
- Charts: flat fills, print the numbers or label the scale, give a keyboard reading and a table alternative ("Show
  these numbers as a table"). Counted and agent time are never summed, and "Agent only" is not part of the credited bar.
  Agent runtime is hatched in every chart. Narrow cards reflow (container queries) instead of shrinking the bars.
- Overlays: `--shadow-pop` is the only raised shadow; dialogs, toasts and the command palette use it, with a
  `--line-strong` hairline so they stay visible in dark.
- Copy: short and plain. No claim of success that did not happen.

## Done when

`npm run check` has 0 errors and 0 warnings, `npm run build` passes, the changed pages are looked at in light and dark,
text contrast is at least 4.5:1, focus is visible and reduced motion is respected.
