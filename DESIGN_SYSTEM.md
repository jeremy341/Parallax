# Parallax design system, draft v0.1: "Register"

Status: **proposal for approval.** Replaces the earlier "measurement sheet" mockups. Prototype: `site-mockup/hero-register.html`. Nothing here is built into the product yet.

## 1. Why the first mockups looked AI-generated

Specific faults, so we do not repeat them:
- A centred stack of pill tag, big headline, grey sub-line and two buttons. This is the default output of every landing-page generator.
- Rounded white cards on beige, soft borders, and the system sans-serif.
- One orange accent on cream. Common, and not tied to the product.
- Nothing specific to the subject. No detail a human would only add for this product.
- Generic copy ("one thing, seen from two angles") that says nothing the visuals do not.

What the better references do instead: one committed visual idea carried by the whole page (Aino and Ghostty make an ASCII drawing the hero), small technical details (Oxide's "FIG." caption with a leader line, Rauno's ruler ticks and crosshair), tiny uppercase mono navigation, and hard edges.

## 2. References, and what we take

| Reference | Take | Leave |
|---|---|---|
| Aino (aino.agency) | Text as the medium. ASCII figure as the whole hero. Tiny mono nav spread across the top edge. | Its layout is a full-bleed art piece, ours must carry a message. |
| Ghostty (ghostty.org) | ASCII as the identity, in a window frame. | The macOS window chrome. |
| Oxide (oxide.computer) | "FIG. 1" caption with a leader line. Uppercase mono nav, 1px-bordered square buttons. | Dark server photography. |
| Rauno Freiberg (rauno.me) | Ruler ticks, a crosshair detail, huge confident type. | Single yellow circle. |
| Are.na (are.na) | Plain, voiced copy. Lettered lists. Quiet confidence. | Soft rounded product screenshots. |
| Riso demos (Chris Lemke, UXPilot "Riso Club") | Overprint, misregistration, crop marks. | The warm pink-and-yellow riso palette and offset drop shadows, which read as neo-brutalist cliche. |
| Hackatime, Kairos, Lapse, WakaTime, Toggl, Plausible, Linear | What to avoid: dashboard-screenshot heroes, award walls, feature-card grids. | |
| Your own sites | Nishiki: one metaphor, deterministic art, one accent. Loadout: field-manual identity, grain, a counterfactual test, named anti-slop bans. Portfolio: boxy, mono labels, no radii. | |

## 3. The idea: register

In print, **registration** is when separate ink layers line up. **Misregistration** is when they do not, and a colour fringe shows. A parallax is the apparent shift between two viewpoints. Parallax draws every hour as two layers, one from each angle:
- **Person** (cyan, dotted characters): observed input and attention.
- **Evidence** (magenta, dashed characters): what the work shows.
- **Overlap** (overprint blue, `#`): where both agree. This is the struggle range.
- **Fog** (grey hatch `/`): time with no signal. Unknown.

The hero animation starts misregistered and snaps into register. If two sources' clocks disagree, agreement is lost, and the page can show that.

## 4. Boxy rules

- Radius is 0 everywhere. No shadows. No gradients except pattern fills.
- 1px ink hairlines. Boxes sit on a 12-column grid and share borders.
- Figures have a tab caption (`FIG. 1 — ...`), crop marks on the corners, a registration mark on the edge and a ruler along the bottom.
- Labels are 10.5px uppercase mono with 0.09em tracking.
- Annotations use leader lines in the overlap colour.

## 5. Colour

| Token | Value | Use |
|---|---|---|
| `--paper` | `#ece8dc` | page |
| `--ink` | `#12141a` | text, borders, attended |
| `--cyan` | `#0097d6` | the person layer |
| `--mag` | `#e6007e` | the evidence layer |
| `--ovl` | `#2020c4` | overlap and the struggle range. Used for nothing else. |
| `--fog` | `#8c8f93` | unknown |

Dark theme (to design): additive instead of subtractive. Cyan and magenta on near-black, with the overlap printing as bright paper-white instead of dark blue. Same logic, inverted ink.

Risk to check: `--ovl` is close to Kairos's indigo. Ours differs because it is a small overprint accent on warm paper, not a full saturated background. Test side by side before locking.

## 6. Type

- **Display and UI labels:** Martian Mono, a wide monospace. Not used by the portfolio, MIRA or Nishiki.
- **Body:** Instrument Sans.
- Self-host both before launch, so no third-party font request is made.

## 7. Layout

Header 46px with a hairline. Hero = copy row (headline left, text and buttons right), then a full-width figure, then a four-cell readout table sharing the figure's border, then a status strip (`local only · 0 prompts stored · 0 screenshots · 0 scores`).

## 8. Motion

Stepped, not eased: 85ms steps as the layers settle into register, like a print aligning. Pointer position over the figure moves the evidence layer. `prefers-reduced-motion` shows the static in-register state. A range slider offers the same control without a pointer.

## 9. Accessibility

- Layers differ by glyph family as well as colour (dots, dashes, hashes, slashes).
- A "hide ASCII drawings" switch, like Loadout.
- The art is `aria-hidden`. Every number is also text in the readout.
- Controls are native: buttons, links, and a range input.

## 10. Hook and copy bank

- **H1 (current):** Time tracking that admits what it can't see.
- Alternatives: "Two angles. One honest range." / "Hours, in register." / "Don't guess the hour. Show the overlap." / "Your hours, with the fog left in."
- Voice: plain, specific, a little dry. State limits in the same breath as the claim.
- No "revolutionise", "seamless", "unlock", "trusted by", or exclamation marks.

## 11. Named bans

Pill tags. Rounded white cards. A centred headline stack. Soft shadows. Gradient blobs or glow. Glassmorphism. Equal-card feature grids. Fake dashboards. Award or logo walls. Emoji. A system-default font. Cookie banners we caused.

## 12. Counterfactual test

If a screen could belong to any time tracker, it has failed. The identity depends on the two-layer overprint, the register animation, the fog, and the figure-caption detail.

## 13. Open decisions

1. Hook line.
2. The overlap blue against Kairos's indigo.
3. Dark theme design.
4. Whether the hero animation autoplays or waits for the first pointer move.
5. Self-hosting fonts, and the final mark (the logo's two-bar shape already echoes the overlap).

## Revision 2 (after "still looks AI")

- **Hero v2 uses real data**, not generated terrain: `site-mockup/hero-v2.html`, built from the timestamps of an actual AI-assisted session (`session-data.json`: offsets in seconds, no message content). Regenerate with the template script; numbers change as the session grows.
- **Colour is meaning:** machine activity is ink, a person's messages are magenta, silence is hatched. The overlap blue returns for claims, where two sources agree.
- **Ornament must carry information.** Crop marks, the registration mark, "01 /" numbering and version chips were removed because they did nothing.
- **No invented numbers on the public site.** Every figure is computed from a real log, and the page says what the figure cannot tell you (the 71-minute figure is labelled a proxy).
- **Voice:** concrete and first-hand. Say what happened, with the number, and state the limit in the same sentence.
- New named bans: invented data, decoration with no function, labels in tracked uppercase everywhere.
- Privacy note: `session-data.json` is derived from a private session log (timestamps only). Do not publish it unless that is intended.
