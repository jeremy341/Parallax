<script lang="ts" module>
	import type { Part } from '$lib/calm/types';

	export interface ProjectRow {
		key: string;
		label: string;
		seconds: number;
		href?: string;
		/** Its time by app. Missing where the report can't say: the bar is then one neutral piece. */
		apps?: Part[];
	}
</script>

<script lang="ts">
	// Each project as one wide bar on a shared scale, split by the app it was worked in, with the apps written under it.
	import ChartFrame from './ChartFrame.svelte';
	import SplitBar from '$lib/calm/SplitBar.svelte';
	import { duration } from '$lib/data/format';

	let { rows }: { rows: ProjectRow[] } = $props();
	const most = $derived(Math.max(1, ...rows.map((r) => r.seconds)));
	const parts = (row: ProjectRow): Part[] => row.apps ?? [{ id: 'total', label: 'Counted', seconds: row.seconds, colour: 'var(--series)' }];
	const written = (row: ProjectRow) => row.apps?.filter((p) => p.seconds > 0).map((p) => `${p.label} ${duration(p.seconds)}`);
	const table = $derived({
		caption: 'Counted time today by project',
		columns: ['Project', 'Counted', 'Apps'],
		rows: rows.map((r) => [r.label, duration(r.seconds), written(r)?.join(', ') ?? 'Not reported'])
	});
</script>

<ChartFrame title="Projects" heading={2} meta={[rows.some((r) => r.apps) ? 'Today, split by app' : 'Today']} {table}>
	<ul aria-label="Projects by counted time today">
		{#each rows as row (row.key)}
			<li>
				<p class="top">
					<span class="name">
						{#if row.href}<a href={row.href}>{row.label}</a>{:else}{row.label}{/if}
					</span>
					<b class="num">{duration(row.seconds)}</b>
				</p>
				<span class="bar" style:width="{Math.max(2, (row.seconds / most) * 100)}%"><SplitBar parts={parts(row)} /></span>
				{#if row.apps}
					<p class="apps">
						{#each row.apps.filter((p) => p.seconds > 0) as p (p.id)}
							<span><i class="swatch" style:background={p.colour} aria-hidden="true"></i>{p.label} <span class="num">{duration(p.seconds)}</span></span>
						{/each}
					</p>
				{/if}
			</li>
		{/each}
	</ul>
</ChartFrame>

<style>
	ul { display: grid; gap: var(--s-4); margin: 0; padding: 0; list-style: none; }
	.top { display: flex; align-items: baseline; justify-content: space-between; gap: var(--s-3); margin-bottom: 6px; }
	.name { min-width: 0; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	b { flex: none; font-weight: 600; }
	.bar { display: block; }
	.bar :global(.split-bar) { height: 18px; }
	.bar :global(.split-bar i) { border-radius: 4px; }
	.apps { display: flex; flex-wrap: wrap; gap: 2px var(--s-3); margin-top: 6px; color: var(--muted); font-size: 11px; line-height: 15px; }
	.apps > span { display: inline-flex; align-items: center; gap: 5px; white-space: nowrap; }
</style>
