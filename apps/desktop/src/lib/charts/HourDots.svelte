<script lang="ts">
	// Every day of the range as a column of 24 hours, a dot where time was counted: the fuller the hour, the bigger the
	// dot. Beside it, what each hour adds up to over all the days.
	import ChartFrame from './ChartFrame.svelte';
	import Tip from './Tip.svelte';
	import { duration, longDate, shortDate } from '$lib/data/format';
	import { hourTotals } from '$lib/data/habits';

	interface Props {
		dates: string[];
		/** Counted seconds: a row per date, 24 hours in each. */
		grid: number[][];
		rangeLabel: string;
	}
	let { dates, grid, rangeLabel }: Props = $props();

	const ROW = 14;
	const TOP = 4;
	const HEIGHT = TOP + 24 * ROW + 24;
	const LEFT = 30;
	let width = $state(900);

	/** Room for the totals: a bar and its figure. */
	const side = $derived(width < 640 ? 100 : 170);
	const plotW = $derived(Math.max(60, width - LEFT - side - 16));
	// Where the columns would be too thin, only the newest days are drawn. The totals still cover all of them.
	const fits = $derived(Math.max(7, Math.floor(plotW / 7)));
	const first = $derived(Math.max(0, dates.length - fits));
	const shown = $derived(dates.slice(first));
	const colW = $derived(plotW / shown.length);
	const plotEnd = $derived(LEFT + colW * shown.length);
	const x = (i: number) => LEFT + colW * i + colW / 2;
	const y = (h: number) => TOP + ROW * h + ROW / 2;
	const most = $derived(Math.max(1, Math.min(colW, ROW) / 2 - 0.5));
	// The area of a dot is the share of the hour that was counted.
	const radius = (s: number) => Math.max(1.5, Math.sqrt(Math.min(1, s / 3600)) * most);

	const totals = $derived(hourTotals(grid));
	const peak = $derived(Math.max(1, ...totals));
	const barMax = $derived(side - 64);
	const barX = $derived(width - side);
	const every = $derived(Math.max(1, Math.ceil(52 / colW)));
	const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
	const span = (h: number) => `${clock(h)} to ${clock(h + 1)}`;

	let at = $state<{ i: number; h: number } | null>(null);
	let pointer = $state(false);
	const cell = $derived(at && at.i < shown.length ? at : null);
	const value = (i: number, h: number) => grid[first + i]?.[h] ?? 0;
	const said = (c: { i: number; h: number }) => `${longDate(shown[c.i])}, ${span(c.h)}: ${value(c.i, c.h) > 0 ? duration(value(c.i, c.h)) : 'nothing'} counted.`;

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.floor((e.clientX - box.left - LEFT) / colW);
		const h = Math.floor((e.clientY - box.top - TOP) / ROW);
		at = i >= 0 && i < shown.length && h >= 0 && h < 24 ? { i, h } : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const now = cell ?? { i: shown.length - 1, h: Math.max(0, totals.indexOf(Math.max(...totals))) };
		let { i, h } = now;
		if (e.key === 'ArrowLeft') i--;
		else if (e.key === 'ArrowRight') i++;
		else if (e.key === 'ArrowUp') h--;
		else if (e.key === 'ArrowDown') h++;
		else if (e.key === 'Home') i = 0;
		else if (e.key === 'End') i = shown.length - 1;
		else if (e.key === 'Escape') return void (at = null);
		else return;
		e.preventDefault();
		at = { i: Math.max(0, Math.min(shown.length - 1, i)), h: Math.max(0, Math.min(23, h)) };
		pointer = false;
	}
	const tip = $derived(cell ? { x: Math.max(90, Math.min(width - 90, x(cell.i))), y: Math.max(48, y(cell.h) - 4), ...cell } : undefined);

	const table = $derived({
		caption: `Counted time by hour of the day, ${rangeLabel}`,
		columns: ['Date', 'Counted', 'Hours with counted time'],
		rows: [
			...dates.map((d, i) => [shortDate(d), duration(grid[i].reduce((a, b) => a + b, 0)), grid[i].flatMap((s, h) => (s > 0 ? [`${clock(h).slice(0, 2)} (${duration(s)})`] : [])).join(', ') || '–']),
			...totals.flatMap((s, h) => (s > 0 ? [[`All days, ${span(h)}`, duration(s), '']] : []))
		]
	});
</script>

<ChartFrame
	title="Hour by hour, day by day"
	heading={2}
	meta={[`${first > 0 ? `The newest ${shown.length} days` : rangeLabel}. A dot is an hour with counted time: the bigger, the more of it.`]}
	notes={[
		'Each column is a day and each row an hour of your local time. A full dot is a whole hour.',
		`The bars on the right add up each hour over ${first > 0 ? `all ${dates.length} days of the range` : 'these days'}.`,
		'Hover an hour, or focus the chart and use the arrow keys, to read it.'
	]}
	{table}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot" role="group" tabindex="0" aria-label="Counted time by day and hour. Use the arrow keys to read each hour." onkeydown={onKey} onblur={() => !pointer && (at = null)}>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (at = null)}>
				{#each [0, 6, 12, 18, 24] as h (h)}
					<line x1={LEFT} x2={plotEnd} y1={TOP + ROW * h} y2={TOP + ROW * h} stroke="var(--grid)" />
					<line x1={barX} x2={width} y1={TOP + ROW * h} y2={TOP + ROW * h} stroke="var(--grid)" />
				{/each}
				{#each [0, 3, 6, 9, 12, 15, 18, 21] as h (h)}
					<text x={LEFT - 8} y={y(h) + 4} text-anchor="end">{clock(h).slice(0, 2)}</text>
				{/each}
				{#if cell}
					<rect class="band" x={x(cell.i) - colW / 2} y={TOP} width={colW} height={ROW * 24} />
					<rect class="band" x={LEFT} y={TOP + ROW * cell.h} width={plotEnd - LEFT} height={ROW} />
				{/if}
				{#each shown as date, i (date)}
					{#each grid[first + i] as s, h (h)}
						{#if s > 0}
							<circle cx={x(i)} cy={y(h)} r={radius(s)} />
						{:else}
							<circle class="none" cx={x(i)} cy={y(h)} r="0.9" />
						{/if}
					{/each}
					{#if (shown.length - 1 - i) % every === 0}
						<text x={Math.max(LEFT + 16, x(i))} y={HEIGHT - 6} text-anchor="middle">{shortDate(date)}</text>
					{/if}
				{/each}
				{#if cell}<circle class="ringed" cx={x(cell.i)} cy={y(cell.h)} r={(value(cell.i, cell.h) > 0 ? radius(value(cell.i, cell.h)) : 2) + 2} />{/if}
				{#each totals as s, h (h)}
					{#if s > 0}
						<rect class="total" data-mark data-dim={cell && cell.h !== h ? '' : undefined} x={barX} y={y(h) - 4} width={Math.max(2, (s / peak) * barMax)} height="8" rx="2" />
						<text class="figure" class:top={s === peak} x={barX + Math.max(2, (s / peak) * barMax) + 6} y={y(h) + 4}>{duration(s)}</text>
					{/if}
				{/each}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{shortDate(shown[t.i])}, {span(t.h)}</b>
					<div class="row"><span>Counted</span><strong>{value(t.i, t.h) > 0 ? duration(value(t.i, t.h)) : 'none'}</strong></div>
					<div class="row"><span>This hour, all days</span><strong>{duration(totals[t.h])}</strong></div>
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{cell && !pointer ? said(cell) : ''}</p>
		</div>
	</div>
	<div class="key" aria-hidden="true">
		<span><i style:--d="6px"></i>15 minutes</span>
		<span><i style:--d="9px"></i>30 minutes</span>
		<span><i style:--d="13px"></i>A full hour</span>
	</div>
</ChartFrame>

<style>
	.wrap, .pxc-plot { position: relative; }
	circle { fill: var(--accent); }
	circle.none { fill: var(--line-strong); }
	circle.ringed { fill: none; stroke: var(--ink); stroke-width: 1.5; }
	.band { fill: var(--hover); }
	.total { fill: var(--accent); }
	svg text.figure { font-size: 10px; }
	svg text.figure.top { fill: var(--ink); font-weight: 600; }
	.key { display: flex; flex-wrap: wrap; gap: var(--s-4); margin-top: var(--s-2); color: var(--muted); font-size: 11px; }
	.key span { display: inline-flex; align-items: center; gap: 6px; }
	.key i { width: var(--d); height: var(--d); border-radius: 50%; background: var(--accent); }
	@media (forced-colors: active) {
		circle, .total, .key i { fill: CanvasText; background: CanvasText; }
		circle.none { fill: GrayText; }
		circle.ringed { fill: none; stroke: Highlight; }
	}
</style>
