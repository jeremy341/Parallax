<script lang="ts">
	// Each project's share of the range as a plain bar, largest first.
	import BarList from '$lib/charts/BarList.svelte';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { duration, percentText } from '$lib/data/format';

	interface Item {
		id: string;
		/** Short, without the owner where that still tells them apart. */
		label: string;
		full: string;
		seconds: number;
	}
	interface Props {
		/** Largest first. */
		items: Item[];
		/** All counted time in the range, the shares' whole. */
		total: number;
		/** What is not drawn. */
		rest?: { projects: number; seconds: number };
		rangeLabel: string;
	}
	let { items, total, rest, rangeLabel }: Props = $props();

	const share = (seconds: number) => percentText((seconds / total) * 100);
	const rows = $derived(
		items.map((i) => ({
			key: i.id,
			label: i.label,
			figure: `${duration(i.seconds)} · ${share(i.seconds)}`,
			bars: [[{ id: i.id, label: i.full, seconds: i.seconds, colour: 'var(--accent)' }]]
		}))
	);
	const table = $derived({
		caption: `Counted time by project, ${rangeLabel}`,
		columns: ['Project', 'Counted', 'Share'],
		rows: [
			...items.map((i) => [i.full, duration(i.seconds), share(i.seconds)]),
			...(rest?.projects ? [[`${rest.projects} others`, duration(rest.seconds), share(rest.seconds)]] : [])
		]
	});
</script>

<ChartFrame title="Share of the range" heading={2} meta={[rangeLabel]} notes={['Each project’s counted time, and its share of everything counted in the range.']} {table}>
	<BarList {rows} label="Counted time by project" />
	{#if rest?.projects}<p class="rest">{rest.projects} more projects, {duration(rest.seconds)}, are in the list below.</p>{/if}
</ChartFrame>

<style>
	.rest { margin-top: var(--s-3); color: var(--muted); font-size: var(--text-xs); }
</style>
