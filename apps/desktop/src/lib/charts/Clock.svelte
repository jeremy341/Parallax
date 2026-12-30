<script lang="ts">
	// The 24 hours of a day around a dial: the longer a wedge, the more time was counted in that hour. Midnight is at the
	// top. The middle reads what is pointed at or focused, else the busiest hour.
	import ChartFrame from './ChartFrame.svelte';
	import { intro, stagger } from './motion';
	import { duration } from '$lib/data/format';

	interface Props {
		/** Counted seconds for each hour of the day, 24 of them. */
		seconds: number[];
		rangeLabel: string;
		title?: string;
	}
	let { seconds, rangeLabel, title = 'Around the clock' }: Props = $props();

	const INNER = 40;
	const OUTER = 92;
	const SLOT = (Math.PI * 2) / 24;
	const GAP = 0.025; // radians

	const most = $derived(Math.max(1, ...seconds));
	const busiest = $derived(seconds.indexOf(Math.max(...seconds)));
	const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
	const hours = (h: number) => `${clock(h)} to ${clock(h + 1)}`;

	const at = (r: number, angle: number) => `${(r * Math.sin(angle)).toFixed(2)} ${(-r * Math.cos(angle)).toFixed(2)}`;
	/** The part of hour `h`'s slice between the inner edge and radius `r`. */
	function wedge(h: number, r: number): string {
		const a = h * SLOT + GAP / 2;
		const b = (h + 1) * SLOT - GAP / 2;
		return `M${at(INNER, a)}L${at(r, a)}A${r} ${r} 0 0 1 ${at(r, b)}L${at(INNER, b)}A${INNER} ${INNER} 0 0 0 ${at(INNER, a)}Z`;
	}
	// A linear length from the inner edge; an hour with anything at all is still seen.
	const reach = (s: number) => INNER + Math.max(3, (s / most) * (OUTER - INNER));

	let picked = $state<number | null>(null);
	let pointer = $state(false);
	const shown = $derived(picked ?? busiest);

	function onKey(e: KeyboardEvent) {
		const at = picked ?? busiest;
		const next = { ArrowRight: at + 1, ArrowUp: at + 1, ArrowLeft: at - 1, ArrowDown: at - 1, Home: 0, End: 23 }[e.key];
		if (e.key === 'Escape') picked = null;
		if (next === undefined) return;
		e.preventDefault();
		picked = (next + 24) % 24;
		pointer = false;
	}

	const table = $derived({
		caption: `${title}, ${rangeLabel}`,
		columns: ['Hour', 'Counted'],
		rows: seconds.map((s, h) => [hours(h), duration(s)])
	});
</script>

<ChartFrame
	{title}
	heading={2}
	meta={[rangeLabel]}
	notes={['Counted time in each hour of the day, added up over the days named above. A longer wedge means more.', 'Hover a wedge, or focus the chart and use the arrow keys, to read one hour.']}
	{table}
>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div
		class="pxc-plot dial"
		role="group"
		tabindex="0"
		aria-label="{title}. Use the arrow keys to read each hour."
		onkeydown={onKey}
		onblur={() => !pointer && (picked = null)}
	>
		<svg viewBox="-118 -112 236 224" aria-hidden="true" onpointerleave={() => ((picked = null), (pointer = false))} {@attach intro}>
			{#each seconds as s, h (h)}
				<g data-dim={picked !== null && picked !== h ? '' : undefined} style:--d={stagger(h, 24)} onpointerenter={() => ((picked = h), (pointer = true))} role="presentation">
					<path class="slot" d={wedge(h, OUTER)} />
					{#if s > 0}<path class="fill" d={wedge(h, reach(s))} />{/if}
				</g>
			{/each}
			<text x="0" y="-101" text-anchor="middle">00</text>
			<text x="108" y="4" text-anchor="middle">06</text>
			<text x="0" y="108" text-anchor="middle">12</text>
			<text x="-108" y="4" text-anchor="middle">18</text>
		</svg>
		<p aria-hidden="true">
			<b class="num">{clock(shown)}</b>
			<span>{duration(seconds[shown] ?? 0)}</span>
		</p>
		<p class="pxc-sr" aria-live="polite">{picked !== null && !pointer ? `${hours(picked)}: ${duration(seconds[picked])} counted.` : ''}</p>
	</div>
</ChartFrame>

<style>
	.dial { position: relative; max-width: 300px; margin-inline: auto; }
	.slot { fill: var(--pxc-track); }
	.fill { fill: var(--pxc-counted); }
	g { transition: opacity var(--m-in) var(--ease); }
	g[data-dim] .fill { opacity: 0.4; }
	p:not(.pxc-sr) { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; margin: 0; pointer-events: none; }
	p b { font-size: var(--text-lg, 16px); font-weight: 600; line-height: 20px; }
	p span { color: var(--muted); font-size: 11px; }
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .fill { animation: rise 0.5s var(--ease) var(--d) backwards; }
	}
	@keyframes rise { from { opacity: 0; transform: scale(0.6); } }
	@media (forced-colors: active) {
		.slot { fill: none; stroke: CanvasText; }
		.fill { fill: CanvasText; }
	}
</style>
