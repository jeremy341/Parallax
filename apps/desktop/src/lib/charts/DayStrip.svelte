<script lang="ts">
	// The range's days side by side, marked by whether each one counts towards a streak: the consistency under the
	// Habits total. Past about three months the days are too thin to tell apart, and it is one bar.
	import { duration, shortDate } from '$lib/data/format';
	import { qualifies } from '$lib/data/habits';

	interface Props {
		dates: string[];
		seconds: ReadonlyMap<string, number>;
		/** The counted seconds a day needs for a streak; 0 where any time does. */
		least: number;
	}
	let { dates, seconds, least }: Props = $props();

	const made = $derived(dates.filter((d) => qualifies(seconds.get(d) ?? 0, least)).length);
	const some = $derived(dates.filter((d) => (seconds.get(d) ?? 0) > 0).length - made);
	const state = (d: string) => (qualifies(seconds.get(d) ?? 0, least) ? 'made' : (seconds.get(d) ?? 0) > 0 ? 'some' : 'none');
	const needed = $derived(least > 0 ? `${duration(least)} or more` : 'counted time');
</script>

<p class="said"><b class="num">{made} of {dates.length}</b> {dates.length === 1 ? 'day' : 'days'} had {needed}</p>
{#if dates.length <= 92}
	<div class="strip" aria-hidden="true">
		{#each dates as d (d)}
			<i data-state={state(d)} title="{shortDate(d)}: {duration(seconds.get(d) ?? 0)}"></i>
		{/each}
	</div>
{:else}
	<div class="bar" aria-hidden="true"><i style:width="{(made / dates.length) * 100}%"></i></div>
{/if}
<p class="ends" aria-hidden="true">
	<span>{shortDate(dates[0])}</span>
	{#if least > 0 && some > 0 && dates.length <= 92}<span class="key"><i></i>under {duration(least)}</span>{/if}
	<span>{shortDate(dates[dates.length - 1])}</span>
</p>

<style>
	.said { margin-bottom: var(--s-2); color: var(--muted); font-size: var(--text-xs); }
	.said b { color: var(--ink); font-size: var(--text-md); font-weight: 600; }
	.strip { display: flex; gap: 2px; height: 24px; }
	.strip i { flex: 1; min-width: 1px; max-width: 24px; border-radius: 3px; background: var(--track); }
	.strip i[data-state='made'] { background: var(--accent); }
	.strip i[data-state='some'], .key i { background: color-mix(in oklab, var(--accent) 38%, var(--track)); }
	.bar { height: 12px; overflow: hidden; border-radius: var(--r-bar); background: var(--track); }
	.bar i { display: block; height: 100%; background: var(--accent); }
	.ends { display: flex; justify-content: space-between; gap: var(--s-3); margin-top: 6px; color: var(--muted); font-size: 11px; line-height: 14px; }
	.key { display: inline-flex; align-items: center; gap: 5px; }
	.key i { width: 8px; height: 8px; border-radius: 2px; }
	@media (forced-colors: active) {
		.strip i { border: 1px solid CanvasText; }
		.strip i[data-state='made'], .bar i { background: CanvasText; }
	}
</style>
