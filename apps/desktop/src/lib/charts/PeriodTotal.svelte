<script lang="ts">
	// The range's counted time added up day by day, over the same-length period before it where the history covers one.
	import ChartFrame from './ChartFrame.svelte';
	import Tip from './Tip.svelte';
	import { intro } from './motion';
	import { duration, shortDate } from '$lib/data/format';
	import { tickLabel } from '$lib/data/today';
	import { axisScale, minuteChange } from '$lib/data/trends';

	interface Line {
		dates: string[];
		/** The total reached by the end of each date. */
		totals: number[];
	}
	interface Props {
		current: Line;
		previous?: Line;
		/** Why there is no earlier line. */
		missing?: string;
		/** The last date is today, which isn't over. */
		partial?: boolean;
	}
	let { current, previous, missing, partial = false }: Props = $props();

	/** The chart takes whatever height the card has beside its neighbour, and never less than this. */
	let tall = $state(262);
	const HEIGHT = $derived(Math.max(262, tall));
	const M = { top: 14, right: 58, bottom: 24, left: 50 };
	let width = $state(520);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = $derived(HEIGHT - M.top - M.bottom);

	const n = $derived(current.dates.length);
	const end = $derived(current.totals[n - 1] ?? 0);
	const before = $derived(previous?.totals[previous.totals.length - 1]);
	const scale = $derived(axisScale(Math.max(end, before ?? 0)));
	const x = (i: number) => M.left + (n > 1 ? i / (n - 1) : 1) * plotW;
	const y = (s: number) => M.top + plotH - (s / scale.top) * plotH;
	const line = (totals: readonly number[]) => totals.map((s, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(s).toFixed(1)}`).join('');
	const area = $derived(`${line(current.totals)}L${x(n - 1)},${y(0)}L${x(0)},${y(0)}Z`);
	const every = $derived(Math.max(1, Math.ceil((60 * n) / plotW)));
	// The two end labels stay apart however close the lines end.
	const beforeY = $derived(before === undefined ? 0 : Math.abs(y(before) - y(end)) < 14 ? y(end) + (before > end ? -14 : 14) : y(before));

	const verdict = $derived.by(() => {
		if (before === undefined) return missing;
		const change = minuteChange(end, before);
		const what = n === 1 ? 'the day before' : `the ${n} days before`;
		return change === 0 ? `About the same as ${what}.` : `${duration(Math.abs(change))} ${change > 0 ? 'more' : 'less'} than ${what}${partial ? ', with today still going' : ''}.`;
	});
	const earlier = $derived(previous ? `${shortDate(previous.dates[0])} to ${shortDate(previous.dates[previous.dates.length - 1])}` : '');

	let at = $state<number | null>(null);
	let pointer = $state(false);
	const own = (line: Line, i: number) => line.totals[i] - (i ? line.totals[i - 1] : 0);
	const said = (i: number) =>
		`${shortDate(current.dates[i])}: ${duration(current.totals[i])} so far in the range, ${duration(own(current, i))} that day.${previous ? ` By ${shortDate(previous.dates[i])} of the period before: ${duration(previous.totals[i])}.` : ''}`;
	const tip = $derived(at === null || at >= n ? undefined : { x: Math.max(92, Math.min(width - 92, x(at))), y: M.top + 44, i: at });

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.round(((e.clientX - box.left - M.left) / plotW) * (n - 1));
		at = i >= 0 && i < n ? i : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const now = at ?? n - 1;
		const next = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: n - 1, PageUp: now - 7, PageDown: now + 7 }[e.key];
		if (e.key === 'Escape') at = null;
		if (next === undefined) return;
		e.preventDefault();
		at = Math.max(0, Math.min(n - 1, next));
		pointer = false;
	}

	const table = $derived({
		caption: 'Counted time added up through the range',
		columns: ['Date', 'That day', 'So far', ...(previous ? ['Earlier date', 'So far then'] : [])],
		rows: current.dates.map((d, i) => [shortDate(d), duration(own(current, i)), duration(current.totals[i]), ...(previous ? [shortDate(previous.dates[i]), duration(previous.totals[i])] : [])])
	});
</script>

<div class="period">
<ChartFrame
	title="Adding up"
	heading={2}
	meta={verdict ? [verdict] : []}
	notes={[
		'The line rises on days with counted time and stays flat on days with none.',
		...(previous ? [`The dashed line is ${earlier}, lined up day for day.`] : []),
		'Point at the chart, or focus it and use the left and right arrow keys, to read it.'
	]}
	{table}
>
	<div class="wrap" bind:clientWidth={width} bind:clientHeight={tall}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot" role="group" tabindex="0" aria-label="Counted time added up through the range. Use the left and right arrow keys to read it." onkeydown={onKey} onblur={() => !pointer && (at = null)}>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (at = null)}>
				{#each scale.ticks as t (t)}
					<line x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} stroke={t === 0 ? 'var(--line-strong)' : 'var(--grid)'} />
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{tickLabel(t)}</text>
				{/each}
				{#each current.dates as date, i (date)}
					{#if (n - 1 - i) % every === 0}
						<text x={x(i)} y={HEIGHT - 6} text-anchor="middle">{shortDate(date)}</text>
					{/if}
				{/each}
				<g {@attach intro}>
					<g data-grow="wipe">
						<path class="area" d={area} />
						{#if previous}<path class="before" d={line(previous.totals)} />{/if}
						<path class="now" d={line(current.totals)} />
						<circle class="dot" cx={x(n - 1)} cy={y(end)} r="4.5" />
					</g>
				</g>
				<text class="end" x={x(n - 1) + 9} y={y(end) + 4}>{duration(end)}</text>
				{#if before !== undefined}<text x={x(n - 1) + 9} y={beforeY + 4}>{duration(before)}</text>{/if}
				{#if at !== null && at < n}
					<line class="cursor" x1={x(at)} x2={x(at)} y1={M.top} y2={y(0)} />
					{#if previous}<circle class="mark before-mark" cx={x(at)} cy={y(previous.totals[at])} r="3.5" />{/if}
					<circle class="mark" cx={x(at)} cy={y(current.totals[at])} r="3.5" />
				{/if}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{shortDate(current.dates[t.i])}</b>
					<div class="row"><span>So far</span><strong>{duration(current.totals[t.i])}</strong></div>
					<div class="row"><span>That day</span><strong>{duration(own(current, t.i))}</strong></div>
					{#if previous}<div class="row"><span>By {shortDate(previous.dates[t.i])}</span><strong>{duration(previous.totals[t.i])}</strong></div>{/if}
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{at !== null && at < n && !pointer ? said(at) : ''}</p>
		</div>
	</div>
	<ul class="pxc-legend" aria-label="Lines">
		<li><span class="item"><i class="pxc-sw line" style:--c="var(--accent)" aria-hidden="true"></i>This range</span></li>
		{#if previous}<li><span class="item"><i class="pxc-sw dashed" style:--c="var(--muted)" aria-hidden="true"></i>{earlier}</span></li>{/if}
	</ul>
</ChartFrame>
</div>

<style>
	.period { height: 100%; }
	.period :global(.pxc) { display: flex; flex-direction: column; height: 100%; }
	.wrap { position: relative; flex: 1 0 262px; }
	.pxc-plot { position: absolute; inset: 0; }
	path { fill: none; stroke-linejoin: round; stroke-linecap: round; }
	.area { fill: var(--accent-tint); }
	.now { stroke: var(--accent); stroke-width: 2.5; }
	.before { stroke: var(--muted); stroke-width: 1.5; stroke-dasharray: 5 4; stroke-linecap: butt; }
	.dot, .mark { fill: var(--accent); stroke: var(--pxc-surface); stroke-width: 2; }
	.before-mark { fill: var(--muted); }
	.cursor { stroke: var(--line-strong); }
	svg text.end { fill: var(--ink); font-weight: 600; }
	@media (forced-colors: active) {
		.area { fill: none; }
		.now, .cursor { stroke: CanvasText; }
		.before { stroke: GrayText; }
		.dot, .mark { fill: CanvasText; }
	}
</style>
