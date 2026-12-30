<script lang="ts">
	// One row per project: name with its main language, its last twelve weeks, counted time as a bar on one scale for
	// the whole list, split by activity, and agent runtime apart.
	import SplitBar from '$lib/calm/SplitBar.svelte';
	import { brandColour, UNKNOWN_COLOUR } from '$lib/data/brand';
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
		/** The most counted time of any project listed on the page: a bar that long fills its column. */
		most: number;
		/** Agent runtime isn't known per project: leave its column out. */
		noAgent?: boolean;
	}
	let { rows, known, today, grouped, label, empty, most, noAgent = false }: Props = $props();

	const groups = $derived<[string, ProjectRow[]][]>(grouped ? byRecency(rows, known, today) : [['', rows]]);
	// Without history there are no weeks to draw, so there is no column for them.
	const history = $derived(known.size > 0);
</script>

{#if rows.length === 0}
	<p class="quiet blank">{empty}</p>
{:else}
	<div class="list" class:no-agent={noAgent} class:no-weeks={!history} aria-label={label} role="group">
		<p class="heads" aria-hidden="true">
			<span>Project</span>{#if history}<span class="weeks-head">Last {WEEKS} weeks</span>{/if}<span>Counted in range</span>{#if !noAgent}<span class="end">Agent</span>{/if}
		</p>
		{#each groups as [title, list] (title)}
			{#if title}<h3>{title} <span>{list.length}</span></h3>{/if}
			<ul>
				{#each list as r (r.name)}
					{@const seen = known.get(r.name)}
					{@const top = Math.max(...(seen?.weeks ?? [0]), 1)}
					<li>
						<div class="what">
							{#if r.name}<a href="/projects/{encodeURIComponent(r.name)}{viewQuery()}" title={projectName(r.name) === r.name ? undefined : `Folder ${r.name}`}>{projectName(r.name)}</a>{:else}<span>{projectName(r.name)}</span>{/if}
							<small>
								{#if r.language}<i class="swatch" style:background={brandColour('language', r.language) ?? UNKNOWN_COLOUR} aria-hidden="true"></i>{r.language}{:else if !seen}Language not reported{/if}
								{#if r.app}<span>{r.language ? '·' : ''} {r.app}</span>{/if}
								{#if seen}<span>{r.language || r.app ? '·' : ''} last {shortDate(seen.last)}</span>{/if}
							</small>
						</div>
						{#if history}
							<span class="weeks" role="img" aria-label={seen ? `Counted time over the last ${WEEKS} weeks, ${duration(seen.weeks.reduce((s, w) => s + w, 0))} in all` : 'No weekly history'}>
								{#each seen?.weeks ?? [] as w, i (i)}
									<i data-empty={w <= 0 ? '' : undefined} data-now={i === WEEKS - 1 ? '' : undefined} style:height={w > 0 ? `${Math.max(12, (w / top) * 100)}%` : undefined}></i>
								{/each}
							</span>
						{/if}
						<span class="total">
							<span class="bar">
								<span style:width="{r.counted_s > 0 && most > 0 ? Math.max(1.5, (r.counted_s / most) * 100) : 0}%">
									<SplitBar parts={r.split ? splitParts(r.split) : [{ id: 'total', label: 'Counted', colour: 'var(--series)', seconds: r.counted_s }]} />
								</span>
							</span>
							<b class="num">{duration(r.counted_s)}</b>
						</span>
						{#if !noAgent}
							<span class="agent">
								<b class="num">{r.agent_s === undefined ? '–' : duration(r.agent_s)}</b>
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
	.heads, li { display: grid; grid-template-columns: minmax(0, 1.2fr) 132px minmax(0, 1.3fr) 96px; align-items: center; gap: var(--s-4); }
	.no-agent .heads, .no-agent li { grid-template-columns: minmax(0, 1.2fr) 132px minmax(0, 1.3fr); }
	.no-weeks .heads, .no-weeks li { grid-template-columns: minmax(0, 1.2fr) minmax(0, 1.3fr) 96px; }
	.no-weeks.no-agent .heads, .no-weeks.no-agent li { grid-template-columns: minmax(0, 1.2fr) minmax(0, 1.3fr); }
	.heads { margin: var(--s-3) 0 0; color: var(--muted); font-size: 11px; line-height: 15px; }
	.end { text-align: right; }
	h3 { margin: var(--s-3) 0 0; padding-bottom: 6px; border-bottom: 1px solid var(--line); font-size: var(--text-xs); font-weight: 600; }
	h3 span { margin-left: 4px; color: var(--muted); font-weight: 400; }
	ul { margin: 0; padding: 0; list-style: none; }
	li { min-height: 52px; padding-block: 8px; border-bottom: 1px solid var(--line); }
	li:last-child { border-bottom: 0; }
	.what { display: flex; min-width: 0; flex-direction: column; align-items: flex-start; }
	.what a, .what > span { overflow-wrap: anywhere; font-weight: 600; text-decoration: none; }
	.what a:hover { text-decoration: underline; text-underline-offset: 3px; }
	small { color: var(--muted); font-size: 11px; line-height: 15px; }
	small .swatch { margin-right: 5px; }
	.weeks { display: flex; height: 24px; align-items: flex-end; gap: 2px; }
	.weeks i { display: block; flex: 1; border-radius: 2px; background: var(--series); }
	.weeks i[data-empty] { height: 2px; background: var(--faint); }
	.weeks i[data-now]:not([data-empty]) { background: var(--accent); }
	.total { display: grid; grid-template-columns: minmax(0, 1fr) 56px; align-items: center; gap: var(--s-3); }
	.bar, .bar > span { display: block; min-width: 0; }
	.total b { text-align: right; white-space: nowrap; }
	.agent { display: flex; min-width: 0; flex-direction: column; align-items: flex-end; text-align: right; }
	b { font-weight: 600; font-size: var(--text-xs); }
	.agent b { color: var(--muted); font-weight: 500; }
	.blank { padding: var(--s-3) 0; }
	@container (max-width: 640px) {
		.heads, li, .no-weeks .heads, .no-weeks li { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 80px; gap: var(--s-3); }
		.no-agent .heads, .no-agent li, .no-weeks.no-agent .heads, .no-weeks.no-agent li { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
		.weeks, .weeks-head { display: none; }
	}
	@media (forced-colors: active) {
		.weeks i { background: CanvasText; }
	}
</style>
