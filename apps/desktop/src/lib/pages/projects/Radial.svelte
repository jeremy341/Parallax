<script lang="ts">
	// Projects' shares of the range as arcs, one ring each, the largest outermost. Every arc is named where it starts, so
	// none is told apart by colour. The longest reaches three quarters of the way round; the others are to its scale.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { intro, stagger } from '$lib/charts/motion';
	import { duration, percentText } from '$lib/data/format';

	interface Item {
		id: string;
		/** Short, to fit beside its ring. */
		label: string;
		full: string;
		seconds: number;
	}
	interface Props {
		/** Largest first. */
		items: Item[];
		/** All counted time in the range, the shares' whole. */
		total: number;
		/** What is not drawn. */
		rest?: { projects: number; seconds: number };
		rangeLabel: string;
	}
	let { items, total, rest, rangeLabel }: Props = $props();

	const OUTER = 100;
	const STEP = 15;
	const WIDTH = 9;
	const TURN = 0.75; // of a circle, for the longest

	const most = $derived(Math.max(1, ...items.map((i) => i.seconds)));
	const radius = (i: number) => OUTER - i * STEP;
	const share = (seconds: number) => percentText((seconds / total) * 100);
	const at = (r: number, turn: number) => `${(r * Math.sin(turn * Math.PI * 2)).toFixed(2)} ${(-r * Math.cos(turn * Math.PI * 2)).toFixed(2)}`;
	/** Clockwise from the top. An arc with anything in it is long enough to see. */
	const arc = (r: number, turn: number) => `M${at(r, 0)}A${r} ${r} 0 ${turn > 0.5 ? 1 : 0} 1 ${at(r, turn)}`;
	const sweep = (seconds: number) => Math.max(0.012, (seconds / most) * TURN);
	const clip = (label: string) => (label.length > 15 ? `${label.slice(0, 14)}…` : label);

	let picked = $state<number | null>(null);
	let pointer = $state(false);
	const shown = $derived(items[picked ?? 0] ?? items[0]);

	function onKey(e: KeyboardEvent) {
		const from = picked ?? 0;
		const next = { ArrowDown: from + 1, ArrowRight: from + 1, ArrowUp: from - 1, ArrowLeft: from - 1, Home: 0, End: items.length - 1 }[e.key];
		if (e.key === 'Escape') picked = null;
		if (next === undefined) return;
		e.preventDefault();
		picked = Math.max(0, Math.min(items.length - 1, next));
		pointer = false;
	}

	const table = $derived({
		caption: `Counted time by project, ${rangeLabel}`,
		columns: ['Project', 'Counted', 'Share'],
		rows: [
			...items.map((i) => [i.full, duration(i.seconds), share(i.seconds)]),
			...(rest?.projects ? [[`${rest.projects} others`, duration(rest.seconds), share(rest.seconds)]] : [])
		]
	});
</script>

<ChartFrame title="Share of the range" heading={2} meta={[rangeLabel]} notes={['An arc per project, the largest outside. A longer arc means more counted time; the middle says its share of everything counted in the range.', 'Point at an arc, or focus the chart and use the arrow keys, to read one.']} {table}>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div class="pxc-plot radial" role="group" tabindex="0" aria-label="Projects' shares. Use the arrow keys to read each." onkeydown={onKey} onblur={() => !pointer && (picked = null)}>
		<svg viewBox="-154 -108 262 216" aria-hidden="true" onpointerleave={() => ((picked = null), (pointer = false))} {@attach intro}>
			{#each items as item, i (item.id)}
				<g data-dim={picked !== null && picked !== i ? '' : undefined} style:--d={stagger(i, items.length)} onpointerenter={() => ((picked = i), (pointer = true))} role="presentation">
					<path class="track" d={arc(radius(i), TURN)} stroke-width={WIDTH} />
					<path class="fill" d={arc(radius(i), sweep(item.seconds))} stroke-width={WIDTH} pathLength="1" />
					<text x="-7" y={-radius(i) + 3.5} text-anchor="end">{clip(item.label)} <tspan class="time">{duration(item.seconds)}</tspan></text>
				</g>
			{/each}
		</svg>
		<!-- The middle of the rings: at 154 of 262 across and 108 of 216 down. -->
		<p class="middle" aria-hidden="true" style:--r={radius(items.length - 1) - WIDTH}>
			<b class="num">{shown ? share(shown.seconds) : ''}</b>
		</p>
		<p class="pxc-sr" aria-live="polite">{picked !== null && !pointer && shown ? `${shown.full}: ${duration(shown.seconds)}, ${share(shown.seconds)}` : ''}</p>
	</div>
	<p class="reading" aria-hidden="true">
		{#if picked !== null && shown}
			{shown.full} · {duration(shown.seconds)} · {share(shown.seconds)} of the total
		{:else if shown}
			The middle is {shown.label}’s share of {duration(total)}.{#if rest?.projects}{' '}{rest.projects} more projects, {duration(rest.seconds)}, are not drawn.{/if}
		{/if}
	</p>
</ChartFrame>

<style>
	.radial { position: relative; max-width: 360px; margin-inline: auto; }
	path { fill: none; stroke-linecap: round; }
	.track { stroke: var(--track); }
	.fill { stroke: var(--accent); }
	.radial svg text { fill: var(--ink); font-size: 10.5px; font-weight: 500; }
	.radial svg .time { fill: var(--muted); font-weight: 400; font-variant-numeric: tabular-nums; }
	g { transition: opacity var(--m-in) var(--ease); }
	g[data-dim] { opacity: 0.35; }
	.middle { position: absolute; left: calc(154 / 262 * 100%); top: 50%; margin: 0; translate: -50% -50%; pointer-events: none; }
	.middle b { font-size: var(--text-lg); font-weight: 600; }
	.reading { min-height: 36px; margin-top: var(--s-2); color: var(--muted); font-size: var(--text-xs); line-height: 18px; overflow-wrap: anywhere; }
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .fill { animation: draw 0.7s var(--ease) var(--d) backwards; stroke-dasharray: 1; }
	}
	@keyframes draw { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }
	@media (forced-colors: active) {
		.track { stroke: Canvas; }
		.fill { stroke: CanvasText; }
		.radial svg text, .radial svg .time { fill: CanvasText; }
	}
</style>
