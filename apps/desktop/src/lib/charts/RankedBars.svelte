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
	import { intro, stagger } from './motion';
	import { Picking } from './picking.svelte';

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

	const pick = new Picking();
	/** Read out after an arrow key; pointing and tabbing to a link are already announced or visible. */
	let said = $state('');
	// The rows can be replaced under a reading (a filter, a refresh): a row that is gone dims nothing.
	const lit = $derived(rows.some((r) => r.id === pick.id) ? pick.id : null);

	function onkeydown(e: KeyboardEvent) {
		// Keys pressed on a row's link stay with the link.
		if (e.target !== e.currentTarget) return;
		if (e.key === 'Escape') return void (pick.clear(), (said = ''));
		const last = rows.length - 1;
		const at = rows.findIndex((r) => r.id === pick.focus);
		const next =
			e.key === 'ArrowDown' ? Math.min(last, at + 1)
			: e.key === 'ArrowUp' ? (at < 0 ? last : Math.max(0, at - 1))
			: e.key === 'Home' ? 0
			: e.key === 'End' ? last
			: null;
		if (next === null) return;
		e.preventDefault();
		const r = rows[next];
		pick.hover = null;
		pick.focus = r.id;
		said = `${r.label}: ${exactDuration(r.seconds)}${shareOf ? `, ${percentText((r.seconds / shareOf) * 100)}` : ''}.`;
	}
</script>

<ChartFrame {title} {meta} {notes} table={rows.length ? table : undefined}>
	{#if rows.length === 0}
		<p class="pxc-readout">{empty}</p>
	{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div
			class="ranks pxc-plot"
			role="group"
			tabindex="0"
			aria-label="{title}. Use the up and down arrow keys to read each row."
			{onkeydown}
			onblur={() => ((pick.focus = null), (said = ''))}
		>
			<ol class="rank" aria-label={title} onpointerleave={() => (pick.hover = null)} {@attach intro}>
				{#each rows as r, i (r.id)}
					<li
						title="{r.label}: {exactDuration(r.seconds)}"
						class:on={lit === r.id}
						onpointerenter={() => (pick.hover = r.id)}
						onfocusin={() => (pick.focus = r.id)}
						onfocusout={() => (pick.focus = null)}
					>
						<span class="name">
							{#if r.href}<a href={r.href}>{r.label}</a>{:else}{r.label}{/if}
							{#if r.note}<small>{r.note}</small>{/if}
						</span>
						<span class="track" aria-hidden="true">
							<i
								data-mark
								data-grow="right"
								data-dim={lit !== null && lit !== r.id ? '' : undefined}
								style:--d={stagger(i, rows.length)}
								style:width="{Math.max(1.5, (r.seconds / max) * 100)}%"
								style:background={r.colour}
							></i>
						</span>
						<span class="val">{duration(r.seconds)}</span>
						{#if shareOf}<span class="pct">{percentText((r.seconds / shareOf) * 100)}</span>{/if}
					</li>
				{/each}
			</ol>
			<p class="pxc-sr" aria-live="polite">{said}</p>
		</div>
	{/if}
</ChartFrame>

<style>
	.ranks {
		container-type: inline-size;
	}
	/* Clear of the row highlight, which reaches past the list. */
	.ranks:focus-visible {
		outline-offset: 8px;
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
		/* Room for the highlight without moving the row. */
		margin: -4px -6px;
		padding: 4px 6px;
		border-radius: 8px;
	}
	li.on {
		background: var(--hover);
	}
	@media (prefers-reduced-motion: no-preference) {
		li {
			transition: background-color var(--m-out) var(--ease);
		}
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
