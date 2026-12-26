<script lang="ts" module>
  export interface Stat {
    label: string;
    value: string;
    note?: string;
    /** Counted time is drawn in the accent colour. */
    counted?: boolean;
    /** The server did not report it. Shows "Not reported", never 0. */
    missing?: boolean;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  /** Headline numbers side by side in one card, with room for what belongs to them underneath. */
  type Props = { items: Stat[]; label: string; children?: Snippet };
  let { items, label, children }: Props = $props();
</script>

<section class="box summary" aria-label={label}>
  <dl style:--n={items.length}>
    {#each items as s (s.label)}
      <div>
        <dt>{s.label}</dt>
        <dd class="v num" class:counted={s.counted} class:missing={s.missing}>{s.missing ? 'Not reported' : s.value}</dd>
        {#if s.note}<dd class="n">{s.note}</dd>{/if}
      </div>
    {/each}
  </dl>
  {@render children?.()}
</section>

<style>
  .summary {
    container-type: inline-size;
    display: grid;
    gap: var(--s-5);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    gap: var(--s-4) var(--s-5);
    margin: 0;
  }
  @container (max-width: 40rem) {
    dl {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  dl > div {
    display: grid;
    gap: var(--s-1);
    align-content: start;
    min-width: 0;
  }
  dt,
  .n {
    font-size: var(--text-xs);
    color: var(--muted);
  }
  dd {
    margin: 0;
  }
  .v {
    font-size: clamp(1.75rem, 4.4cqw, 2.5rem);
    font-weight: 800;
    line-height: 1.05;
    letter-spacing: -0.045em;
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  .v.counted {
    color: var(--accent-text);
  }
  .v.missing {
    font-size: 15px;
    font-weight: 500;
    color: var(--muted);
  }
</style>
