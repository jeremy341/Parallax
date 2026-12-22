<script lang="ts">
	import { duration } from '$lib/data/format';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';

	interface Props {
		weekday: string; // "Monday"
		todaySeconds: number;
		usual: { weeks: number; average_s: number };
	}
	let { weekday, todaySeconds, usual }: Props = $props();

	const scale = $derived(Math.max(1, todaySeconds, usual.average_s));
	const diff = $derived(Math.floor(todaySeconds / 60) - Math.floor(usual.average_s / 60));
	const rows = $derived([
		{ label: 'Today so far', seconds: todaySeconds, fill: 'var(--pxc-counted)' },
		{ label: `Usual ${weekday}`, seconds: usual.average_s, fill: 'var(--pxc-faint)' }
	]);
</script>

<ChartFrame
	title="Compared with a usual {weekday}"
	meta={['Unit: counted time, both bars on one scale']}
	table={{ caption: `Today so far and a usual ${weekday}`, columns: ['', 'Counted'], rows: [['Today so far', duration(todaySeconds)], [`Usual ${weekday}`, usual.weeks ? duration(usual.average_s) : 'Not enough history']] }}
>
	{#if usual.weeks === 0}
		<p class="pxc-readout">There is not enough history yet to say what a usual {weekday} looks like.</p>
	{:else}
		<div class="rows">
			{#each rows as r (r.label)}
				<div class="r">
					<span class="l">{r.label}</span>
					<span class="track" aria-hidden="true"><i style:width="{Math.max(1, (r.seconds / scale) * 100)}%" style:background={r.fill}></i></span>
					<b>{duration(r.seconds)}</b>
				</div>
			{/each}
		</div>
		<p class="pxc-readout">
			<b>{diff === 0 ? 'About your usual day so far.' : `${duration(Math.abs(diff) * 60)} ${diff > 0 ? 'more' : 'less'} than usual so far.`}</b>
			The usual is the average of the previous {usual.weeks} {weekday}{usual.weeks === 1 ? '' : 's'}, days with nothing counted as zero. Today isn't over.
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
		grid-template-columns: 7.5rem 1fr 4.5rem;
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
