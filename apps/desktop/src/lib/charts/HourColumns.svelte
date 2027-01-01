<script lang="ts">
	// Your day, hour by hour: a column of counted minutes per hour, stacked by app where the report names apps. The line
	// above says what is pointed at, and the arrow keys step through the hours. Agent runtime is not drawn here.
	import ChartFrame from './ChartFrame.svelte';
	import Legend from './Legend.svelte';
	import { intro, stagger } from './motion';
	import { Picking } from './picking.svelte';
	import { activityClock } from '$lib/data/activity';
	import { duration, unreported } from '$lib/data/format';
	import { asTotals, ringParts } from '$lib/data/parts';
	import { hourColumns, inOrder, tickLabel, timeScale } from '$lib/data/today';
	import type { TodayDetail, TodaySpan } from '$lib/data/types';

	let { spans, detail }: { spans: TodaySpan[]; detail?: TodayDetail } = $props();

	const clock = $derived(activityClock(detail));
	const columns = $derived(hourColumns(spans, clock.hours));
	const named = $derived(spans.some((s) => s.tool));
	const apps = $derived.by(() => {
		const totals = new Map<string, number>();
		for (const c of columns) for (const [name, s] of c.apps) totals.set(name, (totals.get(name) ?? 0) + s);
		return totals;
	});
	const series = $derived(
		named
			? ringParts(asTotals([...apps].map(([name, seconds]) => ({ name, seconds }))), 'editor', unreported)
			: [{ id: '', label: 'Counted', colour: 'var(--accent)', seconds: 0 }]
	);
	const ids = $derived(series.map((s) => s.id));
	const stacks = $derived(columns.map((c) => inOrder(c.apps, ids)));
	const scale = $derived(timeScale(Math.max(0, ...columns.map((c) => c.seconds))));
	const busiest = $derived(columns.reduce((best, c, i) => (c.seconds > (columns[best]?.seconds ?? 0) ? i : best), 0));

	const from = (i: number) => clock.label(columns[i].hour);
	const times = (i: number) => `${from(i)} to ${clock.label(Math.min(columns[i].hour + 1, clock.hours))}`;
	const reading = (i: number) =>
		`${times(i)} · ${columns[i].seconds > 0 ? `${duration(columns[i].seconds)} counted` : 'nothing counted'}${
			named ? stacks[i].map((s, k) => (s > 0 ? ` · ${series[k].label} ${duration(s)}` : '')).join('') : ''
		}`;

	let picked = $state<number | null>(null);
	let pointer = $state(false);
	const shown = $derived(picked !== null && picked < columns.length ? picked : null);
	/** A series picked in the legend, followed across the columns. */
	const pick = new Picking();
	const chosen = $derived(series.some((s) => s.id === pick.id) ? pick.id : null);

	function onKey(e: KeyboardEvent) {
		const last = columns.length - 1;
		const at = shown;
		const next = { ArrowRight: at === null ? 0 : at + 1, ArrowLeft: at === null ? last : at - 1, Home: 0, End: last }[e.key];
		if (e.key === 'Escape') picked = null;
		if (next === undefined) return;
		e.preventDefault();
		picked = Math.max(0, Math.min(last, next));
		pointer = false;
	}
	function point(i: number) {
		picked = i;
		pointer = true;
	}

	const table = $derived({
		caption: `Your day: counted time in each hour${named ? ', by app' : ''}`,
		columns: ['Hour', 'Counted', ...(named ? series.map((s) => s.label) : [])],
		rows: columns.map((c, i) => [times(i), duration(c.seconds), ...(named ? stacks[i].map(duration) : [])])
	});
</script>

<ChartFrame
	title="Your day"
	heading={2}
	meta={[named ? 'Counted time in each hour, by app' : 'Counted time in each hour']}
	notes={['One column for each hour, from the first counted one to the last.', 'Point at or tap a column, or focus the chart and use the arrow keys, to read it.']}
	table={columns.length ? table : undefined}
>
	{#if columns.length === 0}
		<p class="quiet">Nothing counted has a time yet today.</p>
	{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot hours" role="group" tabindex="0" aria-label="Your day. Use the left and right arrow keys to read each hour." onkeydown={onKey} onblur={() => !pointer && (picked = null)}>
			<p class="reading" aria-hidden="true">{shown !== null ? reading(shown) : 'Point at or tap an hour to read it.'}</p>
			<div class="chart" aria-hidden="true">
				<div class="scale">
					{#each scale.ticks as t (t)}<span style:bottom="{(t / scale.top) * 100}%">{tickLabel(t)}</span>{/each}
				</div>
				<div class="area">
					{#each scale.ticks as t (t)}<i class="grid" data-base={t === 0 ? '' : undefined} style:bottom="{(t / scale.top) * 100}%"></i>{/each}
					<div class="columns" {@attach intro} onpointerleave={(e) => e.pointerType !== 'touch' && (picked = null)} role="presentation">
						{#each columns as c, i (c.hour)}
							<div class="slot" data-on={shown === i ? '' : undefined} onpointerenter={() => point(i)} onpointerdown={() => point(i)} role="presentation">
								{#if c.seconds > 0}
									<div class="stack" data-dim={shown !== null && shown !== i ? '' : undefined} style:height="{(c.seconds / scale.top) * 100}%" style:--d={stagger(i, columns.length)}>
										{#if i === busiest && shown === null}<b class="peak num">{tickLabel(c.seconds)}</b>{/if}
										<div class="fill">
											{#each stacks[i] as s, k (series[k].id)}
												{#if s > 0}<i data-dim={chosen !== null && chosen !== series[k].id ? '' : undefined} style:flex-grow={s} style:background={series[k].colour}></i>{/if}
											{/each}
										</div>
									</div>
								{/if}
							</div>
						{/each}
					</div>
				</div>
				<span></span>
				<div class="axis mono">
					{#each columns as c, i (c.hour)}<span data-on={shown === i ? '' : undefined}>{from(i).slice(0, 2)}</span>{/each}
				</div>
			</div>
			<p class="pxc-sr" aria-live="polite">{shown !== null && !pointer ? reading(shown) : ''}</p>
		</div>
		{#if named}
			<Legend label="Apps" {pick} items={series.map((s) => ({ id: s.id, label: s.label, colour: s.colour }))} />
		{/if}
	{/if}
</ChartFrame>

<style>
	.hours { container-type: inline-size; }
	.reading { min-height: 19px; margin: 0 0 var(--s-5); overflow: hidden; color: var(--muted); font-variant-numeric: tabular-nums; text-overflow: ellipsis; white-space: nowrap; }
	.chart { display: grid; grid-template-columns: 46px minmax(0, 1fr); row-gap: var(--s-2); }
	.scale { position: relative; }
	.scale span { position: absolute; right: var(--s-2); translate: 0 50%; color: var(--muted); font-size: 11px; line-height: 14px; white-space: nowrap; }
	.area { position: relative; height: 208px; }
	.grid { position: absolute; right: 0; left: 0; height: 1px; background: var(--grid); }
	.grid[data-base] { background: var(--line-strong); }
	.columns, .axis { display: grid; grid-auto-columns: minmax(0, 1fr); grid-auto-flow: column; }
	.columns { position: absolute; inset: 0; }
	.slot { display: flex; min-width: 0; align-items: flex-end; justify-content: center; border-radius: var(--r-block) var(--r-block) 0 0; }
	.slot[data-on] { background: var(--hover); }
	.stack { position: relative; width: min(64%, 48px); min-height: 3px; transition: opacity var(--m-in) var(--ease); }
	.stack[data-dim] { opacity: 0.4; }
	.fill { display: flex; height: 100%; flex-direction: column-reverse; gap: 1px; overflow: hidden; border-radius: 5px 5px 0 0; }
	.fill i { min-height: 1px; flex-basis: 0; transition: opacity var(--m-in) var(--ease); }
	.fill i[data-dim] { opacity: 0.25; }
	.peak { position: absolute; bottom: calc(100% + 3px); left: 50%; translate: -50% 0; font-size: var(--text-xs); line-height: 16px; font-weight: 600; white-space: nowrap; }
	.axis { color: var(--muted); font-size: 11px; line-height: 14px; text-align: center; }
	.axis span[data-on] { color: var(--ink); }

	@container (max-width: 520px) {
		.axis span:nth-child(even) { visibility: hidden; }
	}
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .stack { transform-origin: bottom; animation: grow 0.45s var(--ease) var(--d) backwards; }
	}
	@keyframes grow { from { transform: scaleY(0); } }
	@media (forced-colors: active) {
		.fill i { border: 1px solid Canvas; background: CanvasText !important; forced-color-adjust: none; }
		.grid { background: GrayText; }
	}
</style>
