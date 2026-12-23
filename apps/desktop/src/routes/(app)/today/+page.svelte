<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { duration, exactDuration, kindInfo, KIND_GROUPS, projectName } from '$lib/data/format';
	import { buildTimeline, countedBreakdown, mergePeriods, overlapPeriods, secondsIn } from '$lib/data/activity';
	import { fromIso, usualDay, usualDayFromDays } from '$lib/data/analytics';
	import type { Dashboard } from '$lib/data/types';
	import { RankedBars, StackedBar, Timeline } from '$lib/charts';
	import Mirror from '$lib/charts/Mirror.svelte';
	import Header from '$lib/charts/page/Header.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Empty from '$lib/charts/page/Empty.svelte';
	import { Button, EmptyState } from '$lib/ui';
	import Usual from './Usual.svelte';

	$effect(() => dashboard.ensure(page.url));

	/** Categories are all counted time, so they share the accent. Biggest first, lighter as they get smaller. */
	const SHADE = [100, 80, 66, 56, 48, 42, 38, 35];
	const shade = (rank: number) => `color-mix(in oklab, var(--accent) ${SHADE[Math.min(rank, SHADE.length - 1)]}%, var(--bg))`;

	const weekdayOf = (iso: string) => fromIso(iso).toLocaleDateString('en-US', { weekday: 'long' });

	/** One column per hour of the account's day: how much of it was counted, and how long the agent ran in it. */
	function hourColumns(t: ReturnType<typeof buildTimeline>, nowHour: number | undefined) {
		const counted = mergePeriods(t.counted, 0, t.clock.hours);
		return Array.from({ length: Math.ceil(t.clock.hours) }, (_, h) => {
			const hour = [{ start_h: h, end_h: Math.min(h + 1, t.clock.hours) }];
			return {
				id: String(h),
				tick: h % 3 === 0 ? t.clock.label(h) : '',
				name: `${t.clock.label(h)} to ${t.clock.label(hour[0].end_h)}`,
				up: secondsIn(overlapPeriods(counted, hour)),
				down: t.agent === undefined ? undefined : secondsIn(overlapPeriods(t.agent, hour)),
				future: nowHour !== undefined && h > nowHour
			};
		});
	}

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
		const usual = data.history ? usualDay(data.history, data.today.date) : usualDayFromDays(data.days, data.today.date);
		const start = data.today_detail?.day_start_ts;
		const nowHour = start === undefined ? undefined : (data.generated_at - start) / 3600;
		return { timeline, breakdown, usual, nowHour: nowHour !== undefined && nowHour > 0 && nowHour < timeline.clock.hours ? nowHour : undefined };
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
			{@const split = [...m.breakdown.rows].sort((a, b) => b.seconds - a.seconds)}
			{@const agent = data.today.agent_s}
			{@const nothingYet = data.all_time_counted_s === 0 && counted === 0 && agent === 0}
			<div class="stack">
				<section class="twice" aria-labelledby="hero-h">
					<h2 id="hero-h" class="sr-only">Today, seen twice</h2>
					<dl class="totals">
						<div class="you">
							<dt><span class="key counted" aria-hidden="true"></span>Counted today</dt>
							<dd title={counted > 0 ? exactDuration(counted) : undefined}>{duration(counted)}</dd>
						</div>
						<div class="agent">
							<dt><span class="key hatched" aria-hidden="true"></span>Agent runtime, not added</dt>
							<dd title={agent > 0 ? exactDuration(agent) : undefined}>{duration(agent)}</dd>
						</div>
					</dl>
					{#if nothingYet}
						<div class="box">
							<EmptyState title="Nothing on this account yet" description="Time appears here after a tracked computer records activity and uploads it. Zero means nothing has arrived, not that you did not work.">
								<Button size="sm" href="/computers">See your computers</Button>
							</EmptyState>
						</div>
					{:else}
						<div class="box">
							<p class="note">
								{#if counted === 0}Nothing counted yet today.{/if}
								{#if m.timeline.together_s !== undefined && counted > 0}{duration(m.timeline.together_s)} of your counted time was while an agent ran. It is already in the total.{/if}
								{#if m.timeline.agent_s === undefined}The server did not say when the agent ran, so no agent times are drawn.{/if}
								{#if data.streak_days > 0}{data.streak_days} {data.streak_days === 1 ? 'day' : 'days'} in a row.{/if}
							</p>
							<Mirror columns={hourColumns(m.timeline, m.nowHour)} max={3600} label="Today by hour" unit="hour" />
						</div>
					{/if}
				</section>

				{#if !nothingYet}
				<section class="section box" aria-labelledby="week-h">
					<h2 id="week-h">The last seven days</h2>
					<Mirror columns={week} max={Math.max(1, ...week.map((d) => Math.max(d.up, d.down)))} label="The last seven days" unit="day" height={140} />
				</section>

				<section class="section box" aria-labelledby="exact-h">
					<h2 id="exact-h" class="sr-only">Exact timeline</h2>
					<Timeline timeline={m.timeline} nowHour={m.nowHour} />
				</section>

				<section class="section box" aria-labelledby="split-h">
					<h2 id="split-h">Where today's counted time went</h2>
					{#if m.breakdown.rows.length > 0 && !m.breakdown.overlaps}
						<StackedBar
							title="Counted time today by kind"
							items={split.map((r, i) => ({ id: r.id, label: r.label, seconds: r.seconds, colour: shade(i), note: r.note, group: KIND_GROUPS[kindInfo(r.id).group] }))}
							total={m.breakdown.seconds}
							groups={['Observed', 'Estimated', 'Joined gaps', 'Other']}
							meta={['Share of counted time today. Gaps and unobserved time are not shown.']}
						/>
						{#if Math.abs(counted - m.breakdown.seconds) > 1}
							<p class="cap">
								{counted > m.breakdown.seconds ? `The split covers ${duration(m.breakdown.seconds)} of the counted total.` : 'The timed split and the daily total do not match in this report.'}
							</p>
						{/if}
					{:else if m.breakdown.overlaps}
						<Empty title="No reliable split" text="This report puts some seconds in two categories, so the split is not drawn." />
					{:else if counted > 0}
						<Empty title="Total only" text="The daily total is available, but the timed categories are not reported." />
					{:else}
						<Empty title="No counted activity yet today" text="Your first counted minutes will show up here." />
					{/if}
				</section>

				<div class="grid2">
					<section class="section box">
						<Usual weekday={weekdayOf(data.today.date)} todaySeconds={counted} usual={m.usual} />
					</section>
					<section class="section box">
						{#if data.today_detail?.projects}
							<RankedBars
								title="Counted time today by project"
								meta={['Agent runtime by project is not mixed in.']}
								rows={data.today_detail.projects.filter((p) => p.seconds > 0).map((p) => ({ id: p.name, label: projectName(p.name), seconds: p.seconds, colour: 'var(--accent)', href: p.name && p.linkable !== false ? `/projects/${encodeURIComponent(p.name)}` : undefined }))}
								empty="No counted time on a project yet today."
							/>
						{:else}
							<Empty title="Projects today: not reported" text="This server did not say which projects today's time belongs to." />
						{/if}
					</section>
				</div>
				{/if}

				<section class="open" aria-labelledby="cant-h">
					<h2 id="cant-h">What we can't tell</h2>
					<ul class="cant">
						<li>Short pauses, such as thinking away from the keyboard, and quiet reading are only estimated. They are labelled as estimates.</li>
						<li>Time away from the tracked tools is not seen. Parallax only sees the apps it tracks.</li>
						<li>A device that is not tracked is not seen. Its work does not appear here.</li>
						<li>Agent runtime is not your attention. It is shown on its own and is never added to counted time.</li>
						<li>Missing data is shown as missing, not as zero.</li>
					</ul>
					<p class="cap">
						Counted work time includes manual editor activity, observed input, and separately labelled estimates for short work pauses or quiet reading. Agent runtime and unsupported gaps are not added.
					</p>
				</section>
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
	.twice {
		display: grid;
		gap: var(--s-4);
	}
	.totals {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--s-4) var(--s-7);
		margin: 0;
		padding: 0 var(--s-1);
	}
	.totals dt {
		display: flex;
		align-items: center;
		gap: var(--s-2);
		color: var(--muted);
		font-size: var(--text-sm);
	}
	.totals dd {
		margin: var(--s-1) 0 0;
		font-size: clamp(2.5rem, 6vw, 3.75rem);
		font-weight: 600;
		letter-spacing: -0.035em;
		line-height: 1;
		font-variant-numeric: tabular-nums;
	}
	.agent dd {
		color: var(--muted);
		font-size: var(--text-2xl);
		font-weight: 500;
		letter-spacing: -0.02em;
	}
	/* Two keys that match the two halves of the chart below. */
	.key {
		width: 12px;
		height: 12px;
		flex: none;
	}
	.key.counted {
		background: var(--accent);
	}
	.key.hatched {
		background-color: var(--faint);
		background-image: repeating-linear-gradient(135deg, var(--hatch) 0 2px, transparent 2px 5px);
	}
	.note {
		margin: 0 0 var(--s-5);
		color: var(--muted);
		font-size: var(--text-sm);
		min-height: 1.2em;
	}
	.open {
		padding: var(--s-3) var(--s-1) 0;
	}
	.section > h2,
	.open > h2 {
		margin: 0 0 var(--s-3, 12px);
		font-size: 15px;
		font-weight: 600;
	}
	/* Two cards only while each keeps room for its bars: the sidebar takes part of the window. */
	.grid2 {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
		gap: var(--s-4);
	}
	.cap {
		margin: var(--s-2, 8px) 0 0;
		color: var(--muted);
		font-size: 13px;
		line-height: 1.5;
	}
	.cant {
		display: grid;
		gap: var(--s-2, 8px);
		margin: 0;
		padding-left: 1.1rem;
		color: var(--muted);
		font-size: 14px;
		line-height: 1.5;
	}
	.cant li::marker {
		color: var(--faint);
	}
</style>
