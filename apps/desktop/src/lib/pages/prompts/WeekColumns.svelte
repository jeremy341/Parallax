<script lang="ts">
	// Which weekdays prompts go out on: the average for each, Monday first.
	import Columns from '$lib/charts/Columns.svelte';
	import type { Weekday } from '$lib/data/prompts';

	interface Props {
		/** Monday first. */
		week: Weekday[];
		rangeLabel: string;
	}
	let { week, rangeLabel }: Props = $props();

	const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const say = (n: number) => (n > 0 && n < 10 ? (Math.round(n * 10) / 10).toLocaleString('en-US') : Math.round(n).toLocaleString('en-US'));
	const items = $derived(week.map((d, i) => ({ key: DAYS[i], label: DAYS[i].slice(0, 3), name: DAYS[i], value: d.average })));
	const table = $derived({
		caption: `Prompts by weekday, ${rangeLabel}`,
		columns: ['Weekday', 'Average', 'Prompts', 'Days in range'],
		rows: week.map((d, i) => [DAYS[i], d.days ? say(d.average) : '–', d.prompts.toLocaleString('en-US'), d.days])
	});
</script>

<Columns
	title="Prompts through the week"
	{items}
	{say}
	meta={[week.every((d) => d.days <= 1) ? 'Prompts on each weekday' : 'Average prompts on each weekday']}
	notes={['Days with no prompts are part of the average.', 'Point at or tap a column, or focus the chart and use the arrow keys, to read it.']}
	{table}
/>
