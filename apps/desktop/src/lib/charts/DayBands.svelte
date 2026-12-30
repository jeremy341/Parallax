<script lang="ts">
	// Night, morning, afternoon and evening as four rings, one inside the other: each arc is that part's share of the
	// counted time. Three quarters of a turn would be all of it, which leaves room to name each ring where it starts.
	import ChartFrame from './ChartFrame.svelte';
	import { intro } from './motion';
	import { duration, percentText } from '$lib/data/format';
	import { bandTotals } from '$lib/data/habits';

	interface Props {
		/** Counted seconds for each hour of the day, 24 of them. */
		hours: number[];
		rangeLabel: string;
	}
	let { hours, rangeLabel }: Props = $props();

	const RADII = [92, 74, 56, 38];
	const FULL = 0.75;

	const bands = $derived(bandTotals(hours));
	const total = $derived(Math.max(1, bands.reduce((n, b) => n + b.seconds, 0)));
	const top = $derived(bands.reduce((best, b) => (b.seconds > best.seconds ? b : best), bands[0]));
	const share = (s: number) => percentText((s / total) * 100);
	const range = (b: { from: number; to: number }) => `${String(b.from).padStart(2, '0')}–${String(b.to).padStart(2, '0')}`;

	/** An arc of `turn` of a circle, clockwise from the top. */
	function arc(r: number, turn: number): string {
		const a = turn * Math.PI * 2;
		return `M0,${-r}A${r},${r} 0 ${turn > 0.5 ? 1 : 0} 1 ${(r * Math.sin(a)).toFixed(2)},${(-r * Math.cos(a)).toFixed(2)}`;
	}

	let picked = $state<string | null>(null);
	const one = $derived(bands.find((b) => b.id === picked) ?? top);

	const table = $derived({
		caption: `Counted time by part of the day, ${rangeLabel}`,
		columns: ['Part of the day', 'Hours', 'Counted', 'Share'],
		rows: bands.map((b) => [b.label, range(b), duration(b.seconds), share(b.seconds)])
	});
</script>

<ChartFrame
	title="Time of day"
	heading={2}
	meta={[rangeLabel]}
	notes={['Each ring is a part of the day, in your local time. Its length is its share of the counted time; three quarters of a turn would be all of it.', 'Point at a ring or its row, or tab to the rows, to read it.']}
	{table}
>
	<div class="bands" onpointerleave={() => (picked = null)} role="presentation">
		<svg viewBox="-112 -102 212 204" aria-hidden="true" {@attach intro}>
			{#each bands as b, i (b.id)}
				<g class="ring" data-dim={picked && picked !== b.id ? '' : undefined} onpointerenter={() => (picked = b.id)} role="presentation">
					<path class="slot" d={arc(RADII[i], FULL)} />
					{#if b.seconds > 0}<path class="fill" d={arc(RADII[i], Math.max(0.004, (b.seconds / total) * FULL))} pathLength="1" />{/if}
					<text x="-10" y={-RADII[i] + 3.5} text-anchor="end">{b.label}</text>
				</g>
			{/each}
			<text class="big" x="0" y="2" text-anchor="middle">{share(one.seconds)}</text>
			<text class="small" x="0" y="15" text-anchor="middle">{one.label.toLowerCase()}</text>
		</svg>
		<ul aria-label="Counted time by part of the day">
			{#each bands as b (b.id)}
				<li>
					<button type="button" data-on={picked === b.id ? '' : undefined} onpointerenter={() => (picked = b.id)} onfocus={() => (picked = b.id)} onblur={() => (picked = null)} onclick={() => (picked = b.id)}>
						<span class="name">{b.label} <small class="num">{range(b)}</small></span>
						<span class="num">{duration(b.seconds)}</span>
						<span class="num share">{share(b.seconds)}</span>
					</button>
				</li>
			{/each}
		</ul>
	</div>
</ChartFrame>

<style>
	.bands { display: grid; justify-items: center; gap: var(--s-4); }
	svg { max-width: 290px; }
	.slot, .fill { fill: none; stroke-width: 12; stroke-linecap: round; }
	.slot { stroke: var(--track); }
	.fill { stroke: var(--accent); }
	.ring { transition: opacity var(--m-in) var(--ease); }
	.ring[data-dim] { opacity: 0.4; }
	/* Sizes are in viewBox units; `svg text` here outranks the shared `.pxc svg text`. */
	svg text { font-size: 9px; }
	svg text.big { fill: var(--ink); font-size: 16px; font-weight: 600; }
	svg text.small { font-size: 8px; }
	ul { width: 100%; margin: 0; padding: 0; list-style: none; }
	li { border-top: 1px solid var(--line); }
	li:first-child { border-top: 0; }
	button { display: grid; grid-template-columns: minmax(0, 1fr) auto 36px; align-items: center; gap: var(--s-2); width: 100%; min-height: 30px; padding: 2px var(--s-2); border: 0; border-radius: var(--r-block); background: none; text-align: left; }
	button[data-on] { background: var(--hover); }
	.name { overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	small { margin-left: 4px; color: var(--muted); font-size: 11px; font-weight: 400; }
	.num { font-size: var(--text-xs); white-space: nowrap; }
	.share { color: var(--muted); text-align: right; }
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .fill { stroke-dasharray: 1; animation: draw 0.7s var(--ease) both; }
	}
	@keyframes draw { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }
	@media (forced-colors: active) {
		.slot { stroke: none; }
		.fill { stroke: CanvasText; }
	}
</style>
