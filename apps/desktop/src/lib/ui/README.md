# `$lib/ui` primitives

Import everything from `$lib/ui`. Hand-built Svelte 5 (runes). Tokens live in `src/app.css`. Do not edit this folder from a page
folder; if something is missing, build a local component in your own folder.

Direction: the calm system (see `apps/desktop/DESIGN.md`, binding), shared with the signed-in website. Neutral
canvas, flat rounded cards on `--surface` with no border or shadow; only overlays cast `--shadow-pop`. Colour is only for
data: the split tokens (`--edit`, `--write`, `--read`, `--term`, `--gap`, `--other`) and the accent for the primary action. Agent
runtime is striped (`.hatched` or `background: var(--hatch-fill)`) and never added to counted time. Controls and tracks
use `--well`, `--well-on` and `--control-bg`. Icons are Lucide (2 px, `currentColor`). Numbers use `.num`; dates and
small numbers use `.mono`. The first-run screens keep the older bold look under `[data-look='bold']`.
The split bar, day strip, facts and lists shared by the pages live in `$lib/calm`.
Theme: `import { theme } from '$lib/theme.svelte'`; `theme.mode` ('system'|'light'|'dark'), `theme.resolved`, `theme.setMode(m)`.

```ts
         InfoButton, EmptyState, ErrorState, PageHeader, Icon, toast,
         formatDuration, splitDuration, formatClock, formatUntil, formatAgo } from '$lib/ui';
import type { IconName } from '$lib/ui';
```

| Component | Props (all optional unless marked **req**) | Notes |
|---|---|---|
| `Button` | `variant: 'primary'\|'secondary'(default)\|'ghost'\|'danger'`, `size: 'sm'\|'md'`, `icon`, `iconEnd` (IconName), `href`, `type`, `disabled`, `loading`, `block`, `onclick`, `children` **req** | `href` renders `<a>` (internal paths). For external links use `onclick` + `openExternal` from `$lib/ipc`. |
| `IconButton` | `icon` **req**, `label` **req** (aria-label + tooltip), `tooltip` (when it should be shorter than the label), `variant: 'ghost'\|'secondary'`, `size: 'sm'\|'md'`, `pressed`, `element` (`bind:`), plus native button attributes (`onclick`, `disabled`, `aria-expanded`, …) | |
| `InfoButton` | `label` **req** (name of the button and popover, e.g. "About Today by hour"), `text: string[]` (paragraphs), snippet `children` (richer content after them), `size: 'sm'(default)\|'md'` | For explanations only, never for errors or sample-data notices. Opens on click, Enter or Space, not on hover; focus moves into the popover; Escape, a click outside or tabbing away closes it. Charts get it through `ChartFrame`'s `notes`. |
| `Card` | `title`, `description`, `level: 2\|3\|4` (heading level, default 2), `padding: 'none'\|'sm'\|'md'`, `tone: 'default'\|'inset'`, snippets `actions`, `children` | `--surface`, 16 px radius, 24 px padding, no border or shadow. `inset` = a `--raised` well. Header right side = `actions` snippet. |
| `Pill` | `tone: 'neutral'\|'ok'\|'warn'\|'danger'\|'brand'\|'counted'\|'agent'\|'you'`, `icon`, `size: 'sm'\|'md'`, `children` **req** | Quiet status: a square mark (or `icon`) and a word, no capsule. `counted`/`brand` = accent, `agent` = hatched grey, `you` = ink. Prefer plain text; use only for a status. |
| `Tabs<T extends string>` | `items: {id:T,label,count?,disabled?}[]` **req**, `value` **req** (`bind:`), `label` **req** (aria), `variant: 'underline'\|'segmented'`, `idPrefix`, `onchange(id)` | Roving tabindex, arrows/Home/End. Panels are yours: `id="{idPrefix}-panel"`, `aria-labelledby="{idPrefix}-tab-{id}"`. |
| `Toggle` | `checked` **req** (`bind:`), `label` **req**, `description`, `disabled`, `onchange(checked)` | Native `role="switch"` checkbox. |
| `Select<T extends string>` | `value` **req** (`bind:`), `options: {value:T,label,disabled?}[]` **req**, `label` **req**, `hideLabel`, `size: 'sm'\|'md'`, `disabled`, `onchange(v)` | Native `<select>`, styled. |
| `Dialog` | `open` **req** (`bind:`), `title` **req**, `description`, `tone: 'default'\|'danger'`, `onclose`, snippets `children`, `actions` | Native `<dialog>`: modal, focus trap, Esc, backdrop click. Close with `open = false`. |
| `Toast` | none | Mount once (root layout already does). Push with `toast.show({title,message?,tone?:'info'\|'ok'\|'warn'\|'danger',action?:{label,onclick},duration?})`, `toast.ok(title,msg?)`, `toast.error(title,msg?)`. Errors stay until dismissed; a toast with an action stays 10 s, others 5 s. |
| `Skeleton` | `width` ('100%'), `height` ('14px'), `lines` (1), `radius` | Decorative, put `aria-busy="true"` on the region. |
| `EmptyState` | `title` **req**, `description`, `icon`, `level: 2\|3` (default 3; use 2 directly under the page h1), snippet `children` (the next action) | |
| `ErrorState` | `message` **req**, `title`, `detail` (mono, selectable), `onretry`, `retryLabel`, `compact` | `role="alert"`. |
| `PageHeader` | `title` **req**, `description`, `help` (`string[]`, info button next to the title), `sample` (one muted line under the title: "Sample data — not connected to your account yet", info icon), `local` (`{rule, busy, onrefresh}`: the line that says the numbers are this computer's, with Refresh), `line` (mono line over the title, such as a date), `badge` (small muted word after the title, e.g. "TBA"), snippets `meta`, `actions` | Renders the page `<h1>` (`--text-title`). One per page. No logo glyph, no pill. |
| `Icon` | `name: IconName` **req**, `size` (16), `weight` (compat; only `bold` changes anything), `label` | Lucide, default size 18. Decorative unless `label` is given. Names (old and Lucide-style): home today calendar habits folder projects bar-chart trends code languages layers message-square prompts monitor desktop computers settings circle-dot recording search plus x close check check-circle chevron-down chevron-up chevron-left chevron-right info alert-triangle warning error external-link external trash pencil pause play power sun moon wifi-off offline clock lock refresh minimize maximize restore arrow-right sign-in plug plug-connected shield key timer cpu download copy terminal browser gauge rows table cut area. Add more in `icons.ts`. |

## Motion and card tools

Buttons shrink a little when pressed; `Button` also lifts 1 px under a mouse. Both use `translate` and `scale`, only
when motion is allowed. Anything that opens uses `animation: pop-in var(--m-pop) var(--ease)` (`--pop-y` and
`transform-origin` say where from); a panel that replaces another uses `fade-up`. A segmented control of your own gets
the sliding indicator with `use:slideSelected` from `$lib/ui`: mark the chosen button with `aria-selected`,
`aria-checked` or `aria-pressed`, give the container and buttons `position: relative`, and style
`[data-ind]::before`. In a card's header (`header`, `.head`, `.set-head`, `.pxc-tools`) an `InfoButton`, or a button
in `.card-tool`, shows when the card is hovered or has focus, while open, and always on touch screens.

## Chart frame (`$lib/charts`)

`ChartFrame` is a card's header and body for one chart; put it in a `.box` (or `Section`). Props: `title` **req**,
`heading: 2|3` (makes the title a real heading), `meta: string[]` (short visible lines, such as the range),
`notes: string[]` (explanations, behind the info button), snippet `help` (richer explanation), `table` (`{caption,
columns, rows}`, behind the table button), `hideTitle`, snippets `actions` and `children`.

## Helpers (`$lib/ui/format`)

`formatDuration(secs)` -> `"4h 07m"` / `"23m"` / `"<1m"` / `"0m"`; `splitDuration(secs)` -> `{h, m}`; `formatClock(unixSecs)`;
`formatUntil(unixSecs)` -> `"14:30"` or `"tomorrow 06:00"`; `formatAgo(unixSecs)`.

## Layout contract for pages

The `(app)` layout supplies the scroll area and padding. A page is one `<div class="page">` (max 1040 px, vertical gap 12)
starting with `<PageHeader>`. Utility classes in `app.css`: `.page`, `.box` (a card), `.on-page` (an overlay that opens
from inside a card), `.row`, `.stack`, `.label` (small muted group name), `.num` (tabular figures), `.mono`,
`.selectable`, `.sr-only`. Chrome is not selectable by default; `main` is.

## Daemon and IPC

`import { daemon } from '$lib/stores/daemon.svelte'` (reactive): `daemon.status`, `daemon.phase`, `daemon.headline`, `daemon.detail`,
`daemon.tone`, `daemon.issues`, `daemon.recording`, `daemon.busy`, `daemon.mock`, methods `pause(d)`, `resume()`, `setTracking(on)`,
`startTracker()`, `restartTracking()`, `refresh()`. `$lib/ipc` has the raw commands (same names as the contract, camelCased).
In a plain browser the mock daemon answers: `?mock=ok|down|missing|paused|off|signedout|local|rejected|update|required|error|uploaderr`.
