<script lang="ts">
	// Habits: the range's total with how often you showed up, then when: the hours of the day, the week, the parts of
	// the day, the calendar and how long the days were.
	import { page } from '$app/state';
	import Facts from '$lib/calm/Facts.svelte';
	import type { Fact } from '$lib/calm/types';
	import Calendar from '$lib/charts/Calendar.svelte';
	import DayBands from '$lib/charts/DayBands.svelte';
	import DayLengths from '$lib/charts/DayLengths.svelte';
	import DayStrip from '$lib/charts/DayStrip.svelte';
	import HourTotals from '$lib/charts/HourTotals.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import WeekdayColumns from '$lib/charts/WeekdayColumns.svelte';
	import { countedByDate, rhythm } from '$lib/data/analytics';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { duration, shortDate } from '$lib/data/format';
	import { dayHours, dayLengths, hourTotals, longestRun, weekdayAverages } from '$lib/data/habits';
	import { STREAK_SECONDS } from '$lib/data/local';
	import { historyStart } from '$lib/data/trends';
	import type { Dashboard } from '$lib/data/types';
	import { select, view } from '$lib/data/view.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import { PageHeader } from '$lib/ui';

	const PATH = '/habits';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});
	const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
	const plural = (n: number) => `${n} ${n === 1 ? 'day' : 'days'}`;
	/** Under a week, a weekday has no average and a spread of day lengths says nothing. */
	const WEEK = 7;

	/** What the page reads from, whether from the detailed history or from daily totals alone. */
	function model(data: Dashboard, dates: string[], seconds: Map<string, number>) {
		const least = data.local ? STREAK_SECONDS : 0;
		return { dates, seconds, least, rhythm: rhythm(dates, seconds), longest: longestRun(dates, seconds, least) };
	}

	function facts(data: Dashboard, m: ReturnType<typeof model>, hours?: number[]): Fact[] {
		const r = m.rhythm;
		const busiest = hours ? hours.indexOf(Math.max(...hours)) : -1;
		return [
			{ label: 'Busiest weekday', value: r.busiest === undefined ? 'None' : WEEKDAYS[r.busiest], note: r.busiest === undefined ? undefined : `${duration(r.busiest_average_s)} on an average one` },
			hours
				? { label: 'Busiest hour', value: clock(busiest), note: `${duration(hours[busiest])} in that hour` }
				: { label: 'Average day', value: duration(r.worked_average_s), note: `over ${plural(r.worked)} with counted time` },
			{ label: 'Current streak', value: plural(data.streak_days), note: 'ignores range and filters' },
			{ label: 'Longest streak', value: plural(m.longest), note: 'in this range' }
		];
	}
</script>

<svelte:head><title>Habits · Parallax</title></svelte:head>

{#snippet summary(data: Dashboard, m: ReturnType<typeof model>, hours?: number[])}
	<section class="hero-card" aria-label="Your habits in the chosen range">
		<div class="hero-main">
			<p class="hero-label">Counted in this range</p>
			<p class="hero-total num">{duration(m.rhythm.total_s)}</p>
			<!-- One day is the figure above: there is no run of days to show. -->
			{#if m.dates.length > 1}<DayStrip dates={m.dates} seconds={m.seconds} least={m.least} />{/if}
		</div>
		<Facts items={facts(data, m, hours)} />
	</section>
{/snippet}

<div class="page">
	<PageHeader
		title="Habits"
		help={['When you work: counted time by day, by hour and by weekday.', dashboard.isLocal ? 'A streak is days in a row with at least 15 minutes of counted time.' : 'A streak is days in a row with counted time.']}
		sample={dashboard.isSample}
		local={dashboard.note}
	/>

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="habits">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} filters={data.local ? ['project'] : s.entries ? undefined : []} />
			{#if !s.entries || !s.lastYear}
				{@const wanted = new Set(s.dates)}
				{@const sent = data.days.filter((d) => wanted.has(d.date))}
				<!-- Days before the first one with any time are unknown, not days off. -->
				{@const since = data.days.find((d) => d.counted_s > 0 || d.agent_s > 0)?.date}
				{@const days = sent.filter((d) => since !== undefined && d.date >= since)}
				{#if days.every((d) => d.counted_s === 0)}
					<NoResults path={PATH} filtered={false} title="No counted time in these days" description="This server sends totals for the last 30 days only." />
				{:else}
					{@const m = model(data, days.map((d) => d.date), new Map(days.map((d) => [d.date, d.counted_s])))}
					{@render summary(data, m)}
					{#if m.dates.length >= WEEK}
						<div class="pair">
							<section class="box"><WeekdayColumns days={weekdayAverages(m.dates, m.seconds)} rangeLabel={view.rangeLabel} /></section>
							<section class="box"><DayLengths buckets={dayLengths(m.dates, m.seconds)} rangeLabel={view.rangeLabel} /></section>
						</div>
					{/if}
				{/if}
				<p class="muted">
					{sent.length < s.dates.length ? `Only the last 30 days of daily totals are sent, so ${sent.length} of the ${s.dates.length} chosen days are read. ` : ''}The hour of the day and the calendar cannot be told from daily totals. They need the detailed history, which this server does not send.
				</p>
			{:else}
				{@const since = historyStart(data.history, data.local?.agent_by_date)}
				{@const dates = s.dates.filter((d) => since !== undefined && d >= since)}
				{@const seconds = countedByDate(s.entries)}
				{@const m = model(data, dates, seconds)}
				{@const any = m.rhythm.total_s > 0}
				<!-- A few months of calendar are narrow enough to sit beside the day lengths. -->
				{@const short = !!since && Date.parse(data.today.date) - Date.parse(since) < 150 * 86_400_000}
				{#if !any}
					<NoResults path={PATH} title="Nothing counted in this range" description={since && !dates.length ? `Your history starts on ${shortDate(since)}. Choose dates from then on.` : 'No counted time matches this range and these filters.'} />
				{:else}
					{@const grid = dayHours(s.entries, dates)}
					{@const hours = hourTotals(grid)}
					{@render summary(data, m, hours)}
					<!-- One day hour by hour is what Today is for. -->
					{#if dates.length > 1}
						<section class="box">
							<HourTotals {hours} rangeLabel={view.rangeLabel} />
						</section>
					{/if}
					<div class="pair">
						{#if dates.length >= WEEK}
							<section class="box"><WeekdayColumns days={weekdayAverages(dates, seconds)} rangeLabel={view.rangeLabel} /></section>
						{/if}
						<section class="box"><DayBands {hours} rangeLabel={view.rangeLabel} /></section>
					</div>
				{/if}
				<div class="pair" class:stacked={!short}>
					<section class="box">
						<Calendar seconds={countedByDate(s.lastYear)} end={data.today.date} {since} />
					</section>
					{#if any && dates.length >= WEEK}
						<section class="box"><DayLengths buckets={dayLengths(dates, seconds)} rangeLabel={view.rangeLabel} /></section>
					{/if}
				</div>
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page { gap: var(--s-3); }
	.pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s-3); }
	.pair > :only-child { grid-column: 1 / -1; }
	.pair.stacked { grid-template-columns: minmax(0, 1fr); }
	/* Beside the sidebar there is no room for two charts in a window much narrower than this. */
	@media (max-width: 1060px) {
		.pair { grid-template-columns: minmax(0, 1fr); }
	}
	.muted { margin: 0; color: var(--muted); font-size: 13px; }
</style>
