<script lang="ts">
	import { duration, percentText, projectName } from '$lib/data/format';
	import { viewQuery } from '$lib/data/view.svelte';
	import type { ProjectRow } from './rows';

	interface Props {
		rows: ProjectRow[];
		caption: string;
		empty: string;
		/** Counted seconds of every project listed for this range: what a row's share is a share of. */
		total: number;
	}
	let { rows, caption, empty, total }: Props = $props();
</script>

<div class="scroll">
	<table>
		<caption class="sr-only">{caption}</caption>
		<thead>
			<tr>
				<th scope="col">Project</th>
				<th scope="col" class="n">Counted</th>
				<th scope="col" class="share">Share</th>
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
					<td class="share">
						{#if total > 0}
							<span class="meter">
								<span class="track" aria-hidden="true"><i style:width="{(r.counted_s / total) * 100}%"></i></span>
								<span class="pct">{percentText((r.counted_s / total) * 100)}</span>
							</span>
						{:else}–{/if}
					</td>
					<td class="n agent">{r.agent_s === undefined ? 'Not reported' : duration(r.agent_s)}</td>
					<td class="lang">{r.language || 'Not reported'}</td>
				</tr>
			{:else}
				<tr class="blank"><td colspan="5">{empty}</td></tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.scroll {
		container-type: inline-size;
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
		background: var(--hover);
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
		width: 7rem;
		text-align: right;
	}
	.share {
		width: 11rem;
	}
	.lang {
		width: 9rem;
	}
	.meter {
		display: flex;
		align-items: center;
		gap: var(--s-3);
	}
	.track {
		flex: 1;
		height: 6px;
		overflow: hidden;
		border-radius: var(--r-bar);
		background: var(--well);
	}
	.track i {
		display: block;
		height: 100%;
		border-radius: var(--r-bar);
		background: var(--accent);
	}
	.pct {
		width: 4ch;
		margin-left: auto;
		text-align: right;
		color: var(--muted);
	}
	/* A narrow card keeps the percentage and drops the bar. */
	@container (max-width: 40rem) {
		.track {
			display: none;
		}
		.n,
		.share,
		.lang {
			width: auto;
		}
		th,
		td {
			padding-inline: var(--s-2);
		}
	}
	@media (forced-colors: active) {
		.track i {
			background: CanvasText;
		}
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
