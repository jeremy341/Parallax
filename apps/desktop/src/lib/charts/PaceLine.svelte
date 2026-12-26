<script lang="ts">
	// Today's counted time as a running total, against the running total of a usual same weekday.
	import { duration } from '$lib/data/format';
	import ChartFrame from './ChartFrame.svelte';
	import Legend from './Legend.svelte';
	import Readout from './Readout.svelte';
	import { intro, softFade } from './motion';
	import { Picking } from './picking.svelte';

	interface Props {
		title: string;
		/** Counted seconds in each of the 24 hours of today. */
		today: number[];
		/** Average counted seconds in each hour of the earlier same weekdays; undefined when there are none. */
		usual: number[] | undefined;
		usualName: string;
		/** The hour now running; hours after it have not happened. */
		nowHour: number;
		notes?: string[];
	}
	let { title, today, usual, usualName, nowHour, notes = [] }: Props = $props();

	const uid = $props.id();
	const H = 190;
	let width = $state(0);
	let selected = $state<number | null>(null);
	let pointer = $state(false);

	const running = (hours: number[]) => hours.reduce<number[]>((out, s) => [...out, (out.at(-1) ?? 0) + s], []);
	const now = $derived(Math.max(0, Math.min(23, Math.floor(nowHour))));
	const mine = $derived(running(today).slice(0, now + 1));
	const theirs = $derived(usual ? running(usual) : undefined);
	const top = $derived(Math.max(3600, mine.at(-1) ?? 0, theirs?.at(-1) ?? 0));
	/** A point sits at the end of its hour; every line starts at zero at midnight. */
	const x = (hours: number) => (hours / 24) * width;
	const y = (s: number) => H - (s / top) * (H - 8);
	const line = (values: number[]) => `M0 ${H}` + values.map((v, i) => `L${x(i + 1)} ${y(v)}`).join('');
	/** The two lines, told apart from the legend. */
	const pick = new Picking();
	// With no usual day there is one line, so nothing to set it apart from.
	const dimMine = $derived(theirs && pick.dims('mine') ? '' : undefined);
	// The cursor stays where it was while it fades out.
	let kept: number | undefined;
	const cursor = $derived.by(() => (kept = selected === null ? kept : x(selected + 1)));
	const clock = (h: number) => `${String(h).padStart(2, '0')}:00`;
	const say = (i: number) =>
		`By ${clock(i + 1)}: ${i <= now ? `today ${duration(mine[i])}` : 'today not yet'}${theirs ? `, a usual ${usualName} ${duration(theirs[i])}` : ''}.`;
	const table = $derived({
		caption: title,
		columns: ['By', 'Today', `Usual ${usualName}`],
		rows: today.map((_, i) => [clock(i + 1), i <= now ? duration(mine[i]) : 'Not yet', theirs ? duration(theirs[i]) : 'Not enough history'])
	});

	function onpointermove(e: PointerEvent) {
		const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
		selected = Math.max(0, Math.min(23, Math.floor(((e.clientX - box.left) / Math.max(1, box.width)) * 24)));
		pointer = true;
	}
	function onkeydown(e: KeyboardEvent) {
		const at = selected ?? now;
		const next =
			e.key === 'ArrowRight' ? Math.min(23, at + 1)
			: e.key === 'ArrowLeft' ? Math.max(0, at - 1)
			: e.key === 'Home' ? 0
			: e.key === 'End' ? 23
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
	{table}
	notes={[...notes, 'Counted time added up over the day. Point at the chart, or focus it and use the arrow keys, to read an hour.']}
>
	<div class="legend">
		<Legend
			label="Lines"
			{pick}
			items={[
				{ id: 'mine', label: 'Today', colour: 'var(--accent)', mark: 'line' },
				...(theirs ? [{ id: 'usual', label: `Usual ${usualName}`, colour: 'var(--neutral)', mark: 'dashed' as const }] : [])
			]}
		/>
		{#if !theirs}<span>Not enough history for a usual {usualName}</span>{/if}
		<span class="peak">Top: {duration(top)}</span>
	</div>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		class="pxc-plot"
		role="group"
		aria-label="{title}. Use the arrow keys to read each hour."
		tabindex="0"
		bind:clientWidth={width}
		{onpointermove}
		{onkeydown}
		onpointerleave={() => (selected = null)}
		onblur={() => !pointer && (selected = null)}
	>
		{#if width > 0}
			<svg viewBox="0 0 {width} {H}" style:height="{H}px" aria-hidden="true">
				<defs>
					<pattern id="{uid}-g" width="6" height="6" patternUnits="userSpaceOnUse">
						<path d="M0 0h3v3H0zM3 3h3v3H3z" fill="var(--accent)" fill-opacity="0.28" />
					</pattern>
				</defs>
				<line class="base" x1="0" x2={width} y1={H} y2={H} />
				<g data-grow="wipe" {@attach intro}>
					<path d="{line(mine)}L{x(mine.length)} {H}Z" fill="url(#{uid}-g)" data-mark data-dim={dimMine} />
					{#if theirs}<path class="usual" d={line(theirs)} data-mark data-dim={pick.dims('usual') ? '' : undefined} />{/if}
					<g data-mark data-dim={dimMine}>
						<path class="mine" d={line(mine)} />
						<rect class="dot" x={x(mine.length) - 5} y={y(mine.at(-1) ?? 0) - 5} width="10" height="10" />
					</g>
				</g>
				{#if selected !== null}
					<g transition:softFade><line class="cursor pxc-glide" y1="0" y2={H} style:transform="translate({cursor}px, 0)" /></g>
				{/if}
			</svg>
		{/if}
		<div class="ticks" aria-hidden="true">
			{#each [0, 6, 12, 18, 24] as h (h)}<span>{clock(h)}</span>{/each}
		</div>
	</div>
	<Readout idle text={selected === null ? '' : say(selected)} />
	<p class="pxc-sr" aria-live="polite">{selected !== null && !pointer ? say(selected) : ''}</p>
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
	path.mine,
	path.usual {
		fill: none;
		stroke-width: 2;
		stroke-linejoin: round;
	}
	path.mine {
		stroke: var(--accent);
		stroke-width: 3;
		stroke-linejoin: miter;
	}
	path.usual {
		stroke: var(--neutral);
		stroke-dasharray: 5 4;
	}
	.base {
		stroke: var(--line-strong);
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
		display: flex;
		justify-content: space-between;
		margin-top: 6px;
		color: var(--muted);
		font-size: var(--text-xs);
	}
</style>
