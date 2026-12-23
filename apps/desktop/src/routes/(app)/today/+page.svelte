<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { projectName } from '$lib/data/format';
	import { buildTimeline, countedBreakdown, mergePeriods, overlapPeriods, secondsIn, type Timeline as Day } from '$lib/data/activity';
	import { fromIso, usualDay, usualDayFromDays } from '$lib/data/analytics';
	import type { Dashboard } from '$lib/data/types';
	import { Timeline } from '$lib/charts';
	import DayDial from '$lib/charts/DayDial.svelte';
	import DonutList from '$lib/charts/DonutList.svelte';
	import Header from '$lib/charts/page/Header.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Empty from '$lib/charts/page/Empty.svelte';
	import { Button, EmptyState } from '$lib/ui';
	import WeekRings from './WeekRings.svelte';
	import TimeCard from './TimeCard.svelte';

	$effect(() => dashboard.ensure(page.url));

	/** One entry per hour of the account's day: how much of it was counted, and how long the agent ran in it. */
	function hourColumns(t: Day, nowHour: number | undefined) {
		const counted = mergePeriods(t.counted, 0, t.clock.hours);
		return Array.from({ length: Math.ceil(t.clock.hours) }, (_, h) => {
			const hour = [{ start_h: h, end_h: Math.min(h + 1, t.clock.hours) }];
			return {
				id: String(h),
				tick: '',
				name: `${t.clock.label(h)} to ${t.clock.label(hour[0].end_h)}`,
				up: secondsIn(overlapPeriods(counted, hour)),
				down: t.agent === undefined ? undefined : secondsIn(overlapPeriods(t.agent, hour)),
				future: nowHour !== undefined && h > nowHour
			};
		});
	}

	function model(data: Dashboard) {
		const timeline = buildTimeline(data.today_spans, data.today_detail);
		const breakdown = countedBreakdown(data.today_spans, timeline.clock.hours);
		const start = data.today_detail?.day_start_ts;
		const nowHour = start === undefined ? undefined : (data.generated_at - start) / 3600;
		return { timeline, breakdown, nowHour: nowHour !== undefined && nowHour > 0 && nowHour < timeline.clock.hours ? nowHour : undefined };
	}
</script>

<svelte:head><title>Today · Parallax</title></svelte:head>

<div class="today">
	<Header title="Today" />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="today">
		{#snippet children(data)}
			{@const m = model(data)}
			{@const usual = data.history ? usualDay(data.history, data.today.date) : usualDayFromDays(data.days, data.today.date)}
			{@const counted = data.today.counted_s}
			{@const agent = data.today.agent_s}
			{@const nothingYet = data.all_time_counted_s === 0 && counted === 0 && agent === 0}
			<div class="stack">
				<TimeCard
					{counted}
					{agent}
					breakdown={m.breakdown}
					together={m.timeline.together_s}
					streak={data.streak_days}
					weekday={fromIso(data.today.date).toLocaleDateString('en-US', { weekday: 'long' })}
					{usual}
				/>

				{#if nothingYet}
					<section class="box">
						<EmptyState level={2} title="Nothing on this account yet" description="Time appears here after a tracked computer records activity and uploads it. Zero means nothing has arrived, not that you did not work.">
							<Button size="sm" href="/computers">See your computers</Button>
						</EmptyState>
					</section>
				{:else}
					<div class="grid2">
						<section class="box" aria-label="Today around the clock">
							<DayDial title="Around the clock" columns={hourColumns(m.timeline, m.nowHour)} />
						</section>
						<section class="box" aria-label="Projects today">
							{#if data.today_detail?.projects}
								<DonutList
									title="Projects today"
									notes={['Counted time only. Agent runtime by project is not mixed in.']}
									rows={data.today_detail.projects.filter((p) => p.seconds > 0).map((p) => ({ id: p.name, label: projectName(p.name), seconds: p.seconds, colour: '', href: p.name && p.linkable !== false ? `/projects/${encodeURIComponent(p.name)}` : undefined }))}
									empty="No counted time on a project yet today."
								/>
							{:else}
								<Empty title="Projects today: not reported" text="This server did not say which projects today's time belongs to." />
							{/if}
						</section>
					</div>

					<section class="box" aria-labelledby="exact-h">
						<h2 id="exact-h" class="sr-only">Exact timeline</h2>
						<Timeline timeline={m.timeline} nowHour={m.nowHour} />
					</section>

					<section class="box" aria-label="The last seven days">
						<WeekRings days={data.days.slice(-7)} />
					</section>
				{/if}
			</div>
		{/snippet}
	</PageState>
</div>

<style>
	/* The same gap under the title as on the other pages, loading blocks included. */
	.today {
		display: grid;
		gap: var(--s-5);
		align-content: start;
	}
	.stack {
		display: grid;
		gap: var(--s-4);
	}
	/* Two cards only while each keeps room for its bars: the sidebar takes part of the window. */
	.grid2 {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
		gap: var(--s-4);
	}
</style>
