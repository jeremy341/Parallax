<script lang="ts">
	// The words written in prompts, day by day, as one area. A day without prompts is at zero: nothing was written to a
	// connected tool. The largest day is named on the chart.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import Tip from '$lib/charts/Tip.svelte';
	import { intro } from '$lib/charts/motion';
	import { longDate, shortDate } from '$lib/data/format';
	import { countScale, shortCount } from '$lib/data/prompts';

	interface Props {
		days: { date: string; words: number; prompts: number }[];
		rangeLabel: string;
	}
	let { days, rangeLabel }: Props = $props();

	const HEIGHT = 220;
	const M = { top: 22, right: 14, bottom: 26, left: 44 };
	let width = $state(720);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = HEIGHT - M.top - M.bottom;

	const peak = $derived(days.reduce((best, d, i) => (d.words > days[best].words ? i : best), 0));
	const scale = $derived(countScale(days[peak]?.words ?? 0));
	const x = (i: number) => M.left + (days.length > 1 ? (i / (days.length - 1)) * plotW : plotW / 2);
	const y = (words: number) => M.top + plotH - (words / scale.top) * plotH;
	const line = $derived(days.map((d, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(d.words).toFixed(1)}`).join(''));
	const area = $derived(`${line}L${x(days.length - 1).toFixed(1)},${y(0)}L${x(0).toFixed(1)},${y(0)}Z`);
	const step = $derived(days.length > 1 ? plotW / (days.length - 1) : plotW);
	const labelEvery = $derived(Math.max(1, Math.ceil(58 / step)));

	const n = (v: number) => v.toLocaleString('en-US');
	let active = $state<number | null>(null);
	let pointer = $state(false);
	const tip = $derived(
		active !== null && days[active] ? { x: Math.max(90, Math.min(width - 90, x(active))), y: Math.max(64, y(days[active].words)), day: days[active] } : undefined
	);
	const reading = (i: number) => `${longDate(days[i].date)}: ${n(days[i].words)} words in ${n(days[i].prompts)} prompts.`;

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.round((e.clientX - box.left - M.left) / step);
		active = i >= 0 && i < days.length ? i : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const last = days.length - 1;
		const at = active ?? last;
		const next = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: last, PageUp: at - 7, PageDown: at + 7 }[e.key];
		if (e.key === 'Escape') active = null;
		if (next === undefined) return;
		e.preventDefault();
		active = Math.min(last, Math.max(0, next));
		pointer = false;
	}

	const table = $derived({
		caption: `Words written in prompts per day, ${rangeLabel}`,
		columns: ['Date', 'Words', 'Prompts'],
		rows: days.map((d) => [shortDate(d.date), n(d.words), n(d.prompts)])
	});
</script>

<ChartFrame
	title="Words you wrote"
	heading={2}
	meta={[`In prompts, per day, ${rangeLabel}`]}
	notes={['The words in the prompts connected tools reported, added up for each day. Only the counts are kept, never the text.', 'Hover the chart, or focus it and use the left and right arrow keys, to read one day.']}
	{table}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div
			class="pxc-plot"
			role="group"
			tabindex="0"
			aria-label="Words written in prompts per day. Use the left and right arrow keys to read each day."
			onkeydown={onKey}
			onblur={() => !pointer && (active = null)}
		>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={() => ((active = null), (pointer = false))} {@attach intro}>
				{#each scale.ticks as t (t)}
					<line class="grid" data-base={t === 0 ? '' : undefined} x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} />
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{shortCount(t)}</text>
				{/each}
				<g data-grow="wipe">
					<path class="area" d={area} />
					<path class="line" d={line} />
				</g>
				{#if days[peak]?.words > 0}
					<circle class="dot" cx={x(peak)} cy={y(days[peak].words)} r="3.5" />
					<text class="peak" x={Math.max(M.left + 30, Math.min(width - M.right - 30, x(peak)))} y={y(days[peak].words) - 9} text-anchor="middle">{n(days[peak].words)}</text>
				{/if}
				{#if active !== null && days[active]}
					<line class="cursor" x1={x(active)} x2={x(active)} y1={M.top} y2={y(0)} />
					<circle class="dot" cx={x(active)} cy={y(days[active].words)} r="4.5" />
				{/if}
				{#each days as d, i (d.date)}
					{#if i % labelEvery === 0}
						<text x={x(i)} y={HEIGHT - 8} text-anchor={i === 0 ? 'start' : 'middle'}>{shortDate(d.date)}</text>
					{/if}
				{/each}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{shortDate(t.day.date)}</b>
					<div class="row"><span>Words</span><strong>{n(t.day.words)}</strong></div>
					<div class="row"><span>Prompts</span><strong>{n(t.day.prompts)}</strong></div>
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{active !== null && !pointer ? reading(active) : ''}</p>
		</div>
	</div>
</ChartFrame>

<style>
	.wrap, .pxc-plot { position: relative; }
	.grid { stroke: var(--pxc-grid); stroke-width: 1; }
	.grid[data-base] { stroke: var(--line-strong); }
	.area { fill: color-mix(in oklab, var(--pxc-ink) 9%, transparent); }
	.line { fill: none; stroke: var(--pxc-ink); stroke-width: 1.75; stroke-linejoin: round; }
	.dot { fill: var(--pxc-ink); stroke: var(--pxc-surface); stroke-width: 2; }
	.cursor { stroke: var(--pxc-dim); stroke-width: 1; stroke-dasharray: 3 3; }
	svg text.peak { fill: var(--pxc-ink); font-weight: 600; }
	@media (forced-colors: active) {
		.area { fill: none; }
		.line, .cursor { stroke: CanvasText; }
		.dot { fill: CanvasText; }
	}
</style>
