<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { duration, projectName } from '$lib/data/format';
	import { buildTimeline, countedBreakdown } from '$lib/data/activity';
	import { fromIso } from '$lib/data/analytics';
	import type { Dashboard } from '$lib/data/types';
	import { RankedBars, Timeline } from '$lib/charts';
	import Mirror from '$lib/charts/Mirror.svelte';
	import Header from '$lib/charts/page/Header.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Empty from '$lib/charts/page/Empty.svelte';
	import { Button, EmptyState } from '$lib/ui';
	import Stats from './Stats.svelte';
	import TimeCard from './TimeCard.svelte';

	$effect(() => dashboard.ensure(page.url));

	function weekColumns(data: Dashboard) {
		return data.days.slice(-7).map((d) => ({
			id: d.date,
			tick: fromIso(d.date).toLocaleDateString('en-US', { weekday: 'short' }),
			name: fromIso(d.date).toLocaleDateString('en-US', { weekday: 'long', month: 'short', day: 'numeric' }),
			up: d.counted_s,
			down: d.agent_s
		}));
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
			{@const week = weekColumns(data)}
			{@const counted = data.today.counted_s}
			{@const agent = data.today.agent_s}
			{@const nothingYet = data.all_time_counted_s === 0 && counted === 0 && agent === 0}
			<div class="stack">
				<div class="grid2">
					<TimeCard {counted} {agent} breakdown={m.breakdown} />

					<section class="box" aria-label={nothingYet ? undefined : 'Projects today'}>
						{#if nothingYet}
							<EmptyState level={2} title="Nothing on this account yet" description="Time appears here after a tracked computer records activity and uploads it. Zero means nothing has arrived, not that you did not work.">
								<Button size="sm" href="/computers">See your computers</Button>
							</EmptyState>
						{:else if data.today_detail?.projects}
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
				</div>

				{#if !nothingYet}
					<section class="box" aria-labelledby="exact-h">
						<h2 id="exact-h" class="sr-only">Exact timeline</h2>
						<Timeline timeline={m.timeline} nowHour={m.nowHour} />
						<div class="foot">
							<Stats
								items={[
									{ label: 'With an agent running', value: duration(m.timeline.together_s ?? 0), missing: m.timeline.together_s === undefined, note: 'Already in the counted total' },
									{ label: 'Days in a row', value: String(data.streak_days), note: 'Days with counted time' }
								]}
							/>
						</div>
					</section>

					<section class="box" aria-label="The last seven days">
						<Mirror columns={week} max={Math.max(1, ...week.map((d) => Math.max(d.up, d.down)))} label="The last seven days" unit="day" height={140} title="The last seven days" heading={2} />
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
	.foot {
		margin-top: var(--s-3);
	}
</style>
