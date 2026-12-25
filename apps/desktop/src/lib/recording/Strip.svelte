<script lang="ts">
  import type { TimeRange } from './types';
  import { rangeWords, stopwatch, type Block } from './words';

  /** The timeline of a recording by source time: captured, missing and cut parts, and where the player is. */
  let { blocks, span, at, picked = null, label }: { blocks: Block[]; span: TimeRange; at: number; picked?: TimeRange | null; label: string } = $props();

  const length = $derived(span.end_ms - span.start_ms || 1);
  const place = (r: TimeRange) => `left: ${((r.start_ms - span.start_ms) / length) * 100}%; width: ${((r.end_ms - r.start_ms) / length) * 100}%`;
  const kinds = $derived([
    { kind: 'yes', words: 'Captured' },
    { kind: 'no', words: 'Nothing captured' },
    { kind: 'cut', words: 'Cut' }
  ].filter((k) => blocks.some((b) => b.kind === k.kind && !b.skip)));
</script>

<div>
  <div class="strip" role="img" aria-label={label}>
    {#each blocks as b, i (i)}
      <span class={b.kind} style={place(b.range)} title="{rangeWords(b.range)} ({stopwatch(b.range.end_ms - b.range.start_ms)}): {b.words}"></span>
    {/each}
    {#if picked}<span class="picked" style={place(picked)}></span>{/if}
    <i style:left="{((at - span.start_ms) / length) * 100}%"></i>
  </div>
  <p class="key" aria-hidden="true">
    {#each kinds as k (k.kind)}<span><b class={k.kind}></b>{k.words}</span>{/each}
  </p>
</div>

<style>
  .strip {
    position: relative;
    height: 18px;
    border-radius: var(--r-bar);
    overflow: hidden;
    background: var(--well);
  }
  .strip span {
    position: absolute;
    inset-block: 0;
  }
  .yes {
    background: var(--cat-3);
  }
  .no {
    background: var(--hatch-fill);
  }
  .cut {
    background: var(--well);
    box-shadow: inset 0 0 0 1.5px var(--ink);
  }
  .strip .picked {
    min-width: 4px;
    background: var(--accent-tint);
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .strip i {
    position: absolute;
    inset-block: 0;
    width: 3px;
    margin-left: -1px;
    background: var(--ink);
    outline: 1px solid var(--surface);
  }
  .key {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1) var(--s-4);
    margin-top: var(--s-2);
    font-size: 12.5px;
    color: var(--muted);
  }
  .key span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .key b {
    width: 14px;
    height: 10px;
    border-radius: 2px;
  }
  @media (forced-colors: active) {
    .yes {
      background: CanvasText;
      forced-color-adjust: none;
    }
    .cut,
    .strip .picked {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
  }
</style>
