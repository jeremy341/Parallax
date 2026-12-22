<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { perDay, sumTotals, totalsBy, weeksByProject } from '$lib/data/analytics';
	import { duration, shortDate } from '$lib/data/format';
	import { DayBars, WeeklyBars } from '$lib/charts';
	import { EmptyState, PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import Figures from '$lib/pages/projects/Figures.svelte';
	import Section from '$lib/pages/projects/Section.svelte';

	const PATH = '/trends';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});
</script>

<svelte:head><title>Trends · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Trends" description="Week by week and day by day. Counted time and agent runtime are charted apart." sample={dashboard.isSample} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="trends">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} />
			{#if !s.entries}
				<EmptyState title="Weekly bars need the detailed history" description="This server sends daily totals for the last 30 days only. The last 30 days are shown below without project, language or system detail." />
				<Section>
					<DayBars title="Counted time per day" days={data.days.map((d) => ({ date: d.date, seconds: d.counted_s }))} colour="var(--accent)" rangeLabel="Last 30 days" what="counted" />
				</Section>
			{:else}
				{@const days = perDay(s.entries, s.dates)}
				{@const sum = sumTotals(days)}
				{@const order = totalsBy(data.history ?? [], 'project').map((t) => t.name)}
				{@const byWeek = weeksByProject(s.entries, s.dates, order)}
				{@const active = days.filter((d) => d.counted_s > 0)}
				{@const best = [...days].sort((a, b) => b.counted_s - a.counted_s)[0]}
				{#if sum.counted_s === 0 && sum.agent_s === 0}
					<EmptyState title="Nothing in this range" description="No time matches this range and these filters." />
				{:else}
					<Figures
						items={[
							{ label: 'Counted time', value: duration(sum.counted_s), counted: true, note: view.rangeLabel },
							{ label: 'Days with counted time', value: `${active.length} of ${days.length}`, note: active.length ? `${duration(sum.counted_s / active.length)} on an average active day` : undefined },
							{ label: 'Busiest day', value: best && best.counted_s > 0 ? duration(best.counted_s) : 'None', note: best && best.counted_s > 0 ? shortDate(best.date) : undefined },
							{ label: 'Agent runtime', value: duration(sum.agent_s), note: 'Shown separately, never added' }
						]}
					/>

					<Section>
						{#if byWeek}
							<WeeklyBars series={byWeek.series} weeks={byWeek.weeks} rangeLabel={view.rangeLabel} />
						{:else}
							<p class="muted">No counted time in this range. Agent runtime alone is not drawn in the weekly project bars.</p>
						{/if}
					</Section>

					<Section>
						<DayBars title="Counted time per day" days={days.map((d) => ({ date: d.date, seconds: d.counted_s }))} colour="var(--accent)" rangeLabel={view.rangeLabel} what="counted" />
					</Section>
					<Section>
						<DayBars title="Agent runtime per day" days={days.map((d) => ({ date: d.date, seconds: d.agent_s }))} colour="var(--faint)" rangeLabel={view.rangeLabel} what="agent runtime" height={120} />
						<p class="cap">Its own scale. Not added to the counted time above.</p>
					</Section>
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
	.cap,
	.muted {
		margin: var(--s-2) 0 0;
		color: var(--muted);
		font-size: 12px;
	}
	.muted {
		margin: 0;
		font-size: 14px;
	}
</style>
