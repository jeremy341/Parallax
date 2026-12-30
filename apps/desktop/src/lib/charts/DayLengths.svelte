<script lang="ts">
	// How long the days were: how many of them had each length of counted time.
	import ChartFrame from './ChartFrame.svelte';
	import { intro, stagger } from './motion';

	interface Props {
		buckets: { label: string; days: number }[];
		rangeLabel: string;
	}
	let { buckets, rangeLabel }: Props = $props();

	const most = $derived(Math.max(1, ...buckets.map((b) => b.days)));
	const total = $derived(buckets.reduce((n, b) => n + b.days, 0));
	const common = $derived(buckets.reduce((best, b) => (b.days > best.days ? b : best), buckets[0]));
	const tied = $derived(buckets.filter((b) => b.days === common.days).length > 1);
	const worded = (label: string) => (label === 'None' ? 'had nothing counted' : label === '4h+' ? 'had 4 hours or more' : label.startsWith('<') ? 'had under 15 minutes' : `had ${label}`);

	const table = $derived({
		caption: `Days by length of counted time, ${rangeLabel}`,
		columns: ['Counted in a day', 'Days'],
		rows: buckets.map((b) => [b.label, b.days])
	});
</script>

<ChartFrame
	title="How long your days are"
	heading={2}
	meta={[`${common.days} of ${total} days ${worded(common.label)}, ${tied ? 'as many as' : 'more than'} any other length`]}
	notes={['Each column is how many days of the range had that much counted time. A day on the line between two lengths is in the longer one.']}
	{table}
>
	<ul aria-label="Days by length of counted time" {@attach intro}>
		{#each buckets as b, i (b.label)}
			<li>
				<span class="count num" aria-hidden="true">{b.days}</span>
				<span class="well" aria-hidden="true">
					{#if b.days > 0}<i data-grow="up" class:none={b.label === 'None'} style:height="{(b.days / most) * 100}%" style:--d={stagger(i, buckets.length)}></i>{/if}
				</span>
				<span class="label" aria-hidden="true">{b.label}</span>
				<span class="sr-only">{b.label}: {b.days} {b.days === 1 ? 'day' : 'days'}</span>
			</li>
		{/each}
	</ul>
</ChartFrame>

<style>
	ul { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: var(--s-2); height: 200px; margin: 0; padding: 0; list-style: none; }
	li { display: grid; grid-template-rows: 18px minmax(0, 1fr) 18px; gap: 4px; text-align: center; }
	.count { font-size: var(--text-xs); font-weight: 600; }
	.well { display: flex; align-items: flex-end; border-bottom: 1px solid var(--line-strong); }
	i { display: block; width: 100%; min-height: 3px; border-radius: 4px 4px 0 0; background: var(--accent); }
	i.none { background: var(--gap); }
	.label { color: var(--muted); font-size: 11px; white-space: nowrap; }
	@media (forced-colors: active) {
		i { background: CanvasText; }
	}
</style>
