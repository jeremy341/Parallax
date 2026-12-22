<script lang="ts" module>
  export type Segment = {
    id: string;
    label: string;
    /** Same unit for every segment (usually seconds). `null` = the server did not report it: legend says so, bar skips it. */
    value: number | null;
    tone?: 'counted' | 'agent' | 'you' | 'neutral' | 'brand';
    /** Any CSS colour; wins over `tone`. For series that only need to be told apart (languages, projects). */
    color?: string;
    /** Legend group heading, e.g. "Counts" / "Doesn't count". Segments with the same group are listed together. */
    group?: string;
    /** Listed in the legend but NOT drawn in the bar and not in its total (e.g. "Agent only"). */
    excluded?: boolean;
    /** Short explanation shown as a tooltip and read by screen readers. */
    hint?: string;
  };
</script>

<script lang="ts">
  type Props = {
    segments: Segment[];
    /** Accessible name of the whole bar, say what and over which range: "Counted time today by category". */
    label: string;
    /** Turns a value into text, e.g. formatDuration. Default: the number. */
    format?: (v: number) => string;
    height?: number;
    legend?: boolean;
  };

  let { segments, label, format = (v) => String(v), height = 14, legend = true }: Props = $props();

  const drawn = $derived(segments.filter((s) => !s.excluded && s.value != null && s.value > 0));
  const total = $derived(drawn.reduce((a, s) => a + (s.value ?? 0), 0));

  const groups = $derived.by(() => {
    const map = new Map<string, Segment[]>();
    for (const s of segments) {
      const g = s.group ?? '';
      map.set(g, [...(map.get(g) ?? []), s]);
    }
    return [...map.entries()];
  });

  const HATCH = 'repeating-linear-gradient(135deg, var(--hatch) 0 1.5px, transparent 1.5px 6px), var(--faint)';
  /** Counted = accent, you = ink, agent = hatched grey (never a colour), neutral = grey. `color` wins. */
  const colour = (s: Segment) =>
    s.color ??
    {
      counted: 'var(--accent)',
      agent: HATCH,
      you: 'var(--ink)',
      brand: 'var(--accent)',
      neutral: 'var(--neutral)'
    }[s.tone ?? 'neutral'];

  const summary = $derived(
    `${label}: ` +
      segments.map((s) => `${s.label} ${s.value == null ? 'not reported' : format(s.value)}${s.excluded ? ' (not part of the bar)' : ''}`).join(', ')
  );
</script>

<div class="segbar">
  <div class="bar" role="img" aria-label={summary} style:height="{height}px">
    {#if total === 0}
      <span class="none"></span>
    {:else}
      {#each drawn as s (s.id)}
        <span class="seg" style:flex-grow={s.value} style:background={colour(s)} title="{s.label}: {format(s.value ?? 0)}"></span>
      {/each}
    {/if}
  </div>

  {#if legend}
    <div class="legend">
      {#each groups as [group, list] (group)}
        <div class="grp">
          {#if group}<div class="label">{group}</div>{/if}
          <ul>
            {#each list as s (s.id)}
              <li title={s.hint}>
                <span class="sw" class:hollow={s.excluded && s.tone !== 'agent'} style:--sw={colour(s)}></span>
                <span class="nm">{s.label}</span>
                <span class="v num" class:miss={s.value == null}>{s.value == null ? 'Not reported' : format(s.value)}</span>
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .segbar {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    min-width: 0;
  }
  .bar {
    display: flex;
    gap: 2px;
    width: 100%;
    border-radius: var(--r-bar);
    overflow: hidden;
  }
  .seg {
    min-width: 3px;
    flex-basis: 0;
  }
  .none {
    flex: 1;
    background: var(--faint);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-4) var(--s-6);
  }
  .grp {
    min-width: 180px;
    flex: 1 1 200px;
  }
  .label {
    margin-bottom: var(--s-2);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  li {
    display: grid;
    grid-template-columns: 10px 1fr auto;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--text-md);
  }
  .sw {
    width: 10px;
    height: 10px;
    background: var(--sw);
    border-radius: 4px;
  }
  .sw.hollow {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--neutral);
  }
  .nm {
    color: var(--ink);
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .v {
    font-weight: 500;
  }
  .v.miss {
    font-size: var(--text-sm);
    font-weight: 400;
    color: var(--muted);
  }
  @media (forced-colors: active) {
    .seg,
    .sw {
      forced-color-adjust: none;
    }
  }
</style>
