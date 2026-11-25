# Parallax site: design system

One system for the public pages (`/`) and the product app (`/app`). Source of truth: `src/styles/tokens.css`.
Nothing else in the site hard-codes a colour, size or space. The Tailwind layer (`src/styles/app.css`) only renames tokens.

## The idea

Two views of the same hour. The machine's view is a **cyan ink**. The person's view is a **magenta ink**.

- **Light theme = print.** Inks multiply on paper. Where the views agree they overprint to a deep blue.
- **Dark theme = light.** The views add. Where they agree they make white.

The hero draws the word twice, once per view. Moving the pointer near the word changes the viewpoint and the two copies split. Click snaps them into register.

## Rules

1. **Colour means a view or an action.** Cyan: machine. Magenta: person. Red: the one action colour (buttons). Everything else is ink, paper or grey. No decorative colour, no gradients, no glow, no shadows.
2. **Real data only.** Every number and chart on the site comes from a real log. Charts use step lines for binned counts. Unknown time is its own mark (hatching) and is never counted.
3. **Hard edges.** Radius 2px, 1px hairlines.
4. **Left-aligned reading.** The hero copy aligns to the word's left edge. Text blocks stay under 60 characters wide.
5. **Mono is for data.** Geist Mono is for numbers, tiny labels and the nav. Sentences are Geist.

## Type

| Role | Face | Size |
|---|---|---|
| Hero word | Archivo Black (drawn from characters on a canvas) | fits 80% of width, max 1040px |
| Headings, body, buttons | Geist 400/500 | 16 / 18 body, 28 to 40 headings |
| Numbers, labels, nav | Geist Mono 400/500 | 12 labels, 30 to 52 ledger numbers |

All fonts are self-hosted from npm (`@fontsource/*`). Arial Black is only a fallback. It is installed on Windows, not on Mac or Linux.

## Tokens (see tokens.css)

- Colour: `--bg --surface --fg --fg-muted --fg-subtle --line --line-strong --view-machine --view-person --view-agree --accent --accent-hi --focus --hatch`. Light and dark values for each.
- Space: 4, 8, 12, 16, 24, 32, 48, 72, 96.
- Layout: `--w-content: 1040px`, `--w-hero: 1040px`, `--gutter: 28px`.
- Theme: `data-theme="light|dark"` on `<html>`, set before first paint, stored in `localStorage` (`parallax-theme`), follows the system until the visitor chooses.

## Components

- **Button** (`.btn`, `.btn.ghost`): 184px by 46px, one filled red, one outlined. Same width. On phones they split the row.
- **Link** (`.link`): small mono text, used in the bar and the theme toggle.
- **Ledger** (`.ledger`): three numbers separated by hairlines. Colour of the number says which view it counts.
- **Rows** (`.row`): label left, text right, hairline between.
- **Session strip** (`SessionStrip.astro`): static SVG drawn at build time from the data. No script.
- **Charts in the app**: Bklit components, coloured only through the tokens.

## What made it read as AI (and what changed)

| Tell | Change |
|---|---|
| Neon cyan and magenta on blue-black, with a starfield | Print inks on paper by default, warm ink-black in dark, stars removed |
| Centred hero: giant word, centred tagline, two buttons | Copy and buttons left-aligned to the word, word narrower (max 1040px) |
| Mono for everything, including the sentence tagline | Sentences in Geist, mono only for data and labels |
| Stretched 1180px columns and loose gaps | 1040px column, spacing from the scale |
| Text-only sections with a three-up stat row | A real session timeline above the numbers |
| Gray-on-dark body text with low contrast | Muted text raised to AA contrast in both themes |

Still open: the product has no screenshot yet, the hero has no second visual moment, and `/app` has a chart sizing glitch (the card is shorter than the plot).
