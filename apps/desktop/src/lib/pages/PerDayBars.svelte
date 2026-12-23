<script lang="ts">
  import { shortDate } from '$lib/data/extra';

  type Day = { date: string; prompts: number };
  type Props = { days: Day[]; caption: string };
  let { days, caption }: Props = $props();

  const max = $derived(Math.max(1, ...days.map((d) => d.prompts)));
  const first = $derived(days[0]?.date);
  const last = $derived(days[days.length - 1]?.date);
  const count = (n: number) => n.toLocaleString('en-US');
  const prompts = (n: number) => `${count(n)} ${n === 1 ? 'prompt' : 'prompts'}`;
</script>

<figure>
  <figcaption class="sr-only">{caption}</figcaption>
  <div class="chart">
    <div class="axis" aria-hidden="true">
      <span class="num">{count(max)}</span>
      <span class="num">0</span>
    </div>
    <div class="bars" role="img" aria-label="{caption}. Most in one day: {count(Math.max(0, ...days.map((d) => d.prompts)))}. A table with every day follows.">
      {#each days as d (d.date)}
        <span class="slot" title="{shortDate(d.date)}: {prompts(d.prompts)}">
          <i class="bar" class:zero={d.prompts === 0} style:height="{(d.prompts / max) * 100}%"></i>
        </span>
      {/each}
    </div>
  </div>
  <div class="x" aria-hidden="true">
    <span>{first ? shortDate(first) : ''}</span>
    <span>{last ? shortDate(last) : ''}</span>
  </div>
  <details>
    <summary>Show as a table</summary>
    <table>
      <caption class="sr-only">{caption}</caption>
      <thead><tr><th scope="col">Date</th><th scope="col">Prompts</th></tr></thead>
      <tbody>
        {#each [...days].reverse() as d (d.date)}
          <tr><th scope="row">{shortDate(d.date)}</th><td>{count(d.prompts)}</td></tr>
        {/each}
      </tbody>
    </table>
  </details>
</figure>

<style>
  figure {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  .chart {
    display: flex;
    gap: var(--s-2);
    height: 180px;
  }
  .axis {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: flex-end;
    font-size: 12px;
    color: var(--muted);
    min-width: 2.2ch;
  }
  .bars {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: stretch;
    gap: 3px;
    border-bottom: 1px solid var(--line);
    background: repeating-linear-gradient(to top, transparent 0, transparent calc(25% - 1px), var(--grid) calc(25% - 1px), var(--grid) 25%);
  }
  .slot {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: flex-end;
  }
  .bar {
    display: block;
    width: 100%;
    background: var(--ink);
    border-radius: var(--r-bar) var(--r-bar) 0 0;
    min-height: 0;
  }
  .slot:hover .bar {
    background: var(--muted);
  }
  /* A real zero day: a hairline on the baseline, so it reads as "zero", not as a gap in the data. */
  .bar.zero {
    height: 2px !important;
    background: var(--line-strong);
    border-radius: 0;
  }
  .x {
    display: flex;
    justify-content: space-between;
    padding-left: calc(2.2ch + var(--s-2));
    font-size: 12px;
    color: var(--muted);
  }
  details {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  summary {
    cursor: pointer;
    width: fit-content;
  }
  table {
    margin-top: var(--s-2);
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 4px var(--s-5) 4px 0;
    text-align: left;
    font-weight: 400;
    border-bottom: 1px solid var(--line);
  }
  @media (forced-colors: active) {
    .bar {
      background: CanvasText;
    }
  }
</style>
