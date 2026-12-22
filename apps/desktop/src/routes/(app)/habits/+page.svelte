<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { weekdayHours } from '$lib/data/analytics';
	import { duration } from '$lib/data/format';
	import { Calendar, Heatmap } from '$lib/charts';
	import { EmptyState, PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import Figures from '$lib/pages/projects/Figures.svelte';
	import Section from '$lib/pages/projects/Section.svelte';

	const PATH = '/habits';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});
	const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const clock = (h: number) => `${String(h).padStart(2, '0')}:00–${String((h + 1) % 24).padStart(2, '0')}:00`;
</script>

<svelte:head><title>Habits · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Habits" description="When you work: counted time by hour of the day and day of the week." sample={dashboard.isSample} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="habits">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} filters={['project', 'language', 'editor', 'os']} />
			{#if !s.entries || !s.lastYear}
				<EmptyState title="Habits need the detailed history" description="Counted time by hour and weekday is only available when the server sends hourly activity. This server sends daily totals only." />
			{:else}
				{@const grid = weekdayHours(s.entries)}
				{@const byDay = grid.map((row) => row.reduce((n, v) => n + v, 0))}
				{@const byHour = Array.from({ length: 24 }, (_, h) => grid.reduce((n, row) => n + row[h], 0))}
				{@const total = byDay.reduce((n, v) => n + v, 0)}
				{@const bestDay = byDay.indexOf(Math.max(...byDay))}
				{@const bestHour = byHour.indexOf(Math.max(...byHour))}
				{@const year = new Map(s.lastYear.reduce((m, e) => m.set(e.date, (m.get(e.date) ?? 0) + e.counted_s), new Map<string, number>()))}
				{#if total === 0}
					<EmptyState title="Nothing counted in this range" description="No counted time matches this range and these filters." />
				{:else}
					<Figures
						items={[
							{ label: 'Busiest weekday', value: WEEKDAYS[bestDay], note: `${duration(byDay[bestDay])} counted in ${view.rangeLabel.toLowerCase()}` },
							{ label: 'Busiest hour', value: clock(bestHour), note: `${duration(byHour[bestHour])} counted in ${view.rangeLabel.toLowerCase()}` },
							{ label: 'Counted in range', value: duration(total), counted: true, note: view.rangeLabel }
						]}
					/>
					<Section>
						<Heatmap {grid} rangeLabel={view.rangeLabel} />
					</Section>
				{/if}
				<Section>
					<Calendar seconds={year} end={data.today.date} />
					<p class="cap">The calendar follows the filters but not the date range.</p>
				</Section>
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
	.cap {
		margin: var(--s-2) 0 0;
		color: var(--muted);
		font-size: 12px;
	}
</style>
