<script lang="ts">
	import { duration, shortDate } from '$lib/data/format';
	import { USUAL_WEEKS } from '$lib/data/analytics';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';

	interface Props {
		weekday: string; // "Monday"
		todaySeconds: number;
		usual: { weeks: number; average_s: number; since: string };
	}
	let { weekday, todaySeconds, usual }: Props = $props();

	const scale = $derived(Math.max(1, todaySeconds, usual.average_s));
	const diff = $derived(Math.floor(todaySeconds / 60) - Math.floor(usual.average_s / 60));
	const rows = $derived([
		{ label: 'Today so far', seconds: todaySeconds, fill: 'var(--pxc-counted)' },
		{ label: `Usual ${weekday}, whole day`, seconds: usual.average_s, fill: 'var(--pxc-faint)' }
	]);
</script>

<ChartFrame
	title="Compared with a usual {weekday}"
	heading={3}
	notes={[
		'Counted time, both bars on one scale.',
		...(usual.weeks > 0 && usual.average_s > 0
			? [`The usual is the average of the previous ${usual.weeks} ${weekday}${usual.weeks === 1 ? '' : 's'}, days with nothing counted as zero. Today isn't over.`]
			: []),
		...(usual.average_s > 0 && usual.weeks < USUAL_WEEKS ? [`Your history starts on ${shortDate(usual.since)}, so only ${usual.weeks} of the last ${USUAL_WEEKS} are used.`] : [])
	]}
	table={{ caption: `Today so far and a usual ${weekday}`, columns: ['', 'Counted'], rows: [['Today so far', duration(todaySeconds)], [`Usual ${weekday}`, usual.weeks ? duration(usual.average_s) : 'Not enough history']] }}
>
	{#if usual.weeks === 0}
		<p class="pxc-readout">There is not enough history yet to say what a usual {weekday} looks like.</p>
	{:else if usual.average_s === 0}
		<p class="pxc-readout">Nothing was counted on the previous {usual.weeks} {weekday}{usual.weeks === 1 ? '' : 's'}, so there is no usual day to compare with.</p>
	{:else}
		<div class="rows">
			{#each rows as r (r.label)}
				<div class="r">
					<span class="l">{r.label}</span>
					<span class="track" aria-hidden="true"><i style:width="{r.seconds > 0 ? Math.max(1, (r.seconds / scale) * 100) : 0}%" style:background={r.fill}></i></span>
					<b>{duration(r.seconds)}</b>
				</div>
			{/each}
		</div>
		<p class="pxc-readout">
			<b>{diff === 0 ? 'About your usual day so far.' : `${duration(Math.abs(diff) * 60)} ${diff > 0 ? 'more' : 'less'} than usual so far.`}</b>
		</p>
	{/if}
</ChartFrame>

<style>
	.rows {
		display: grid;
		gap: 12px;
	}
	.r {
		display: grid;
		grid-template-columns: minmax(6rem, 11rem) 1fr 4.5rem;
		align-items: center;
		gap: 12px;
		font-size: 14px;
	}
	.l {
		color: var(--pxc-dim);
	}
	.track {
		height: 8px;
		border-radius: var(--r-bar, 6px);
		background: var(--pxc-track);
		overflow: hidden;
	}
	.track i {
		display: block;
		height: 100%;
		border-radius: var(--r-bar, 6px);
	}
	b {
		font-weight: 500;
		text-align: right;
	}
</style>
