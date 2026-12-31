# V10 tracking migration and limits

- `credit_v10` is observation-first. No fixed 35/230 WPM budget, minimum prompt word count, 180-second bridge, agent-runtime bonus or model-cost multiplier.
- The local input bit means keyboard OR pointer activity. It is not a typing sensor, a WPM estimate, proof of attentive work, or evidence of learning.
- Unobserved reading, thought, offscreen project work, missing masks and uncertain project attribution may be **undercounted**. A zero credit is not a finding of inactivity or dishonesty.
- The metadata-only V10 claim is not eligible under the later screen-recording-required submission policy. The new `evidence` module is pure interval math, **not a functional video editor or a complete reviewer service**.
- V9 and earlier remain reproducible: `parallax report --rule v9`, `--rule v8`. Existing stored historical outcomes should be compared rather than treated as silently verified by V10.
- `privacy::OptionalSignals` is a prospective permission contract. Coarse browser docs context is the only newly activated opt-in here; raw URLs/titles/prompts are never reported by that extension.
- `episodes::markers` supplies content-free candidate markers, not an AI/trajectory analysis or productive-struggle score.
- `reconciliation::compare_heartbeat_projection` is a **local simulation** of a capped-gap duration formula. It does not fetch or represent the real remote Hackatime accepted total. We do not create fake heartbeats.
- Future PRs must supply locally verifiable prompt provenance, optional adapter event streams, canonical cross-device claim review, media continuity and real accepted-range persistence. Tests must show pause/resume does not backfill disallowed native history.

## Key test scenarios

- CJK versus English prompt counts, pasted and short messages.
- Single-second pointer activity versus long reply.
- Manual editor input while agent runs.
- Missing/invalid input mask and unverified silent reading.
- No automatic 3-minute bridging.
- Explicit pause covering more than 25 hours.
- Duplicate/multi-device intervals and source-time privacy cuts.
- Event-origin uncertainty and reviewer revision binding.
- Extension OFF by default, docs category only after opt-in, never full URLs.
- Hackatime heartbeat-gap discrepancy and deduplicated remote observations.

**Important:** The repo requires physical validation on Windows/macOS/Linux and an independently accepted bounty program packet; CI build success cannot establish those.

## Capped quiet-work pilot

V10 also distinguishes directly observed interaction from evidence-backed reading or reasoning. See the [site counting rule](../../site/src/content/docs/docs/counting-rule.md) for anchors, limits, and review flags. V10 is no longer the current rule; it remains available for comparison, as V8 and V9 do.

## V11 replaced it

`credit_v11` was the rule from stored credit revision 16 until revision 17, where [`parallax_1`](parallax-1.md) took over the same way (migration 0031, `p1_effective_from`). It counts the way Kairos does; see the [site counting rule](../../site/src/content/docs/docs/counting-rule.md) and [CHANGES.md](../CHANGES.md).

- Migration 0021 stores `v11_effective_from` for every account that exists then. The server starts V11 there and never rewrites credit, days or totals before it, as migration 0019 did for V10. The later of the two times is the one that holds.
- The new revision makes the server recount each stored account once when it starts. For an existing account that recount begins at `v11_effective_from`.
- Activity from before that time that uploads later is kept and can be compared, but adds nothing to official totals.
- An account made after the migration has no such time and counts under V11 from its start.
- V11 has no Markdown reading estimate. The **Reading or thinking to review** flags still come from V10's evidence, less what V11 counted.
