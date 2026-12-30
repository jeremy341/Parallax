<script lang="ts">
	// The average counted time of each weekday, around a seven-pointed web. The figures are written at the points.
	import ChartFrame from './ChartFrame.svelte';
	import { intro } from './motion';
	import { duration } from '$lib/data/format';
	import { tickLabel, timeScale } from '$lib/data/today';
	import type { Weekday } from '$lib/data/habits';

	interface Props {
		/** Monday first. */
		days: Weekday[];
		rangeLabel: string;
	}
	let { days, rangeLabel }: Props = $props();

	const SHORT = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
	const LONG = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const R = 92;

	const best = $derived(days.reduce((top, d, i) => (d.average > days[top].average ? i : top), 0));
	const scale = $derived(timeScale(days[best].average));
	const angle = (i: number) => (i / 7) * Math.PI * 2;
	const px = (r: number, i: number) => +(r * Math.sin(angle(i))).toFixed(2);
	const py = (r: number, i: number) => +(-r * Math.cos(angle(i))).toFixed(2);
	const web = (r: number) => `M${SHORT.map((_, i) => `${px(r, i)},${py(r, i)}`).join('L')}Z`;
	const shape = $derived(`M${days.map((d, i) => `${px((d.average / scale.top) * R, i)},${py((d.average / scale.top) * R, i)}`).join('L')}Z`);

	let at = $state<number | null>(null);
	let pointer = $state(false);
	const said = (i: number) => `${LONG[i]}: ${duration(days[i].average)} on average, ${duration(days[i].total)} over ${days[i].days} ${days[i].days === 1 ? LONG[i] : `${LONG[i]}s`}.`;

	function onKey(e: KeyboardEvent) {
		const now = at ?? best;
		const next = { ArrowRight: now + 1, ArrowDown: now + 1, ArrowLeft: now - 1, ArrowUp: now - 1, Home: 0, End: 6 }[e.key];
		if (e.key === 'Escape') at = null;
		if (next === undefined) return;
		e.preventDefault();
		at = (next + 7) % 7;
		pointer = false;
	}
	function onMove(e: PointerEvent) {
		const svg = e.currentTarget as SVGSVGElement;
		const point = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM()!.inverse());
		const turn = Math.atan2(point.x, -point.y) / (Math.PI * 2);
		at = (Math.round(turn * 7) + 7) % 7;
		pointer = true;
	}

	const table = $derived({
		caption: `Counted time by weekday, ${rangeLabel}`,
		columns: ['Weekday', 'Average', 'Total', 'Times in range'],
		rows: days.map((d, i) => [LONG[i], duration(d.average), duration(d.total), d.days])
	});
</script>

<div class="week">
<ChartFrame
	title="Your week"
	heading={2}
	meta={[`Counted time on an average day of each weekday${days[best].average > 0 ? `. Each ring is ${tickLabel(scale.ticks[1])}.` : ''}`]}
	notes={[
		'The further a point is from the middle, the more an average day of that weekday holds. Days with nothing counted are part of the average.',
		'Point at the chart, or focus it and use the arrow keys, to read one weekday.'
	]}
	{table}
>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div class="pxc-plot radar" role="group" tabindex="0" aria-label="Average counted time by weekday. Use the arrow keys to read each one." onkeydown={onKey} onblur={() => !pointer && (at = null)}>
		<svg viewBox="-160 -122 320 244" aria-hidden="true" onpointermove={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (at = null)}>
			{#each scale.ticks.slice(1) as t (t)}
				<path class="web" d={web((t / scale.top) * R)} />
			{/each}
			{#each SHORT as _, i (i)}
				<line class="web" class:on={at === i} x1="0" y1="0" x2={px(R, i)} y2={py(R, i)} />
			{/each}
			<g {@attach intro}>
				<g class="rise">
					<path class="shape" d={shape} />
					{#each days as d, i (i)}
						<circle class="dot" cx={px((d.average / scale.top) * R, i)} cy={py((d.average / scale.top) * R, i)} r={at === i ? 5 : 3} />
					{/each}
				</g>
			</g>
			{#each days as d, i (i)}
				{@const sin = Math.sin(angle(i))}
				<g class="label" class:best={i === best && d.average > 0} class:on={at === i} transform="translate({px(R + 14, i)}, {py(R + 14, i) + (i === 0 ? -8 : Math.cos(angle(i)) < -0.5 ? 6 : -2)})" text-anchor={Math.abs(sin) < 0.1 ? 'middle' : sin > 0 ? 'start' : 'end'}>
					<text class="day">{SHORT[i]}</text>
					<text class="value" y="13">{d.days ? duration(d.average) : '–'}</text>
				</g>
			{/each}
		</svg>
		<p class="pxc-sr" aria-live="polite">{at !== null && !pointer ? said(at) : ''}</p>
	</div>
	<p class="reading">{at === null ? (days[best].average > 0 ? `Most on a ${LONG[best]}.` : 'Nothing counted.') : said(at)}</p>
</ChartFrame>
</div>

<style>
	/* Beside a taller card the web sits in the middle of this one. */
	.week { height: 100%; }
	.week :global(.pxc) { display: flex; flex-direction: column; height: 100%; }
	.radar { width: 100%; max-width: 400px; margin: auto; }
	.web { fill: none; stroke: var(--grid); }
	line.web.on { stroke: var(--ink); }
	.shape { fill: var(--accent-tint); stroke: var(--accent); stroke-width: 2; stroke-linejoin: round; }
	.dot { fill: var(--accent); }
	svg text { font-size: 10.5px; }
	svg text.value { fill: var(--ink); font-weight: 500; }
	svg .best text.value, svg .on text.value { font-weight: 700; }
	svg .best text.day, svg .on text.day { fill: var(--ink); font-weight: 600; }
	.reading { min-height: 2.8em; margin-top: var(--s-2); color: var(--muted); font-size: var(--text-xs); line-height: 1.4; text-align: center; }
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .rise { animation: rise 0.5s var(--ease) backwards; }
	}
	@keyframes rise { from { opacity: 0; transform: scale(0.6); } }
	@media (forced-colors: active) {
		.shape { fill: none; stroke: CanvasText; }
		.dot { fill: CanvasText; }
	}
</style>
