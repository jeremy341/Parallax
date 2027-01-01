<script lang="ts">
	// A week beside the one before: counted time, days, the best day, the top project, the daily target and the
	// streak. From what this computer counted, like the website's Week page does for the account.
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import Facts from '$lib/calm/Facts.svelte';
	import GroupKey from '$lib/calm/GroupKey.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import SplitRows from '$lib/calm/SplitRows.svelte';
	import { fromIso, iso, shiftIso } from '$lib/data/analytics';
	import { duration, shortDate } from '$lib/data/format';
	import type { LocalReport } from '$lib/data/local';
	import { splitOf, splitParts } from '$lib/data/split';
	import { weekOf, type Week, type WeekSum } from '$lib/data/week';
	import { alertsGet, localReport } from '$lib/ipc';
	import { Button, ErrorState, PageHeader, Skeleton } from '$lib/ui';

	let report = $state.raw<LocalReport | null>(null);
	let error = $state<string | null>(null);
	let targetMin = $state<number | null>(null);

	let busy = $state(false);

	async function load() {
		busy = true;
		error = null;
		try {
			report = await localReport();
		} catch (reason) {
			error = reason instanceof Error ? reason.message : String(reason);
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		void load();
		alertsGet()
			.then((a) => (targetMin = a.target ? a.target_min : null))
			.catch(() => {});
	});

	const week = $derived(report ? weekOf(report, iso(new Date()), page.url.searchParams.get('week') ?? undefined) : null);

	const weekday = (date: string) => fromIso(date).toLocaleDateString('en-US', { weekday: 'long' });
	const day = (d: WeekSum['best']) => (d ? `${weekday(d.date)}, ${duration(d.counted_s)}` : 'None');
	const top = (t: WeekSum['top']) => (t ? `${t.project}, ${duration(t.counted_s)}` : 'None');

	function facts(w: Week) {
		return [
			{ label: 'Days worked', value: `${w.total.days_worked} of ${w.compared}`, note: w.running ? 'so far' : undefined },
			w.total.best
				? { label: 'Best day', value: weekday(w.total.best.date), note: duration(w.total.best.counted_s) }
				: { label: 'Best day', value: 'None', missing: true },
			w.total.top
				? { label: 'Top project', value: w.total.top.project, note: duration(w.total.top.counted_s), title: w.total.top.project }
				: { label: 'Top project', value: w.total.counted_s > 0 ? 'No project named' : 'None', missing: true },
			{ label: w.running ? 'Days in a row' : 'Days in a row at its end', value: String(w.streak), note: 'of 15 minutes or more' }
		];
	}

	const rows = (w: Week) =>
		w.days
			.filter((d) => d.date <= w.today)
			.map((d) => ({ key: d.date, href: `/day?date=${d.date}`, label: `${weekday(d.date)}, ${shortDate(d.date)}`, seconds: d.counted_s, split: splitOf(d.kinds) }));

	const split = (w: Week) => splitOf(w.days.flatMap((d) => d.kinds));
	const reached = (w: Week, minutes: number) => w.days.filter((d) => d.counted_s >= minutes * 60).length;
</script>

<svelte:head><title>Week · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Week" description={week ? `${shortDate(week.from)} to ${shortDate(week.to)}, ${week.to.slice(0, 4)}. Weeks start on a Monday.` : undefined} local={{ rule: report?.rule, busy, onrefresh: () => void load() }} />

	{#if error}
		<ErrorState title="The week could not be read" message={error} onretry={() => void load()} />
	{:else if !week}
		<Skeleton height="160px" />
	{:else}
		<nav class="weeks" aria-label="Weeks">
			<Button size="sm" icon="chevron-left" href="/week?week={shiftIso(week.from, -7)}" disabled={!week.earlier}>Week before</Button>
			<Button size="sm" iconEnd="chevron-right" href="/week?week={shiftIso(week.from, 7)}" disabled={week.running}>Week after</Button>
			{#if !week.running}<Button size="sm" href="/week">This week</Button>{/if}
		</nav>

		<section class="hero-card" aria-label={week.running ? 'This week' : 'That week'}>
			<div class="hero-main">
				<p class="hero-label">{week.running ? 'Counted this week, so far' : 'Counted that week'}</p>
				<p class="hero-total num">{duration(week.total.counted_s)}</p>
				{#if week.total.counted_s > 0}
					<SplitKey label="Counted time by activity" parts={splitParts(split(week))} />
				{:else}
					<p class="quiet">No counted time in this week.</p>
				{/if}
			</div>
			<Facts items={facts(week)} />
		</section>

		<section class="box">
			<div class="card-head"><h2>Against the week before</h2></div>
			{#if week.previous}
				{#if week.running && week.compared < 7}
					<p class="quiet">The first {week.compared === 1 ? 'day' : `${week.compared} days`} of each week are compared.</p>
				{/if}
				<table>
					<thead>
						<tr><th scope="col"><span class="sr-only">Measure</span></th><th scope="col">{week.running ? 'This week' : 'That week'}</th><th scope="col">Week before</th></tr>
					</thead>
					<tbody>
						<tr><th scope="row">Counted</th><td>{duration(week.total.counted_s)}</td><td>{duration(week.previous.counted_s)}</td></tr>
						<tr><th scope="row">Days worked</th><td>{week.total.days_worked}</td><td>{week.previous.days_worked}</td></tr>
						<tr><th scope="row">Best day</th><td>{day(week.total.best)}</td><td>{day(week.previous.best)}</td></tr>
						<tr><th scope="row">Top project</th><td>{top(week.total.top)}</td><td>{top(week.previous.top)}</td></tr>
					</tbody>
				</table>
			{:else}
				<p class="quiet">There is no earlier week here to compare with. This computer's report goes back 90 days.</p>
			{/if}
		</section>

		<section class="box">
			<div class="card-head"><h2>Days</h2><span class="quiet">Open a day to see it in order.</span></div>
			{#if week.total.counted_s > 0}<GroupKey />{/if}
			<SplitRows rows={rows(week)} label="Days of the week by counted time" />
		</section>

		<section class="box">
			<div class="card-head"><h2>Daily target</h2></div>
			{#if targetMin}
				<p>
					Reached on <strong class="num">{reached(week, targetMin)}</strong> of {week.compared}
					{week.compared === 1 ? 'day' : 'days'}. The target is {duration(targetMin * 60)}, as it is set now.
				</p>
			{:else}
				<p class="quiet">No daily target is set. <a href="/settings">Set one in Settings.</a></p>
			{/if}
		</section>
	{/if}
</div>

<style>
	.weeks {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-2);
	}
	table {
		width: 100%;
		border-collapse: collapse;
		table-layout: fixed;
		font-size: var(--text-md);
	}
	th,
	td {
		padding: var(--s-2) var(--s-3) var(--s-2) 0;
		border-top: 1px solid var(--line);
		text-align: left;
		overflow-wrap: anywhere;
	}
	thead th {
		border-top: 0;
		font-size: var(--text-xs);
		font-weight: 400;
		color: var(--muted);
	}
	tbody th {
		font-weight: 500;
	}
</style>
