<script lang="ts" module>
	export interface TrendColumn {
		/** The first date in the column. */
		date: string;
		label: string;
		/** Follows the series, in the same order. */
		values: number[];
		total: number;
		/** Agent runtime: drawn beside the column, never added. */
		agent: number;
		/** What is unusual about it, such as a week only partly in the range. */
		note?: string;
	}
</script>

<script lang="ts">
	// The range as a column per day or week, stacked by kind or by app, with the average drawn across. Agent runtime is
	// a thin striped column beside each one, on the same scale.
	import type { Snippet } from 'svelte';
	import ChartFrame from './ChartFrame.svelte';
	import Legend from './Legend.svelte';
	import Tip from './Tip.svelte';
	import { intro, stagger } from './motion';
	import { Picking } from './picking.svelte';
	import { duration, shortDate } from '$lib/data/format';
	import { tickLabel } from '$lib/data/today';
	import { axisScale } from '$lib/data/trends';
	import type { Series } from '$lib/data/analytics';

	interface Props {
		series: Series[];
		columns: TrendColumn[];
		weekly: boolean;
		title: string;
		meta: string[];
		/** Counted time of an average day, or week. Drawn as a dashed line. */
		average: number;
		/** What the series are, for the legend and the table. */
		by: string;
		noAgent?: boolean;
		actions?: Snippet;
	}
	let { series, columns, weekly, title, meta, average, by, noAgent = false, actions }: Props = $props();
	const uid = $props.id();

	const HEIGHT = 300;
	const M = { top: 10, right: 8, bottom: 26, left: 50 };
	let width = $state(880);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = HEIGHT - M.top - M.bottom;

	// One column is its own average: there is nothing to draw across.
	const averaged = $derived(columns.length > 1 && average > 0);
	const anyAgent = $derived(!noAgent && columns.some((c) => c.agent > 0));
	const most = $derived(Math.max(averaged ? average : 0, ...columns.map((c) => Math.max(c.total, anyAgent ? c.agent : 0))));
	const scale = $derived(axisScale(most));
	const y = (s: number) => M.top + plotH - (s / scale.top) * plotH;
	const band = $derived(plotW / columns.length);
	const barW = $derived(Math.max(2, Math.min(44, band * 0.72)));
	const mainW = $derived(anyAgent ? barW * 0.68 : barW);
	const agentW = $derived(Math.max(1, barW - mainW - 1));
	const xOf = (i: number) => M.left + band * i + (band - barW) / 2;
	// Counted back from the newest, so the last column is always named.
	const every = $derived(Math.max(1, Math.ceil(56 / band)));

	/** A column's pieces from the bottom up; only the top one is rounded. */
	function pieces(column: TrendColumn) {
		let acc = 0;
		const out: { s: Series; y: number; h: number; top: boolean }[] = [];
		column.values.forEach((value, k) => {
			if (value <= 0) return;
			const y0 = y(acc);
			acc += value;
			out.push({ s: series[k], y: y(acc), h: y0 - y(acc), top: false });
		});
		if (out.length) out[out.length - 1].top = true;
		return out;
	}
	function path(x: number, top: number, w: number, h: number, round: boolean) {
		const r = round ? Math.min(3, w / 2, h) : 0;
		return `M${x},${top + h}V${top + r}Q${x},${top} ${x + r},${top}H${x + w - r}Q${x + w},${top} ${x + w},${top + r}V${top + h}Z`;
	}

	let active = $state<number | null>(null);
	let pointer = $state(false);
	const column = $derived(active === null ? undefined : columns[active]);
	const heading = (c: TrendColumn) => `${weekly ? `Week of ${c.label}` : c.label}${c.note ? `, ${c.note}` : ''}`;
	const reading = (c: TrendColumn) => {
		const parts = c.values.flatMap((v, k) => (v > 0 ? [`${series[k].label} ${duration(v)}`] : []));
		return `${heading(c)}: ${duration(c.total)} counted${parts.length > 1 ? `. ${parts.join(', ')}` : ''}${anyAgent ? `. Agent ran ${duration(c.agent)}, not added` : ''}.`;
	};

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.floor((e.clientX - box.left - M.left) / band);
		active = i >= 0 && i < columns.length ? i : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const last = columns.length - 1;
		const at = active ?? last;
		const leap = weekly ? 4 : 7;
		const next = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: last, PageUp: at - leap, PageDown: at + leap }[e.key];
		if (e.key === 'Escape') active = null;
		if (next === undefined) return;
		e.preventDefault();
		active = Math.min(last, Math.max(0, next));
		pointer = false;
	}
	const tip = $derived(column && active !== null ? { x: Math.max(100, Math.min(width - 100, M.left + band * active + band / 2)), y: Math.max(70, y(Math.max(column.total, anyAgent ? column.agent : 0))), column } : undefined);

	const pick = new Picking();
	const chosen = $derived(series.some((s) => s.key === pick.id) ? pick.id : null);

	const table = $derived({
		caption: title,
		columns: [weekly ? 'Week from' : 'Date', 'Counted', ...(series.length > 1 ? series.map((s) => s.label) : []), ...(anyAgent ? ['Agent runtime, not added'] : [])],
		rows: columns.map((c) => [c.label, duration(c.total), ...(series.length > 1 ? c.values.map((v) => duration(v)) : []), ...(anyAgent ? [duration(c.agent)] : [])])
	});
</script>

<ChartFrame
	{title}
	heading={2}
	{meta}
	notes={[
		`Each column is one ${weekly ? 'week, starting on Monday' : 'day'}, split by ${by}.`,
		...(averaged ? [`The dashed line is the average ${weekly ? 'week (seven average days)' : 'day, days with nothing counted included'}.`] : []),
		...(anyAgent ? ['The striped column is agent runtime. It is never added to counted time.'] : []),
		'Hover a column, or focus the chart and use the left and right arrow keys, to read it.'
	]}
	{table}
	{actions}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot" role="group" tabindex="0" aria-label="{title}. Use the left and right arrow keys to read each column." onkeydown={onKey} onblur={() => !pointer && (active = null)}>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (active = null)}>
				<defs>
					<pattern id="{uid}-stripe" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
						<rect width="2" height="5" fill="var(--stripe)" />
					</pattern>
				</defs>
				{#each scale.ticks as t (t)}
					<line x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} stroke={t === 0 ? 'var(--line-strong)' : 'var(--grid)'} />
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{tickLabel(t)}</text>
				{/each}
				<g {@attach intro}>
					{#each columns as c, i (c.date)}
						<g data-mark data-grow="up" data-dim={active !== null && active !== i ? '' : undefined} style:--d={stagger(i, columns.length)}>
							{#each pieces(c) as piece (piece.s.key)}
								<path data-mark data-dim={chosen !== null && chosen !== piece.s.key ? '' : undefined} d={path(xOf(i), piece.y, mainW, piece.h, piece.top)} style:fill={piece.s.colour} stroke="var(--pxc-surface)" stroke-width={piece.h > 3 ? 1 : 0} />
							{/each}
							{#if anyAgent && c.agent > 0}
								<rect x={xOf(i) + mainW + 1} y={y(c.agent)} width={agentW} height={y(0) - y(c.agent)} rx="1" fill="url(#{uid}-stripe)" />
							{/if}
						</g>
					{/each}
				</g>
				{#if averaged}
					<line class="average" x1={M.left} x2={M.left + plotW} y1={y(average)} y2={y(average)} />
				{/if}
				{#each columns as c, i (c.date)}
					{#if (columns.length - 1 - i) % every === 0}
						<text x={Math.min(width - 22, xOf(i) + barW / 2)} y={HEIGHT - 8} text-anchor="middle">{shortDate(c.date)}</text>
					{/if}
				{/each}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{heading(t.column)}</b>
					<div class="row"><span>Counted</span><strong>{duration(t.column.total)}</strong></div>
					{#if series.length > 1}
						{#each t.column.values as v, k (k)}
							{#if v > 0 && series[k]}
								<div class="row"><span><i class="pxc-sw" style:background={series[k].colour}></i>{series[k].label}</span><strong>{duration(v)}</strong></div>
							{/if}
						{/each}
					{/if}
					{#if anyAgent}<div class="row"><span>Agent, not added</span><strong>{duration(t.column.agent)}</strong></div>{/if}
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{column && !pointer ? reading(column) : ''}</p>
		</div>
	</div>
	<div class="keys">
		<Legend label={by} {pick} items={series.map((s) => ({ id: s.key, label: s.label, colour: s.colour, value: duration(s.value) }))} />
		<p>
			{#if averaged}<span><i class="dash" aria-hidden="true"></i>Average {weekly ? 'week' : 'day'} <span class="num">{duration(average)}</span></span>{/if}
			{#if anyAgent}<span><i class="swatch swatch-stripe" aria-hidden="true"></i>Agent runtime, not added</span>{/if}
		</p>
	</div>
</ChartFrame>

<style>
	.wrap, .pxc-plot { position: relative; }
	.average { stroke: var(--ink); stroke-width: 1; stroke-dasharray: 4 4; opacity: 0.55; pointer-events: none; }
	.keys { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 2px var(--s-4); margin-top: var(--s-3); }
	.keys :global(.pxc-legend) { margin: 0; }
	p { display: flex; flex-wrap: wrap; gap: 4px var(--s-4); margin: 0 0 0 auto; color: var(--muted); font-size: 13px; }
	p > span { display: inline-flex; align-items: center; gap: 6px; }
	.dash { width: 14px; border-top: 1px dashed currentColor; }
	@media (forced-colors: active) {
		path { stroke: CanvasText; }
		.average { stroke: CanvasText; opacity: 1; }
	}
</style>
