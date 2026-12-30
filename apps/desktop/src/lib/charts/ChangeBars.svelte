<script lang="ts" module>
	export interface ChangeRow {
		key: string;
		label: string;
		href?: string;
		now: number;
		before: number;
	}
</script>

<script lang="ts">
	// What went up and what went down: two bars per project on one scale, the earlier period in grey above the later one.
	import BarList from './BarList.svelte';
	import ChartFrame from './ChartFrame.svelte';
	import { duration } from '$lib/data/format';
	import { minuteChange } from '$lib/data/trends';

	interface Props {
		title: string;
		rows: ChangeRow[];
		/** The two periods in words, e.g. "Dec 24 to Dec 30". */
		now: string;
		before: string;
		/** The later period ends today, which isn't over. */
		partial?: boolean;
		more?: number;
	}
	let { title, rows, now, before, partial = false, more = 0 }: Props = $props();

	const EARLIER = 'var(--gap)';
	const LATER = 'var(--accent)';
	const changed = (r: ChangeRow) => {
		const d = minuteChange(r.now, r.before);
		return d === 0 ? 'no change' : `${d > 0 ? '+' : '−'}${duration(Math.abs(d))}`;
	};
	const bars = $derived(
		rows.map((r) => ({
			key: r.key,
			label: r.label,
			href: r.href,
			hint: `${duration(r.before)} → ${duration(r.now)}`,
			figure: changed(r),
			bars: [[{ id: 'before', label: before, seconds: r.before, colour: EARLIER }], [{ id: 'now', label: now, seconds: r.now, colour: LATER }]]
		}))
	);
	const table = $derived({
		caption: `${title}: ${now} against ${before}`,
		columns: ['Project', before, now, 'Change'],
		rows: rows.map((r) => [r.label, duration(r.before), duration(r.now), changed(r)])
	});
</script>

<ChartFrame
	{title}
	heading={2}
	meta={[`${now} against ${before}${partial ? '. Today isn’t over.' : ''}`]}
	notes={['Counted time per project in two periods of the same length.', 'The grey bar is the earlier period and the coloured one the later. All bars share one scale.', ...(more ? [`${more} smaller ${more === 1 ? 'project is' : 'projects are'} left out.`] : [])]}
	{table}
>
	<BarList rows={bars} label={title} />
	<ul class="pxc-legend" aria-label="Bars">
		<li><span class="item"><i class="pxc-sw" style:--c={EARLIER} aria-hidden="true"></i>{before}</span></li>
		<li><span class="item"><i class="pxc-sw" style:--c={LATER} aria-hidden="true"></i>{now}</span></li>
	</ul>
</ChartFrame>
