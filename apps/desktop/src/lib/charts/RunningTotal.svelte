<script lang="ts">
	// Today's running total beside the usual one for this weekday. Today's line is exact and stops at now; the usual one
	// is an average known at whole hours, so it is a stair. Counted time only.
	import ChartFrame from './ChartFrame.svelte';
	import Tip from './Tip.svelte';
	import { intro } from './motion';
	import { duration } from '$lib/data/format';
	import { tickLabel, timeScale, totalAt, type Point } from '$lib/data/today';

	interface Props {
		today: Point[];
		/** Missing where the history can't say. */
		usual?: Point[];
		/** "Usual Monday". */
		usualName: string;
		/** Why there is no usual line. */
		missing?: string;
		/** The hours the axis runs from and to. */
		from: number;
		to: number;
		/** The wall clock at an hour of the day. */
		clock: (hour: number) => string;
	}
	let { today, usual, usualName, missing, from, to, clock }: Props = $props();

	const HEIGHT = 312;
	const M = { top: 22, right: 46, bottom: 24, left: 50 };
	let width = $state(520);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = HEIGHT - M.top - M.bottom;

	const end = $derived(today[today.length - 1]);
	const usualEnd = $derived(usual?.[usual.length - 1]);
	const scale = $derived(timeScale(Math.max(end.seconds, usualEnd?.seconds ?? 0)));
	const x = (h: number) => M.left + ((h - from) / (to - from)) * plotW;
	const y = (s: number) => M.top + plotH - (s / scale.top) * plotH;
	const line = (points: readonly Point[]) => points.map((p, i) => `${i ? 'L' : 'M'}${x(p.h).toFixed(1)},${y(p.seconds).toFixed(1)}`).join('');
	const area = $derived(`${line(today)}L${x(end.h).toFixed(1)},${y(0)}L${x(today[0].h).toFixed(1)},${y(0)}Z`);
	/** The usual stair from where the axis starts. */
	const stair = $derived(usual ? [{ h: from, seconds: totalAt(usual, from) }, ...usual.filter((p) => p.h > from).map((p) => ({ ...p, h: Math.min(p.h, to) }))] : undefined);
	// An hour mark every one, two, three, four or six hours, far enough apart for their labels.
	const step = $derived([1, 2, 3, 4, 6].find((s) => (plotW / (to - from)) * s >= 40) ?? 6);
	const ticks = $derived(Array.from({ length: Math.floor((to - from) / step) + 1 }, (_, i) => from + i * step));
	// The two end labels stay apart however close the lines end.
	const usualLabel = $derived(usualEnd ? (Math.abs(y(usualEnd.seconds) - y(end.seconds)) < 14 && x(to) - x(end.h) < 50 ? y(end.seconds) + 18 : y(usualEnd.seconds) + 4) : 0);

	let at = $state<number | null>(null);
	let pointer = $state(false);
	/** "Usual Monday" inside a sentence. */
	const usualInside = $derived(usualName.charAt(0).toLowerCase() + usualName.slice(1));
	const todayAt = (h: number) => (h > end.h ? undefined : totalAt(today, h));
	const said = (h: number) => {
		const t = todayAt(h);
		return `By ${clock(h)}: today ${t === undefined ? 'not yet' : duration(t)}${usual ? `, ${usualInside} ${duration(totalAt(usual, h))}` : ''}.`;
	};
	const tip = $derived(at === null ? undefined : { x: Math.max(84, Math.min(width - 84, x(at))), y: M.top + 30, h: at });

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const h = from + ((e.clientX - box.left - M.left) / plotW) * (to - from);
		at = h >= from && h <= to ? Math.round(h * 4) / 4 : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const now = at ?? Math.round(end.h);
		const next = { ArrowLeft: Math.ceil(now) - 1, ArrowRight: Math.floor(now) + 1, Home: from, End: to }[e.key];
		if (e.key === 'Escape') at = null;
		if (next === undefined) return;
		e.preventDefault();
		at = Math.max(from, Math.min(to, next));
		pointer = false;
	}

	const table = $derived({
		caption: usual ? `Counted time by the end of each hour, today and the ${usualInside}` : 'Counted time by the end of each hour today',
		columns: ['By', 'Today', ...(usual ? [usualName] : [])],
		rows: Array.from({ length: Math.ceil(to) - Math.floor(from) }, (_, i) => {
			const h = Math.min(to, Math.floor(from) + i + 1);
			const t = h - 1 >= end.h ? '' : duration(totalAt(today, Math.min(h, end.h)));
			return [clock(h), t, ...(usual ? [duration(totalAt(usual, h))] : [])];
		})
	});
</script>

<ChartFrame
	title={usual ? `Against your ${usualInside}` : 'Today so far'}
	heading={2}
	meta={[missing ?? 'Counted time, added up through the day']}
	notes={[
		'Today’s line rises while time is counted and stays flat while none is.',
		...(usual ? [`The dashed line is the average of earlier days on the same weekday. It is only known by the hour, so it steps up at the end of each one.`] : []),
		'Point at the chart, or focus it and use the left and right arrow keys, to read it.'
	]}
	{table}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot" role="group" tabindex="0" aria-label="Running total. Use the left and right arrow keys to read it." onkeydown={onKey} onblur={() => !pointer && (at = null)}>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={(e) => e.pointerType !== 'touch' && (at = null)}>
				{#each scale.ticks as t (t)}
					<line x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} stroke={t === 0 ? 'var(--line-strong)' : 'var(--grid)'} />
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{tickLabel(t)}</text>
				{/each}
				{#each ticks as t (t)}
					<text x={x(t)} y={HEIGHT - 6} text-anchor="middle">{clock(t).slice(0, 2)}</text>
				{/each}
				<g {@attach intro}>
					<g data-grow="wipe">
						<path class="area" d={area} />
						{#if stair}<path class="usual" d={line(stair)} />{/if}
						<path class="today" d={line(today)} />
						<circle class="dot" cx={x(end.h)} cy={y(end.seconds)} r="4.5" />
					</g>
				</g>
				<text class="end" x={x(end.h) + (x(to) - x(end.h) < 50 ? 2 : 8)} y={x(to) - x(end.h) < 50 ? y(end.seconds) - 9 : y(end.seconds) + 4} text-anchor="start">{duration(end.seconds)}</text>
				{#if usualEnd}<text x={x(to) + 6} y={usualLabel}>{duration(usualEnd.seconds)}</text>{/if}
				{#if at !== null}
					<line class="cursor" x1={x(at)} x2={x(at)} y1={M.top} y2={y(0)} />
					{#if usual}<circle class="mark usual-mark" cx={x(at)} cy={y(totalAt(usual, at))} r="3.5" />{/if}
					{#if todayAt(at) !== undefined}<circle class="mark" cx={x(at)} cy={y(totalAt(today, at))} r="3.5" />{/if}
				{/if}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>By {clock(t.h)}</b>
					<div class="row"><span>Today</span><strong>{todayAt(t.h) === undefined ? 'Not yet' : duration(totalAt(today, t.h))}</strong></div>
					{#if usual}<div class="row"><span>{usualName}</span><strong>{duration(totalAt(usual, t.h))}</strong></div>{/if}
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{at !== null && !pointer ? said(at) : ''}</p>
		</div>
	</div>
	<ul class="pxc-legend" aria-label="Lines">
		<li><span class="item"><i class="pxc-sw line" style:--c="var(--accent)" aria-hidden="true"></i>Today</span></li>
		{#if usual}<li><span class="item"><i class="pxc-sw dashed" style:--c="var(--muted)" aria-hidden="true"></i>{usualName}</span></li>{/if}
	</ul>
</ChartFrame>

<style>
	.wrap, .pxc-plot { position: relative; }
	path { fill: none; stroke-linejoin: round; stroke-linecap: round; }
	.area { fill: var(--accent-tint); }
	.today { stroke: var(--accent); stroke-width: 2.5; }
	.usual { stroke: var(--muted); stroke-width: 1.5; stroke-dasharray: 5 4; stroke-linecap: butt; }
	.dot, .mark { fill: var(--accent); stroke: var(--pxc-surface); stroke-width: 2; }
	.usual-mark { fill: var(--muted); }
	.cursor { stroke: var(--line-strong); }
	text.end { fill: var(--ink); font-weight: 600; }
	@media (forced-colors: active) {
		.area { fill: none; }
		.today, .cursor { stroke: CanvasText; }
		.usual { stroke: GrayText; }
		.dot, .mark { fill: CanvasText; }
	}
</style>
