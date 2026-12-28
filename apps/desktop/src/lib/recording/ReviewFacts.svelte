<script lang="ts">
  import type { Edited } from './types';
  import { coverWords, plural, rangeWords, stopwatch } from './words';

  /** What comes with the pictures a reviewer would get, spelled out, and what does not. */
  let { edited }: { edited: Edited } = $props();

  /** Half of a picture hidden is a lot to ask someone to trust. The rule for it is not decided. */
  const MUCH = 50;

  const review = $derived(edited.review);
</script>

<div class="facts">
  <h3>What a reviewer would get</h3>
  <dl>
    <div><dt>Pictures</dt><dd class="num">{review.pictures.length}, each with its time</dd></div>
    <div>
      <dt>Cuts</dt>
      <dd class="num">
        {#each review.cuts as c (c.start_ms)}<span>{rangeWords(c)} ({stopwatch(c.end_ms - c.start_ms)})</span>{:else}None{/each}
      </dd>
    </div>
    <div>
      <dt>Covered areas</dt>
      <dd class="num">{review.masks.length ? `${review.masks.length}, hiding up to ${edited.most_covered}% of a picture` : 'None'}</dd>
    </div>
    <div>
      <dt>Gaps</dt>
      <dd class="num">
        {#each review.gaps as g (g.range.start_ms)}<span>{rangeWords(g.range)}: {coverWords(g.reason)}</span>{:else}None{/each}
      </dd>
    </div>
  </dl>
  {#if edited.most_covered >= MUCH}
    <p class="much">Much of a picture is hidden. If a reviewer cannot tell what is going on, they may not accept that time.</p>
  {/if}
  <p>Not included: the name of the window or app, the project, file names, what you cut and what is under a covered area.</p>
  <p>This preview sends nothing. Pictures leave this computer only if you turn on picture checks and send them yourself.</p>
</div>

<style>
  .facts {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding-top: var(--s-3);
    border-top: 1px solid var(--line);
    font-size: 13px;
    color: var(--muted);
  }
  h3 {
    font-size: 15px;
    color: var(--ink);
  }
  dl {
    margin: 0;
  }
  dl div {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    gap: var(--s-3);
    padding: 6px 0;
  }
  dd {
    margin: 0;
    max-height: 160px;
    overflow-y: auto;
    color: var(--ink);
  }
  dd span {
    display: block;
  }
  .much {
    color: var(--ink);
  }
</style>
