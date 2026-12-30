<script lang="ts">
	// Which weekdays prompts go out on: seven spokes, Monday at the top, each reaching the average for that weekday. The
	// number is written at the end of every spoke. One tab stop, arrow keys to read a day.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { intro } from '$lib/charts/motion';
	import type { Weekday } from '$lib/data/prompts';

	interface Props {
		/** Monday first. */
		week: Weekday[];
		rangeLabel: string;
	}
	let { week, rangeLabel }: Props = $props();

	const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const R = 92;
	const RINGS = [0.25, 0.5, 0.75, 1];

	const most = $derived(Math.max(1, ...week.map((d) => d.average)));
	const top = $derived(week.reduce((best, d, i) => (d.average > week[best].average ? i : best), 0));
	const say = (n: number) => (n > 0 && n < 10 ? (Math.round(n * 10) / 10).toLocaleString('en-US') : Math.round(n).toLocaleString('en-US'));
	const point = (i: number, r: number) => {
		const a = (i / 7) * Math.PI * 2;
		return { x: r * Math.sin(a), y: -r * Math.cos(a) };
	};
	const path = (radius: (i: number) => number) =>
		week.map((_, i) => `${i ? 'L' : 'M'}${point(i, radius(i)).x.toFixed(2)} ${point(i, radius(i)).y.toFixed(2)}`).join('') + 'Z';
	const shape = $derived(path((i) => (week[i].average / most) * R));
	/** Where a spoke's label sits, and which side of that point it hangs on. */
	const label = (i: number) => {
		const { x, y } = point(i, R + 14);
		return { x, y: y + (y < -R ? -6 : y > R * 0.6 ? 8 : 0), anchor: Math.abs(x) < 8 ? 'middle' : x > 0 ? 'start' : 'end' };
	};

	let picked = $state<number | null>(null);
	let pointer = $state(false);
	const shown = $derived(picked ?? top);
	const reading = (i: number) => {
		const d = week[i];
		if (!d.days) return `No ${DAYS[i]} is in this range.`;
		if (d.days === 1) return `${DAYS[i]}: ${d.prompts.toLocaleString('en-US')} prompts.`;
		return `${DAYS[i]}: ${say(d.average)} prompts on average, ${d.prompts.toLocaleString('en-US')} over ${d.days} ${DAYS[i]}s.`;
	};

	function onKey(e: KeyboardEvent) {
		const now = picked ?? top;
		const next = { ArrowRight: now + 1, ArrowDown: now + 1, ArrowLeft: now - 1, ArrowUp: now - 1, Home: 0, End: 6 }[e.key];
		if (e.key === 'Escape') picked = null;
		if (next === undefined) return;
		e.preventDefault();
		picked = (next + 7) % 7;
		pointer = false;
	}

	const table = $derived({
		caption: `Prompts by weekday, ${rangeLabel}`,
		columns: ['Weekday', 'Average', 'Prompts', 'Days in range'],
		rows: week.map((d, i) => [DAYS[i], d.days ? say(d.average) : '–', d.prompts.toLocaleString('en-US'), d.days])
	});
</script>

<ChartFrame
	title="Prompts through the week"
	heading={2}
	meta={[week.every((d) => d.days <= 1) ? 'Prompts on each weekday' : 'Average prompts on each weekday']}
	notes={[
		'Each spoke is a weekday. It reaches further the more prompts were sent on one, on average, counting days with none.',
		'Hover a day, or focus the chart and use the arrow keys, to read it.'
	]}
	{table}
>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div
		class="pxc-plot radar"
		role="group"
		tabindex="0"
		aria-label="Prompts through the week. Use the arrow keys to read each day."
		onkeydown={onKey}
		onblur={() => !pointer && (picked = null)}
	>
		<svg viewBox="-150 -122 300 244" aria-hidden="true" onpointerleave={() => ((picked = null), (pointer = false))} {@attach intro}>
			{#each RINGS as ring (ring)}
				<path class="ring" d={path(() => R * ring)} />
			{/each}
			{#each week as _, i (i)}
				<line class="spoke" data-on={picked === i ? '' : undefined} x1="0" y1="0" x2={point(i, R).x} y2={point(i, R).y} />
			{/each}
			<path class="shape" d={shape} />
			{#each week as d, i (i)}
				{#if d.days}
					<circle class="dot" data-on={shown === i ? '' : undefined} cx={point(i, (d.average / most) * R).x} cy={point(i, (d.average / most) * R).y} r={shown === i ? 4.5 : 3} />
				{/if}
			{/each}
			{#each week as d, i (i)}
				{@const l = label(i)}
				<text x={l.x} y={l.y} text-anchor={l.anchor} dominant-baseline="middle">
					<tspan>{DAYS[i].slice(0, 3)}</tspan>
					<tspan class="n" data-on={shown === i ? '' : undefined} dx="4">{d.days ? say(d.average) : '–'}</tspan>
				</text>
				<!-- A wide slice around each spoke to point at. -->
				<path
					class="hit"
					d="M0 0L{point(i - 0.5, R + 30).x} {point(i - 0.5, R + 30).y}L{point(i + 0.5, R + 30).x} {point(i + 0.5, R + 30).y}Z"
					onpointerenter={() => ((picked = i), (pointer = true))}
					role="presentation"
				/>
			{/each}
		</svg>
		<p class="pxc-sr" aria-live="polite">{picked !== null && !pointer ? reading(picked) : ''}</p>
	</div>
	<p class="read" aria-hidden="true">{reading(shown)}</p>
</ChartFrame>

<style>
	.radar { max-width: 380px; margin-inline: auto; }
	.ring { fill: none; stroke: var(--pxc-grid); stroke-width: 1; }
	.spoke { stroke: var(--pxc-grid); stroke-width: 1; }
	.spoke[data-on] { stroke: var(--pxc-dim); }
	.shape { fill: color-mix(in oklab, var(--pxc-ink) 10%, transparent); stroke: var(--pxc-ink); stroke-width: 1.5; stroke-linejoin: round; }
	.dot { fill: var(--pxc-ink); stroke: var(--pxc-surface); stroke-width: 1.5; }
	.dot[data-on] { fill: var(--accent); }
	.radar text .n { fill: var(--pxc-ink); font-weight: 600; }
	.hit { fill: transparent; }
	.read { margin: var(--s-2) 0 0; color: var(--muted); font-size: var(--text-xs); text-align: center; }
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .shape { animation: open 0.5s var(--ease) backwards; }
	}
	@keyframes open { from { opacity: 0; transform: scale(0.6); } }
	@media (forced-colors: active) {
		.ring, .spoke { stroke: GrayText; }
		.shape { fill: none; stroke: CanvasText; }
		.dot { fill: CanvasText; }
	}
</style>
