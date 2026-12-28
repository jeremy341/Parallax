<script lang="ts">
	// One row per project: name, its last twelve weeks, counted time with its split, and agent runtime apart.
	import SplitBar from '$lib/calm/SplitBar.svelte';
	import { duration, projectName, shortDate } from '$lib/data/format';
	import { splitParts } from '$lib/data/split';
	import { viewQuery } from '$lib/data/view.svelte';
	import { byRecency, WEEKS, type Activity, type ProjectRow } from './rows';

	interface Props {
		rows: ProjectRow[];
		known: ReadonlyMap<string, Activity>;
		today: string;
		/** Under "Last 7 days", "Last 30 days" and "Earlier": only when the rows are sorted by recency. */
		grouped: boolean;
		label: string;
		empty: string;
		/** Agent runtime isn't known per project: leave its column out. */
		noAgent?: boolean;
	}
	let { rows, known, today, grouped, label, empty, noAgent = false }: Props = $props();

	const groups = $derived<[string, ProjectRow[]][]>(grouped ? byRecency(rows, known, today) : [['', rows]]);
</script>

{#if rows.length === 0}
	<p class="quiet blank">{empty}</p>
{:else}
	<div class="list" class:no-agent={noAgent} aria-label={label} role="group">
		{#each groups as [title, list] (title)}
			{#if title}<h3>{title} <span>{list.length}</span></h3>{/if}
			<ul>
				{#each list as r (r.name)}
					{@const seen = known.get(r.name)}
					{@const most = Math.max(...(seen?.weeks ?? [0]), 1)}
					<li>
						<div class="what">
							{#if r.name}<a href="/projects/{encodeURIComponent(r.name)}{viewQuery()}" title={projectName(r.name) === r.name ? undefined : `Folder ${r.name}`}>{projectName(r.name)}</a>{:else}<span>{projectName(r.name)}</span>{/if}
							<small>{r.language || (seen ? `Last active ${shortDate(seen.last)}` : 'Language not reported')}</small>
						</div>
						<span class="weeks" role="img" aria-label={seen ? `Counted time over the last ${WEEKS} weeks, ${duration(seen.weeks.reduce((s, w) => s + w, 0))} in all` : 'No weekly history'}>
							{#each seen?.weeks ?? [] as w, i (i)}
								<i data-empty={w <= 0 ? '' : undefined} data-now={i === WEEKS - 1 ? '' : undefined} style:height={w > 0 ? `${Math.max(12, (w / most) * 100)}%` : undefined}></i>
							{/each}
						</span>
						<span class="total">
							<b class="mono">{duration(r.counted_s)}</b>
							<SplitBar parts={r.split ? splitParts(r.split) : [{ id: 'total', label: 'Counted', colour: 'var(--series)', seconds: r.counted_s }]} />
						</span>
						{#if !noAgent}
							<span class="agent">
								<b class="mono">{r.agent_s === undefined ? '–' : duration(r.agent_s)}</b>
								<small>{r.agent_s === undefined ? 'agent not reported' : 'agent ran'}</small>
							</span>
						{/if}
					</li>
				{/each}
			</ul>
		{/each}
	</div>
{/if}

<style>
	.list { container-type: inline-size; }
	h3 { margin: var(--s-3) 0 0; padding-bottom: 6px; border-bottom: 1px solid var(--line); font-size: var(--text-xs); font-weight: 600; }
	h3 span { margin-left: 4px; color: var(--muted); font-weight: 400; }
	ul { margin: 0; padding: 0; list-style: none; }
	li { display: grid; grid-template-columns: minmax(0, 1.4fr) minmax(90px, 1fr) 120px 96px; align-items: center; gap: var(--s-4); min-height: 56px; padding-block: 8px; border-bottom: 1px solid var(--line); }
	li:last-child { border-bottom: 0; }
	.no-agent li { grid-template-columns: minmax(0, 1.4fr) minmax(90px, 1fr) 120px; }
	.what { display: flex; min-width: 0; flex-direction: column; align-items: flex-start; }
	.what a, .what > span { overflow-wrap: anywhere; font-weight: 600; text-decoration: none; }
	.what a:hover { text-decoration: underline; text-underline-offset: 3px; }
	small { color: var(--muted); font-size: 11px; line-height: 15px; }
	.weeks { display: flex; height: 24px; align-items: flex-end; gap: 2px; }
	.weeks i { display: block; flex: 1; max-width: 10px; border-radius: 2px; background: var(--series); }
	.weeks i[data-empty] { height: 2px; background: var(--faint); }
	.weeks i[data-now]:not([data-empty]) { background: var(--accent); }
	.total, .agent { display: flex; min-width: 0; flex-direction: column; align-items: flex-end; gap: 4px; text-align: right; }
	b { font-weight: 500; font-size: var(--text-xs); }
	.total :global(.split-bar) { height: 4px; }
	.agent b { color: var(--muted); }
	.blank { padding: var(--s-3) 0; }
	@container (max-width: 560px) {
		li { grid-template-columns: minmax(0, 1fr) 104px 88px; gap: var(--s-3); }
		.weeks { display: none; }
	}
	@media (forced-colors: active) {
		.weeks i { background: CanvasText; }
	}
</style>
