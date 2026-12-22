<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import { duration, exactDuration, percentText } from '$lib/data/format';
	import type { Slice } from '$lib/data/analytics';

	interface Props {
		title: string;
		slices: Slice[];
		/** Counted time of all the slices. Shares are of this, never of counted plus agent time. */
		total: number;
		rangeLabel: string;
		size?: number;
	}
	let { title, slices, total, rangeLabel, size = 176 }: Props = $props();

	const R = $derived(size / 2);
	const INNER = $derived(R * 0.64);
	let hover = $state<string | null>(null);
	let focus = $state<string | null>(null);
	const current = $derived(slices.find((s) => s.id === (hover ?? focus)));

	/** Arc paths, with a small gap between slices. A single slice is a full ring. */
	const arcs = $derived.by(() => {
		let start = -Math.PI / 2;
		const pad = slices.length > 1 ? 0.02 : 0;
		return slices.map((s) => {
			const sweep = Math.min((s.seconds / total) * Math.PI * 2, Math.PI * 2 - 0.0001);
			const a0 = start + pad / 2;
			const a1 = start + sweep - pad / 2;
			start += sweep;
			const large = a1 - a0 > Math.PI ? 1 : 0;
			const p = (a: number, r: number) => `${R + r * Math.cos(a)} ${R + r * Math.sin(a)}`;
			return {
				id: s.id,
				d: `M${p(a0, R - 1)}A${R - 1} ${R - 1} 0 ${large} 1 ${p(a1, R - 1)}L${p(a1, INNER)}A${INNER} ${INNER} 0 ${large} 0 ${p(a0, INNER)}Z`
			};
		});
	});

	const table = $derived({
		caption: `${title}, ${rangeLabel}`,
		columns: ['Name', 'Counted time', 'Share'],
		rows: slices.map((s) => [s.label, exactDuration(s.seconds), percentText(s.percent)])
	});
</script>

<ChartFrame {title} meta={[`${rangeLabel}`, 'Shares of counted time only. Agent runtime is not a slice.']} {table}>
	<div class="layout">
		<svg class="donut" viewBox="0 0 {size} {size}" width={size} height={size} role="img" aria-label="{title}: {slices.map((s) => `${s.label} ${duration(s.seconds)}, ${percentText(s.percent)}`).join('; ')}." onpointerleave={() => (hover = null)}>
			{#each arcs as a (a.id)}
				<path
					d={a.d}
					fill={slices.find((s) => s.id === a.id)!.colour}
					data-anim
					style:opacity={current && current.id !== a.id ? 0.35 : 1}
					onpointerenter={() => (hover = a.id)}
					role="presentation"
				/>
			{/each}
			<g text-anchor="middle" pointer-events="none">
				{#if current}
					<text x={R} y={R - 12} style="fill: var(--pxc-dim); font-size: 12px">{current.label.length > 16 ? current.label.slice(0, 15) + '…' : current.label}</text>
					<text x={R} y={R + 10} style="fill: var(--pxc-ink); font-size: 20px; font-weight: 600">{duration(current.seconds)}</text>
					<text x={R} y={R + 28} style="fill: var(--pxc-dim); font-size: 12px">{percentText(current.percent)}</text>
				{:else}
					<text x={R} y={R - 4} style="fill: var(--pxc-dim); font-size: 12px">Counted</text>
					<text x={R} y={R + 20} style="fill: var(--pxc-ink); font-size: 20px; font-weight: 600">{duration(total)}</text>
				{/if}
			</g>
		</svg>
		<ul class="pxc-legend list" aria-label="{title}, counted time and share">
			{#each slices as s (s.id)}
				<li>
					<button
						type="button"
						data-on={current?.id === s.id}
						aria-label="{s.label}: {exactDuration(s.seconds)}, {percentText(s.percent)} of counted time"
						onfocus={() => (focus = s.id)}
						onblur={() => (focus = null)}
						onpointerenter={() => (hover = s.id)}
						onpointerleave={() => (hover = null)}
					>
						<i class="pxc-sw" style:background={s.colour} aria-hidden="true"></i>
						<span class="name">{s.label}</span>
						<span class="t">{duration(s.seconds)}</span>
						<span class="t pct">{percentText(s.percent)}</span>
					</button>
				</li>
			{/each}
		</ul>
	</div>
</ChartFrame>

<style>
	.layout {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 1rem 1.75rem;
	}
	.donut {
		flex: none;
		width: auto;
	}
	.list {
		flex: 1 1 15rem;
		flex-direction: column;
		gap: 0.1rem;
		margin: 0;
		min-width: 0;
	}
	.list li {
		display: block;
	}
	.list button {
		width: 100%;
		cursor: default;
	}
	.name {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		font-weight: 500;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.pct {
		width: 2.6rem;
		text-align: right;
	}
</style>
