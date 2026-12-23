<script lang="ts">
  import ChartFrame from '$lib/charts/ChartFrame.svelte';
  import { shortDate } from '$lib/data/extra';

  type Day = { date: string; prompts: number };
  type Props = { title: string; days: Day[]; caption: string };
  let { title, days, caption }: Props = $props();

  const max = $derived(Math.max(1, ...days.map((d) => d.prompts)));
  const first = $derived(days[0]?.date);
  const last = $derived(days[days.length - 1]?.date);
  const count = (n: number) => n.toLocaleString('en-US');
  const prompts = (n: number) => `${count(n)} ${n === 1 ? 'prompt' : 'prompts'}`;

  const table = $derived({
    caption,
    columns: ['Date', 'Prompts'],
    rows: [...days].reverse().map((d) => [shortDate(d.date), count(d.prompts)])
  });
</script>

<ChartFrame
  {title}
  heading={2}
  notes={['Every day in the range, oldest first. A flat line is a day with none.', 'Hover a bar to read one day. The table button lists them all.']}
  {table}
>
  <div class="chart">
    <div class="axis" aria-hidden="true">
      <span class="num">{count(max)}</span>
      <span class="num">0</span>
    </div>
    <div class="bars" role="img" aria-label="{caption}. Most in one day: {count(Math.max(0, ...days.map((d) => d.prompts)))}. The table button lists every day.">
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
</ChartFrame>

<style>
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
    border-bottom: 1px solid var(--line-strong);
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
    margin-top: var(--s-2);
    padding-left: calc(2.2ch + var(--s-2));
    font-size: 12px;
    color: var(--muted);
  }
  @media (forced-colors: active) {
    .bar {
      background: CanvasText;
    }
  }
</style>
