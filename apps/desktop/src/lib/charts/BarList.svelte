<script lang="ts" module>
	import type { Part } from '$lib/calm/types';

	export interface BarRow {
		key: string;
		label: string;
		href?: string;
		/** Said after the label, muted. */
		hint?: string;
		/** The row's figure, on the right. */
		figure: string;
		/** One bar each, all on the list's scale. A bar of several parts is stacked. */
		bars: Part[][];
		/** Written under the bars, so no part is told apart by colour alone. */
		written?: Part[];
	}
</script>

<script lang="ts">
	// A list of plain horizontal bars on one shared scale.
	import SplitBar from '$lib/calm/SplitBar.svelte';
	import { duration } from '$lib/data/format';

	let { rows, label, picked = null }: { rows: BarRow[]; label: string; picked?: string | null } = $props();

	const sum = (parts: Part[]) => parts.reduce((n, p) => n + p.seconds, 0);
	const most = $derived(Math.max(1, ...rows.flatMap((r) => r.bars.map(sum))));
</script>

<ul aria-label={label}>
	{#each rows as row (row.key)}
		<li>
			<p class="top">
				<span class="name">
					{#if row.href}<a href={row.href}>{row.label}</a>{:else}{row.label}{/if}
					{#if row.hint}<small class="num">{row.hint}</small>{/if}
				</span>
				<b class="num">{row.figure}</b>
			</p>
			{#each row.bars as parts, i (i)}
				<span class="bar" style:width="{sum(parts) > 0 ? Math.max(1, (sum(parts) / most) * 100) : 0}%"><SplitBar {parts} {picked} /></span>
			{/each}
			{#if row.written}
				<p class="written">
					{#each row.written.filter((p) => p.seconds > 0) as p (p.id)}
						<span><i class="swatch" style:background={p.colour} aria-hidden="true"></i>{p.label} <span class="num">{duration(p.seconds)}</span></span>
					{/each}
				</p>
			{/if}
		</li>
	{/each}
</ul>

<style>
	ul { display: grid; gap: var(--s-4); margin: 0; padding: 0; list-style: none; }
	.top { display: flex; align-items: baseline; justify-content: space-between; gap: var(--s-3); margin-bottom: 6px; }
	.name { min-width: 0; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	small { margin-left: 4px; color: var(--muted); font-size: 11px; font-weight: 400; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	b { flex: none; font-weight: 600; }
	.bar { display: block; }
	.bar + .bar { margin-top: 3px; }
	.bar :global(.split-bar) { height: 12px; }
	.bar :global(.split-bar i) { border-radius: 4px; }
	.written { display: flex; flex-wrap: wrap; gap: 2px var(--s-3); margin-top: 6px; color: var(--muted); font-size: 11px; line-height: 15px; }
	.written > span { display: inline-flex; align-items: center; gap: 5px; white-space: nowrap; }
</style>
