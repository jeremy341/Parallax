<script lang="ts">
	// When in the day the time was counted: a column for each of the 24 hours, added up over the range.
	import Columns from './Columns.svelte';
	import { duration } from '$lib/data/format';
	import { tickLabel } from '$lib/data/today';
	import { axisScale } from '$lib/data/trends';

	interface Props {
		/** Counted seconds for each hour of the day, 24 of them. */
		hours: number[];
		rangeLabel: string;
		title?: string;
	}
	let { hours, rangeLabel, title = 'Hour by hour' }: Props = $props();

	const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
	const items = $derived(hours.map((value, h) => ({ key: String(h), label: clock(h).slice(0, 2), name: `${clock(h)} to ${clock(h + 1)}`, value })));
	const axis = $derived({ ...axisScale(Math.max(0, ...hours)), label: tickLabel });
	const table = $derived({
		caption: `${title}, ${rangeLabel}`,
		columns: ['Hour', 'Counted'],
		rows: items.map((i) => [i.name, duration(i.value)])
	});
</script>

<Columns
	{title}
	{items}
	{axis}
	say={duration}
	meta={[rangeLabel]}
	notes={['Counted time in each hour of your local day, added up over the days named above.', 'Point at or tap a column, or focus the chart and use the arrow keys, to read it.']}
	{table}
/>
