<script lang="ts">
	// Today: the counted total and its split, the facts beside it, and under them the day hour by hour, its running total
	// against the usual weekday, and the apps, projects and languages it went on. Agent runtime is always shown apart and
	// never added.
	import { page } from '$app/state';
	import Facts from '$lib/calm/Facts.svelte';
	import ProgramHours from '$lib/calm/ProgramHours.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import type { Fact } from '$lib/calm/types';
	import { ChartFrame, Timeline } from '$lib/charts';
	import Donut from '$lib/charts/Donut.svelte';
	import HourColumns from '$lib/charts/HourColumns.svelte';
	import Header from '$lib/charts/page/Header.svelte';
	import PageState from '$lib/charts/page/PageState.svelte';
	import ProjectBars, { type ProjectRow } from '$lib/charts/ProjectBars.svelte';
	import RunningTotal from '$lib/charts/RunningTotal.svelte';
	import Treemap from '$lib/charts/Treemap.svelte';
	import { activityClock, buildTimeline, countedBreakdown } from '$lib/data/activity';
	import { fromIso, totalsBy, USUAL_WEEKS, usualDay, usualDayFromDays, usualHours } from '$lib/data/analytics';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { duration, longDate, percentText, projectName, shortDate, unreported } from '$lib/data/format';
	import { asTotals, mapParts, ringParts } from '$lib/data/parts';
	import { splitOf, splitParts, type GroupId } from '$lib/data/split';
	import { addsUp, appsByProject, hourColumns, inOrder, paceHours, runningTotal, usualStair } from '$lib/data/today';
	import type { Dashboard } from '$lib/data/types';
	import { daemon } from '$lib/stores/daemon.svelte';
	import { Button, EmptyState, InfoButton } from '$lib/ui';

	$effect(() => dashboard.ensure(page.url));

	const PART_NOTES: Record<GroupId, string> = {
		edit: 'Time in an editor window with evidence that you edited.',
		write: 'Estimated from what you typed, with other input in agent windows.',
		read: 'Agent replies and documentation. An estimate.',
		term: 'Time in a terminal or testing window.',
		gap: 'Short joined pauses and short visits to another window.',
		other: 'Counted by an older rule, or with no category.'
	};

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

	/** Today's running total beside the usual one, where there is anything to draw. */
	function pace(data: Dashboard) {
		const { hours, label } = activityClock(data.today_detail);
		const columns = hourColumns(data.today_spans, hours);
		const date = data.today.date;
		const weekday = fromIso(date).toLocaleDateString('en-US', { weekday: 'long' });
		const usual = data.history ? usualDay(data.history, date) : undefined;
		const perHour = data.history && usual && usual.average_s > 0 ? usualHours(data.history, date, usual.weeks) : undefined;
		if (!columns.length && !perHour) return undefined;

		const counted = data.today_spans.reduce((end, s) => Math.max(end, s.end_h), 0);
		const start = data.today_detail?.day_start_ts;
		const elapsed = start === undefined ? counted : (data.generated_at - start) / 3600;
		const now = Math.min(hours, Math.max(counted, elapsed));
		const usualFirst = perHour?.findIndex((s) => s > 0) ?? -1;
		const firsts = [...(columns.length ? [columns[0].hour] : []), ...(usualFirst >= 0 ? [usualFirst] : [])];
		const { from, to } = paceHours(firsts, now, hours, perHour !== undefined);
		return {
			today: runningTotal(data.today_spans, hours, from, now),
			usual: perHour ? usualStair(perHour) : undefined,
			usualName: `Usual ${weekday}`,
			missing: perHour ? undefined : !data.history ? 'The usual day needs hour-by-hour history.' : 'Not enough history for a usual day yet.',
			from,
			to,
			clock: (hour: number) => label(hour)
		};
	}

	/** Apps, projects' apps and languages, from today's hourly history. Each is left out where it doesn't add up to the
	 * counted time it would be a split of, rather than guessing where the difference went. */
	function shares(data: Dashboard) {
		const today = (data.history ?? []).filter((e) => e.date === data.today.date && e.counted_s > 0);
		const sum = today.reduce((n, e) => n + e.counted_s, 0);
		const whole = today.length > 0 && addsUp(sum, data.today.counted_s);
		const apps = totalsBy(today, 'editor');
		const languages = totalsBy(today, 'language');
		const ring = whole && apps.some((a) => a.name !== '') ? ringParts(apps, 'editor', unreported) : [];

		const byProject = appsByProject(today, data.today.date);
		const ids = ring.map((p) => p.id);
		const projects: ProjectRow[] = (data.today_detail?.projects ?? [])
			.filter((p) => p.seconds > 0)
			.map((p) => {
				const own = byProject.get(p.name);
				const known = own && addsUp([...own.values()].reduce((n, s) => n + s, 0), p.seconds) && [...own.keys()].some((name) => name !== '');
				// In the ring's order and colours, so an app is the same everywhere on the page.
				const seconds = known && ids.length ? inOrder(own, ids) : undefined;
				return {
					key: p.name,
					label: projectName(p.name),
					seconds: p.seconds,
					href: p.name && p.linkable !== false ? `/projects/${encodeURIComponent(p.name)}` : undefined,
					apps: seconds && ring.map((part, i) => ({ ...part, seconds: seconds[i] }))
				};
			});
		return {
			// One app is no ring: the columns above already name it.
			ring: ring.length > 1 ? ring : [],
			projects,
			languages: whole && languages.some((l) => l.name !== '') ? mapParts(asTotals(languages.map((l) => ({ name: l.name, seconds: l.counted_s })))) : []
		};
	}

	/** A ring's or a treemap's numbers as a table. */
	function partTable(caption: string, column: string, parts: { label: string; seconds: number }[]) {
		const total = parts.reduce((n, p) => n + p.seconds, 0);
		return { caption, columns: [column, 'Counted', 'Share'], rows: parts.map((p) => [p.label, duration(p.seconds), percentText((p.seconds / total) * 100)]) };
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
				{@const line = pace(data)}
				{@const s = shares(data)}
				<section class="box">
					<HourColumns spans={data.today_spans} detail={data.today_detail} />
					<details class="disclosure" ontoggle={(e) => (exact = e.currentTarget.open)}>
						<summary>Exact timeline and evidence</summary>
						{#if exact}
							<div><Timeline timeline={m.timeline} nowHour={m.nowHour} /></div>
						{/if}
					</details>
				</section>

				{#if line || s.ring.length}
					<div class="pair">
						{#if line}
							<section class="box">
								<RunningTotal {...line} />
							</section>
						{/if}
						{#if s.ring.length}
							<section class="box">
								<ChartFrame title="Apps" heading={2} meta={['Today']} table={partTable('Counted time today by app', 'App', s.ring)}>
									<Donut parts={s.ring} label="Counted time today by app" />
								</ChartFrame>
							</section>
						{/if}
					</div>
				{/if}

				{#if counted > 0 || s.projects.length}
					<div class="pair">
						<section class="box">
							{#if s.projects.length}
								<ProjectBars rows={s.projects} />
							{:else}
								<div class="card-head"><h2>Projects</h2></div>
								{#if !data.today_detail?.projects}
									<EmptyState title="Project breakdown unavailable" description="This server did not say which projects today's time belongs to." />
								{:else}
									<EmptyState title="No projects counted today" />
								{/if}
							{/if}
						</section>
						{#if s.languages.length}
							<section class="box">
								<ChartFrame title="Languages" heading={2} meta={['Today']} table={partTable('Counted time today by language', 'Language', s.languages)}>
									<Treemap parts={s.languages} label="Counted time today by language" />
								</ChartFrame>
							</section>
						{/if}
					</div>
				{/if}
			{/if}
		{/snippet}
	</PageState>

	<ProgramHours />
</div>

<style>
	.page { gap: var(--s-3); }
	.pair { display: grid; grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr); gap: var(--s-3); }
	.pair > :only-child { grid-column: 1 / -1; }
	/* Beside the sidebar there is no room for two charts in a window much narrower than this. */
	@media (max-width: 1060px) {
		.pair { grid-template-columns: minmax(0, 1fr); }
	}
	.status { display: inline-flex; align-items: center; gap: 7px; color: var(--muted); font-size: var(--text-xs); }
	.status i { width: 8px; height: 8px; border-radius: 50%; background: var(--line-strong); }
	.status i[data-on] { background: var(--ok); }
	h2#counted-h { font-size: var(--text-xs); font-weight: 400; letter-spacing: 0; }
	.note { margin-top: var(--s-2); font-size: var(--text-xs); }
	.about { max-height: min(22rem, calc(100vh - 260px)); overflow: auto; }
	.about > * + * { margin-top: var(--s-2); }
</style>
