<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import Readout from './Readout.svelte';
	import { intro, softFade, stagger } from './motion';
	import { duration, exactDuration, kindInfo } from '$lib/data/format';
	import {
		activityDomain,
		activityTicks,
		LANES,
		momentAt,
		stretchAround,
		type Timeline
	} from '$lib/data/activity';

	interface Props {
		timeline: Timeline;
		/** Hours since the day began that "now" is, when known. Nothing after it has happened yet. */
		nowHour?: number;
		title?: string;
	}
	let { timeline, nowHour, title = 'Today, minute by minute' }: Props = $props();

	const M = { left: 8, right: 8, top: 6, axis: 24 };
	const LANE_H = 30;
	const LANE_GAP = 10;
	const LABEL_H = 15;
	let width = $state(720);
	let full = $state(false);
	let sel = $state<number | null>(null); // selected minute since the day began
	let pointer = $state(false);

	const dayMin = $derived(Math.round(timeline.clock.hours * 60));
	const [d0, d1] = $derived(
		activityDomain(
			[...timeline.counted, ...(timeline.agent ?? [])],
			timeline.clock.hours,
			full
		)
	);
	const plotW = $derived(Math.max(80, width - M.left - M.right));
	const x = (h: number) => M.left + ((h - d0) / (d1 - d0)) * plotW;
	const laneY = (i: number) => M.top + i * (LANE_H + LANE_GAP + LABEL_H) + LABEL_H;
	const H = $derived(M.top + LANES.length * (LANE_H + LANE_GAP + LABEL_H) - LANE_GAP + M.axis);
	const axisY = $derived(H - M.axis + 6);
	const ticks = $derived(activityTicks(d0, d1));
	const hasCounted = $derived(timeline.counted.length > 0);
	const uid = $props.id();
	/** Counted lanes are orange, deeper where an agent's work was part of it; agent runtime is hatched neutral. */
	const colourOf = (lane: string) =>
		lane === 'agent' ? `url(#${uid}-hatch)` : lane === 'assisted' ? 'var(--pxc-assisted)' : 'var(--pxc-counted)';

	const selHour = $derived(sel === null ? undefined : sel / 60);
	const moment = $derived(selHour === undefined ? undefined : momentAt(timeline, selHour));
	const stretch = $derived(selHour === undefined ? undefined : stretchAround(timeline, selHour));
	/** The stretches under the selected minute. Others step back, unless the minute is empty. */
	const under = (p: { start_h: number; end_h: number }) => selHour !== undefined && p.start_h <= selHour && selHour < p.end_h;
	const onStretch = $derived([...timeline.counted, ...(timeline.agent ?? [])].some(under));
	// The cursor stays where it was while it fades out.
	let kept: number | undefined;
	const cursor = $derived.by(() => (kept = selHour === undefined ? kept : x(selHour)));

	function hourOf(clientX: number, el: Element) {
		const box = el.getBoundingClientRect();
		const h = d0 + ((clientX - box.left - M.left) / plotW) * (d1 - d0);
		return Math.min(d1, Math.max(d0, h));
	}
	function onMove(e: PointerEvent) {
		sel = Math.min(dayMin - 1, Math.max(0, Math.floor(hourOf(e.clientX, e.currentTarget as Element) * 60)));
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		const first = Math.ceil(d0 * 60);
		const last = Math.min(dayMin - 1, Math.floor(d1 * 60));
		const start = sel ?? (nowHour !== undefined ? Math.floor(nowHour * 60) : Math.round(((d0 + d1) / 2) * 60));
		const jump = { ArrowLeft: -1, ArrowRight: 1, PageUp: -60, PageDown: 60 }[e.key];
		let next: number | undefined;
		if (jump !== undefined) next = start + (e.shiftKey && Math.abs(jump) === 1 ? jump * 15 : jump);
		else if (e.key === 'Home') next = first;
		else if (e.key === 'End') next = last;
		else if (e.key === 'Escape') return void ((sel = null), (pointer = false));
		if (next === undefined) return;
		e.preventDefault();
		sel = Math.min(last, Math.max(first, next));
		pointer = false;
	}

	const clock = (h: number, precise = false) => timeline.clock.label(h, precise);
	const mm = (m: number) => `${clock(m / 60)}`;
	const minutes = (h: number) => Math.max(1, Math.round(h * 60));

	/** The reading for the selected minute: what is counted, whether an agent ran, and the stretch it belongs to. */
	const reading = $derived.by(() => {
		if (!moment || sel === null) return '';
		const parts: string[] = [];
		const c = moment.counted;
		if (c) {
			const lane = LANES.find((l) => l.id === c.lane)!;
			parts.push(`${lane.label}, counted (${kindInfo(c.kind ?? 'other').label})`);
		} else parts.push('Nothing counted');
		parts.push(moment.agent === undefined ? 'agent runtime not reported' : moment.agent ? 'agent was running' : 'no agent running');
		const range = stretch ? `${clock(stretch.start_h)}–${clock(stretch.end_h)}, ${minutes(stretch.end_h - stretch.start_h)} min` : '';
		return `${mm(sel)}: ${parts.join('; ')}.${range ? ` This stays the same from ${range}.` : ''}`;
	});

	const table = $derived({
		caption: `${title}: every interval`,
		columns: ['Lane', 'From', 'To', 'Minutes', 'Kind'],
		rows: timeline.all.map((p) => [
			LANES.find((l) => l.id === p.lane)!.label,
			clock(p.start_h, true),
			clock(p.end_h, true),
			minutes(p.end_h - p.start_h),
			p.lane === 'agent' ? 'Not counted' : kindInfo(p.kind ?? 'other').label
		])
	});
</script>

<ChartFrame
	{title}
	notes={[
		`Local time${timeline.clock.timezone ? ` (${timeline.clock.timezone})` : ''}, minute by minute, ${full ? 'for the full day' : 'around counted work and agent runs'}.`,
		'Agent runtime runs on its own lane and is never added to counted time.',
		...(nowHour !== undefined ? [`Dashed line: data up to ${clock(nowHour)}.`] : []),
		'Hover, or focus the chart and use the arrow keys, to read a minute.'
	]}
	{table}
>
	{#snippet actions()}
		<div class="seg" role="group" aria-label="Time window">
			<button type="button" aria-pressed={!full} onclick={() => (full = false)}>Around work</button>
			<button type="button" aria-pressed={full} onclick={() => (full = true)}>Full day</button>
		</div>
	{/snippet}
	<div bind:clientWidth={width} class="wrap">
		<div
			class="pxc-plot"
			role="slider"
			tabindex="0"
			aria-label="{title}. Move through the day with the left and right arrow keys, one minute at a time; Shift for fifteen minutes, Page Up and Page Down for an hour."
			aria-orientation="horizontal"
			aria-valuemin={Math.ceil(d0 * 60)}
			aria-valuemax={Math.min(dayMin - 1, Math.floor(d1 * 60))}
			aria-valuenow={sel ?? undefined}
			aria-valuetext={sel === null ? 'No minute selected' : reading}
			onkeydown={onKey}
			onblur={() => !pointer && (sel = null)}
		>
			<svg viewBox="0 0 {width} {H}" height={H} aria-hidden="true" onpointermove={onMove} onpointerleave={() => ((sel = null), (pointer = false))}>
				<defs>
					<pattern id="{uid}-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
						<rect width="6" height="6" style="fill: var(--pxc-faint)" />
						<line x1="0" y1="0" x2="0" y2="6" stroke-width="2" style="stroke: var(--pxc-hatch)" />
					</pattern>
				</defs>
				<g {@attach intro}>
				{#each LANES as lane, i (lane.id)}
					{@const y = laneY(i)}
					<text x={M.left} y={y - 5} style="fill: var(--pxc-ink); font-size: 12px; font-weight: 500">{lane.label}</text>
					<text x={M.left + plotW} y={y - 5} text-anchor="end">{lane.counted ? 'counted' : 'not counted'}</text>
					<rect x={M.left} {y} width={plotW} height={LANE_H} rx="8" fill="var(--pxc-track)" />
					{#if lane.id === 'agent' && timeline.agent === undefined}
						<text x={M.left + plotW / 2} y={y + LANE_H / 2 + 4} text-anchor="middle">Not reported: the server did not say when the agent ran</text>
					{:else if lane.id !== 'agent' && !hasCounted}
						<text x={M.left + plotW / 2} y={y + LANE_H / 2 + 4} text-anchor="middle">No counted time yet</text>
					{:else}
						<g data-grow="wipe" style:--d={stagger(i, LANES.length)}>
							{#each lane.id === 'agent' ? (timeline.agent ?? []) : timeline.counted.filter((p) => p.lane === lane.id) as p, k (lane.id + k)}
								{#if p.end_h > d0 && p.start_h < d1}
									{@const a = Math.max(d0, p.start_h)}
									{@const b = Math.min(d1, p.end_h)}
									<rect
										data-mark
										data-dim={onStretch && !under(p) ? '' : undefined}
										x={x(a)}
										{y}
										width={Math.max(2, x(b) - x(a) - 1)}
										height={LANE_H}
										rx="5"
										fill={colourOf(lane.id)}
									/>
								{/if}
							{/each}
						</g>
					{/if}
				{/each}
				</g>

				{#each ticks as t (t)}
					<line x1={x(t)} x2={x(t)} y1={axisY - 6} y2={axisY - 2} stroke="var(--pxc-grid)" />
					<text x={x(t)} y={axisY + 10} text-anchor={t === d0 ? 'start' : t === d1 ? 'end' : 'middle'}>{clock(t)}</text>
				{/each}

				{#if nowHour !== undefined && nowHour > d0 && nowHour < d1}
					<line x1={x(nowHour)} x2={x(nowHour)} y1={laneY(0)} y2={axisY - 6} stroke="var(--pxc-dim)" stroke-dasharray="3 3" />
				{/if}

				{#if sel !== null}
					<g transition:softFade>
						<line class="pxc-glide" y1={laneY(0)} y2={axisY - 6} stroke="var(--pxc-ink)" stroke-width="1.5" style:transform="translate({cursor}px, 0)" />
					</g>
				{/if}
			</svg>
		</div>
	</div>
	<Readout idle live text={sel === null ? '' : reading} />
	<p class="pxc-sr">
		Counted {duration(timeline.counted_s)}.
		{timeline.agent_s === undefined ? 'Agent runtime not reported.' : `Agent runtime ${duration(timeline.agent_s)}, not added.`}
	</p>
</ChartFrame>

<style>
	.seg {
		display: inline-flex;
		gap: 2px;
		padding: 3px;
		border-radius: var(--r-control);
		background: var(--well);
		margin-right: var(--s-2);
	}
	.seg button {
		height: var(--control-h-sm);
		padding: 0 var(--s-3);
		border: 0;
		border-radius: 7px;
		background: none;
		color: var(--pxc-dim);
		font: inherit;
		font-size: var(--text-xs);
		font-weight: 500;
		cursor: pointer;
	}
	.seg button:hover {
		color: var(--pxc-ink);
	}
	.seg button[aria-pressed='true'] {
		background: var(--well-on);
		color: var(--pxc-ink);
		font-weight: 600;
	}
	.seg button:focus-visible {
		outline: 2px solid var(--pxc-focus);
		outline-offset: 2px;
	}
	.wrap,
	.pxc-plot {
		position: relative;
	}
</style>
