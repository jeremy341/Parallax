<script lang="ts">
	// The "seen twice" chart as two smooth areas: your counted time above the middle line, agent runtime below it,
	// on one scale. The two are never stacked or added.
	import type { Snippet } from 'svelte';
	import { duration } from '$lib/data/format';
	import ChartFrame from './ChartFrame.svelte';
	import type { MirrorColumn } from './Mirror.svelte';

	interface Props {
		title: string;
		columns: MirrorColumn[];
		/** Seconds that fill one half. */
		max: number;
		/** What one point is: "day", "week". */
		unit: string;
		height?: number;
		actions?: Snippet;
	}
	let { title, columns, max, unit, height = 220, actions }: Props = $props();

	const uid = $props.id();
	let width = $state(0);
	let selected = $state<number | null>(null);
	let pointer = $state(false);
	const picked = $derived(selected === null ? undefined : columns[selected]);
	const mid = $derived(height / 2);
	const step = $derived(width / Math.max(1, columns.length));
	const x = (i: number) => (i + 0.5) * step;
	const y = (seconds: number, dir: 1 | -1) => mid - dir * Math.min(1, seconds / Math.max(1, max)) * (mid - 2);

	/** A smooth line that never overshoots its points, so it cannot dip past the middle line. */
	function curve(values: number[], dir: 1 | -1) {
		const pts = values.map((v, i) => [x(i), y(v, dir)]);
		let d = `M${pts[0][0]} ${pts[0][1]}`;
		for (let i = 1; i < pts.length; i++) {
			const [ax, ay] = pts[i - 1];
			const [bx, by] = pts[i];
			const h = (bx - ax) / 2;
			d += `C${ax + h} ${ay} ${bx - h} ${by} ${bx} ${by}`;
		}
		return d;
	}
	const area = (line: string) => `${line}L${x(columns.length - 1)} ${mid}L${x(0)} ${mid}Z`;
	const anyAgent = $derived(columns.some((c) => c.down !== undefined));
	const up = $derived(curve(columns.map((c) => c.up), 1));
	const down = $derived(curve(columns.map((c) => c.down ?? 0), -1));

	const table = $derived({
		caption: title,
		columns: [unit.charAt(0).toUpperCase() + unit.slice(1), 'Counted', 'Agent runtime'],
		rows: columns.filter((c) => c.up > 0 || (c.down ?? 0) > 0).map((c) => [c.name, duration(c.up), c.down === undefined ? 'Not reported' : duration(c.down)])
	});
	const say = (c: MirrorColumn) => `${c.name}: counted ${duration(c.up)}, agent runtime ${c.down === undefined ? 'not reported' : duration(c.down)}.`;

	function onpointermove(e: PointerEvent) {
		const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
		selected = Math.max(0, Math.min(columns.length - 1, Math.floor((e.clientX - box.left) / Math.max(1, step))));
		pointer = true;
	}
	function onkeydown(e: KeyboardEvent) {
		const last = columns.length - 1;
		const at = selected ?? 0;
		const next =
			e.key === 'ArrowRight' ? (selected === null ? 0 : Math.min(last, at + 1))
			: e.key === 'ArrowLeft' ? (selected === null ? last : Math.max(0, at - 1))
			: e.key === 'Home' ? 0
			: e.key === 'End' ? last
			: null;
		if (e.key === 'Escape') selected = null;
		if (next === null) return;
		e.preventDefault();
		selected = next;
		pointer = false;
	}
</script>

<ChartFrame
	{title}
	heading={2}
	{actions}
	{table}
	notes={[
		`Each point is one ${unit}. Counted time rises above the line, agent runtime hangs below it, on the same scale. The two are never added.`,
		`Point at the chart, or focus it and use the arrow keys, to read one ${unit}.`
	]}
>
	<p class="legend" aria-hidden="true">
		<i class="you"></i>Counted<i class="agent"></i>{anyAgent ? 'Agent runtime' : 'Agent runtime not reported'}
		<span class="peak">Top and bottom: {duration(max)}</span>
	</p>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		class="plot pxc-plot"
		role="group"
		aria-label="{title}. Use the arrow keys to read each {unit}."
		tabindex="0"
		bind:clientWidth={width}
		{onpointermove}
		{onkeydown}
		onpointerleave={() => (selected = null)}
		onblur={() => !pointer && (selected = null)}
	>
		{#if width > 0 && columns.length}
			<svg viewBox="0 0 {width} {height}" style:height="{height}px" aria-hidden="true">
				<defs>
					<linearGradient id="{uid}-g" x1="0" y1="0" x2="0" y2="1">
						<stop offset="0" stop-color="var(--accent)" stop-opacity="0.55" />
						<stop offset="1" stop-color="var(--accent)" stop-opacity="0.04" />
					</linearGradient>
					<pattern id="{uid}-h" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
						<rect width="1.5" height="6" fill="var(--hatch)" />
					</pattern>
				</defs>
				<path d={area(up)} fill="url(#{uid}-g)" />
				<path class="up" d={up} />
				{#if anyAgent}
					<path d={area(down)} fill="url(#{uid}-h)" />
					<path class="down" d={down} />
				{/if}
				<line class="base" x1="0" x2={width} y1={mid} y2={mid} />
				{#if picked && selected !== null}
					<line class="cursor" x1={x(selected)} x2={x(selected)} y1="0" y2={height} />
					<circle cx={x(selected)} cy={y(picked.up, 1)} r="4" class="dot" />
				{/if}
			</svg>
		{/if}
		<div class="ticks" aria-hidden="true">
			{#each columns as c, i (c.id)}
				{#if c.tick}<span style:left="{x(i)}px">{c.tick}</span>{/if}
			{/each}
		</div>
	</div>
	<p class="pxc-readout idle">{picked ? say(picked) : ''}</p>
	<p class="pxc-sr" aria-live="polite">{picked && !pointer ? say(picked) : ''}</p>
</ChartFrame>

<style>
	.legend {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 6px;
		margin: 0 0 var(--s-3);
		color: var(--muted);
		font-size: var(--text-xs);
	}
	.legend i {
		width: 10px;
		height: 10px;
		border-radius: 3px;
	}
	i.you {
		background: var(--accent);
	}
	i.agent {
		margin-left: 10px;
		background: var(--hatch-fill);
	}
	.peak {
		margin-left: auto;
	}
	svg {
		overflow: visible;
	}
	.up,
	.down {
		fill: none;
		stroke-width: 2;
		stroke-linejoin: round;
	}
	.up {
		stroke: var(--accent);
	}
	.down {
		stroke: var(--neutral);
	}
	.base {
		stroke: var(--neutral);
	}
	.cursor {
		stroke: var(--line-strong);
		stroke-dasharray: 3 3;
	}
	.dot {
		fill: var(--accent);
		stroke: var(--surface);
		stroke-width: 2;
	}
	.ticks {
		position: relative;
		height: 20px;
		color: var(--muted);
		font-size: var(--text-xs);
	}
	.ticks span {
		position: absolute;
		top: 4px;
		translate: -50% 0;
		white-space: nowrap;
	}
</style>
