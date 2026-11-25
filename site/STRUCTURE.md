# Parallax site: structure and references

Status: proposal, 2026-11-25. Nothing here is built except the hero and the "three counts" section.

## What the references say

**Kairos landing page** (the one in `parallax-kairos/crates/server/templates/landing.html`). The parts worth keeping:
- A dithered, pixelated "drip" where the coloured hero fades into the dark page. It is the most memorable detail on the page.
- An interactive demo right in the hero (a pixel clock you can move across to read any moment).
- "How it works" as four tabs, each with a small drawn scene (terminal, browser, editor, dashboard) and an auto-advancing progress bar.
- A privacy block as two framed columns: "Sent to your dashboard" and "Stays on your computer".
- A FAQ as plain accordions, a closing call to action, and a huge wordmark in the footer.

**Evil Martians' study of 100 dev tool landing pages** (read in full; summary below). It is the only empirical source I found:
- Typical order: hero, a trust block, the feature story, social proof, supporting blocks (FAQ, comparisons), then a final call to action.
- Centred layout with a supporting visual under the headline. Side-by-side text and visual is rare.
- Two buttons: a bold primary with a *specific* label, and a visibly lighter secondary (docs, GitHub). A secondary styled like the primary competes with it.
- Lead the feature story with the user's problem, not a list of functions.
- For a new or niche product, clarity beats a bold slogan.
- A final call to action is the safety net for people who scrolled past the first one.

**From earlier research** (see `DESIGN_SYSTEM.md` at the repo root): Aino and Ghostty (text and ASCII as the identity), Oxide (figure captions, square 1px buttons), Rauno (ruler ticks, restraint), Are.na (plain, voiced copy), and your own Nishiki (one living metaphor that reacts to the pointer).

**Linear** is repeatedly named as the gold standard for dark developer pages: restrained, product UI early, small motion. I did not open it in this pass.

**Gaps, stated plainly.** The search results were thin. I found nothing solid on how to show *uncertainty* in a time-tracking UI (ranges, unknown time), so the rules below come from our own principles, not a source. A page on Bayer dithering (Codrops) refused automated access, so the dither plan below is from my own knowledge, not from that article.

## What we copy, and what we do differently

| Pattern | Do we copy it? | How it becomes ours |
|---|---|---|
| Dithered edge between hero and page | Yes | Bayer dither in the two view colours (cyan and magenta), theme-aware. The edge itself can split in two views as you move near it. |
| Interactive demo in the hero | Partly | Our hero already reacts to the pointer. The demo moves to the timeline section: hover a moment to read what each view saw there. |
| Four-step tabs with small scenes | Yes | Install, sign in, build as usual, read your range. The last scene shows a range with an unknown part, which Kairos cannot show. |
| Sent / stays on your computer columns | Yes, unchanged in idea | This is the trust block. We have more to promise than most: no prompts, no screenshots, no AI judging. |
| Big wordmark footer | Yes | The same shade-block word, small and static. |
| Logo wall, testimonials | No | We have none. Use GitHub stars and the licence line when they exist. |

## Public site, in order

1. **Hero.** Word, one-line promise, two buttons (primary: a specific label, secondary: source). Add the install command with OS tabs and a copy button once an installer exists.
2. **Dithered edge** into the page.
3. **Three counts.** The real session timeline plus the three numbers (clock, agent minutes, messages). Make it hoverable.
4. **How it works.** Four tabs with small scenes.
5. **Two views, one hour.** One diagram: machine view, person view, where they agree, and the unknown part. This is the idea of the product in one picture.
6. **What it sends / what stays.** Two framed columns.
7. **What it doesn't do.** No AI judging, no effort score, thresholds are placeholders until validated.
8. **FAQ.** Accordions: what counts, can I pause it, can I exclude a folder, how do I remove it, is it open source, how is this different from Hackatime and Kairos.
9. **Final call to action** and the footer with the wordmark, licence, "Built on Kairos. Made for Hack Club."

Separate pages: `/method` (the rules and the placeholder thresholds, written for reviewers), `/privacy`, `/docs`.

## App (`/app`), later

- **Overview:** today and this week as ranges, never one score. Unknown time is a visible hatched mark.
- **Project page:** the claims for one project, each with lower bound, upper bound and unknown.
- **Review:** a reviewer sees a person's claims with the evidence behind each.
- **Settings:** devices, excluded folders, export, delete.

Rules for every screen: a number always shows its range; unknown is never hidden or counted; every figure comes from a real log; colour means a view or an action.

## Build order (suggested)

1. Dithered edge (small, high impact, the thing you liked).
2. "What it sends / what stays" and the FAQ (cheap, builds trust).
3. How-it-works tabs with scenes.
4. The two-views diagram and hoverable timeline.
5. `/method` and `/privacy` pages.
6. Install block, once an installer exists.
