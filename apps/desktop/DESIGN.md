# Parallax desktop: design

Soft, rounded and quiet. The shell takes its structure from the app screens of Hack Club's Orchard
(orchard.hackclub.com): a warm canvas, white rounded cards, pill buttons. Learn the system only;
their logo, fonts, colours, copy and name are not ours. Behaviour, IPC and data seams are in `CONTRACT.md`.

## The system

- **Canvas and cards.** The window is `--canvas`; cards are `--bg` with a 1 px `--line` border and a 16 px radius. The
  sidebar is `--bg` too, but it is part of the window frame, not a card.
- **Not everything is a card.** A card (`.box`) holds a chart, a table or a form. Page titles, headline numbers, filters,
  notes and explanations sit straight on the canvas.
- **Rounded.** Cards 16 px, controls 10 px, bars 5 px, buttons and toggles are pills.
- **Current page** in the sidebar: orange tint with `--accent-text`.
- **Seen twice.** A parallax is one thing seen from two places. The signature chart (`lib/charts/Mirror.svelte`) draws
  counted time above a centre line and agent runtime below it, on the same scale, so they can be compared and are never
  stacked or added. It is used on Today (by hour, last seven days) and on a project (last 30 days).

## Tokens

Defined in `src/app.css`; components only use them.

- **Accent = logo orange** (`--accent #d9702f`, dark `#e8854a`): counted time, primary action, focus. Text on it is
  `--accent-ink` (near black). Orange text on the page uses `--accent-text`.
- **Ink** (`--ink #17191d`, the logo's ink): text and your own effort.
- **Hatched grey** (`--hatch` over `--faint`): agent runtime. Never a colour, never credit.
- `--ok`, `--off`, `--warn`: small dots and words only. No gradients, glow or coloured shadows.
- Type: Geist for everything, Geist Mono for ids, paths and versions. Weights 400/500/600. Figures are tabular.
- Spacing from the `--s-*` scale. Motion 90–150 ms on feedback only, none under `prefers-reduced-motion`.

## Layout

- Frameless window with its own thin title bar. The window itself never scrolls; the content column does, and is
  positioned so hidden text cannot stretch the document.
- Docked left sidebar, full window height with a line on its right: logo and name, nav items with icon and label,
  account at the bottom. Its empty areas drag the window. The title bar covers the content column only.
  `Ctrl`/`Cmd` + `1`–`9` opens the pages in sidebar order.
- Content: one centred column, max 1040 px. Sample data is one quiet line under the title.
- Tray window 360 × 460: one dark `--field` panel with status and today's time, plain buttons below.

## Components

- Buttons: primary = accent fill, secondary = `--surface` fill, ghost = text only. No borders except the focus ring
  (2 px `--accent`, 2 px offset).
- Status: a dot and a word. No bordered capsules.
- Tables: hairline row separators, right-aligned tabular numbers, row hover `--surface`.
- Charts: flat fills, print the numbers, give a keyboard reading and a table alternative. Counted and agent time are
  never summed, and "Agent only" is not part of the credited bar.
- Overlays: `--shadow-pop` is the only raised shadow; dialogs, toasts, the command palette and filter menus use it.
- Copy: short and plain. No claim of success that did not happen.

## Done when

`npm run check` has 0 errors and 0 warnings, `npm run build` passes, the changed pages are looked at in light and dark,
text contrast is at least 4.5:1, focus is visible and reduced motion is respected.
