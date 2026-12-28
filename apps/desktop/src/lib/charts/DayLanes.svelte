<script lang="ts">
	// Your day, one lane per app: a block wherever it has counted time. The line above the lanes says what is pointed at or
	// focused, and the arrow keys step through the blocks in time order. Agent runtime is not drawn here.
	import ChartFrame from './ChartFrame.svelte';
	import { lanesOf, type Block, type Lane } from './lanes';
	import { intro, stagger } from './motion';
	import { activityClock } from '$lib/data/activity';
	import { duration, projectName } from '$lib/data/format';
	import type { TodayDetail, TodaySpan } from '$lib/data/types';

	let { spans, detail, title = 'Your day' }: { spans: TodaySpan[]; detail?: TodayDetail; title?: string } = $props();

	const clock = $derived(activityClock(detail));
	const day = $derived(lanesOf(spans, clock.hours));
	const width = $derived(Math.max(1, day.to - day.from));
	const left = (hour: number) => ((hour - day.from) / width) * 100;
	// An hour mark every one, two, three or four hours, so their labels never run into each other.
	const step = $derived(width <= 8 ? 1 : width <= 14 ? 2 : width <= 20 ? 3 : 4);
	const ticks = $derived(Array.from({ length: Math.floor(width / step) + 1 }, (_, i) => day.from + i * step));

	const ordered = $derived(day.lanes.flatMap((lane) => lane.blocks.map((block) => ({ lane, block }))).sort((a, b) => a.block.start_h - b.block.start_h));
	// Raw: a block is found again by being the same object.
	let picked = $state.raw<Block | null>(null);
	let pointer = $state(false);
	const shown = $derived(ordered.find((o) => o.block === picked));
	const times = (b: Block) => `${clock.label(b.start_h)} to ${clock.label(b.end_h)}`;
	const reading = (lane: Lane, b: Block) => `${times(b)} · ${lane.label} · ${projectName(b.project)} · ${duration(b.seconds)} counted`;

	function onKey(e: KeyboardEvent) {
		const last = ordered.length - 1;
		const at = ordered.findIndex((o) => o.block === picked);
		const next = { ArrowRight: at + 1, ArrowLeft: at < 0 ? last : at - 1, Home: 0, End: last }[e.key];
		if (e.key === 'Escape') picked = null;
		if (next === undefined) return;
		e.preventDefault();
		picked = ordered[Math.max(0, Math.min(last, next))]?.block ?? null;
		pointer = false;
	}

	const table = $derived({
		caption: `${title}: counted time by app`,
		columns: ['From and to', 'App', 'Project', 'Counted'],
		rows: ordered.map((o) => [times(o.block), o.lane.label, projectName(o.block.project), duration(o.block.seconds)])
	});
</script>

<ChartFrame {title} heading={2} notes={['One lane for each app or editor, with a block wherever it has counted time.', 'Hover a block, or focus the chart and use the arrow keys, to read it.']} {table}>
	{#if day.lanes.length === 0}
		<p class="quiet">Nothing counted has a time yet today.</p>
	{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div
			class="pxc-plot lanes"
			role="group"
			tabindex="0"
			aria-label="{title}. Use the left and right arrow keys to read each block."
			onkeydown={onKey}
			onblur={() => !pointer && (picked = null)}
		>
			<p class="reading" aria-hidden="true">{shown ? reading(shown.lane, shown.block) : 'Point at or tap a block to read it.'}</p>
			<div class="rows" {@attach intro} onpointerleave={(e) => e.pointerType !== 'touch' && (picked = null)} role="presentation">
				{#each day.lanes as lane, i (lane.name)}
					<span class="name" aria-hidden="true"><i class="swatch" style:background={lane.colour}></i>{lane.label}</span>
					<span class="track" aria-hidden="true" style:--d={stagger(i, day.lanes.length)}>
						{#each lane.blocks as b (b.start_h)}
							<i
								class="block"
								data-dim={shown && shown.block !== b ? '' : undefined}
								style:left="{left(b.start_h)}%"
								style:width="{left(b.end_h) - left(b.start_h)}%"
								style:background={lane.colour}
								onpointerenter={() => ((picked = b), (pointer = true))}
								role="presentation"
							></i>
						{/each}
					</span>
					<span class="num total" aria-hidden="true">{duration(lane.seconds)}</span>
				{/each}
				<span></span>
				<span class="axis mono" aria-hidden="true">
					{#each ticks as t (t)}<span style:left="{left(t)}%" data-edge={left(t) < 3 ? 'start' : left(t) > 97 ? 'end' : undefined}>{clock.label(t).slice(0, 2)}</span>{/each}
				</span>
				<span></span>
			</div>
			<p class="pxc-sr" aria-live="polite">{shown && !pointer ? reading(shown.lane, shown.block) : ''}</p>
		</div>
	{/if}
</ChartFrame>

<style>
	.lanes { container-type: inline-size; }
	.reading { min-height: 19px; margin: 0 0 var(--s-3); overflow: hidden; color: var(--muted); font-variant-numeric: tabular-nums; text-overflow: ellipsis; white-space: nowrap; }
	.rows { display: grid; grid-template-columns: minmax(0, max-content) minmax(0, 1fr) max-content; align-items: center; gap: 6px var(--s-3); }
	.name { display: flex; align-items: center; gap: var(--s-2); overflow: hidden; font-size: var(--text-xs); font-weight: 500; white-space: nowrap; }
	.track { position: relative; height: 26px; border-radius: var(--r-block); background: var(--track); }
	/* A minute is still seen and pointed at. */
	.block { position: absolute; top: 3px; bottom: 3px; min-width: 3px; border-radius: 4px; transition: opacity var(--m-in) var(--ease); }
	.block[data-dim] { opacity: 0.35; }
	.total { justify-self: end; color: var(--muted); font-size: var(--text-xs); white-space: nowrap; }
	.axis { position: relative; height: 16px; color: var(--muted); font-size: 11px; }
	.axis span { position: absolute; transform: translateX(-50%); }
	.axis span[data-edge='start'] { transform: none; }
	.axis span[data-edge='end'] { transform: translateX(-100%); }
	@container (max-width: 480px) {
		.name { max-width: 88px; }
		.axis span:nth-child(even) { visibility: hidden; }
	}
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .track { transform-origin: left; animation: wipe 0.5s var(--ease) var(--d) backwards; }
	}
	@keyframes wipe { from { clip-path: inset(0 100% 0 0); } to { clip-path: inset(0 0 0 0); } }
	@media (forced-colors: active) {
		.track { border: 1px solid CanvasText; }
		.block { background: CanvasText !important; forced-color-adjust: none; }
	}
</style>
