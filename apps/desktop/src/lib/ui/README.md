# `$lib/ui` primitives

Import everything from `$lib/ui`. Hand-built Svelte 5 (runes). Tokens live in `src/app.css`. Do not edit this folder from a page
folder; if something is missing, build a local component in your own folder.

Direction: flat and quiet (see `apps/desktop/DESIGN.md`, binding). Light by default, dark as a second theme. Cards are a
`--surface` fill with no border or shadow; one accent (`--accent`, the logo orange) marks the primary action, counted time and the
current nav item; ink (`--ink`) is your own effort; agent runtime is hatched grey (`.hatched`, `--hatch` over `--faint`), never a
colour and never added to counted time. Icons are Lucide (2 px, `currentColor`). Figures use the `.num` class (tabular).
Theme: `import { theme } from '$lib/theme.svelte'`; `theme.mode` ('system'|'light'|'dark'), `theme.resolved`, `theme.setMode(m)`.

```ts
import { Button, IconButton, Card, Pill, Stat, Tabs, Toggle, Select, Dialog, Toast, Skeleton,
         EmptyState, ErrorState, SegBar, PageHeader, Icon, toast,
         formatDuration, splitDuration, formatClock, formatUntil, formatAgo } from '$lib/ui';
import type { IconName, Segment } from '$lib/ui';
```

| Component | Props (all optional unless marked **req**) | Notes |
|---|---|---|
| `Button` | `variant: 'primary'\|'secondary'(default)\|'ghost'\|'danger'`, `size: 'sm'\|'md'`, `icon`, `iconEnd` (IconName), `href`, `type`, `disabled`, `loading`, `block`, `onclick`, `children` **req** | `href` renders `<a>` (internal paths). For external links use `onclick` + `openExternal` from `$lib/ipc`. |
| `IconButton` | `icon` **req**, `label` **req** (aria-label + tooltip), `variant: 'ghost'\|'secondary'`, `size: 'sm'\|'md'`, `pressed`, `disabled`, `onclick` | |
| `Card` | `title`, `description`, `level: 2\|3\|4` (heading level, default 2), `padding: 'none'\|'sm'\|'md'`, `tone: 'default'\|'inset'`, snippets `actions`, `children` | `--surface`, 16 px radius, 24 px padding, no border/shadow. `inset` = a `--raised` well. Prefer a heading + whitespace over a card per group. Header right side = `actions` snippet. |
| `Pill` | `tone: 'neutral'\|'ok'\|'warn'\|'danger'\|'brand'\|'counted'\|'agent'\|'you'`, `icon`, `size: 'sm'\|'md'`, `children` **req** | Quiet status: a dot (or `icon`) and a word, no capsule. `counted`/`brand` = accent, `agent` = hatched grey, `you` = ink. Prefer plain text; use only for a status. |
| `Stat` | `label` **req**, `value` **req** (pre-formatted string), `note`, `tone: 'neutral'\|'counted'(accent)\|'agent'(muted)\|'you'(ink)`, `size: 'md'\|'lg'\|'xl'`, `missing` (shows "Not reported", never 0), snippet `extra` | `"4h 07m"` is drawn with small units. |
| `Tabs<T extends string>` | `items: {id:T,label,count?,disabled?}[]` **req**, `value` **req** (`bind:`), `label` **req** (aria), `variant: 'underline'\|'segmented'`, `idPrefix`, `onchange(id)` | Roving tabindex, arrows/Home/End. Panels are yours: `id="{idPrefix}-panel"`, `aria-labelledby="{idPrefix}-tab-{id}"`. |
| `Toggle` | `checked` **req** (`bind:`), `label` **req**, `description`, `disabled`, `onchange(checked)` | Native `role="switch"` checkbox. |
| `Select<T extends string>` | `value` **req** (`bind:`), `options: {value:T,label,disabled?}[]` **req**, `label` **req**, `hideLabel`, `size: 'sm'\|'md'`, `disabled`, `onchange(v)` | Native `<select>`, styled. |
| `Dialog` | `open` **req** (`bind:`), `title` **req**, `description`, `tone: 'default'\|'danger'`, `onclose`, snippets `children`, `actions` | Native `<dialog>`: modal, focus trap, Esc, backdrop click. Close with `open = false`. |
| `Toast` | none | Mount once (root layout already does). Push with `toast.show({title,message?,tone?:'info'\|'ok'\|'warn'\|'danger',action?:{label,onclick},duration?})`, `toast.ok(title,msg?)`, `toast.error(title,msg?)`. Errors stay until dismissed. |
| `Skeleton` | `width` ('100%'), `height` ('14px'), `lines` (1), `radius` | Decorative, put `aria-busy="true"` on the region. |
| `EmptyState` | `title` **req**, `description`, `icon`, snippet `children` (the next action) | |
| `ErrorState` | `message` **req**, `title`, `detail` (mono, selectable), `onretry`, `retryLabel`, `compact` | `role="alert"`. |
| `SegBar` | `segments: Segment[]` **req**, `label` **req** (what + range), `format(v)=>string`, `height` (14), `legend` (true) | `Segment = {id,label,value:number\|null,tone?:'counted'\|'agent'\|'you'\|'neutral'\|'brand',color?,group?,excluded?,hint?}`. `value:null` = "Not reported" (not drawn, not zero). `excluded:true` = in legend only, not in the bar or its total (use for "Agent only"). `group` = legend heading ("Counts", "Doesn't count"). |
| `PageHeader` | `title` **req**, `description`, `sample` (one muted line under the title: "Sample data — not connected to your account yet", info icon), `badge` (small muted word after the title, e.g. "TBA"), snippets `meta`, `actions` | Renders the page `<h1>` (28 px). One per page. No logo glyph, no pill. |
| `Icon` | `name: IconName` **req**, `size` (16), `weight` (compat; only `bold` changes anything), `label` | Lucide, default size 18. Decorative unless `label` is given. Names (old and Lucide-style): home today calendar habits folder projects bar-chart trends code languages layers message-square prompts monitor desktop computers settings circle-dot recording search plus x close check check-circle chevron-down chevron-up chevron-left chevron-right info alert-triangle warning error external-link external trash pencil pause play power sun moon wifi-off offline clock lock refresh minimize maximize restore arrow-right sign-in plug plug-connected shield key timer cpu download copy terminal browser gauge rows. Add more in `icons.ts`. |

## Helpers (`$lib/ui/format`)

`formatDuration(secs)` -> `"4h 07m"` / `"23m"` / `"<1m"` / `"0m"`; `splitDuration(secs)` -> `{h, m}`; `formatClock(unixSecs)`;
`formatUntil(unixSecs)` -> `"14:30"` or `"tomorrow 06:00"`; `formatAgo(unixSecs)`.

## Layout contract for pages

The `(app)` layout supplies the scroll area and padding. A page is one `<div class="page">` (max 1040 px, vertical gap 24)
starting with `<PageHeader>`. Utility classes in `app.css`: `.page`, `.row`, `.stack`, `.label` (small caps group name),
`.num` (tabular figures), `.mono`, `.selectable`, `.sr-only`. Chrome is not selectable by default; `main` is.

## Daemon and IPC

`import { daemon } from '$lib/stores/daemon.svelte'` (reactive): `daemon.status`, `daemon.phase`, `daemon.headline`, `daemon.detail`,
`daemon.tone`, `daemon.issues`, `daemon.recording`, `daemon.busy`, `daemon.mock`, methods `pause(d)`, `resume()`, `setTracking(on)`,
`startTracker()`, `restartTracking()`, `refresh()`. `$lib/ipc` has the raw commands (same names as the contract, camelCased).
In a plain browser the mock daemon answers: `?mock=ok|down|missing|paused|off|signedout|local|rejected|update|required|error|uploaderr`.
