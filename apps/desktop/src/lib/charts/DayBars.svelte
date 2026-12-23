<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import { duration, exactDuration, longDate, shortDate } from '$lib/data/format';

	interface Props {
		title: string;
		days: { date: string; seconds: number }[];
		colour: string;
		rangeLabel: string;
		/** "counted" or "agent runtime": said in the caption and the reading. */
		what: string;
		height?: number;
		/** Draw the bars hatched: agent runtime. Defaults to whether `what` names it. */
		hatched?: boolean;
	}
	let { title, days, colour, rangeLabel, what, height = 150, hatched = what.startsWith('agent') }: Props = $props();
	const uid = $props.id();

	/** A bar with rounded top corners, standing on the baseline. */
	function bar(x: number, top: number, w: number, h: number) {
		const r = Math.min(5, w / 2, h);
		return `M${x},${top + h}V${top + r}a${r},${r} 0 0 1 ${r},${-r}H${x + w - r}a${r},${r} 0 0 1 ${r},${r}V${top + h}Z`;
	}

	const M = { top: 8, right: 6, bottom: 24, left: 44 };
	let width = $state(720);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = $derived(height - M.top - M.bottom);
	const axis = $derived.by(() => {
		const maxH = Math.max(0.5, ...days.map((d) => d.seconds / 3600));
		const steps = [0.5, 1, 2, 5, 10, 20];
		const step = steps.find((s) => maxH / s <= 3) ?? 20;
		const top = Math.ceil(maxH / step) * step;
		const ticks: number[] = [];
		for (let t = 0; t <= top + 1e-9; t += step) ticks.push(t);
		return { top, ticks };
	});
	const y = (h: number) => M.top + plotH - (h / axis.top) * plotH;
	const band = $derived(plotW / Math.max(1, days.length));
	const barW = $derived(Math.max(2, Math.min(28, band * 0.7)));
	const every = $derived(Math.max(1, Math.ceil(60 / band)));

	let active = $state<number | null>(null);
	let pointer = $state(false);
	const d = $derived(active === null ? undefined : days[active]);
	const read = (x: { date: string; seconds: number }) => `${longDate(x.date)}: ${x.seconds > 0 ? exactDuration(x.seconds) : 'nothing'} ${what}.`;

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.floor((e.clientX - box.left - M.left) / band);
		active = i >= 0 && i < days.length ? i : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const last = days.length - 1;
		const at = active ?? last;
		const next = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: last, PageUp: at - 7, PageDown: at + 7 }[e.key];
		if (e.key === 'Escape') active = null;
		if (next === undefined) return;
		e.preventDefault();
		active = Math.min(last, Math.max(0, next));
		pointer = false;
	}
	const table = $derived({ caption: `${title}, ${rangeLabel}`, columns: ['Date', 'Time'], rows: days.map((x) => [x.date, x.seconds > 0 ? exactDuration(x.seconds) : '–']) });
</script>

<ChartFrame {title} meta={[rangeLabel, `Unit: hours of ${what === "counted" ? "counted time" : what} per day`]} {table}>
	<div bind:clientWidth={width} class="wrap">
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot rel" role="group" tabindex="0" aria-label="{title}. Use the left and right arrow keys to read each day." onkeydown={onKey} onblur={() => !pointer && (active = null)}>
			<svg viewBox="0 0 {width} {height}" {height} aria-hidden="true" onpointermove={onMove} onpointerleave={() => ((active = null), (pointer = false))}>
				{#if hatched}
					<defs>
						<pattern id="{uid}-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
							<rect width="6" height="6" style="fill: var(--pxc-faint)" />
							<line x1="0" y1="0" x2="0" y2="6" stroke-width="3" style="stroke: var(--pxc-hatch)" />
						</pattern>
					</defs>
				{/if}
				{#each axis.ticks as t (t)}
					<line x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} stroke="var(--pxc-grid)" />
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{t} h</text>
				{/each}
				{#each days as x, i (x.date)}
					{@const h = y(0) - y(x.seconds / 3600)}
					{#if x.seconds > 0}
						<path data-anim d={bar(M.left + band * i + (band - barW) / 2, y(0) - Math.max(1, h), barW, Math.max(1, h))} fill={hatched ? `url(#${uid}-hatch)` : colour} style:opacity={active !== null && active !== i ? 0.45 : 1} />
					{/if}
					{#if i % every === 0}
						<text x={M.left + band * i + band / 2} y={height - 6} text-anchor="middle">{shortDate(x.date)}</text>
					{/if}
				{/each}
			</svg>
			{#if d && active !== null}
				<div class="pxc-tip" aria-hidden="true" style:left="clamp(80px, {M.left + band * active + band / 2}px, calc(100% - 80px))" style:top="{y(d.seconds / 3600)}px">
					<b>{shortDate(d.date)}</b>
					<div class="row"><span>{what}</span><strong>{d.seconds > 0 ? duration(d.seconds) : 'none'}</strong></div>
				</div>
			{/if}
			<p class="pxc-sr" aria-live="polite">{d && !pointer ? read(d) : ''}</p>
		</div>
	</div>
</ChartFrame>

<style>
	.rel {
		position: relative;
	}
</style>
