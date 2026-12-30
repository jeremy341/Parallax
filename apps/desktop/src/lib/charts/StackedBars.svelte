<script lang="ts">
	// One column per day or week, split into named series. The measure is counted time or a count of things.
	import ChartFrame from './ChartFrame.svelte';
	import Legend from './Legend.svelte';
	import Tip from './Tip.svelte';
	import { intro, stagger } from './motion';
	import { Picking } from './picking.svelte';
	import { duration, exactDuration, shortDate } from '$lib/data/format';
	import type { Series, Stack } from '$lib/data/analytics';

	interface Props {
		series: Series[];
		stacks: Stack[];
		weekly?: boolean;
		/** The values are seconds of counted time, or plain counts. */
		measure?: 'time' | 'count';
		title: string;
		/** The range label, e.g. "Last 30 days". */
		rangeLabel: string;
		/** What the series are, for the legend and the table. */
		by: string;
		/** What one column measures: "Counted" or "Prompts". */
		name?: string;
		heading?: 2 | 3;
	}
	let { series, stacks, weekly = false, measure = 'time', title, rangeLabel, by, name = 'Counted', heading }: Props = $props();

	const timed = $derived(measure === 'time');
	const say = (v: number) => (timed ? duration(v) : Math.round(v).toLocaleString('en-US'));
	const sayExactly = (v: number) => (timed ? exactDuration(v) : say(v));
	const HEIGHT = 250;
	const M = { top: 12, right: 8, bottom: 30, left: 50 };
	let width = $state(720);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = HEIGHT - M.top - M.bottom;

	/** A round axis maximum and its ticks, in hours for time. */
	const unit = $derived(timed ? 3600 : 1);
	const axis = $derived.by(() => {
		const most = Math.max(timed ? 0.5 : 1, ...stacks.map((w) => w.total / unit));
		const steps = timed ? [0.25, 0.5, 1, 2, 5, 10, 20, 25, 50, 100] : [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2500, 5000];
		const step = steps.find((s) => most / s <= 5) ?? steps[steps.length - 1];
		const top = Math.ceil(most / step) * step;
		const ticks: number[] = [];
		for (let t = 0; t <= top + 1e-9; t += step) ticks.push(t);
		return { top, ticks };
	});
	/** An axis label. Time reads as on the other charts: "15m", "1h", "1h 15m". */
	const tick = (t: number) => {
		if (!timed) return t.toLocaleString('en-US');
		const minutes = Math.round(t * 60);
		return minutes > 0 && minutes % 60 === 0 ? `${minutes / 60}h` : duration(minutes * 60);
	};
	const y = (at: number) => M.top + plotH - (at / axis.top) * plotH;
	const band = $derived(plotW / stacks.length);
	const barW = $derived(Math.max(3, Math.min(52, band * 0.72)));
	const xOf = (i: number) => M.left + band * i + (band - barW) / 2;
	const labelEvery = $derived(Math.max(1, Math.ceil(58 / band)));
	const partial = $derived(weekly ? stacks.filter((w) => w.days < 7) : []);

	/** A column's segments, bottom to top, each with its own y and height. */
	function segments(w: Stack) {
		let acc = 0;
		const out: { s: Series; y: number; h: number }[] = [];
		w.values.forEach((value, i) => {
			if (value <= 0) return;
			const y0 = y(acc / unit);
			acc += value;
			const y1 = y(acc / unit);
			out.push({ s: series[i], y: y1, h: y0 - y1 });
		});
		return out;
	}
	const path = (x: number, top: number, w: number, h: number) => `M${x},${top + h}V${top}H${x + w}V${top + h}Z`;

	let active = $state<number | null>(null);
	let pointer = $state(false);
	const column = $derived(active === null ? undefined : stacks[active]);
	const label = (w: Stack) => (weekly ? `Week of ${shortDate(w.date)}${w.days < 7 ? `, ${w.days} of 7 days in range` : ''}` : shortDate(w.date));
	const reading = (w: Stack) =>
		`${label(w)}: ${w.total > 0 ? sayExactly(w.total) : 'nothing'}${
			w.total > 0 ? '. ' + w.values.flatMap((v, i) => (v > 0 ? [`${series[i].label} ${say(v)}`] : [])).join(', ') : ''
		}.`;

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.floor((e.clientX - box.left - M.left) / band);
		active = i >= 0 && i < stacks.length ? i : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const last = stacks.length - 1;
		const at = active ?? last;
		const leap = weekly ? 4 : 7;
		const next = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: last, PageUp: at - leap, PageDown: at + leap }[e.key];
		if (e.key === 'Escape') active = null;
		if (next === undefined) return;
		e.preventDefault();
		active = Math.min(last, Math.max(0, next));
		pointer = false;
	}
	const tip = $derived(
		column && active !== null
			? { x: Math.max(100, Math.min(width - 100, M.left + band * active + band / 2)), y: y(column.total / unit), column }
			: undefined
	);
	/** A series picked in the legend, followed across the columns. */
	const pick = new Picking();
	const chosen = $derived(series.some((s) => s.key === pick.id) ? pick.id : null);

	const table = $derived({
		caption: `${title}, ${rangeLabel}`,
		columns: [weekly ? 'Week starting' : 'Date', ...(weekly ? ['Days in range'] : []), name, ...series.map((s) => s.label)],
		rows: stacks.map((w) => [shortDate(w.date), ...(weekly ? [w.days] : []), say(w.total), ...w.values.map((v) => say(v))])
	});
</script>

<ChartFrame
	{title}
	{heading}
	meta={[rangeLabel]}
	notes={[
		`Each column is one ${weekly ? 'week' : 'day'}, split by ${by}.${weekly ? ' Weeks start on Monday.' : ''}`,
		...(partial.length ? [`${partial.length === 1 ? 'One week is' : `${partial.length} weeks are`} only partly in the range.`] : []),
		`Hover a column, or focus the chart and use the left and right arrow keys, to read it.`
	]}
	{table}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div
			class="pxc-plot"
			role="group"
			tabindex="0"
			aria-label="{title}. Use the left and right arrow keys to read each column."
			onkeydown={onKey}
			onblur={() => !pointer && (active = null)}
		>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={() => ((active = null), (pointer = false))}>
				{#each axis.ticks as t (t)}
					{#if t === 0}<line x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} stroke="var(--line-strong)" stroke-width="1" />{/if}
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{tick(t)}</text>
				{/each}
				<g {@attach intro}>
					{#each stacks as w, i (w.date)}
						<g data-mark data-grow="up" data-dim={active !== null && active !== i ? '' : undefined} style:--d={stagger(i, stacks.length)}>
							{#each segments(w) as seg (seg.s.key)}
								<path
									data-mark
									data-dim={chosen !== null && chosen !== seg.s.key ? '' : undefined}
									d={path(xOf(i), seg.y, barW, seg.h)}
									style:fill={seg.s.colour}
									stroke="var(--pxc-surface)"
									stroke-width="1"
								/>
							{/each}
						</g>
					{/each}
				</g>
				{#each stacks as w, i (w.date)}
					{#if i % labelEvery === 0}
						<text x={xOf(i) + barW / 2} y={HEIGHT - 10} text-anchor="middle">{shortDate(w.date)}</text>
					{/if}
				{/each}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{label(t.column)}</b>
					<div class="row"><span>{name}</span><strong>{say(t.column.total)}</strong></div>
					{#each t.column.values as v, i (i)}
						{#if v > 0 && series[i]}
							<div class="row">
								<span><i class="pxc-sw" style:background={series[i].colour}></i>{series[i].label}</span>
								<strong>{say(v)}</strong>
							</div>
						{/if}
					{/each}
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{column && !pointer ? reading(column) : ''}</p>
		</div>
	</div>
	<Legend label={by} {pick} items={series.map((s) => ({ id: s.key, label: s.label, colour: s.colour, value: say(s.value) }))} />
</ChartFrame>

<style>
	.wrap {
		position: relative;
	}
	.pxc-plot {
		position: relative;
	}
</style>
