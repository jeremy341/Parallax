<script lang="ts" module>
	export interface TableData {
		caption: string;
		columns: string[];
		/** Columns after the first are right-aligned numbers. */
		rows: (string | number)[][];
	}
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';
	import IconButton from '$lib/ui/IconButton.svelte';
	import InfoButton from '$lib/ui/InfoButton.svelte';
	import './charts.css';

	interface Props {
		/** What the chart shows, e.g. "Counted time per week". */
		title: string;
		/** Makes the title a heading of this level, when it is the card's own heading. */
		heading?: 2 | 3;
		/** Short lines that stay visible under the title, such as the range. */
		meta?: string[];
		/** Explanations (how to read it, units, hover hints). Behind the info button, not on the card. */
		notes?: string[];
		/** Richer explanation in the same popover, after `notes`. */
		help?: Snippet;
		/** The text alternative: the same numbers as a table, opened by the table button. */
		table?: TableData;
		/** Hide the visible title when the page already has a heading for it. */
		hideTitle?: boolean;
		/** Controls that belong to the chart, on the right of the title row (e.g. a window toggle). */
		actions?: Snippet;
		children: Snippet;
	}
	let { title, heading, meta = [], notes = [], help, table, hideTitle = false, actions, children }: Props = $props();
	const uid = $props.id();

	let open = $state(false);
	const explained = $derived(notes.length > 0 || help !== undefined);
	const tools = $derived(explained || table !== undefined || actions !== undefined);
</script>

<figure class="pxc" aria-labelledby="{uid}-t">
	<figcaption class="pxc-cap" class:pxc-sr={hideTitle && meta.length === 0 && !tools}>
		<div class="pxc-capt">
			<svelte:element this={heading ? `h${heading}` : 'b'} id="{uid}-t" class={['pxc-title', hideTitle && 'pxc-sr']}>{title}</svelte:element>
			{#each meta as line (line)}<span>{line}</span>{/each}
		</div>
		{#if tools}
			<div class="pxc-tools">
				{@render actions?.()}
				{#if explained}
					<InfoButton label="About {title}" text={notes} children={help} />
				{/if}
				{#if table}
					<span class="card-tool">
						<IconButton
							icon="table"
							size="sm"
							label="Show these numbers as a table: {title}"
							tooltip={open ? 'Hide the table' : 'Show these numbers as a table'}
							aria-expanded={open}
							aria-controls="{uid}-table"
							onclick={() => (open = !open)}
						/>
					</span>
				{/if}
			</div>
		{/if}
	</figcaption>
	{@render children()}
	{#if table}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -- a scrolling region has to be reachable by keyboard -->
		<div class="pxc-table" id="{uid}-table" role="region" aria-label={table.caption} tabindex="0" hidden={!open}>
			<table>
				<caption class="pxc-sr">{table.caption}</caption>
				<thead>
					<tr>
						{#each table.columns as c, i (i)}<th scope="col" class:n={i > 0}>{c}</th>{/each}
					</tr>
				</thead>
				<tbody>
					{#each table.rows as row, r (r)}
						<tr>
							{#each row as cell, i (i)}
								{#if i === 0}<th scope="row">{cell}</th>{:else}<td class="n">{cell}</td>{/if}
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</figure>

<style>
	.card-tool {
		display: inline-flex;
	}
	.pxc-capt {
		font-size: var(--text-xs);
	}
	/* `hidden` takes it out of the layout, so this runs each time the table is opened. */
	.pxc-table:not([hidden]) {
		animation: pop-in var(--m-pop) var(--ease);
		transform-origin: top right;
	}
</style>
