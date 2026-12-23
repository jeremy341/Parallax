<script lang="ts">
	import { duration, projectName } from '$lib/data/format';
	import { viewQuery } from '$lib/data/view.svelte';
	import type { ProjectRow } from './rows';

	interface Props {
		rows: ProjectRow[];
		caption: string;
		empty: string;
	}
	let { rows, caption, empty }: Props = $props();
</script>

<div class="scroll">
	<table>
		<caption class="sr-only">{caption}</caption>
		<thead>
			<tr>
				<th scope="col">Project</th>
				<th scope="col" class="n">Counted</th>
				<th scope="col" class="n">Agent ran</th>
				<th scope="col" class="lang">Main language</th>
			</tr>
		</thead>
		<tbody>
			{#each rows as r (r.name)}
				<tr>
					<th scope="row">
						{#if r.name}<a href="/projects/{encodeURIComponent(r.name)}{viewQuery()}">{r.name}</a>{:else}{projectName(r.name)}{/if}
					</th>
					<td class="n counted">{duration(r.counted_s)}</td>
					<td class="n agent">{r.agent_s === undefined ? 'Not reported' : duration(r.agent_s)}</td>
					<td class="lang">{r.language || 'Not reported'}</td>
				</tr>
			{:else}
				<tr class="blank"><td colspan="4">{empty}</td></tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.scroll {
		overflow-x: auto;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: 14px;
		font-variant-numeric: tabular-nums;
	}
	th,
	td {
		padding: 14px var(--s-3);
		text-align: left;
		white-space: nowrap;
	}
	thead th {
		padding-top: 0;
		padding-bottom: var(--s-2);
		color: var(--muted);
		font-size: 13px;
		font-weight: 500;
	}
	tbody tr {
		border-top: 1px solid var(--line);
		transition: background var(--m-in) var(--ease);
	}
	tbody tr:hover:not(.blank) {
		background: var(--surface);
	}
	tbody th {
		font-weight: 600;
		color: var(--ink);
		/* A long project name wraps, so the time columns stay in view in a narrow window. */
		white-space: normal;
		overflow-wrap: anywhere;
		min-width: 9rem;
	}
	tbody th a {
		color: inherit;
		text-decoration: none;
	}
	tbody th a:hover {
		text-decoration: underline;
		text-underline-offset: 3px;
	}
	tbody th a:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
		border-radius: 6px;
	}
	.n {
		text-align: right;
	}
	.counted {
		color: var(--ink);
		font-weight: 500;
	}
	.agent,
	.lang {
		color: var(--muted);
	}
	.blank td {
		padding-left: var(--s-3);
		color: var(--muted);
		white-space: normal;
	}
</style>
