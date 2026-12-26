<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { projectName } from '$lib/data/format';
	import { buildTimeline, countedBreakdown } from '$lib/data/activity';
	import { fromIso, hoursOf, usualDay, usualDayFromDays, usualHours, USUAL_WEEKS } from '$lib/data/analytics';
	import type { Dashboard } from '$lib/data/types';
	import { dayColumns, tallest } from '$lib/pages/columns';
	import TodayHero from '$lib/pages/today/TodayHero.svelte';
	import TodayPanel from '$lib/pages/today/TodayPanel.svelte';
	import { RankedBars, Timeline } from '$lib/charts';
	import Mirror from '$lib/charts/Mirror.svelte';
	import PaceLine from '$lib/charts/PaceLine.svelte';
	import Header from '$lib/charts/page/Header.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Empty from '$lib/charts/page/Empty.svelte';
	import { Button, EmptyState } from '$lib/ui';

	$effect(() => dashboard.ensure(page.url));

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
	{#if dashboard.state.status === 'error'}
		<Header title="Today" />
	{:else if dashboard.state.status === 'loading'}
		<!-- The same field as the loaded page, so nothing jumps when the numbers arrive. -->
		<TodayHero sample={dashboard.isSample}><div class="waiting" aria-hidden="true"></div></TodayHero>
	{/if}

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="today">
		{#snippet children(data)}
			{@const m = model(data)}
			{@const usual = data.history ? usualDay(data.history, data.today.date) : usualDayFromDays(data.days, data.today.date)}
			{@const weekday = fromIso(data.today.date).toLocaleDateString('en-US', { weekday: 'long' })}
			<!-- A week of columns: short weekday names instead of dates. -->
			{@const week = dayColumns(data.days.slice(-7)).map((c) => ({ ...c, tick: fromIso(c.id).toLocaleDateString('en-US', { weekday: 'short' }) }))}
			{@const nothingYet = data.all_time_counted_s === 0 && data.today.counted_s === 0 && data.today.agent_s === 0}
			<div class="stack">
				<TodayPanel
					date={data.today.date}
					sample={dashboard.isSample}
					counted={data.today.counted_s}
					agent={data.today.agent_s}
					breakdown={m.breakdown}
					together={m.timeline.together_s}
					streak={data.streak_days}
					week={data.week.counted_s}
					{weekday}
					{usual}
				/>

				{#if nothingYet}
					<section class="box">
						<EmptyState level={2} title="Nothing on this account yet" description="Time appears here after a tracked computer records activity and uploads it. Zero means nothing has arrived, not that you did not work.">
							<Button size="sm" href="/computers">See your computers</Button>
						</EmptyState>
					</section>
				{:else}
					<!-- In order of importance: today against a usual day, when, on what, and the days before. -->
					{#if data.history}
						<section class="box" aria-label="Today against a usual {weekday}">
							<PaceLine
								title="Today against a usual {weekday}"
								today={hoursOf(data.history, data.today.date)}
								usual={usualHours(data.history, data.today.date, usual.weeks)}
								usualName={weekday}
								nowHour={m.nowHour ?? 23}
								notes={[`The usual is the average of up to ${USUAL_WEEKS} earlier ${weekday}s, days with nothing counted as zero.`]}
							/>
						</section>
					{/if}

					<section class="box" aria-labelledby="exact-h">
						<h2 id="exact-h" class="sr-only">Exact timeline</h2>
						<Timeline timeline={m.timeline} nowHour={m.nowHour} />
					</section>

					<div class="pair">
						<section class="box" aria-label="Projects today">
							{#if data.today_detail?.projects}
								<RankedBars
									title="Projects today"
									notes={['Counted time only. Agent runtime by project is not mixed in.']}
									rows={data.today_detail.projects.filter((p) => p.seconds > 0).map((p) => ({ id: p.name, label: projectName(p.name), seconds: p.seconds, colour: 'var(--accent)', href: p.name && p.linkable !== false ? `/projects/${encodeURIComponent(p.name)}` : undefined }))}
									empty="No counted time on a project yet today."
								/>
							{:else}
								<Empty title="Projects today: not reported" text="This server did not say which projects today's time belongs to." />
							{/if}
						</section>
						<section class="box" aria-label="The last seven days">
							<Mirror columns={week} max={tallest(week)} label="The last seven days" unit="day" height={140} title="The last seven days" heading={2} />
						</section>
					</div>
				{/if}
			</div>
		{/snippet}
	</PageState>
</div>

<style>
	/* The same gap under the title as on the other pages, loading blocks included. */
	.today {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--s-4);
		align-content: start;
	}
	/* The height of the figure, the split and the facts. The figure grows with the field, so this does too. */
	.waiting {
		height: calc(236px + clamp(4rem, 14cqw, 8.5rem));
	}
	.stack {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--s-4);
	}
	/* Two cards only while each keeps room for its bars: the sidebar takes part of the window. */
	.pair {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 23rem), 1fr));
		gap: var(--s-4);
	}
	/* A short entrance under the field, top to bottom. None when the system asks for less motion. */
	@media (prefers-reduced-motion: no-preference) {
		.stack > :global(:not(:first-child)) {
			animation: rise 260ms var(--ease) backwards;
		}
		.stack > :global(:nth-child(3)) {
			animation-delay: 40ms;
		}
		.stack > :global(:nth-child(4)) {
			animation-delay: 80ms;
		}
		.stack > :global(:nth-child(5)) {
			animation-delay: 120ms;
		}
	}
	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(6px);
		}
	}
</style>
