<script lang="ts" module>
	export interface RankedRow {
		id: string;
		label: string;
		seconds: number;
		colour: string;
		/** A small second line, e.g. a share. */
		note?: string;
		/** When set, the label is a link (keep it a real address, no script). */
		href?: string;
	}
</script>

<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import { duration, exactDuration, percentText } from '$lib/data/format';

	interface Props {
		title: string;
		rows: RankedRow[];
		meta?: string[];
		/** Explanations, behind the info button. */
		notes?: string[];
		/** When set, each row also shows its share of this total. Use counted time only. */
		shareOf?: number;
		/** Shown when there are no rows. */
		empty?: string;
	}
	let { title, rows, meta = [], notes = [], shareOf, empty = 'Nothing in this range.' }: Props = $props();

	const max = $derived(Math.max(1, ...rows.map((r) => r.seconds)));
	const table = $derived({
		caption: title,
		columns: ['Name', 'Time', ...(shareOf ? ['Share'] : [])],
		rows: rows.map((r) => [r.label, exactDuration(r.seconds), ...(shareOf ? [percentText((r.seconds / shareOf) * 100)] : [])])
	});
</script>

<ChartFrame {title} {meta} {notes} table={rows.length ? table : undefined}>
	{#if rows.length === 0}
		<p class="pxc-readout">{empty}</p>
	{:else}
		<div class="ranks">
		<ol class="rank" aria-label={title}>
			{#each rows as r (r.id)}
				<li title="{r.label}: {exactDuration(r.seconds)}">
					<span class="name">
						{#if r.href}<a href={r.href}>{r.label}</a>{:else}{r.label}{/if}
						{#if r.note}<small>{r.note}</small>{/if}
					</span>
					<span class="track" aria-hidden="true"><i style:width="{Math.max(1.5, (r.seconds / max) * 100)}%" style:background={r.colour}></i></span>
					<span class="val">{duration(r.seconds)}</span>
					{#if shareOf}<span class="pct">{percentText((r.seconds / shareOf) * 100)}</span>{/if}
				</li>
			{/each}
		</ol>
		</div>
	{/if}
</ChartFrame>

<style>
	.ranks {
		container-type: inline-size;
	}
	.rank {
		display: grid;
		gap: 12px;
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: 14px;
	}
	li {
		display: grid;
		grid-template-columns: minmax(6rem, 11rem) 1fr auto auto;
		align-items: center;
		gap: 0.75rem;
	}
	.name {
		min-width: 0;
		overflow: hidden;
		font-weight: 500;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.name a {
		color: inherit;
		text-underline-offset: 3px;
	}
	.name small {
		display: block;
		color: var(--pxc-dim);
		font-size: 12px;
		font-weight: 400;
	}
	.track {
		height: 8px;
		border-radius: var(--r-bar, 6px);
		background: var(--pxc-track);
		overflow: hidden;
	}
	.track i {
		display: block;
		height: 100%;
		border-radius: var(--r-bar, 6px);
	}
	.val {
		min-width: 4.2rem;
		text-align: right;
		font-weight: 500;
	}
	.pct {
		min-width: 2.6rem;
		text-align: right;
		color: var(--pxc-dim);
	}
	/* In a narrow card the bar drops under the name, so it keeps a readable length. */
	@container (max-width: 420px) {
		li {
			grid-template-columns: minmax(0, 1fr) auto auto;
			row-gap: 4px;
		}
		.track {
			grid-column: 1 / -1;
			grid-row: 2;
		}
	}
</style>
