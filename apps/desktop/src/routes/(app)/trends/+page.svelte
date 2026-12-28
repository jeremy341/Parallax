<script lang="ts">
	// Trends: the chosen range as one total and split, a column per day or week, then what it went on.
	// Agent runtime is drawn beside the columns, striped, and never added.
	import { page } from '$app/state';
	import DayColumns from '$lib/calm/DayColumns.svelte';
	import Facts from '$lib/calm/Facts.svelte';
	import GroupKey from '$lib/calm/GroupKey.svelte';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import SplitRows from '$lib/calm/SplitRows.svelte';
	import { WeeklyBars } from '$lib/charts';
	import PageState from '$lib/charts/page/PageState.svelte';
	import { perDay, sumTotals, totalsBy, weeksByProject } from '$lib/data/analytics';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { columnsOf } from '$lib/data/day-columns';
	import { duration, kindInfo, projectName, shortDate } from '$lib/data/format';
	import { projectSplits, splitOf, splitParts, splitSum } from '$lib/data/split';
	import type { Entry } from '$lib/data/types';
	import { select, view } from '$lib/data/view.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import { PageHeader, Tabs } from '$lib/ui';

	const PATH = '/trends';
	const ROWS = 6;
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	/** Days or weeks, when the reader chose. */
	let picked = $state<'day' | 'week' | null>(null);
	const UNITS = [
		{ id: 'day' as const, label: 'Days' },
		{ id: 'week' as const, label: 'Weeks' }
	];

	const splitTotal = (entries: Entry[]) => splitOf(entries.map((e) => ({ kind: e.kind, seconds: e.counted_s })));

	function projectRows(entries: Entry[]) {
		const splits = projectSplits(entries);
		return totalsBy(entries, 'project')
			.filter((t) => t.counted_s > 0)
			.sort((a, b) => b.counted_s - a.counted_s)
			.map((t) => ({
				key: t.name,
				label: projectName(t.name),
				seconds: t.counted_s,
				split: splits.get(t.name),
				href: t.name ? `/projects/${encodeURIComponent(t.name)}` : undefined
			}));
	}
</script>

<svelte:head><title>Trends · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Trends" sample={dashboard.isSample} local={dashboard.note} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="trends">
		{#snippet children(data)}
			{@const s = select(data)}
			{@const wanted = new Set(s.dates)}
			<!-- This computer's report has agent runtime per day, not per project: with a project chosen it isn't known. -->
			{@const noAgent = !!data.local && !!view.filters.project?.length}
			{@const totals = s.entries ? perDay(s.entries, s.dates) : data.days.filter((d) => wanted.has(d.date))}
			{@const days = data.local && !noAgent ? totals.map((d) => ({ ...d, agent_s: data.local!.agent_by_date[d.date] ?? 0 })) : totals}
			{@const sum = sumTotals(days)}
			<Filters {data} path={PATH} filters={data.local ? ['project'] : s.entries ? undefined : []} />

			{#if days.length === 0}
				<NoResults
					path={PATH}
					filtered={false}
					title={s.entries ? 'No days selected' : 'No daily totals for these dates'}
					description={s.entries ? 'Change the dates above.' : 'This server sends totals for the last 30 days only. Choose dates inside them.'}
				/>
			{:else if sum.counted_s === 0 && sum.agent_s === 0}
				<NoResults path={PATH} filtered={s.entries !== undefined && view.filterCount > 0} title="Nothing in this range" description="No time matches this range and these filters." />
			{:else}
				{@const active = days.filter((d) => d.counted_s > 0).length}
				{@const best = days.reduce((top, d) => (d.counted_s > (top?.counted_s ?? 0) ? d : top), days[0])}
				<!-- Past about three months daily columns are too thin to point at; under two weeks, weeks say too little. -->
				{@const choice = days.length > 14 && days.length <= 92}
				{@const weekly = choice && picked !== null ? picked === 'week' : days.length > 62}
				{@const split = s.entries ? splitTotal(s.entries) : undefined}
				{#if data.local && s.cut}
					<p class="quiet">Only the days since {shortDate(data.local.since)} are read from this computer.</p>
				{/if}
				{#if !s.entries && days.length < s.dates.length}
					<p class="quiet">Only the last 30 days of daily totals are sent, so {days.length} of the {s.dates.length} chosen days are shown.</p>
				{/if}

				<section class="hero-card" aria-label="Totals for the chosen range">
					<div class="hero-main">
						<p class="hero-label">Counted in this range</p>
						<p class="hero-total num">{duration(sum.counted_s)}</p>
						{#if split && splitSum(split) > 0}
							<SplitKey label="Counted time by activity" parts={splitParts(split)} />
						{/if}
					</div>
					<Facts
						items={[
							noAgent
								? { label: 'Agent runtime', value: 'Not by project', note: 'clear the project filter', missing: true }
								: { label: 'Agent runtime', value: duration(sum.agent_s), note: 'not added', striped: true },
							{ label: 'Average per day', value: duration(sum.counted_s / days.length), note: `over ${days.length} dates` },
							{ label: 'Days with counted time', value: `${active} of ${days.length}` },
							{ label: 'Best day', value: best.counted_s > 0 ? shortDate(best.date) : 'None', note: best.counted_s > 0 ? `${duration(best.counted_s)} counted` : undefined }
						]}
					/>
				</section>

				<section class="box" aria-labelledby="days-h">
					<div class="card-head">
						<h2 id="days-h">{weekly ? 'Week by week' : 'Day by day'}</h2>
						{#if choice}
							<Tabs variant="segmented" label="Column length" items={UNITS} value={weekly ? 'week' : 'day'} onchange={(v) => (picked = v)} />
						{/if}
					</div>
					<DayColumns columns={columnsOf(days, s.entries, weekly)} {weekly} {noAgent} label={weekly ? 'Time per week' : 'Time per day'} />
				</section>

				{#if s.entries}
					{@const rows = projectRows(s.entries)}
					{@const kinds = totalsBy(s.entries, 'kind').filter((t) => t.counted_s > 0).sort((a, b) => b.counted_s - a.counted_s)}
					{@const order = totalsBy(data.history ?? [], 'project').map((t) => t.name)}
					{@const byProject = weeksByProject(s.entries, s.dates, order)}
					<div class="two-up">
						<section class="box" aria-labelledby="projects-h">
							<div class="card-head"><h2 id="projects-h">Projects</h2></div>
							<GroupKey />
							<SplitRows rows={rows.slice(0, ROWS)} label="Projects by counted time" />
							{#if rows.length > ROWS}<p class="quiet more"><a href="/projects">{rows.length - ROWS} more on Projects</a></p>{/if}
						</section>
						<section class="box" aria-labelledby="what-h">
							<div class="card-head"><h2 id="what-h">What it was</h2></div>
							<SeriesList share rows={kinds.map((t) => ({ key: t.name, label: kindInfo(t.name).label, title: kindInfo(t.name).note, value: t.counted_s }))} empty="No counted time in this range." />
						</section>
					</div>
					{#if byProject}
						<section class="box">
							<WeeklyBars series={byProject.series} weeks={byProject.weeks} rangeLabel={view.rangeLabel} />
						</section>
					{/if}
				{:else}
					<p class="quiet">The split by project and by kind of counted time needs the detailed history, which this server does not send.</p>
				{/if}
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page { gap: var(--s-3); }
	.more { margin-top: var(--s-2); font-size: var(--text-xs); }
</style>
