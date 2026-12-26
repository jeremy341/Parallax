<script lang="ts">
  import ChartFrame from '$lib/charts/ChartFrame.svelte';
  import Tip from '$lib/charts/Tip.svelte';
  import { intro, stagger } from '$lib/charts/motion';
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

  /** The plot's height in the CSS below, for placing the tooltip. */
  const HEIGHT = 180;
  const GAP = 3;
  let width = $state(0);
  let selected = $state<number | null>(null);
  let pointer = $state(false);
  // The range can change under a reading.
  const picked = $derived(selected === null ? undefined : days[selected]);
  const slot = $derived((width - GAP * (days.length - 1)) / Math.max(1, days.length));
  const tip = $derived(
    picked && selected !== null
      ? {
          x: Math.max(60, Math.min(width - 60, selected * (slot + GAP) + slot / 2)),
          y: HEIGHT - (picked.prompts / max) * HEIGHT,
          day: picked
        }
      : undefined
  );

  function onkeydown(e: KeyboardEvent) {
    const end = days.length - 1;
    const next =
      e.key === 'ArrowRight' ? (selected === null ? 0 : Math.min(end, selected + 1))
      : e.key === 'ArrowLeft' ? (selected === null ? end : Math.max(0, selected - 1))
      : e.key === 'Home' ? 0
      : e.key === 'End' ? end
      : null;
    if (e.key === 'Escape') selected = null;
    if (next === null) return;
    e.preventDefault();
    selected = next;
    pointer = false;
  }
</script>

<ChartFrame
  {title}
  heading={2}
  notes={['Every day in the range, oldest first. A flat line is a day with none.', 'Hover a bar, or focus the chart and use the arrow keys, to read one day. The table button lists them all.']}
  {table}
>
  <div class="chart">
    <div class="axis" aria-hidden="true">
      <span class="num">{count(max)}</span>
      <span class="num">0</span>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
    <div
      class="plot pxc-plot"
      role="group"
      tabindex="0"
      aria-label="{caption}. Most in one day: {count(Math.max(0, ...days.map((d) => d.prompts)))}. Use the arrow keys to read each day; the table button lists them all."
      bind:clientWidth={width}
      {onkeydown}
      onpointerleave={() => (selected = null)}
      onblur={() => !pointer && (selected = null)}
    >
      <div class="bars" {@attach intro}>
        {#each days as d, i (d.date)}
          <span class="slot" role="presentation" onpointerenter={() => ((selected = i), (pointer = true))}>
            <i
              class="bar"
              class:zero={d.prompts === 0}
              data-mark
              data-grow="up"
              data-dim={picked && selected !== i ? '' : undefined}
              style:--d={stagger(i, days.length)}
              style:height="{(d.prompts / max) * 100}%"
            ></i>
          </span>
        {/each}
      </div>
      <Tip at={tip}>
        {#snippet children(t)}
          <b>{shortDate(t.day.date)}</b>
          <div class="row"><span>Prompts</span><strong>{count(t.day.prompts)}</strong></div>
        {/snippet}
      </Tip>
      <p class="pxc-sr" aria-live="polite">{picked && !pointer ? `${shortDate(picked.date)}: ${prompts(picked.prompts)}.` : ''}</p>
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
  .plot {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .bars {
    height: 100%;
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
    background: var(--series);
    border-radius: var(--r-bar) var(--r-bar) 0 0;
    min-height: 0;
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
