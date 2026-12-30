<script lang="ts">
	// Trends: the chosen range as one total and split, then how it moved: a column per day or week, the running total
	// against the period before, the apps, each project over time, the languages week by week and what went up or down.
	// Agent runtime is drawn beside the columns, striped, and never added.
	import { page } from '$app/state';
	import Facts from '$lib/calm/Facts.svelte';
	import GroupKey from '$lib/calm/GroupKey.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import SplitRows from '$lib/calm/SplitRows.svelte';
	import ChangeBars from '$lib/charts/ChangeBars.svelte';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import Donut from '$lib/charts/Donut.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import PeriodTotal from '$lib/charts/PeriodTotal.svelte';
	import ProjectTrends from '$lib/charts/ProjectTrends.svelte';
	import StackedBars from '$lib/charts/StackedBars.svelte';
	import Treemap from '$lib/charts/Treemap.svelte';
	import TrendColumns, { type TrendColumn } from '$lib/charts/TrendColumns.svelte';
	import { applyFilters, countedByDate, perDay, stacksOf, sumTotals, totalsBy, type Series } from '$lib/data/analytics';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { duration, percentText, projectName, shortDate, unreported } from '$lib/data/format';
	import { colourOf, mapParts, ringParts } from '$lib/data/parts';
	import { projectSplits, splitOf, splitParts, splitSum } from '$lib/data/split';
	import { bucketsOf, changes, historyStart, kindStacks, periodsOf, projectSeries, runningSum } from '$lib/data/trends';
	import type { Dashboard, DayTotal, Entry } from '$lib/data/types';
	import { select, view } from '$lib/data/view.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import { PageHeader, Tabs } from '$lib/ui';

	const PATH = '/trends';
	const ROWS = 6;
	/** A small chart over fewer points than this says less than a plain bar. */
	const POINTS = 5;
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	/** Days or weeks, when the reader chose. */
	let picked = $state<'day' | 'week' | null>(null);
	let by = $state<'kind' | 'app'>('kind');
	const UNITS = [
		{ id: 'day' as const, label: 'Days' },
		{ id: 'week' as const, label: 'Weeks' }
	];
	const BY = [
		{ id: 'kind' as const, label: 'By activity' },
		{ id: 'app' as const, label: 'By app' }
	];

	const splitTotal = (entries: Entry[]) => splitOf(entries.map((e) => ({ kind: e.kind, seconds: e.counted_s })));

	const projectHref = (name: string) => (name ? `/projects/${encodeURIComponent(name)}` : undefined);

	function projectRows(entries: Entry[]) {
		const splits = projectSplits(entries);
		return totalsBy(entries, 'project')
			.filter((t) => t.counted_s > 0)
			.map((t) => ({ key: t.name, label: projectName(t.name), seconds: t.counted_s, split: splits.get(t.name), href: projectHref(t.name) }));
	}

	const appStacks = (entries: Entry[], dates: string[], weekly: boolean) =>
		stacksOf(
			entries.map((e) => ({ date: e.date, name: e.editor, value: e.counted_s })),
			dates,
			weekly,
			unreported,
			(name) => colourOf('editor', name, name)
		);

	/** The columns of the main chart, and what they are split into. */
	function columns(days: DayTotal[], entries: Entry[] | undefined, weekly: boolean, split: 'kind' | 'app', today: string) {
		const dates = days.map((d) => d.date);
		const { buckets, at } = bucketsOf(dates, weekly);
		const agent = buckets.map(() => 0);
		const counted = buckets.map(() => 0);
		for (const d of days) {
			agent[at.get(d.date)!] += d.agent_s;
			counted[at.get(d.date)!] += d.counted_s;
		}
		const apps = entries && split === 'app' ? appStacks(entries, dates, weekly) : undefined;
		const found: { series: Series[]; values: number[][] } = apps
			? { series: apps.series, values: apps.stacks.map((s) => s.values) }
			: entries
				? kindStacks(entries, dates, weekly)
				: { series: [{ key: 'counted', label: 'Counted', colour: 'var(--accent)', value: counted.reduce((a, b) => a + b, 0) }], values: counted.map((v) => [v]) };
		const list: TrendColumn[] = buckets.map((b, i) => {
			const notes = [weekly && b.days < 7 ? `${b.days} of 7 days` : '', i === buckets.length - 1 && dates.at(-1) === today ? 'today so far' : ''].filter(Boolean);
			return { date: b.date, label: shortDate(b.date), values: found.values[i], total: counted[i], agent: agent[i], note: notes.join(', ') || undefined };
		});
		return { series: found.series, list, byApp: !!apps };
	}

	/** The running total of the range, and of the period before it where the history covers that. */
	function running(data: Dashboard, days: DayTotal[], since: string | undefined) {
		const dates = days.map((d) => d.date);
		const current = { dates, totals: runningSum(days.map((d) => d.counted_s)) };
		const periods = periodsOf(dates, since);
		if (!periods || periods.lastWeek || !data.history) return { current, previous: undefined };
		const seconds = countedByDate(applyFilters(data.history, view.filters, periods.previous));
		return { current, previous: { dates: periods.previous, totals: runningSum(periods.previous.map((d) => seconds.get(d) ?? 0)) } };
	}

	function moved(data: Dashboard, dates: string[], since: string | undefined) {
		const periods = periodsOf(dates, since);
		if (!periods || !data.history) return undefined;
		const found = changes(applyFilters(data.history, view.filters, [...periods.previous, ...periods.current]), periods, ROWS);
		if (!found.rows.length) return undefined;
		const said = (list: string[]) => (list.length === 1 ? shortDate(list[0]) : `${shortDate(list[0])} to ${shortDate(list[list.length - 1])}`);
		const length = periods.current.length;
		return {
			title: length === 1 ? 'Against the day before' : `Last ${length} days against the ${length} before`,
			rows: found.rows.map((r) => ({ key: r.name, label: projectName(r.name), href: projectHref(r.name), now: r.now, before: r.before })),
			more: found.more,
			now: said(periods.current),
			before: said(periods.previous),
			partial: periods.current.at(-1) === data.today.date
		};
	}

	function languages(entries: Entry[], dates: string[]) {
		const totals = totalsBy(entries, 'language');
		if (!totals.some((t) => t.name !== '' && t.counted_s > 0)) return undefined;
		const weekly = stacksOf(
			entries.map((e) => ({ date: e.date, name: e.language, value: e.counted_s })),
			dates,
			true,
			unreported,
			(name) => colourOf('language', name, name)
		);
		const filled = weekly?.stacks.filter((s) => s.total > 0).length ?? 0;
		return { parts: mapParts(totals), weekly: weekly && filled >= 3 ? weekly : undefined };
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
			{@const all = data.local && !noAgent ? totals.map((d) => ({ ...d, agent_s: data.local!.agent_by_date[d.date] ?? 0 })) : totals}
			<!-- Days before the first thing ever recorded are unknown, so they are neither drawn nor averaged over. -->
			{@const since = historyStart(data.history, data.local?.agent_by_date)}
			{@const days = since ? all.filter((d) => d.date >= since) : all}
			{@const sum = sumTotals(days)}
			<Filters {data} path={PATH} filters={data.local ? ['project'] : s.entries ? undefined : []} />

			{#if days.length === 0}
				<NoResults
					path={PATH}
					filtered={false}
					title={s.entries ? 'No days selected' : 'No daily totals for these dates'}
					description={s.entries ? (all.length && since ? `Your history starts on ${shortDate(since)}. Choose dates from then on.` : 'Change the dates above.') : 'This server sends totals for the last 30 days only. Choose dates inside them.'}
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
				{@const dates = days.map((d) => d.date)}
				{#if data.local && s.cut}
					<p class="quiet">Only the days since {shortDate(data.local.since)} are read from this computer.</p>
				{/if}
				{#if !s.entries && all.length < s.dates.length}
					<p class="quiet">Only the last 30 days of daily totals are sent, so {all.length} of the {s.dates.length} chosen days are shown.</p>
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
							{ label: 'Average per day', value: duration(sum.counted_s / days.length), note: `over ${days.length} ${days.length === 1 ? 'date' : 'dates'}${days.length < all.length && since ? ` since ${shortDate(since)}` : ''}` },
							{ label: 'Days with counted time', value: `${active} of ${days.length}` },
							{ label: 'Best day', value: best.counted_s > 0 ? shortDate(best.date) : 'None', note: best.counted_s > 0 ? `${duration(best.counted_s)} counted` : undefined }
						]}
					/>
				</section>

				{@const main = columns(days, s.entries, weekly, by, data.today.date)}
				<section class="box">
					{#snippet controls()}
						{#if s.entries && s.entries.some((e) => e.editor !== '')}
							<Tabs variant="segmented" label="Split the columns" items={BY} value={by} onchange={(v) => (by = v)} />
						{/if}
						{#if choice}
							<Tabs variant="segmented" label="Column length" items={UNITS} value={weekly ? 'week' : 'day'} onchange={(v) => (picked = v)} />
						{/if}
					{/snippet}
					<TrendColumns
						series={main.series}
						columns={main.list}
						{weekly}
						title={weekly ? 'Week by week' : 'Day by day'}
						meta={[view.rangeLabel]}
						average={(sum.counted_s / days.length) * (weekly ? 7 : 1)}
						by={main.byApp ? 'app' : 'activity'}
						{noAgent}
						actions={controls}
					/>
				</section>

				{@const apps = s.entries && s.entries.some((e) => e.editor !== '' && e.counted_s > 0) ? ringParts(totalsBy(s.entries, 'editor'), 'editor', unreported) : []}
				{#if days.length > 1 && sum.counted_s > 0}
					{@const lines = running(data, days, since)}
					<div class="pair">
						<section class="box">
							<PeriodTotal {...lines} partial={dates.at(-1) === data.today.date} missing={since ? `No earlier period to compare: your history starts on ${shortDate(since)}.` : undefined} />
						</section>
						{#if apps.length}
							<section class="box">
								<ChartFrame
									title="Apps"
									heading={2}
									meta={[view.rangeLabel]}
									table={{ caption: 'Counted time by app', columns: ['App', 'Counted', 'Share'], rows: apps.map((p) => [p.label, duration(p.seconds), percentText((p.seconds / sum.counted_s) * 100)]) }}
								>
									<Donut parts={apps} label="Counted time by app" />
								</ChartFrame>
							</section>
						{/if}
					</div>
				{/if}

				{#if s.entries}
					{@const small = projectSeries(s.entries, dates, days.length > 62, ROWS)}
					{#if small.rows.length}
						<section class="box">
							{#if small.buckets.length >= POINTS}
								<ProjectTrends
									rows={small.rows.map((r) => ({ key: r.name, label: projectName(r.name), href: projectHref(r.name), total: r.total, values: r.values }))}
									buckets={small.buckets}
									weekly={days.length > 62}
									more={small.more}
								/>
							{:else}
								{@const rows = projectRows(s.entries)}
								<div class="card-head"><h2>Projects</h2></div>
								<GroupKey />
								<SplitRows rows={rows.slice(0, ROWS)} label="Projects by counted time" />
								{#if rows.length > ROWS}<p class="quiet more"><a href="/projects">{rows.length - ROWS} more on Projects</a></p>{/if}
							{/if}
						</section>
					{/if}

					{@const mix = languages(s.entries, dates)}
					{@const change = moved(data, dates, since)}
					{#if mix || change}
						<div class="pair">
							{#if mix}
								<section class="box">
									{#if mix.weekly}
										<StackedBars series={mix.weekly.series} stacks={mix.weekly.stacks} weekly heading={2} title="Languages week by week" rangeLabel={view.rangeLabel} by="language" />
									{:else}
										<ChartFrame
											title="Languages"
											heading={2}
											meta={[view.rangeLabel]}
											table={{ caption: 'Counted time by language', columns: ['Language', 'Counted'], rows: mix.parts.map((p) => [p.label, duration(p.seconds)]) }}
										>
											<Treemap parts={mix.parts} label="Counted time by language" />
										</ChartFrame>
									{/if}
								</section>
							{/if}
							{#if change}
								<section class="box">
									<ChangeBars {...change} />
								</section>
							{/if}
						</div>
					{/if}
				{:else}
					<p class="quiet">The split by project, app and language needs the detailed history, which this server does not send.</p>
				{/if}
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page { gap: var(--s-3); }
	.more { margin-top: var(--s-2); font-size: var(--text-xs); }
	.pair { display: grid; grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr); gap: var(--s-3); }
	.pair > :only-child { grid-column: 1 / -1; }
	/* Beside the sidebar there is no room for two charts in a window much narrower than this. */
	@media (max-width: 1060px) {
		.pair { grid-template-columns: minmax(0, 1fr); }
	}
</style>
