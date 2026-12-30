<script lang="ts">
	// Night, morning, afternoon and evening as four bars: how much of the counted time fell in each.
	import BarList from './BarList.svelte';
	import ChartFrame from './ChartFrame.svelte';
	import { duration, percentText } from '$lib/data/format';
	import { bandTotals } from '$lib/data/habits';

	interface Props {
		/** Counted seconds for each hour of the day, 24 of them. */
		hours: number[];
		rangeLabel: string;
	}
	let { hours, rangeLabel }: Props = $props();

	const bands = $derived(bandTotals(hours));
	const total = $derived(Math.max(1, bands.reduce((n, b) => n + b.seconds, 0)));
	const share = (s: number) => percentText((s / total) * 100);
	const range = (b: { from: number; to: number }) => `${String(b.from).padStart(2, '0')}–${String(b.to).padStart(2, '0')}`;
	const rows = $derived(
		bands.map((b) => ({
			key: b.id,
			label: b.label,
			hint: range(b),
			figure: `${duration(b.seconds)} · ${share(b.seconds)}`,
			bars: [[{ id: b.id, label: b.label, seconds: b.seconds, colour: 'var(--accent)' }]]
		}))
	);
	const table = $derived({
		caption: `Counted time by part of the day, ${rangeLabel}`,
		columns: ['Part of the day', 'Hours', 'Counted', 'Share'],
		rows: bands.map((b) => [b.label, range(b), duration(b.seconds), share(b.seconds)])
	});
</script>

<ChartFrame title="Time of day" heading={2} meta={[rangeLabel]} notes={['Counted time in each part of the day, in your local time.']} {table}>
	<BarList {rows} label="Counted time by part of the day" />
</ChartFrame>
