<script lang="ts">
	// How the mix changed: each name's share of every week's time, stacked to 100%.
	import ChartFrame from './ChartFrame.svelte';
	import Legend from './Legend.svelte';
	import Tip from './Tip.svelte';
	import { intro } from './motion';
	import { Picking } from './picking.svelte';
	import { duration, percentText, shortDate } from '$lib/data/format';
	import { inkOn } from '$lib/data/brand';
	import type { Series, Stack } from '$lib/data/analytics';

	interface Props {
		title: string;
		series: Series[];
		/** Weeks with something in them, oldest first. At least two. */
		stacks: Stack[];
		/** What the series are, such as "language". */
		by: string;
	}
	let { title, series, stacks, by }: Props = $props();

	const HEIGHT = 250;
	const M = { top: 8, right: 8, bottom: 26, left: 40 };
	let width = $state(520);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = HEIGHT - M.top - M.bottom;

	const n = $derived(stacks.length);
	const x = (i: number) => M.left + (i / (n - 1)) * plotW;
	const y = (share: number) => M.top + (1 - share) * plotH;
	const total = $derived(series.reduce((sum, s) => sum + s.value, 0));
	/** edges[k][i]: the share below series k in week i; one more row than there are series. */
	const edges = $derived.by(() => {
		const out = [stacks.map(() => 0)];
		for (let k = 0; k < series.length; k++) out.push(stacks.map((s, i) => out[k][i] + (s.total ? s.values[k] / s.total : 0)));
		return out;
	});
	const point = (i: number, share: number) => `${x(i).toFixed(1)},${y(share).toFixed(1)}`;
	const bandPath = (k: number) => `M${edges[k + 1].map((v, i) => point(i, v)).join('L')}L${edges[k].map((v, i) => point(i, v)).reverse().join('L')}Z`;
	/** A name written inside a band, at the week where it is thickest, when there is room for it. */
	const named = $derived(
		series.flatMap((s, k) => {
			const heights = stacks.map((_, i) => (edges[k + 1][i] - edges[k][i]) * plotH);
			// An inner week is preferred: at the ends the label would hang off the plot.
			const inner = heights.map((h, i) => h * (i === 0 || i === n - 1 ? 0.7 : 1));
			const i = inner.indexOf(Math.max(...inner));
			if (heights[i] < 22) return [];
			const anchor = i === 0 ? 'start' : i === n - 1 ? 'end' : 'middle';
			return [{ key: s.key, label: s.label, x: x(i) + (i === 0 ? 8 : i === n - 1 ? -8 : 0), y: y((edges[k][i] + edges[k + 1][i]) / 2) + 4, anchor, ink: s.colour.startsWith('#') ? inkOn(s.colour) : 'var(--ink)' }];
		})
	);
	const every = $derived(Math.max(1, Math.ceil((60 * n) / plotW)));

	let at = $state<number | null>(null);
	let pointer = $state(false);
	const pick = new Picking();
	const chosen = $derived(series.some((s) => s.key === pick.id) ? pick.id : null);
	const share = (s: Stack, k: number) => percentText((s.values[k] / s.total) * 100);
	const week = (s: Stack) => `Week of ${shortDate(s.date)}${s.days < 7 ? `, ${s.days} of 7 days in range` : ''}`;
	const said = (i: number) => `${week(stacks[i])}: ${series.flatMap((s, k) => (stacks[i].values[k] > 0 ? [`${s.label} ${share(stacks[i], k)}, ${duration(stacks[i].values[k])}`] : [])).join('; ')}.`;
	const tip = $derived(at === null || at >= n ? undefined : { x: Math.max(100, Math.min(width - 100, x(at))), y: M.top + 30, i: at });

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.round(((e.clientX - box.left - M.left) / plotW) * (n - 1));
		at = Math.max(0, Math.min(n - 1, i));
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const now = at ?? n - 1;
		const next = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: n - 1 }[e.key];
		if (e.key === 'Escape') at = null;
		if (next === undefined) return;
		e.preventDefault();
		at = Math.max(0, Math.min(n - 1, next));
		pointer = false;
	}

	const table = $derived({
		caption: title,
		columns: ['Week from', ...series.map((s) => s.label)],
		rows: stacks.map((s) => [shortDate(s.date), ...s.values.map((v, k) => (v > 0 ? `${share(s, k)}, ${duration(v)}` : '–'))])
	});
</script>

<ChartFrame
	{title}
	heading={2}
	meta={[`Share of each week’s counted time by ${by}`]}
	notes={[
		'Each point is one week, starting on Monday. The bands of a week add up to all of its counted time. Weeks with none are left out.',
		'Point at the chart, or focus it and use the left and right arrow keys, to read a week.'
	]}
	{table}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot" role="group" tabindex="0" aria-label="{title}. Use the left and right arrow keys to read each week." onkeydown={onKey} onblur={() => !pointer && (at = null)}>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (at = null)}>
				{#each [0, 0.5, 1] as t (t)}
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{t * 100}%</text>
				{/each}
				<g {@attach intro}>
					<g data-grow="wipe">
						{#each series as s, k (s.key)}
							<path data-mark data-dim={chosen !== null && chosen !== s.key ? '' : undefined} d={bandPath(k)} style:fill={s.colour} />
						{/each}
					</g>
				</g>
				{#each named as label (label.key)}
					<text class="name" x={label.x} y={label.y} text-anchor={label.anchor} style:fill={label.ink}>{label.label}</text>
				{/each}
				{#each stacks as s, i (s.date)}
					{#if (n - 1 - i) % every === 0}
						<text x={x(i)} y={HEIGHT - 8} text-anchor={i === 0 ? 'start' : i === n - 1 ? 'end' : 'middle'}>{shortDate(s.date)}</text>
					{/if}
				{/each}
				{#if at !== null && at < n}<line class="cursor" x1={x(at)} x2={x(at)} y1={M.top} y2={y(0)} />{/if}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{week(stacks[t.i])}</b>
					{#each series as s, k (s.key)}
						{#if stacks[t.i].values[k] > 0}
							<div class="row"><span><i class="pxc-sw" style:background={s.colour}></i>{s.label}</span><strong>{share(stacks[t.i], k)} · {duration(stacks[t.i].values[k])}</strong></div>
						{/if}
					{/each}
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{at !== null && at < n && !pointer ? said(at) : ''}</p>
		</div>
	</div>
	<Legend label={by} {pick} items={series.map((s) => ({ id: s.key, label: s.label, colour: s.colour, value: percentText((s.value / total) * 100) }))} />
</ChartFrame>

<style>
	.wrap, .pxc-plot { position: relative; }
	path { stroke: var(--surface); stroke-width: 2; stroke-linejoin: round; }
	svg text.name { font-size: 11px; font-weight: 600; pointer-events: none; }
	.cursor { stroke: var(--ink); stroke-width: 1; }
	@media (forced-colors: active) {
		path { fill: none !important; stroke: CanvasText; }
		text.name { fill: CanvasText !important; }
	}
</style>
