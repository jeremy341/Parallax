<script lang="ts">
	// Name, split bar, time. The bars share one scale: the longest row fills the width.
	import { duration } from '$lib/data/format';
	import { splitParts } from '$lib/data/split';
	import SplitBar from './SplitBar.svelte';
	import type { Part, SplitRow } from './types';

	let { rows, label }: { rows: readonly SplitRow[]; label: string } = $props();
	const most = $derived(Math.max(...rows.map((r) => r.seconds), 1));

	const parts = (row: SplitRow): Part[] => (row.split ? splitParts(row.split) : [{ id: 'total', label: 'Counted', seconds: row.seconds, colour: 'var(--series)' }]);
	const describe = (row: SplitRow) =>
		row.split
			? splitParts(row.split).filter((p) => p.seconds > 0).map((p) => `${p.label} ${duration(p.seconds)}`).join(', ')
			: 'split not reported';
</script>

<ul class="rows" aria-label={label}>
	{#each rows as row (row.key)}
		<li title={describe(row)}>
			<span class="name">
				{#if row.href}<a href={row.href}>{row.label}</a>{:else}<span>{row.label}</span>{/if}
			</span>
			<span class="bar">
				<span style:width="{Math.max(1, (row.seconds / most) * 100)}%"><SplitBar parts={parts(row)} /></span>
				<span class="sr-only">{describe(row)}</span>
			</span>
			<span class="time mono">{duration(row.seconds)}</span>
		</li>
	{/each}
</ul>

<style>
	ul { display: grid; margin: 0; padding: 0; list-style: none; }
	li { display: grid; grid-template-columns: minmax(80px, 160px) minmax(0, 1fr) 64px; align-items: center; gap: var(--s-3); min-height: 36px; }
	.name { display: flex; min-width: 0; font-weight: 500; }
	.name > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	.bar, .bar > span:first-child { display: block; min-width: 0; }
	.bar :global(.split-bar) { transition: opacity var(--m-in) var(--ease); }
	ul:hover .bar :global(.split-bar) { opacity: 0.5; }
	ul li:hover .bar :global(.split-bar) { opacity: 1; }
	.time { text-align: right; font-size: var(--text-xs); white-space: nowrap; }
</style>
