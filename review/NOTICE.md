# Where this comes from

The desk was started from the review desk of Loadout (MIT, Copyright 2026 Jerry and Pixl), which is itself a copy of
Pixl's internal dashboard (MIT). Both notices are in [`licenses/`](licenses/): `loadout-LICENSE` and `PIXL-LICENSE.md`.
Neither covers any art, font or brand, and none was copied.

Copied or adapted from Loadout:

| Here | From `apps/landing/` |
| --- | --- |
| `components/shell/` | `reviewer-dash/app/_ui/` (rail, drawer, top bar, search, shortcuts) |
| `components/queue/`, `components/ui.tsx` | `reviewer-dash/app/_components/`, `_ui/ui.tsx`, the queue page |
| `styles/base.css`, `shell.css`, `queue.css` | `_ui/admin.css`, `rail.css`, `review-queue.css` (names and layout; rewritten) |
| `app/[program]/layout.tsx`, `app/[program]/(tabs)/` | the reviewer and review tab layouts |
| `lib/markdown.ts`, `safeUrl.ts`, `paging.ts`, `queue.ts`, `pollWhileVisible.ts` | `reviewer-dash/lib/`, `queue-view.ts` |

Icons are [`@hackclub/icons`](https://github.com/hackclub/icons) (BSD 3-Clause, `licenses/hackclub-icons-LICENSE`).
Fonts are Geist and Geist Mono (SIL Open Font License), from the `@fontsource-variable` packages.
