<script lang="ts">
	// The range's days side by side, marked by whether each one counts towards a streak: the consistency under the
	// Habits total. A day that counts stands full height, a shorter one half and an empty one is a stub, so the three
	// don't rest on colour. Past about three months the days are too thin to tell apart, and it is one bar.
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
	const none = $derived(dates.length - made - some);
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
	{#if dates.length <= 92 && (some > 0 || none > 0)}
		<span class="keys">
			{#if some > 0}<span class="key"><i data-state="some"></i>under {duration(least)}</span>{/if}
			{#if none > 0}<span class="key"><i data-state="none"></i>nothing</span>{/if}
		</span>
	{/if}
	<span>{shortDate(dates[dates.length - 1])}</span>
</p>

<style>
	.said { margin-bottom: var(--s-2); color: var(--muted); font-size: var(--text-xs); }
	.said b { color: var(--ink); font-size: var(--text-md); font-weight: 600; }
	.strip { display: flex; align-items: flex-end; gap: 2px; height: 24px; }
	.strip i { flex: 1; min-width: 1px; height: 100%; border-radius: 3px; background: var(--accent); }
	i[data-state='some'] { background: color-mix(in oklab, var(--accent) 45%, var(--track)); }
	i[data-state='none'] { background: var(--line-strong); }
	.strip i[data-state='some'] { height: 50%; }
	.strip i[data-state='none'] { height: 3px; border-radius: 1px; }
	.bar { height: 12px; overflow: hidden; border-radius: var(--r-bar); background: var(--track); }
	.bar i { display: block; height: 100%; background: var(--accent); }
	.ends { display: flex; justify-content: space-between; gap: var(--s-3); margin-top: 6px; color: var(--muted); font-size: 11px; line-height: 14px; }
	.keys { display: inline-flex; gap: var(--s-3); }
	.key { display: inline-flex; align-items: center; gap: 5px; }
	.key i { width: 8px; border-radius: 1px; }
	.key i[data-state='some'] { height: 6px; }
	.key i[data-state='none'] { height: 3px; }
	@media (forced-colors: active) {
		.strip i, .key i, .bar i { background: CanvasText; }
	}
</style>
