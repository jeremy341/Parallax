<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { countedByDate, rhythm, weekdayHours } from '$lib/data/analytics';
	import { duration } from '$lib/data/format';
	import { Calendar, Heatmap } from '$lib/charts';
	import Clock from '$lib/charts/Clock.svelte';
	import { PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import Facts from '$lib/calm/Facts.svelte';
	import type { Fact } from '$lib/calm/types';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import Section from '$lib/pages/projects/Section.svelte';

	const PATH = '/habits';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});
	const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
	const plural = (n: number) => `${n} ${n === 1 ? 'day' : 'days'}`;

	/** The figures that need only daily totals. */
	function figures(r: ReturnType<typeof rhythm>, streak: number): Fact[] {
		const average = r.worked ? `${duration(r.worked_average_s)} on average over ${plural(r.worked)} with counted time` : 'No days with counted time';
		return [
			{ label: 'Counted in range', value: duration(r.total_s), note: `${view.rangeLabel}. ${average}` },
			{ label: 'Busiest weekday', value: r.busiest === undefined ? 'None' : WEEKDAYS[r.busiest], note: r.busiest === undefined ? undefined : `${duration(r.busiest_average_s)} on an average ${WEEKDAYS[r.busiest]}` },
			{ label: 'Current streak', value: plural(streak), note: `Ignores the range and filters. Longest in range: ${plural(r.longest)}` }
		];
	}
</script>

<svelte:head><title>Habits · Parallax</title></svelte:head>

{#snippet facts(items: Fact[])}
	<section class="box facts-row" aria-labelledby="habits-h">
		<div class="card-head"><h2 id="habits-h">Your habits</h2></div>
		<Facts {items} />
	</section>
{/snippet}

<div class="page">
	<PageHeader title="Habits" help={['When you work: counted time by hour of the day and day of the week.', dashboard.isLocal ? 'A streak is days in a row with at least 15 minutes of counted time.' : 'A streak is days in a row with counted time.']} sample={dashboard.isSample} local={dashboard.note} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="habits">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} filters={data.local ? ['project'] : s.entries ? undefined : []} />
			{#if !s.entries || !s.lastYear}
				{@const wanted = new Set(s.dates)}
				{@const days = data.days.filter((d) => wanted.has(d.date))}
				{#if days.every((d) => d.counted_s === 0)}
					<NoResults path={PATH} filtered={false} title="No counted time in these days" description="This server sends totals for the last 30 days only." />
				{:else}
					{@render facts(figures(rhythm(days.map((d) => d.date), new Map(days.map((d) => [d.date, d.counted_s]))), data.streak_days))}
				{/if}
				<p class="muted">
					{days.length < s.dates.length ? `These figures cover ${days.length} of the ${s.dates.length} chosen days: only the last 30 are sent. ` : ''}The hour of the day and the yearly calendar cannot be told from daily totals. They need the detailed history, which this server does not send.
				</p>
			{:else}
				{@const grid = weekdayHours(s.entries)}
				{@const byHour = Array.from({ length: 24 }, (_, h) => grid.reduce((n, row) => n + row[h], 0))}
				{@const r = rhythm(s.dates, countedByDate(s.entries))}
				{@const bestHour = byHour.indexOf(Math.max(...byHour))}
				{#if r.total_s === 0}
					<NoResults path={PATH} title="Nothing counted in this range" description="No counted time matches this range and these filters." />
				{:else}
					{@const [total, weekday, streak] = figures(r, data.streak_days)}
					{@render facts([total, weekday, { label: 'Busiest hour', value: clock(bestHour), note: `To ${clock(bestHour + 1)}, ${duration(byHour[bestHour])} counted in total` }, streak])}
				{/if}
				{@const since = data.history?.map((e) => e.date).sort()[0]}
				<!-- A few months of calendar are narrow enough to sit beside the clock. -->
				<div class="cal" class:two-up={r.total_s > 0 && !!since && Date.parse(data.today.date) - Date.parse(since) < 150 * 86_400_000}>
					<Section>
						<Calendar seconds={countedByDate(s.lastYear)} end={data.today.date} {since} />
					</Section>
					{#if r.total_s > 0}
						<Section>
							<Clock seconds={byHour} rangeLabel={view.rangeLabel} />
						</Section>
					{/if}
				</div>
				{#if r.total_s > 0}
					<Section>
						<Heatmap {grid} rangeLabel={view.rangeLabel} />
					</Section>
				{/if}
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page {
		display: grid;
		gap: var(--s-3);
		align-content: start;
	}
	/* Without two columns the calendar and the clock still keep the page's spacing. */
	.cal:not(.two-up) {
		display: grid;
		gap: var(--s-3);
	}
	.muted {
		margin: 0;
		color: var(--muted);
		font-size: 13px;
	}
</style>
