<script lang="ts" module>
	export interface Column {
		key: string;
		/** Under the column, short. */
		label: string;
		/** What is read: "Monday", "09:00 to 10:00". */
		name: string;
		value: number;
	}
</script>

<script lang="ts">
	// Plain columns, one per item, on one scale. A few columns carry their figure; with many, there is an axis and only
	// the tallest is labelled. The line above reads what is pointed at, and the arrow keys step through them.
	import ChartFrame, { type TableData } from './ChartFrame.svelte';
	import { intro, stagger } from './motion';

	interface Props {
		title: string;
		items: Column[];
		say: (value: number) => string;
		/** An axis, for when there are too many columns to write every figure. */
		axis?: { top: number; ticks: number[]; label: (value: number) => string };
		meta?: string[];
		notes?: string[];
		table?: TableData;
	}
	let { title, items, say, axis, meta = [], notes = [], table }: Props = $props();

	const top = $derived(axis?.top ?? Math.max(1, ...items.map((i) => i.value)));
	const highest = $derived(items.reduce((best, c, i) => (c.value > (items[best]?.value ?? 0) ? i : best), 0));

	let picked = $state<number | null>(null);
	let pointer = $state(false);
	const shown = $derived(picked !== null && picked < items.length ? picked : null);
	const reading = (i: number) => `${items[i].name} · ${say(items[i].value)}`;

	function onKey(e: KeyboardEvent) {
		const last = items.length - 1;
		const next = { ArrowRight: shown === null ? 0 : shown + 1, ArrowLeft: shown === null ? last : shown - 1, Home: 0, End: last }[e.key];
		if (e.key === 'Escape') picked = null;
		if (next === undefined) return;
		e.preventDefault();
		picked = Math.max(0, Math.min(last, next));
		pointer = false;
	}
	const point = (i: number) => ((picked = i), (pointer = true));
</script>

<ChartFrame {title} heading={2} {meta} {notes} {table}>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div class="pxc-plot columns" class:dense={!!axis} role="group" tabindex="0" aria-label="{title}. Use the left and right arrow keys to read each column." onkeydown={onKey} onblur={() => !pointer && (picked = null)}>
		<p class="reading" aria-hidden="true">{shown !== null ? reading(shown) : 'Point at or tap a column to read it.'}</p>
		<div class="chart" aria-hidden="true">
			{#if axis}
				<div class="scale">
					{#each axis.ticks as t (t)}<span style:bottom="{(t / top) * 100}%">{axis.label(t)}</span>{/each}
				</div>
			{/if}
			<div class="area">
				{#each axis?.ticks ?? [0] as t (t)}<i class="grid" data-base={t === 0 ? '' : undefined} style:bottom="{(t / top) * 100}%"></i>{/each}
				<div class="slots" {@attach intro} onpointerleave={(e) => e.pointerType !== 'touch' && (picked = null)} role="presentation">
					{#each items as c, i (c.key)}
						<div class="slot" data-on={shown === i ? '' : undefined} onpointerenter={() => point(i)} onpointerdown={() => point(i)} role="presentation">
							{#if c.value > 0}
								<div class="bar" style:height="{(c.value / top) * 100}%" style:--d={stagger(i, items.length)}>
									{#if !axis || (i === highest && shown === null)}<b class="num">{say(c.value)}</b>{/if}
								</div>
							{/if}
						</div>
					{/each}
				</div>
			</div>
			<div class="labels mono">
				{#each items as c, i (c.key)}<span data-on={shown === i ? '' : undefined}>{c.label}</span>{/each}
			</div>
		</div>
		<p class="pxc-sr" aria-live="polite">{shown !== null && !pointer ? reading(shown) : ''}</p>
	</div>
</ChartFrame>

<style>
	.columns { container-type: inline-size; }
	.reading { min-height: 19px; margin: 0 0 var(--s-5); color: var(--muted); font-size: var(--text-xs); font-variant-numeric: tabular-nums; }
	.chart { display: grid; grid-template-columns: minmax(0, 1fr); row-gap: var(--s-2); }
	.dense .chart { grid-template-columns: 46px minmax(0, 1fr); }
	.scale { position: relative; }
	.scale span { position: absolute; right: var(--s-2); translate: 0 50%; color: var(--muted); font-size: 11px; line-height: 14px; white-space: nowrap; }
	.area { position: relative; height: 176px; }
	.grid { position: absolute; right: 0; left: 0; height: 1px; background: var(--grid); }
	.grid[data-base] { background: var(--line-strong); }
	.slots, .labels { display: grid; grid-auto-columns: minmax(0, 1fr); grid-auto-flow: column; }
	.slots { position: absolute; inset: 0; }
	.slot { display: flex; min-width: 0; align-items: flex-end; justify-content: center; border-radius: var(--r-block) var(--r-block) 0 0; }
	.slot[data-on] { background: var(--hover); }
	.bar { position: relative; width: min(64%, 48px); min-height: 3px; border-radius: 4px 4px 0 0; background: var(--accent); }
	.bar b { position: absolute; bottom: calc(100% + 3px); left: 50%; translate: -50% 0; font-size: 11px; line-height: 14px; font-weight: 600; white-space: nowrap; }
	.labels { color: var(--muted); font-size: 11px; line-height: 14px; text-align: center; }
	.dense .labels { grid-column: 2; }
	.labels span[data-on] { color: var(--ink); }
	@container (max-width: 520px) {
		.dense .labels span:nth-child(even) { visibility: hidden; }
	}
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .bar { transform-origin: bottom; animation: grow 0.45s var(--ease) var(--d) backwards; }
	}
	@keyframes grow { from { transform: scaleY(0); } }
	@media (forced-colors: active) {
		.bar { background: CanvasText; forced-color-adjust: none; }
		.grid { background: GrayText; }
	}
</style>
