<script lang="ts">
	// Today: the counted total and its split, the facts beside it, the day on one strip, and what it went on.
	// Agent runtime is always shown apart and never added.
	import { page } from '$app/state';
	import DayStrip from '$lib/calm/DayStrip.svelte';
	import Facts from '$lib/calm/Facts.svelte';
	import GroupKey from '$lib/calm/GroupKey.svelte';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import SplitRows from '$lib/calm/SplitRows.svelte';
	import type { Fact, SplitRow } from '$lib/calm/types';
	import { Timeline } from '$lib/charts';
	import DayLanes from '$lib/charts/DayLanes.svelte';
	import Header from '$lib/charts/page/Header.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import { buildTimeline, countedBreakdown } from '$lib/data/activity';
	import { fromIso, USUAL_WEEKS, usualDay, usualDayFromDays } from '$lib/data/analytics';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { duration, kindInfo, longDate, projectName, shortDate } from '$lib/data/format';
	import { accountsFor, projectSplits, splitOf, splitParts, type GroupId } from '$lib/data/split';
	import type { Dashboard } from '$lib/data/types';
	import { daemon } from '$lib/stores/daemon.svelte';
	import { Button, EmptyState, InfoButton } from '$lib/ui';

	$effect(() => dashboard.ensure(page.url));

	const PART_NOTES: Record<GroupId, string> = {
		edit: 'Time in an editor window with evidence that you edited.',
		talk: 'Writing prompts and reading replies. Both are estimates.',
		term: 'Time in a terminal or testing window.',
		gap: 'Short joined pauses and short visits to another window.',
		other: 'Counted by an older rule, or with no category.'
	};
	const ESTIMATED = new Set(['typing', 'reading']);

	function model(data: Dashboard) {
		const timeline = buildTimeline(data.today_spans, data.today_detail);
		const breakdown = countedBreakdown(data.today_spans, timeline.clock.hours);
		const split = splitOf(breakdown.rows.map((r) => ({ kind: r.id, seconds: r.seconds })));
		const start = data.today_detail?.day_start_ts;
		const nowHour = start === undefined ? undefined : (data.generated_at - start) / 3600;
		return {
			timeline,
			breakdown,
			split,
			available: breakdown.rows.length > 0 && !breakdown.overlaps,
			nowHour: nowHour !== undefined && nowHour > 0 && nowHour < timeline.clock.hours ? nowHour : undefined
		};
	}

	function facts(data: Dashboard): Fact[] {
		const counted = data.today.counted_s;
		const usual = data.history ? usualDay(data.history, data.today.date) : usualDayFromDays(data.days, data.today.date);
		const weekday = fromIso(data.today.date).toLocaleDateString('en-US', { weekday: 'long' });
		// Whole minutes, as both figures are shown, so the difference matches what is written beside it.
		const difference = Math.floor(counted / 60) - Math.floor(usual.average_s / 60);
		const usualFact: Fact =
			usual.weeks > 0 && usual.average_s > 0
				? {
						label: `Usual ${weekday}`,
						value: duration(usual.average_s),
						note: difference === 0 ? 'about the same so far' : `${duration(Math.abs(difference) * 60)} ${difference > 0 ? 'over' : 'under'} so far`,
						title: `The average counted time of the previous ${usual.weeks === 1 ? weekday : `${usual.weeks} ${weekday}s`}, counting any with none. Today isn't over yet.${usual.weeks < USUAL_WEEKS ? ` Your history starts on ${shortDate(usual.since)}, so only ${usual.weeks} of the last ${USUAL_WEEKS} are used.` : ''}`
					}
				: { label: `Usual ${weekday}`, value: 'Not enough history', missing: true };
		return [
			{ label: 'Agent runtime', value: duration(data.today.agent_s), note: 'not added' },
			usualFact,
			{ label: 'Last 7 days', value: duration(data.week.counted_s), note: 'counted' },
			{ label: 'Days in a row', value: String(data.streak_days), note: data.local ? 'with 15 minutes or more' : 'with counted time' }
		];
	}

	// Today's split per project comes from the hourly history; it is drawn only where it adds up to the project's total.
	function projectRows(data: Dashboard): SplitRow[] {
		const splits = projectSplits(data.history ?? [], new Set([data.today.date]));
		return (data.today_detail?.projects ?? [])
			.filter((p) => p.seconds > 0)
			.map((p) => {
				const split = splits.get(p.name);
				return {
					key: p.name,
					label: projectName(p.name),
					seconds: p.seconds,
					split: split && accountsFor(split, p.seconds) ? split : undefined,
					href: p.name && p.linkable !== false ? `/projects/${encodeURIComponent(p.name)}` : undefined
				};
			});
	}

	let exact = $state(false);
</script>

<svelte:head><title>Today · Parallax</title></svelte:head>

<div class="page">
	{#if dashboard.state.status !== 'ready'}
		<Header title="Today" />
	{/if}

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="today">
		{#snippet children(data)}
			{@const m = model(data)}
			{@const counted = data.today.counted_s}
			{@const nothingYet = data.all_time_counted_s === 0 && counted === 0 && data.today.agent_s === 0}
			{@const rows = projectRows(data)}
			<Header title="Today" line={longDate(data.today.date)}>
				{#snippet actions()}
					<span class="status"><i data-on={daemon.phase === 'tracking' ? '' : undefined} aria-hidden="true"></i>{daemon.headline}</span>
				{/snippet}
			</Header>

			<section class="hero-card" aria-label="Counted today">
				<div class="hero-main">
					<div class="hero-label">
						<h2 id="counted-h">Counted today</h2>
						<InfoButton label="About today's counted time">
							<!-- Kept short enough to open inside the window; it scrolls, by wheel or keyboard. -->
							<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
							<div class="about" role="region" aria-label="What today's counted time is" tabindex="0">
								<p>Counted work time includes editor, terminal and testing activity, and separately labelled estimates for writing prompts, reading replies and short work pauses. Agent runtime and unsupported gaps are not added.</p>
								<p><b>What we can't tell</b></p>
								<ul>
									<li>Writing prompts, reading replies and short pauses are only estimated.</li>
									<li>Time away from the tracked tools is not seen. Parallax only sees the apps it tracks.</li>
									<li>A device that is not tracked is not seen. Its work does not appear here.</li>
									<li>Agent runtime is not your attention. It is never added to counted time.</li>
									<li>Missing data is shown as missing, not as zero.</li>
								</ul>
							</div>
						</InfoButton>
					</div>
					<p class="hero-total num">{duration(counted)}</p>
					{#if m.available}
						<SplitKey label="Counted time by activity" parts={splitParts(m.split).map((p) => ({ ...p, note: PART_NOTES[p.id] }))} />
						{#if Math.abs(counted - m.breakdown.seconds) > 1}
							<p class="quiet note">{counted > m.breakdown.seconds ? `The split covers ${duration(m.breakdown.seconds)} of the counted total.` : 'The timed split and the daily total don’t match in this report.'}</p>
						{/if}
					{:else if counted > 0}
						<p class="quiet note">{m.breakdown.overlaps ? 'A reliable split isn’t available for this report.' : 'The total is available, but timed categories aren’t reported.'}</p>
					{:else}
						<p class="quiet note">Your first counted minutes show up here.</p>
					{/if}
				</div>
				<Facts items={facts(data)} />
			</section>

			{#if nothingYet}
				<section class="box">
					{#if data.local}
						<EmptyState level={2} title="Nothing counted on this computer yet" description="Time appears here once the tracker has seen you work in an editor, terminal or agent app. Zero means it has seen nothing, not that you did not work.">
							<Button size="sm" href="/settings?tab=tools">See what it has heard from</Button>
						</EmptyState>
					{:else}
						<EmptyState level={2} title="Nothing on this account yet" description="Time appears here after a tracked computer records activity and uploads it. Zero means nothing has arrived, not that you did not work.">
							<Button size="sm" href="/computers">See your computers</Button>
						</EmptyState>
					{/if}
				</section>
			{:else}
				<section class="box">
					<!-- By app where the report says which; otherwise hour by hour. -->
					{#if data.today_spans.some((s) => s.tool)}
						<DayLanes spans={data.today_spans} detail={data.today_detail} />
					{:else}
						<div class="card-head"><h2>Your day</h2></div>
						<DayStrip spans={data.today_spans} detail={data.today_detail} />
					{/if}
					<details class="disclosure" ontoggle={(e) => (exact = e.currentTarget.open)}>
						<summary>Exact timeline and evidence</summary>
						{#if exact}
							<div><Timeline timeline={m.timeline} nowHour={m.nowHour} /></div>
						{/if}
					</details>
				</section>

				<div class="two-up">
					<section class="box" aria-labelledby="projects-h">
						<div class="card-head">
							<h2 id="projects-h">Projects</h2>
							<span class="hint">Today</span>
						</div>
						{#if !data.today_detail?.projects}
							<EmptyState title="Project breakdown unavailable" description="This server did not say which projects today's time belongs to." />
						{:else if rows.length === 0}
							<EmptyState title="No projects counted today" />
						{:else}
							{#if rows.some((r) => r.split)}<GroupKey />{/if}
							<SplitRows {rows} label="Projects by counted time today" />
						{/if}
					</section>
					<section class="box" aria-labelledby="what-h">
						<div class="card-head">
							<h2 id="what-h">What it was</h2>
							<span class="hint">Today</span>
						</div>
						{#if m.available}
							<SeriesList
								share
								rows={[...m.breakdown.rows]
									.sort((a, b) => b.seconds - a.seconds)
									.map((r) => ({ key: r.id, label: r.label, title: kindInfo(r.id).note, note: ESTIMATED.has(r.id) ? 'estimate' : undefined, value: r.seconds }))}
							/>
						{:else}
							<EmptyState title="No categories yet" />
						{/if}
					</section>
				</div>
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page { gap: var(--s-3); }
	.status { display: inline-flex; align-items: center; gap: 7px; color: var(--muted); font-size: var(--text-xs); }
	.status i { width: 8px; height: 8px; border-radius: 50%; background: var(--line-strong); }
	.status i[data-on] { background: var(--ok); }
	h2#counted-h { font-size: var(--text-xs); font-weight: 400; letter-spacing: 0; }
	.note { margin-top: var(--s-2); font-size: var(--text-xs); }
	.about { max-height: min(22rem, calc(100vh - 260px)); overflow: auto; }
	.about > * + * { margin-top: var(--s-2); }
</style>
