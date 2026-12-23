<script lang="ts">
	// The "seen twice" chart as two areas: your counted time above the middle line, agent runtime below it,
	// on one scale. The two are never stacked or added.
	import type { Snippet } from 'svelte';
	import { duration } from '$lib/data/format';
	import ChartFrame from './ChartFrame.svelte';
	import Legend from './Legend.svelte';
	import Readout from './Readout.svelte';
	import { intro, softFade } from './motion';
	import { Picking } from './picking.svelte';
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
	/** The two series, told apart from the legend. */
	const pick = new Picking();
	// The cursor stays where it was while it fades out.
	let kept: { x: number; y: number } | undefined;
	const cursor = $derived.by(() => (kept = picked && selected !== null ? { x: x(selected), y: y(picked.up, 1) } : kept));
	const mid = $derived(height / 2);
	const step = $derived(width / Math.max(1, columns.length));
	const x = (i: number) => (i + 0.5) * step;
	const y = (seconds: number, dir: 1 | -1) => mid - dir * Math.min(1, seconds / Math.max(1, max)) * (mid - 2);

	/** Straight segments: a curve would suggest values between two points that were never measured. */
	const curve = (values: number[], dir: 1 | -1) => values.map((v, k) => `${k ? 'L' : 'M'}${x(k)} ${y(v, dir)}`).join('');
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
	<div class="legend">
		<Legend
			label="Series"
			{pick}
			items={[
				{ id: 'counted', label: 'Counted', colour: 'var(--accent)' },
				...(anyAgent ? [{ id: 'agent', label: 'Agent runtime', colour: 'var(--hatch-fill)' }] : [])
			]}
		/>
		{#if !anyAgent}<span>Agent runtime not reported</span>{/if}
		<span class="peak">Top and bottom: {duration(max)}</span>
	</div>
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
				<g data-grow="wipe" {@attach intro}>
					<g data-mark data-dim={anyAgent && pick.dims('counted') ? '' : undefined}>
						<path d={area(up)} fill="url(#{uid}-g)" />
						<path class="up" d={up} />
					</g>
					{#if anyAgent}
						<g data-mark data-dim={pick.dims('agent') ? '' : undefined}>
							<path d={area(down)} fill="url(#{uid}-h)" />
							<path class="down" d={down} />
						</g>
					{/if}
				</g>
				<line class="base" x1="0" x2={width} y1={mid} y2={mid} />
				{#if picked && cursor}
					<g transition:softFade>
						<line class="cursor pxc-glide" y1="0" y2={height} style:transform="translate({cursor.x}px, 0)" />
						<circle r="4" class="dot pxc-glide" style:transform="translate({cursor.x}px, {cursor.y}px)" />
					</g>
				{/if}
			</svg>
		{/if}
		<div class="ticks" aria-hidden="true">
			{#each columns as c, i (c.id)}
				{#if c.tick}<span style:left="{x(i)}px">{c.tick}</span>{/if}
			{/each}
		</div>
	</div>
	<Readout idle text={picked ? say(picked) : ''} />
	<p class="pxc-sr" aria-live="polite">{picked && !pointer ? say(picked) : ''}</p>
</ChartFrame>

<style>
	.legend {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 6px 16px;
		margin: 0 0 var(--s-3);
		color: var(--muted);
		font-size: var(--text-xs);
	}
	.legend :global(.pxc-legend) {
		margin-top: 0;
		font-size: inherit;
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
