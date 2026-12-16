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
	import './charts.css';

	interface Props {
		/** What the chart shows, with its unit, e.g. "Counted time per week". */
		title: string;
		/** The range and unit lines under the title. */
		meta?: string[];
		/** The text alternative: the same numbers as a table. */
		table?: TableData;
		/** Hide the visible title when the page already has a heading for it. */
		hideTitle?: boolean;
		/** Controls that belong to the chart, laid out on the right of the title row (e.g. a window toggle). */
		actions?: Snippet;
		children: Snippet;
	}
	let { title, meta = [], table, hideTitle = false, actions, children }: Props = $props();
	const uid = $props.id();
</script>

<figure class="pxc" aria-labelledby="{uid}-t">
	<figcaption class="pxc-cap" class:pxc-sr={hideTitle && meta.length === 0 && !actions}>
		<span class="pxc-capt">
			<b id="{uid}-t" class:pxc-sr={hideTitle}>{title}</b>
			{#each meta as line (line)}<span>{line}</span>{/each}
		</span>
		{#if actions}<span class="pxc-actions">{@render actions()}</span>{/if}
	</figcaption>
	{@render children()}
	{#if table}
		<details class="pxc-table">
			<summary>Show these numbers as a table</summary>
			<div class="scroll" tabindex="-1">
				<table>
					<caption class="pxc-sr">{table.caption}</caption>
					<thead>
						<tr>
							{#each table.columns as c, i (c)}<th scope="col" class:n={i > 0}>{c}</th>{/each}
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
		</details>
	{/if}
</figure>
