<script lang="ts" module>
	export interface TrendProject {
		key: string;
		label: string;
		href?: string;
		total: number;
		/** Counted seconds per bucket. */
		values: number[];
	}
</script>

<script lang="ts">
	// A small area chart per project, all on one scale. Pointing at one, or the arrow keys, reads the same day in all.
	import ChartFrame from './ChartFrame.svelte';
	import { intro } from './motion';
	import { duration, shortDate } from '$lib/data/format';
	import type { Bucket } from '$lib/data/trends';

	interface Props {
		rows: TrendProject[];
		buckets: Bucket[];
		weekly: boolean;
		/** How many projects are not shown. */
		more?: number;
	}
	let { rows, buckets, weekly, more = 0 }: Props = $props();

	const H = 56;
	const n = $derived(buckets.length);
	const top = $derived(Math.max(1, ...rows.flatMap((r) => r.values)));
	// Half a bucket of room at each end, so the first and last are as wide as the others.
	const x = (i: number) => ((i + 0.5) / n) * 100;
	const y = (s: number) => H - 1 - (s / top) * (H - 4);
	const line = (values: number[]) => values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(2)},${y(v).toFixed(2)}`).join('');

	let at = $state<number | null>(null);
	let pointer = $state(false);
	const when = (i: number) => (weekly ? `Week of ${shortDate(buckets[i].date)}` : shortDate(buckets[i].date));
	const shown = $derived(at !== null && at < n ? at : null);

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as Element).getBoundingClientRect();
		at = Math.max(0, Math.min(n - 1, Math.floor(((e.clientX - box.left) / box.width) * n)));
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const now = shown ?? n - 1;
		const leap = weekly ? 4 : 7;
		const next = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: n - 1, PageUp: now - leap, PageDown: now + leap }[e.key];
		if (e.key === 'Escape') at = null;
		if (next === undefined) return;
		e.preventDefault();
		at = Math.max(0, Math.min(n - 1, next));
		pointer = false;
	}
	const said = (i: number) => `${when(i)}: ${rows.map((r) => `${r.label} ${duration(r.values[i])}`).join(', ')}.`;

	const table = $derived({
		caption: `Counted time by project and ${weekly ? 'week' : 'day'}`,
		columns: [weekly ? 'Week from' : 'Date', ...rows.map((r) => r.label)],
		rows: buckets.map((b, i) => [shortDate(b.date), ...rows.map((r) => duration(r.values[i]))])
	});
</script>

<ChartFrame
	title="Projects over time"
	heading={2}
	meta={[`${weekly ? 'Each week' : 'Each day'} of counted time. Every box has the same scale, up to ${duration(top)}.`]}
	notes={['One box per project, the ones with the most time first.', 'Point at any box, or focus the charts and use the left and right arrow keys, to read the same day in all of them.']}
	{table}
>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div class="pxc-plot" role="group" tabindex="0" aria-label="Projects over time. Use the left and right arrow keys to read one day in every box." onkeydown={onKey} onblur={() => !pointer && (at = null)}>
		<p class="when" aria-hidden="true">
			<span>{shortDate(buckets[0].date)}</span>
			<b>{shown === null ? 'Totals for the range' : when(shown)}</b>
			<span>{shortDate(buckets[n - 1].date)}</span>
		</p>
		<ul>
			{#each rows as row (row.key)}
				<li>
					<p class="top">
						<span class="name">
							{#if row.href}<a href={row.href}>{row.label}</a>{:else}{row.label}{/if}
						</span>
						<b class="num">{duration(shown === null ? row.total : row.values[shown])}</b>
					</p>
					<div class="chart" role="presentation" onpointermove={onMove} onpointerdown={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (at = null)}>
						<svg viewBox="0 0 100 {H}" height={H} preserveAspectRatio="none" aria-hidden="true" {@attach intro}>
							<g data-grow="wipe">
								<path class="area" d="{line(row.values)}L{x(n - 1)},{H - 1}L{x(0)},{H - 1}Z" />
								<path class="line" d={line(row.values)} />
							</g>
							<line class="base" x1="0" x2="100" y1={H - 1} y2={H - 1} />
							{#if shown !== null}<line class="cursor" x1={x(shown)} x2={x(shown)} y1="0" y2={H - 1} />{/if}
						</svg>
						{#if shown !== null}<i class="dot" style:left="{x(shown)}%" style:top="{y(row.values[shown])}px"></i>{/if}
					</div>
				</li>
			{/each}
		</ul>
		<p class="pxc-sr" aria-live="polite">{shown !== null && !pointer ? said(shown) : ''}</p>
	</div>
	{#if more > 0}<p class="more"><a href="/projects">{more} more on Projects</a></p>{/if}
</ChartFrame>

<style>
	ul { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s-5) var(--s-5); margin: 0; padding: 0; list-style: none; }
	@media (max-width: 1060px) {
		ul { grid-template-columns: repeat(2, minmax(0, 1fr)); }
	}
	li { min-width: 0; }
	ul > :only-child { grid-column: 1 / -1; }
	.when { display: flex; justify-content: space-between; gap: var(--s-3); margin-bottom: var(--s-3); color: var(--muted); font-size: 11px; line-height: 16px; }
	.when b { color: var(--ink); font-weight: 600; }
	.top { display: flex; align-items: baseline; justify-content: space-between; gap: var(--s-2); margin-bottom: 4px; }
	.name { min-width: 0; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	.top b { flex: none; font-weight: 600; }
	.chart { position: relative; }
	path, line { vector-effect: non-scaling-stroke; }
	.area { fill: var(--accent-tint); }
	.line { fill: none; stroke: var(--accent); stroke-width: 1.5; stroke-linejoin: round; }
	.base { stroke: var(--line-strong); }
	.cursor { stroke: var(--muted); }
	.dot { position: absolute; width: 8px; height: 8px; margin: -4px 0 0 -4px; border: 2px solid var(--surface); border-radius: 50%; background: var(--accent); box-sizing: content-box; margin: -6px 0 0 -6px; pointer-events: none; }
	.more { margin-top: var(--s-3); font-size: var(--text-xs); }
	.more a { text-decoration: underline; color: var(--muted); }
	@media (forced-colors: active) {
		.area { fill: none; }
		.line, .base, .cursor { stroke: CanvasText; }
		.dot { background: CanvasText; }
	}
</style>
