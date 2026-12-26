<script lang="ts">
	// "Seen twice": the same stretch of time as two views on one scale. Your counted time grows up from the middle
	// line, agent runtime grows down from it. The two are never stacked or added.
	import type { Snippet } from 'svelte';
	import { duration } from '$lib/data/format';
	import ChartFrame from './ChartFrame.svelte';
	import Readout from './Readout.svelte';
	import { intro, stagger } from './motion';

	export interface MirrorColumn {
		id: string;
		/** Short label under the column, may be empty to keep the axis quiet. */
		tick: string;
		/** Full name for the readout and the table. */
		name: string;
		/** Counted seconds. */
		up: number;
		/** Agent runtime in seconds; undefined = not reported (which is not zero). */
		down: number | undefined;
		/** Has not happened yet. */
		future?: boolean;
	}

	interface Props {
		columns: MirrorColumn[];
		/** Seconds that fill one half. */
		max: number;
		/** Accessible name of the chart. */
		label: string;
		/** What one column is: "hour", "day". */
		unit: string;
		height?: number;
		/** A visible card heading. Without it the frame's title is `label`, for screen readers only. */
		title?: string;
		heading?: 2 | 3;
		/** Explanations added to the chart's own, behind the info button. */
		notes?: string[];
		/** Controls on the right of the title row. */
		actions?: Snippet;
	}
	let { columns, max, label, unit, height = 200, title, heading, notes = [], actions }: Props = $props();

	let selected = $state<number | null>(null);
	let pointer = $state(false);
	/** Axis label for a full half: "1h", "6h 45m". Nothing when there is nothing to measure. */
	const full = (s: number) => (s < 60 ? '' : duration(s).replace(/ 0+m$/, ''));
	const scale = $derived(Math.max(1, max));
	const pct = (s: number) => (s <= 0 ? 0 : Math.max(2, Math.min(100, (s / scale) * 100)));
	// Each slice of a column is a real stretch of time: an hour of a day, five of a week. Left whole where the slices
	// would be too thin to read.
	const SLICE: Record<string, [number, string]> = { day: [3600, 'one hour'], week: [18_000, 'five hours'], hour: [600, 'ten minutes'] };
	const slice = $derived.by(() => {
		const [seconds, words] = SLICE[unit] ?? [0, ''];
		const px = ((height / 2) * seconds) / scale;
		return px >= 6 ? { px, words } : undefined;
	});
	const anyAgent = $derived(columns.some((c) => c.down !== undefined));
	/** The column being read. The columns can change under a selection (days to weeks). */
	const picked = $derived(selected === null ? undefined : columns[selected]);

	const table = $derived({
		caption: label,
		columns: [unit.charAt(0).toUpperCase() + unit.slice(1), 'Counted', 'Agent runtime'],
		rows: columns
			.filter((c) => !c.future && (c.up > 0 || (c.down ?? 0) > 0))
			.map((c) => [c.name, duration(c.up), c.down === undefined ? 'Not reported' : duration(c.down)])
	});

	function say(c: MirrorColumn) {
		if (c.future) return `${c.name}: not yet.`;
		return `${c.name}: counted ${duration(c.up)}, agent runtime ${c.down === undefined ? 'not reported' : duration(c.down)}.`;
	}

	function onkeydown(e: KeyboardEvent) {
		const last = columns.length - 1;
		const at = selected ?? 0;
		const next =
			e.key === 'ArrowRight' ? (selected === null ? 0 : Math.min(last, at + 1))
			: e.key === 'ArrowLeft' ? (selected === null ? last : Math.max(0, at - 1))
			: e.key === 'Home' ? 0
			: e.key === 'End' ? last
			: null;
		if (e.key === 'Escape') selected = null;
		if (next === null) return;
		e.preventDefault();
		selected = next;
		pointer = false;
	}
</script>

<ChartFrame
	title={title ?? label}
	hideTitle={title === undefined}
	{heading}
	{actions}
	{table}
	notes={[
		...notes,
		`Each column is one ${unit}. Counted time grows up from the line, agent runtime down, on the same scale. The two are never added.`,
		...(slice ? [`Each slice of a column is ${slice.words}.`] : []),
		`Hover a column, or focus the chart and use the arrow keys, to read one ${unit}.`
	]}
>
	<div class="frame">
		<div class="sides" aria-hidden="true" style:height="{height}px">
			<span><small>{full(scale)}</small>You</span>
			<span>Agent<small>{full(scale)}</small></span>
		</div>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
		<div
			class="plot"
			class:few={columns.length <= 10}
			class:sliced={slice}
			style:--slice={slice ? `${slice.px}px` : undefined}
			role="group"
			aria-label="{label}. Counted time above the line, agent runtime below, per {unit}. Use the arrow keys to read each {unit}."
			tabindex="0"
			{onkeydown}
			onpointerleave={() => (selected = null)}
			onblur={() => !pointer && (selected = null)}
			{@attach intro}
		>
			{#each columns as c, i (c.id)}
				{@const dim = picked && selected !== i ? '' : undefined}
				<div
					class="col"
					class:sel={selected === i}
					class:future={c.future}
					role="presentation"
					onpointerenter={() => ((selected = i), (pointer = true))}
					style:--d={stagger(i, columns.length)}
				>
					<div class="half up" style:height="{height / 2}px"><i data-mark data-grow="up" data-dim={dim} style:height="{pct(c.up)}%"></i></div>
					<div class="half down" style:height="{height / 2}px">
						{#if c.down !== undefined}<i data-mark data-grow="down" data-dim={dim} style:height="{pct(c.down)}%"></i>{/if}
					</div>
					<span class="tick">{c.tick}</span>
				</div>
			{/each}
		</div>
	</div>

	<div class="readout">
		<Readout text={picked ? say(picked) : anyAgent ? '' : 'Agent runtime is not reported.'} idle={anyAgent} />
	</div>
	<p class="pxc-sr" aria-live="polite">{picked && !pointer ? say(picked) : ''}</p>
</ChartFrame>

<style>
	.frame {
		display: flex;
		gap: var(--s-3);
	}
	.sides {
		display: grid;
		grid-template-rows: 1fr 1fr;
		width: 48px;
		flex: none;
		font-size: var(--text-xs);
		color: var(--muted);
	}
	.sides span {
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		min-height: 0;
		color: var(--ink);
		font-weight: 500;
	}
	.sides span:first-child {
		padding-bottom: 4px;
	}
	.sides span:last-child {
		padding-top: 4px;
	}
	.sides small {
		color: var(--muted);
		font-size: inherit;
		font-weight: 400;
	}
	.plot {
		flex: 1;
		min-width: 0;
		display: grid;
		grid-auto-flow: column;
		grid-auto-columns: minmax(0, 1fr);
	}
	.plot:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 4px;
	}
	.col {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}
	.col.sel {
		background: var(--hover);
	}
	@media (prefers-reduced-motion: no-preference) {
		.col {
			transition: background-color var(--m-out) var(--ease);
		}
	}
	/* The padding sits inside each half, so the centre line runs unbroken. */
	.half {
		display: flex;
		padding-inline: 2px;
	}
	.half i {
		width: 100%;
	}
	/* A handful of columns (a week) get slim bars with air between them and centred labels. */
	.few .half {
		justify-content: center;
	}
	.few .half i {
		max-width: 56px;
	}
	.few .tick {
		text-align: center;
	}
	.up {
		align-items: flex-end;
		border-bottom: 1px solid var(--neutral);
	}
	.up i {
		background: var(--accent);
	}
	.down {
		align-items: flex-start;
	}
	.down i {
		background: var(--hatch-fill);
	}
	/* The gaps between slices, counted from the centre line outwards. */
	.sliced .up i {
		mask: linear-gradient(to top, #000 0 calc(var(--slice) - 2px), transparent 0) bottom / 100% var(--slice);
	}
	.sliced .down i {
		mask: linear-gradient(#000 0 calc(var(--slice) - 2px), transparent 0) top / 100% var(--slice);
	}
	.future .up {
		border-bottom-style: dashed;
	}
	.tick {
		height: 18px;
		font-size: var(--text-xs);
		color: var(--muted);
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}
	.readout {
		margin-left: 60px;
	}
	.readout :global(.pxc-readout) {
		min-height: 1.4em;
	}
	@media (forced-colors: active) {
		.up i {
			background: CanvasText;
		}
		.down i {
			border: 1px solid CanvasText;
		}
	}
</style>
