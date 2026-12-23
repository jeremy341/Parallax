<script lang="ts">
	// Today's two charts. They read today's own figures, so the page's date range and filters never touch them.
	import { buildTimeline, mergePeriods, overlapPeriods, secondsIn, type Timeline } from '$lib/data/activity';
	import { fromIso, usualDay, usualDayFromDays } from '$lib/data/analytics';
	import type { Dashboard } from '$lib/data/types';
	import Mirror from '$lib/charts/Mirror.svelte';
	import Usual from './Usual.svelte';

	let { data }: { data: Dashboard } = $props();

	/** One column per hour of the account's day: how much of it was counted, and how long the agent ran in it. */
	function hourColumns(t: Timeline, nowHour: number | undefined) {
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

	const timeline = $derived(buildTimeline(data.today_spans, data.today_detail));
	const nowHour = $derived.by(() => {
		const start = data.today_detail?.day_start_ts;
		const at = start === undefined ? undefined : (data.generated_at - start) / 3600;
		return at !== undefined && at > 0 && at < timeline.clock.hours ? at : undefined;
	});
	const usual = $derived(data.history ? usualDay(data.history, data.today.date) : usualDayFromDays(data.days, data.today.date));
	const weekday = $derived(fromIso(data.today.date).toLocaleDateString('en-US', { weekday: 'long' }));
</script>

<section class="now" aria-labelledby="now-h">
	<header>
		<h2 id="now-h">Today</h2>
		<p>The date range and filters above do not change these.</p>
	</header>
	<div class="grid">
		<div class="box">
			<Mirror columns={hourColumns(timeline, nowHour)} max={3600} label="Today by hour" unit="hour" title="Today by hour" heading={3} />
		</div>
		<div class="box">
			<Usual {weekday} todaySeconds={data.today.counted_s} {usual} />
		</div>
	</div>
</section>

<style>
	.now {
		display: grid;
		gap: var(--s-3);
		margin-top: var(--s-4);
	}
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--s-1) var(--s-3);
	}
	h2 {
		font-size: var(--text-card);
		letter-spacing: -0.02em;
	}
	p {
		color: var(--muted);
		font-size: var(--text-sm);
	}
	.grid {
		display: grid;
		gap: var(--s-4);
	}
</style>
