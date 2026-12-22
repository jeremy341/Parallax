<script lang="ts">
	// "Seen twice": the same stretch of time as two views on one scale. Your counted time grows up from the middle
	// line, agent runtime grows down from it. The two are never stacked or added.
	import { duration } from '$lib/data/format';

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
	}
	let { columns, max, label, unit, height = 200 }: Props = $props();

	let selected = $state<number | null>(null);
	const scale = $derived(Math.max(1, max));
	const pct = (s: number) => (s <= 0 ? 0 : Math.max(2, Math.min(100, (s / scale) * 100)));
	const anyAgent = $derived(columns.some((c) => c.down !== undefined));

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
	}
</script>

<figure class="mirror">
	<div class="frame">
		<div class="sides" aria-hidden="true" style:height="{height}px">
			<span>You</span>
			<span>Agent</span>
		</div>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
		<div
			class="plot"
			class:few={columns.length <= 10}
			role="application"
			aria-label="{label}. Counted time above the line, agent runtime below, per {unit}. Use the arrow keys to read each {unit}."
			tabindex="0"
			{onkeydown}
			onpointerleave={() => (selected = null)}
		>
			{#each columns as c, i (c.id)}
				<div
					class="col"
					class:sel={selected === i}
					class:future={c.future}
					role="presentation"
					onpointerenter={() => (selected = i)}
				>
					<div class="half up" style:height="{height / 2}px"><i style:height="{pct(c.up)}%"></i></div>
					<div class="half down" style:height="{height / 2}px">
						{#if c.down !== undefined}<i style:height="{pct(c.down)}%"></i>{/if}
					</div>
					<span class="tick">{c.tick}</span>
				</div>
			{/each}
		</div>
	</div>

	<p class="readout" aria-live="polite">
		{#if selected !== null}
			{say(columns[selected])}
		{:else}
			Each column is one {unit}. A full half is {duration(scale)}.{anyAgent ? '' : ' Agent runtime is not reported.'}
		{/if}
	</p>

	<details>
		<summary>Show as a table</summary>
		<table>
			<caption class="sr-only">{label}</caption>
			<thead><tr><th scope="col">{unit}</th><th scope="col">Counted</th><th scope="col">Agent runtime</th></tr></thead>
			<tbody>
				{#each columns.filter((c) => !c.future && (c.up > 0 || (c.down ?? 0) > 0)) as c (c.id)}
					<tr><th scope="row">{c.name}</th><td>{duration(c.up)}</td><td>{c.down === undefined ? 'Not reported' : duration(c.down)}</td></tr>
				{/each}
			</tbody>
		</table>
	</details>
</figure>

<style>
	.mirror {
		margin: 0;
		min-width: 0;
	}
	.frame {
		display: flex;
		gap: var(--s-3);
	}
	.sides {
		display: grid;
		grid-template-rows: 1fr 1fr;
		width: 40px;
		flex: none;
		font-size: var(--text-xs);
		color: var(--muted);
	}
	.sides span:first-child {
		align-self: end;
		padding-bottom: 4px;
	}
	.sides span:last-child {
		align-self: start;
		padding-top: 4px;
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
		padding-inline: 2px;
		min-width: 0;
	}
	.col.sel {
		background: var(--surface);
	}
	.half {
		display: flex;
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
		border-bottom: 1px solid var(--ink);
	}
	.up i {
		border-radius: var(--r-bar) var(--r-bar) 0 0;
		background: var(--accent);
	}
	.down {
		align-items: flex-start;
	}
	.down i {
		border-radius: 0 0 var(--r-bar) var(--r-bar);
		background-color: var(--faint);
		background-image: repeating-linear-gradient(135deg, var(--hatch) 0 2px, transparent 2px 6px);
	}
	.future .up {
		border-bottom-color: var(--line-strong);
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
		margin: var(--s-2) 0 0 52px;
		font-size: var(--text-sm);
		color: var(--muted);
		min-height: 1.4em;
	}
	details {
		margin: var(--s-2) 0 0 52px;
		font-size: var(--text-sm);
		color: var(--muted);
	}
	summary {
		cursor: pointer;
		width: fit-content;
	}
	table {
		margin-top: var(--s-2);
		border-collapse: collapse;
		font-variant-numeric: tabular-nums;
	}
	th,
	td {
		padding: 4px var(--s-5) 4px 0;
		text-align: left;
		font-weight: 400;
		border-bottom: 1px solid var(--line);
	}
	thead th {
		color: var(--ink);
		font-weight: 500;
		text-transform: capitalize;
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
