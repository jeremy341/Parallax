<script lang="ts">
	// The last seven days as pairs of rings: counted time outside, agent runtime inside, against the same maximum.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { duration } from '$lib/data/format';
	import { fromIso } from '$lib/data/analytics';
	import type { DayTotal } from '$lib/data/types';

	let { days }: { days: DayTotal[] } = $props();

	const uid = $props.id();
	const max = $derived(Math.max(1, ...days.map((d) => Math.max(d.counted_s, d.agent_s))));
	const name = (date: string, weekday: 'short' | 'long') => fromIso(date).toLocaleDateString('en-US', { weekday });
	const length = (s: number) => (s > 0 ? Math.max(3, (s / max) * 100) : 0);
	const table = $derived({
		caption: 'The last seven days',
		columns: ['Day', 'Counted', 'Agent runtime'],
		rows: days.map((d) => [name(d.date, 'long'), duration(d.counted_s), duration(d.agent_s)])
	});
</script>

<ChartFrame
	title="The last seven days"
	heading={2}
	{table}
	notes={['The outer ring is counted time, the inner one agent runtime. A full ring is the largest value of the week, for both. The two are never added.']}
>
	<ul>
		{#each days as d, i (d.date)}
			<li class:today={i === days.length - 1}>
				<svg viewBox="0 0 72 72" aria-hidden="true">
					<defs>
						<pattern id="{uid}-{i}" width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
							<rect width="4" height="4" fill="var(--faint)" />
							<rect width="1.5" height="4" fill="var(--hatch)" />
						</pattern>
					</defs>
					<circle class="track" cx="36" cy="36" r="31" />
					<circle class="track" cx="36" cy="36" r="21" />
					{#if d.counted_s > 0}
						<circle cx="36" cy="36" r="31" stroke="var(--accent)" pathLength="100" stroke-dasharray="{length(d.counted_s)} 100" transform="rotate(-90 36 36)" />
					{/if}
					{#if d.agent_s > 0}
						<circle cx="36" cy="36" r="21" stroke="url(#{uid}-{i})" pathLength="100" stroke-dasharray="{length(d.agent_s)} 100" transform="rotate(-90 36 36)" />
					{/if}
				</svg>
				<span class="day">{i === days.length - 1 ? 'Today' : name(d.date, 'short')}</span>
				<b class="num">{duration(d.counted_s)}</b>
			</li>
		{/each}
	</ul>
</ChartFrame>

<style>
	ul {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(72px, 1fr));
		gap: var(--s-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}
	li {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 2px;
	}
	svg {
		max-width: 84px;
		margin-bottom: var(--s-1);
	}
	circle {
		fill: none;
		stroke-width: 8;
		stroke-linecap: butt;
	}
	.track {
		stroke: var(--well);
	}
	.day {
		color: var(--muted);
		font-size: var(--text-xs);
	}
	.today .day {
		color: var(--ink);
		font-weight: 600;
	}
	b {
		font-size: var(--text-sm);
		font-weight: 500;
		white-space: nowrap;
	}
	@media (forced-colors: active) {
		circle:not(.track) {
			stroke: CanvasText;
		}
	}
</style>
