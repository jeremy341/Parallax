<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { byWeek, perDay, sumTotals, totalsBy, weeksByProject } from '$lib/data/analytics';
	import { duration, kindInfo, shortDate } from '$lib/data/format';
	import { RankedBars, WeeklyBars } from '$lib/charts';
	import AreaMirror from '$lib/charts/AreaMirror.svelte';
	import Mirror from '$lib/charts/Mirror.svelte';
	import { PageHeader, Tabs } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import { dayColumns, tallest, weekColumns } from '$lib/pages/columns';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import Section from '$lib/pages/projects/Section.svelte';
	import Stats from '../today/Stats.svelte';

	const PATH = '/trends';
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
</script>

<svelte:head><title>Trends · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Trends" sample={dashboard.isSample} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="trends">
		{#snippet children(data)}
			{@const s = select(data)}
			{@const wanted = new Set(s.dates)}
			{@const days = s.entries ? perDay(s.entries, s.dates) : data.days.filter((d) => wanted.has(d.date))}
			{@const sum = sumTotals(days)}
			{@const active = days.filter((d) => d.counted_s > 0).length}
			{@const best = days.reduce((top, d) => (d.counted_s > (top?.counted_s ?? 0) ? d : top), days[0])}
			<!-- Past about three months daily bars are too thin to point at; under two weeks, weeks say too little. -->
			{@const choice = days.length > 14 && days.length <= 92}
			{@const weekly = choice && picked !== null ? picked === 'week' : days.length > 62}
			{@const columns = weekly ? weekColumns(byWeek(days)) : dayColumns(days)}
			<Filters {data} path={PATH} filters={s.entries ? undefined : []} />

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
				{#if !s.entries && days.length < s.dates.length}
					<p class="muted">Only the last 30 days of daily totals are sent, so {days.length} of the {s.dates.length} chosen days are shown.</p>
				{/if}
				<section class="box" aria-label="Totals for the chosen range">
					<Stats
						large
						items={[
							{ label: 'Counted time', value: duration(sum.counted_s), swatch: 'counted' },
							{ label: 'Agent runtime', value: duration(sum.agent_s), swatch: 'agent', note: 'Not added to counted time' },
							{ label: 'Average counted per day', value: duration(sum.counted_s / days.length), note: `All ${days.length} days, days off included` },
							{ label: 'Days with counted time', value: `${active} of ${days.length}` },
							{ label: 'Busiest day', value: best.counted_s > 0 ? duration(best.counted_s) : 'None', note: best.counted_s > 0 ? shortDate(best.date) : undefined }
						]}
					/>
				</section>

				{@const heading = weekly ? 'Week by week' : 'Day by day'}
				{#snippet lengths()}
					{#if choice}
						<Tabs variant="segmented" label="Bar length" items={UNITS} value={weekly ? 'week' : 'day'} onchange={(v) => (picked = v)} />
					{/if}
				{/snippet}
				<Section ink>
					<!-- A month of days compares well as columns; past that only the shape reads, so it becomes a line. -->
					{#if columns.length <= 31}
						<Mirror {columns} max={tallest(columns)} label={weekly ? 'Time per week' : 'Time per day'} unit={weekly ? 'week' : 'day'} title={heading} heading={2} actions={lengths} />
					{:else}
						<AreaMirror {columns} max={tallest(columns)} unit={weekly ? 'week' : 'day'} title={heading} actions={lengths} />
					{/if}
				</Section>

				{#if s.entries}
					{@const order = totalsBy(data.history ?? [], 'project').map((t) => t.name)}
					{@const byProject = weeksByProject(s.entries, s.dates, order)}
					{@const kinds = totalsBy(s.entries, 'kind').filter((t) => t.counted_s > 0)}
					<div class="grid2">
						{#if byProject}
							<Section>
								<WeeklyBars series={byProject.series} weeks={byProject.weeks} rangeLabel={view.rangeLabel} />
							</Section>
						{/if}
						<Section>
							<RankedBars
								title="How your time was counted"
								notes={['Counted time only.']}
								rows={kinds.map((t) => ({ id: t.name, label: kindInfo(t.name).label, seconds: t.counted_s, colour: 'var(--neutral)' }))}
								shareOf={kinds.reduce((n, t) => n + t.counted_s, 0)}
								empty="No counted time in this range."
							/>
						</Section>
					</div>
				{:else}
					<p class="muted">The split by project and by kind of counted time needs the detailed history, which this server does not send.</p>
				{/if}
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
	.grid2 {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
		gap: var(--s-4);
	}
	.muted {
		margin: 0;
		color: var(--muted);
		font-size: 13px;
	}
</style>
