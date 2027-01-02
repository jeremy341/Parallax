<script lang="ts">
	// Projects: the range's counted total and a few facts, when each project got its time and its share of the range,
	// and under them every project in a list that can be searched, sorted and, on an account, archived.
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view, viewQuery } from '$lib/data/view.svelte';
	import { shiftIso, sumTotals, totalsBy } from '$lib/data/analytics';
	import { lanesOf, shortNames } from '$lib/data/breakdown';
	import { duration, percentText, projectName } from '$lib/data/format';
	import { accountsFor, projectSplits, splitOf, splitParts, splitSum } from '$lib/data/split';
	import Facts from '$lib/calm/Facts.svelte';
	import GroupKey from '$lib/calm/GroupKey.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import type { Fact } from '$lib/calm/types';
	import { manageSource, type ProjectSettings } from '$lib/data/extra';
	import { Loader } from '$lib/data/load.svelte';
	import type { Dashboard, Entry } from '$lib/data/types';
	import { ErrorState, InfoButton, PageHeader, Select, Skeleton } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import Lanes from '$lib/pages/projects/Lanes.svelte';
	import ProjectList from '$lib/pages/projects/ProjectList.svelte';
	import Shares from '$lib/pages/projects/Shares.svelte';
	import { activity, matchesName, SORT_OPTIONS, sortRows, withArchived, type ProjectRow, type ProjectSort } from '$lib/pages/projects/rows';

	const PATH = '/projects';
	/** Past this many days a square is a week. */
	const DAILY_UP_TO = 62;
	const LANES = 9;
	const SHARES = 6;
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

	/** The language, or app, most of a project's time was in. "" when none was reported. */
	const main = (list: Entry[], key: 'language' | 'editor') => totalsBy(list, key).find((t) => t.name !== '' && t.counted_s > 0)?.name ?? '';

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
				language: main(by.get(t.name) ?? [], 'language'),
				app: main(by.get(t.name) ?? [], 'editor') || undefined,
				archived: false,
				split: split && accountsFor(split, t.counted_s) ? split : undefined
			};
		});
	}

	/** The facts beside the total. Rows are the projects of the range, whatever the search box says. */
	function facts(data: Dashboard, rows: ProjectRow[], entries: Entry[] | undefined, dates: string[], total: number, agent: number | undefined): Fact[] {
		const share = (seconds: number) => percentText((seconds / total) * 100);
		const named = rows.filter((r) => r.name !== '' && r.counted_s > 0).sort((a, b) => b.counted_s - a.counted_s);
		const top = named[0];
		const none = rows.find((r) => r.name === '')?.counted_s ?? 0;
		const last: Fact = data.local
			? { label: 'Days with counted time', value: `${new Set(entries?.filter((e) => e.counted_s > 0).map((e) => e.date)).size} of ${dates.length}` }
			: agent === undefined
				? { label: 'Agent runtime', value: 'Not reported', missing: true }
				: { label: 'Agent runtime', value: duration(agent), note: 'not added', striped: true };
		// Only where the range holds all of the last seven days: otherwise the count would be of part of them.
		const whole = dates.includes(data.today.date) && dates.includes(shiftIso(data.today.date, -6));
		const active = entries && whole ? new Set(entries.filter((e) => e.counted_s > 0 && e.project !== '' && e.date >= shiftIso(data.today.date, -6)).map((e) => e.project)).size : undefined;
		return [
			{ label: 'Projects with time', value: String(named.length), note: active === undefined ? undefined : `${active} in the last 7 days` },
			top
				? { label: 'Most time on', value: projectName(shortNames(named.map((r) => r.name))[0]), note: `${duration(top.counted_s)} · ${share(top.counted_s)}`, title: top.name }
				: { label: 'Most time on', value: 'No project', missing: true },
			{ label: 'Outside a project', value: duration(none), note: none > 0 ? share(none) : undefined },
			last
		];
	}

	/** The largest projects for the share bars, and what is left over. */
	function shares(rows: ProjectRow[]) {
		const sorted = rows.filter((r) => r.counted_s > 0).sort((a, b) => b.counted_s - a.counted_s);
		const shown = sorted.length > SHARES + 1 ? sorted.slice(0, SHARES) : sorted;
		const left = sorted.slice(shown.length);
		const names = shortNames(shown.map((r) => r.name));
		return {
			items: shown.map((r, i) => ({ id: r.name, label: projectName(names[i]), full: projectName(r.name), seconds: r.counted_s })),
			rest: { projects: left.length, seconds: left.reduce((n, r) => n + r.counted_s, 0) }
		};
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
				{#if sum.counted_s > 0}
					{@const split = s.entries ? splitOf(s.entries.map((e) => ({ kind: e.kind, seconds: e.counted_s }))) : undefined}
					<section class="hero-card" aria-label="Counted in this range">
						<div class="hero-main">
							<p class="hero-label">Counted · {rangeText}</p>
							<p class="hero-total num">{duration(sum.counted_s)}</p>
							{#if split && splitSum(split) > 0 && accountsFor(split, sum.counted_s)}
								<SplitKey label="Counted time by activity" parts={splitParts(split)} />
							{/if}
						</div>
						<Facts items={facts(data, rows, s.entries, s.dates, sum.counted_s, agentReported ? sum.agent_s : undefined)} />
					</section>

					<!-- One day has no "when", and one project has no share to compare. -->
					{@const when = s.entries && s.dates.length > 1 ? lanesOf(s.entries, s.dates, s.dates.length > DAILY_UP_TO, LANES) : undefined}
					{@const share = shares(rows)}
					{#if when?.lanes.length || share.items.length > 1}
						<div class="pair">
							{#if when?.lanes.length}
								<section class="box">
									<Lanes data={when} weekly={s.dates.length > DAILY_UP_TO} rangeLabel={rangeText} href={(name) => `/projects/${encodeURIComponent(name)}${viewQuery()}`} />
								</section>
							{/if}
							{#if share.items.length > 1}
								<section class="box">
									<Shares items={share.items} rest={share.rest} total={sum.counted_s} rangeLabel={rangeText} />
								</section>
							{/if}
						</div>
					{/if}
				{/if}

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
								...(known.size ? ['The small columns are counted time in each of the last twelve weeks, whatever the range.'] : [])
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
						{@const most = Math.max(0, ...rows.map((r) => r.counted_s))}
						<p class={needle ? 'status' : 'sr-only'} aria-live="polite">
							Showing {active.length + archived.length} of {rows.length} projects{needle ? ` for “${needle}”` : ''}.
						</p>
						<ProjectList
							rows={active}
							{known}
							{most}
							today={data.today.date}
							grouped={sort === 'recent'}
							label={data.local ? 'Projects, with counted time and when each was last active' : 'Active projects, with counted time, agent runtime and main language'}
							noAgent={!!data.local}
							empty={needle ? `No active project matches “${needle}”.` : 'No active projects in this range.'}
						/>
						{#if !data.local}
						<details class="archived disclosure">
							<summary>{needle ? `Archived, ${archived.length} matching` : `Archived (${archivedInRange})`}</summary>
							<ProjectList
								rows={archived}
								{known}
								{most}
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
	.page { gap: var(--s-3); }
	.pair { display: grid; grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr); gap: var(--s-3); }
	.pair > :only-child { grid-column: 1 / -1; }
	@media (max-width: 1060px) {
		.pair { grid-template-columns: minmax(0, 1fr); }
	}
	.note {
		margin: 0;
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
