<script lang="ts">
	// The day as a clock face. Counted time grows out of the ring, agent runtime grows in from it, on one scale.
	// The two are never stacked or added.
	import { duration } from '$lib/data/format';
	import ChartFrame from './ChartFrame.svelte';
	import type { MirrorColumn } from './Mirror.svelte';

	interface Props {
		title: string;
		/** One per hour of the day, from midnight. */
		columns: MirrorColumn[];
	}
	let { title, columns }: Props = $props();

	const uid = $props.id();
	const C = 160;
	const BASE = 98;
	const REACH = 42;

	let selected = $state<number | null>(null);
	let pointer = $state(false);
	const n = $derived(Math.max(1, columns.length));
	const picked = $derived(selected === null ? undefined : columns[selected]);
	const total = $derived(columns.reduce((sum, c) => sum + c.up, 0));

	const point = (r: number, turn: number) => `${C + r * Math.sin(turn * 2 * Math.PI)} ${C - r * Math.cos(turn * 2 * Math.PI)}`;
	/** The ring slice of one hour between two radii. */
	function slice(i: number, inner: number, outer: number, pad = 0.09) {
		const from = (i + pad) / n;
		const to = (i + 1 - pad) / n;
		return `M${point(outer, from)}A${outer} ${outer} 0 0 1 ${point(outer, to)}L${point(inner, to)}A${inner} ${inner} 0 0 0 ${point(inner, from)}Z`;
	}
	const reach = (s: number) => (s <= 0 ? 0 : Math.max(3, Math.min(1, s / 3600) * REACH));

	const table = $derived({
		caption: title,
		columns: ['Hour', 'Counted', 'Agent runtime'],
		rows: columns.filter((c) => !c.future && (c.up > 0 || (c.down ?? 0) > 0)).map((c) => [c.name, duration(c.up), c.down === undefined ? 'Not reported' : duration(c.down)])
	});
	const say = (c: MirrorColumn) =>
		c.future ? `${c.name}: not yet.` : `${c.name}: counted ${duration(c.up)}, agent runtime ${c.down === undefined ? 'not reported' : duration(c.down)}.`;

	function onkeydown(e: KeyboardEvent) {
		const at = selected ?? 0;
		const next =
			e.key === 'ArrowRight' || e.key === 'ArrowDown' ? (selected === null ? 0 : (at + 1) % n)
			: e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? (selected === null ? n - 1 : (at - 1 + n) % n)
			: e.key === 'Home' ? 0
			: e.key === 'End' ? n - 1
			: null;
		if (e.key === 'Escape') selected = null;
		if (next === null) return;
		e.preventDefault();
		selected = next;
		pointer = false;
	}
</script>

<ChartFrame
	{title}
	heading={2}
	{table}
	notes={[
		'A 24-hour clock, midnight at the top. Counted time grows outwards from the ring, agent runtime inwards, on the same scale: a full bar is one hour. The two are never added.',
		'Point at an hour, or focus the clock and use the arrow keys, to read it.'
	]}
>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		class="dial pxc-plot"
		role="group"
		aria-label="{title}. Use the arrow keys to read each hour."
		tabindex="0"
		{onkeydown}
		onpointerleave={() => (selected = null)}
		onblur={() => !pointer && (selected = null)}
	>
		<svg viewBox="0 0 {C * 2} {C * 2}" aria-hidden="true">
			<defs>
				<pattern id="{uid}-h" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
					<rect width="5" height="5" fill="var(--faint)" />
					<rect width="1.5" height="5" fill="var(--hatch)" />
				</pattern>
			</defs>
			<circle class="base" cx={C} cy={C} r={BASE} />
			{#each columns as c, i (c.id)}
				<g role="presentation" class:dim={selected !== null && selected !== i} onpointerenter={() => ((selected = i), (pointer = true))}>
					<path class="slot" class:future={c.future} d={slice(i, BASE + 1, BASE + REACH)} />
					<path class="slot" class:future={c.future} d={slice(i, BASE - REACH, BASE - 1)} />
					{#if c.up > 0}<path class="up" d={slice(i, BASE + 1, BASE + 1 + reach(c.up))} />{/if}
					{#if (c.down ?? 0) > 0}<path fill="url(#{uid}-h)" d={slice(i, BASE - 1 - reach(c.down!), BASE - 1)} />{/if}
				</g>
			{/each}
			{#each [0, 1, 2, 3] as q (q)}
				{@const at = point(BASE + REACH + 13, q / 4).split(' ')}
				<text x={at[0]} y={at[1]} text-anchor="middle" dominant-baseline="middle">{String(q * 6).padStart(2, '0')}</text>
			{/each}
		</svg>
		<div class="centre" aria-hidden="true">
			<b class="num">{duration(picked ? picked.up : total)}</b>
			<span>{picked ? picked.name : 'counted'}</span>
			{#if picked && !picked.future && picked.down !== undefined}<span>agent {duration(picked.down)}</span>{/if}
		</div>
	</div>
	<p class="key" aria-hidden="true"><i class="you"></i>Counted, outwards<i class="agent"></i>Agent runtime, inwards</p>
	<p class="pxc-sr" aria-live="polite">{picked && !pointer ? say(picked) : ''}</p>
</ChartFrame>

<style>
	.dial {
		position: relative;
		width: min(100%, 340px);
		margin-inline: auto;
	}
	.base {
		fill: none;
		stroke: var(--line-strong);
	}
	.slot {
		fill: var(--well);
		opacity: 0.7;
	}
	.slot.future {
		opacity: 0.25;
	}
	.up {
		fill: var(--accent);
	}
	g.dim {
		opacity: 0.45;
	}
	.centre {
		position: absolute;
		inset: 34%;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		text-align: center;
		pointer-events: none;
	}
	.centre b {
		font-size: var(--text-lg);
		font-weight: 600;
		white-space: nowrap;
	}
	.centre span {
		color: var(--muted);
		font-size: 11px;
		white-space: nowrap;
	}
	.key {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		align-items: center;
		gap: 6px;
		margin: var(--s-3) 0 0;
		color: var(--muted);
		font-size: var(--text-xs);
	}
	.key i {
		width: 10px;
		height: 10px;
		border-radius: 3px;
	}
	.key i.you {
		background: var(--accent);
	}
	.key i.agent {
		margin-left: 10px;
		background: var(--hatch-fill);
	}
	@media (forced-colors: active) {
		.up {
			fill: CanvasText;
		}
	}
</style>
