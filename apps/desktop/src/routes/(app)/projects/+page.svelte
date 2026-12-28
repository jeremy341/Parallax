<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { sumTotals, totalsBy } from '$lib/data/analytics';
	import { duration } from '$lib/data/format';
	import { accountsFor, projectSplits } from '$lib/data/split';
	import GroupKey from '$lib/calm/GroupKey.svelte';
	import { manageSource, type ProjectSettings } from '$lib/data/extra';
	import { Loader } from '$lib/data/load.svelte';
	import type { Dashboard, Entry } from '$lib/data/types';
	import { ErrorState, InfoButton, PageHeader, Select, Skeleton } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import ProjectList from '$lib/pages/projects/ProjectList.svelte';
	import { activity, matchesName, SORT_OPTIONS, sortRows, withArchived, type ProjectRow, type ProjectSort } from '$lib/pages/projects/rows';

	const PATH = '/projects';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	/** Which projects are archived. Read once on open; the list shows nothing archived-related until it arrives.
	 * Archiving is an account setting, so this computer's own report has none. */
	const settings = new Loader<ProjectSettings[]>(async () => (dashboard.isLocal ? [] : manageSource.projectSettings()));
	onMount(() => {
		dashboard.ensure(page.url);
		void settings.run();
	});

	function mainLanguage(list: Entry[]): string {
		const seconds = new Map<string, number>();
		for (const e of list) if (e.language && e.counted_s > 0) seconds.set(e.language, (seconds.get(e.language) ?? 0) + e.counted_s);
		return [...seconds.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? '';
	}

	function rowsOf(data: Dashboard, entries: Entry[] | undefined): ProjectRow[] {
		if (!entries) {
			// Without history only the project filter can be applied, to the server's own 30-day totals.
			const chosen = view.filters.project;
			const projects = chosen?.length ? data.projects.filter((p) => chosen.includes(p.name)) : data.projects;
			return projects.map((p) => ({ name: p.name, counted_s: p.seconds, agent_s: p.agent_s, language: '', archived: false }));
		}
		const by = new Map<string, Entry[]>();
		for (const e of entries) by.set(e.project, [...(by.get(e.project) ?? []), e]);
		const splits = projectSplits(entries);
		return totalsBy(entries, 'project').map((t) => {
			const split = splits.get(t.name);
			return {
				name: t.name,
				counted_s: t.counted_s,
				agent_s: data.local ? undefined : t.agent_s,
				language: mainLanguage(by.get(t.name) ?? []),
				archived: false,
				split: split && accountsFor(split, t.counted_s) ? split : undefined
			};
		});
	}

	let query = $state('');
	/** The reader's choice. Without it: most recent first where the history says when, most time where it does not. */
	let picked = $state<ProjectSort | null>(null);

	/** Escape empties the search box, so the whole list comes back from the keyboard. */
	function clearOnEscape(e: KeyboardEvent) {
		if (e.key === 'Escape' && query) {
			e.preventDefault();
			query = '';
		}
	}
</script>

<svelte:head><title>Projects · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Projects" sample={dashboard.isSample} local={dashboard.note} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="projects">
		{#snippet children(data)}
			{@const s = select(data)}
			{@const rows = rowsOf(data, s.entries)}
			{@const sum = sumTotals(rows.map((r) => ({ counted_s: r.counted_s, agent_s: r.agent_s ?? 0 })))}
			{@const agentReported = rows.length > 0 && rows.every((r) => r.agent_s !== undefined)}
			{@const rangeText = s.entries ? view.rangeLabel : 'Last 30 days'}
			<Filters {data} path={PATH} noRange={!s.entries} filters={s.entries && !data.local ? undefined : ['project']} />
			{#if !s.entries}<p class="note">Last 30 days. This server sends project totals for the last 30 days only.</p>{/if}

			{#if data.all_time_counted_s === 0 && data.projects.length === 0}
				<NoResults path={PATH} filtered={false} title="No projects yet" description={data.local ? 'A project appears once the tracker counts time in it on this computer.' : 'A project appears once a tracked computer records time in it and uploads it.'} />
			{:else if rows.length === 0 || (sum.counted_s === 0 && sum.agent_s === 0)}
				<NoResults path={PATH} title="Nothing in this range" description="No time matches this range and these filters." />
			{:else}
				{@const known = activity(data.history ?? [], data.today.date)}
				{@const sort = picked ?? (known.size ? 'recent' : 'counted')}
				{@const sorts = (known.size ? SORT_OPTIONS : SORT_OPTIONS.slice(1)).filter((o) => !data.local || o.value !== 'agent')}
				<section class="box" aria-labelledby="projects-list">
					<div class="card-head">
						<h2 id="projects-list">All projects</h2>
						<span class="hint">
							{duration(sum.counted_s)} counted{data.local ? '' : agentReported ? `, agent ran ${duration(sum.agent_s)} (not added)` : ', agent runtime not reported'}
						</span>
					</div>
					<div class="tools">
						<label class="search">
							<span class="sr-only">Search by project name</span>
							<input type="search" bind:value={query} placeholder="Search projects" autocomplete="off" spellcheck="false" onkeydown={clearOnEscape} />
						</label>
						<Select label="Sort by" hideLabel size="sm" value={sort} onchange={(v) => (picked = v as ProjectSort)} options={sorts} />
						<InfoButton
							label="About this list"
							text={[
								data.local ? 'Where your counted time went. This computer’s report doesn’t split agent runtime by project.' : 'Where your counted time went. Agent runtime sits in its own column and is never added.',
								`${data.local ? 'Counted time' : 'Counted time and agent runtime'} for this range: ${rangeText}, for the projects shown.`,
								'The small columns are counted time in each of the last twelve weeks, whatever the range.'
							]}
						/>
					</div>
					{#if rows.some((r) => r.split)}<GroupKey />{/if}

					{#if settings.state.status === 'loading'}
						<div aria-busy="true">
							<span class="sr-only" role="status">Loading which projects are archived</span>
							<Skeleton lines={3} />
						</div>
					{:else if settings.state.status === 'error'}
						<ErrorState
							title="The project list could not be sorted into active and archived"
							message="The archive status did not arrive, so the list is hidden rather than shown with the wrong projects."
							detail={settings.state.error.message}
							onretry={() => void settings.run()}
						/>
					{:else}
						{@const flagged = withArchived(rows, new Set(settings.state.data.filter((x) => x.archived).map((x) => x.name)))}
						{@const needle = query.trim()}
						{@const active = sortRows(flagged.filter((r) => !r.archived && matchesName(r, query)), sort, known)}
						{@const archived = sortRows(flagged.filter((r) => r.archived && matchesName(r, query)), sort, known)}
						{@const archivedInRange = flagged.filter((r) => r.archived).length}
						<p class={needle ? 'status' : 'sr-only'} aria-live="polite">
							Showing {active.length + archived.length} of {rows.length} projects{needle ? ` for “${needle}”` : ''}.
						</p>
						<ProjectList
							rows={active}
							{known}
							today={data.today.date}
							grouped={sort === 'recent'}
							label={data.local ? 'Projects, with counted time and when each was last active' : 'Active projects, with counted time, agent runtime and main language'}
							noAgent={!!data.local}
							empty={needle ? `No active project matches “${needle}”.` : 'No active projects in this range.'}
						/>
						{#if !data.local}
						<details class="archived">
							<summary>{needle ? `Archived, ${archived.length} matching` : `Archived (${archivedInRange})`}</summary>
							<ProjectList
								rows={archived}
								{known}
								today={data.today.date}
								grouped={false}
								label="Archived projects, with counted time, agent runtime and main language"
								empty={needle ? `No archived project matches “${needle}”.` : archivedInRange === 0 ? 'No projects are archived in this range.' : 'No archived projects in this range.'}
							/>
						</details>
						{/if}
					{/if}
				</section>
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page {
		display: grid;
		gap: var(--s-4);
		align-content: start;
	}
	.note {
		margin: calc(var(--s-4) * -1) 0 0;
		color: var(--muted);
		font-size: 12px;
	}
	.tools {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--s-2);
		margin-bottom: var(--s-3);
	}
	.search {
		flex: 1 1 14rem;
	}
	.search input {
		width: 100%;
		height: 36px;
		padding: 0 var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--well);
		color: var(--ink);
		font: inherit;
		font-size: var(--text-md);
	}
	.search input::placeholder {
		color: var(--muted);
	}
	.search input:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.status {
		margin: 0 0 var(--s-2);
		font-size: 12px;
		color: var(--muted);
	}
	.archived {
		margin-top: var(--s-4);
	}
	.archived summary {
		cursor: pointer;
		width: max-content;
		padding: var(--s-1) 0;
		font-size: 13px;
		color: var(--muted);
		border-radius: 6px;
	}
	.archived summary:hover {
		color: var(--ink);
	}
	.archived summary:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.archived[open] summary {
		margin-bottom: var(--s-2);
	}
</style>
