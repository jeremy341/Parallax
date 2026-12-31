<script lang="ts">
	// The average counted time of each weekday, Monday first.
	import Columns from './Columns.svelte';
	import { duration } from '$lib/data/format';
	import type { Weekday } from '$lib/data/habits';

	interface Props {
		/** Monday first. */
		days: Weekday[];
		rangeLabel: string;
	}
	let { days, rangeLabel }: Props = $props();

	const LONG = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const items = $derived(days.map((d, i) => ({ key: LONG[i], label: LONG[i].slice(0, 3), name: LONG[i], value: d.average })));
	const table = $derived({
		caption: `Counted time by weekday, ${rangeLabel}`,
		columns: ['Weekday', 'Average', 'Total', 'Times in range'],
		rows: days.map((d, i) => [LONG[i], duration(d.average), duration(d.total), d.days])
	});
</script>

<Columns
	title="Your week"
	{items}
	say={duration}
	meta={['Counted time on an average day of each weekday']}
	notes={['Days with nothing counted are part of the average.', 'Point at or tap a column, or focus the chart and use the arrow keys, to read it.']}
	{table}
/>
