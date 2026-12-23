<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import { duration, exactDuration, projectName, shortDate } from '$lib/data/format';
	import type { ProjectSeries, ProjectWeek } from '$lib/data/analytics';

	interface Props {
		series: ProjectSeries[];
		weeks: ProjectWeek[];
		/** The range label, e.g. "Last 12 months". */
		rangeLabel: string;
		title?: string;
	}
	let { series, weeks, rangeLabel, title = 'Counted time per week, by project' }: Props = $props();

	const HEIGHT = 250;
	const M = { top: 12, right: 8, bottom: 30, left: 44 };
	let width = $state(720);
	const plotW = $derived(Math.max(60, width - M.left - M.right));
	const plotH = HEIGHT - M.top - M.bottom;

	/** A round axis maximum in hours and its ticks. */
	const axis = $derived.by(() => {
		const maxH = Math.max(0.5, ...weeks.map((w) => w.total / 3600));
		const steps = [0.5, 1, 2, 5, 10, 20, 25, 50, 100];
		const step = steps.find((s) => maxH / s <= 4) ?? 100;
		const top = Math.ceil(maxH / step) * step;
		const ticks: number[] = [];
		for (let t = 0; t <= top + 1e-9; t += step) ticks.push(t);
		return { top, ticks };
	});
	const y = (hours: number) => M.top + plotH - (hours / axis.top) * plotH;
	const band = $derived(plotW / weeks.length);
	const barW = $derived(Math.max(3, Math.min(52, band * 0.72)));
	const xOf = (i: number) => M.left + band * i + (band - barW) / 2;
	const labelEvery = $derived(Math.max(1, Math.ceil(58 / band)));
	const partial = $derived(weeks.filter((w) => w.days < 7));

	/** A bar's segments, bottom to top, each with its own y and height. The top segment has rounded corners. */
	function segments(w: ProjectWeek) {
		let acc = 0;
		const out: { s: ProjectSeries; seconds: number; y: number; h: number }[] = [];
		w.seconds.forEach((seconds, i) => {
			if (seconds <= 0) return;
			const y0 = y(acc / 3600);
			acc += seconds;
			const y1 = y(acc / 3600);
			out.push({ s: series[i], seconds, y: y1, h: y0 - y1 });
		});
		return out;
	}
	function path(x: number, top: number, w: number, h: number, round: boolean) {
		const r = round ? Math.min(5, w / 2, h) : 0;
		return `M${x},${top + h}V${top + r}${r ? `a${r},${r} 0 0 1 ${r},${-r}H${x + w - r}a${r},${r} 0 0 1 ${r},${r}` : `H${x + w}`}V${top + h}Z`;
	}

	let active = $state<number | null>(null);
	let pointer = $state(false);
	const week = $derived(active === null ? undefined : weeks[active]);
	const label = (w: ProjectWeek) => `Week of ${shortDate(w.monday)}${w.days < 7 ? `, ${w.days} of 7 days in range` : ''}`;
	const reading = (w: ProjectWeek) =>
		`${label(w)}: ${w.total > 0 ? exactDuration(w.total) : 'no counted time'}${
			w.total > 0
				? '. ' + w.seconds.flatMap((s, i) => (s > 0 ? [`${projectName(series[i].name)} ${duration(s)}`] : [])).join(', ')
				: ''
		}.`;

	function onMove(e: PointerEvent) {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		const i = Math.floor((e.clientX - box.left - M.left) / band);
		active = i >= 0 && i < weeks.length ? i : null;
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const last = weeks.length - 1;
		const at = active ?? last;
		const next = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: last, PageUp: at - 4, PageDown: at + 4 }[e.key];
		if (e.key === 'Escape') active = null;
		if (next === undefined) return;
		e.preventDefault();
		active = Math.min(last, Math.max(0, next));
		pointer = false;
	}
	const tipX = $derived(week && active !== null ? M.left + band * active + band / 2 : 0);
	const tipY = $derived(week ? y(week.total / 3600) : 0);

	const table = $derived({
		caption: `${title}, ${rangeLabel}`,
		columns: ['Week starting', 'Days in range', 'Counted', ...series.map((s) => projectName(s.name))],
		rows: weeks.map((w) => [shortDate(w.monday), w.days, duration(w.total), ...w.seconds.map((s) => duration(s))])
	});
</script>

<ChartFrame
	{title}
	meta={[rangeLabel]}
	notes={[
		'Each bar is one week of counted time in hours, split by project. Weeks start on Monday.',
		...(partial.length ? [`${partial.length === 1 ? 'One week is' : `${partial.length} weeks are`} only partly in the range.`] : []),
		'Hover a week, or focus the chart and use the left and right arrow keys, to read it.'
	]}
	{table}
>
	<div class="wrap" bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div
			class="pxc-plot"
			role="group"
			tabindex="0"
			aria-label="{title}. Use the left and right arrow keys to read each week."
			onkeydown={onKey}
			onblur={() => !pointer && (active = null)}
		>
			<svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} aria-hidden="true" onpointermove={onMove} onpointerleave={() => ((active = null), (pointer = false))}>
				{#each axis.ticks as t (t)}
					{#if t === 0}<line x1={M.left} x2={M.left + plotW} y1={y(t)} y2={y(t)} stroke="var(--line-strong)" stroke-width="1" />{/if}
					<text x={M.left - 8} y={y(t) + 4} text-anchor="end">{t} h</text>
				{/each}
				{#each weeks as w, i (w.monday)}
					{@const segs = segments(w)}
					<g data-anim style:opacity={active !== null && active !== i ? 0.45 : 1}>
						{#each segs as seg, k (seg.s.key)}
							<path
								d={path(xOf(i), seg.y, barW, seg.h, k === segs.length - 1)}
								fill={seg.s.colour}
								stroke="var(--pxc-surface)"
								stroke-width="1"
							/>
						{/each}
					</g>
					{#if i % labelEvery === 0}
						<text x={xOf(i) + barW / 2} y={HEIGHT - 10} text-anchor="middle">{shortDate(w.monday)}</text>
					{/if}
				{/each}
			</svg>
			{#if week}
				<div class="pxc-tip" aria-hidden="true" style:left="clamp(100px, {tipX}px, calc(100% - 100px))" style:top="{tipY}px">
					<b>{label(week)}</b>
					<div class="row"><span>Counted</span><strong>{duration(week.total)}</strong></div>
					{#each week.seconds as s, i (series[i].key)}
						{#if s > 0}
							<div class="row">
								<span><i class="pxc-sw" style:background={series[i].colour}></i>{projectName(series[i].name)}</span>
								<strong>{duration(s)}</strong>
							</div>
						{/if}
					{/each}
				</div>
			{/if}
			<p class="pxc-sr" aria-live="polite">{week && !pointer ? reading(week) : ''}</p>
		</div>
	</div>
	<ul class="pxc-legend" aria-label="Projects">
		{#each series as s (s.key)}
			<li>
				<span class="item"><i class="pxc-sw" style:background={s.colour}></i>{projectName(s.name)} <span class="t">{duration(s.seconds)}</span></span>
			</li>
		{/each}
	</ul>
</ChartFrame>

<style>
	.wrap {
		position: relative;
	}
	.pxc-plot {
		position: relative;
	}
</style>
