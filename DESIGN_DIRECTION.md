# Design direction (proposed, 2026-11-25)

Status: **proposal for your approval.** Describes look, tone and pages. No code.

## 1. What the product must communicate

Parallax shows attended time and a struggle range, with what it does not know. Every screen must make three things obvious:

1. The number is a range, not a score.
2. Unknown time is shown, not hidden.
3. Nothing leaves the device unless the person chose it, and they can see exactly what.

It must never make anyone feel judged. No red/green productivity framing, no "cheating" language, no leaderboards by default (the handoff's non-goals, §1.6).

## 2. Name and mark

**Parallax**: the apparent shift an object shows when seen from two viewpoints. The product looks at the same work from two angles: the person's attention and the work's own evidence. The tagline is "one thing, seen from two angles".

Mark: two offset rules, one slightly lighter. A placeholder in code (`brand.rs`) is to be replaced by a final mark.

## 3. Look

- **Feel:** a lab notebook or instrument panel. Quiet, precise, legible. Not a dashboard full of glowing gradients.
- **Base:** warm off-white (light) and deep slate (dark), both with WCAG AA contrast for text.
- **One accent**: a single indigo used for the range band and links only.
- **Range band:** the signature element. A horizontal bar showing lower bound, the gap to upper bound, and unknown time as a hatched segment.
- **Type:** system UI sans for text; a tabular monospace for numbers, so figures line up.
- **Motion:** none beyond a 150 ms fade. Respect `prefers-reduced-motion`.
- **Avoid:** stock "AI" visuals, purple gradients, glowing orbs, fake charts, screenshots of the product that show invented data without a label.

## 4. Core screens

1. **Claim detail** (the most important screen): the window's attended time, the range band, unknown seconds, which rules fired (with versions), and the evidence digest. Every number has a "how is this computed" link.
2. **Day view:** a list of claims as range bands, with unknown time shown for each.
3. **Privacy panel:** a plain list of every field that is stored, every field that could be uploaded, and the current state of each switch.
4. **Install and setup:** three steps, with the hook installer's exact config diff shown before anything changes.
5. **Landing page:** what Parallax measures, what it does not, the privacy statement, and "Made for Hack Club" in the footer as a factual origin line.

## 5. Copy rules

- Say "attended time" and "struggle range". Never "productive hours" as a single number.
- Say "unknown" instead of "missing" or "zero".
- Say what a metric cannot show, in the same paragraph as the metric.
- No moral words about the person: lazy, cheating, slop, unproductive.

## 6. Accessibility

- Keyboard reachable everything; visible focus ring.
- The range band has a text equivalent: "attended 40 minutes; struggle between 12 and 25 minutes; 5 minutes unknown".
- Works at 320 px width and with 200% text zoom.
- Colour is never the only signal; the hatched unknown segment is a pattern too.

## 7. What I am not deciding here

- The final mark and colour values (placeholder until a designer or you choose).
- Whether a public marketing site exists before the tool is usable.
