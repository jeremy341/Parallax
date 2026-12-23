<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import Tip from './Tip.svelte';
	import { duration, exactDuration } from '$lib/data/format';
	import { mergeHours } from '$lib/data/analytics';

	interface Props {
		/** Counted seconds: 7 rows (Monday first) by 24 hours of the day, summed over the range. */
		grid: number[][];
		rangeLabel: string;
		/** How many days of each weekday are in the range, to say "x per Monday on average". Optional. */
		title?: string;
	}
	let { grid, rangeLabel, title = 'When you work' }: Props = $props();

	const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
	const DAY_LONG = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
	const LABEL_W = 40;
	const MIN_CELL = 16; // px: below this, two hours share a column
	let width = $state(720);

	const step = $derived((width - LABEL_W) / 24 < MIN_CELL ? 2 : 1);
	const cols = $derived(24 / step);
	const data = $derived(step === 1 ? grid : mergeHours(grid, step));
	// Columns share the whole width; rows stop growing so the chart stays short.
	const colW = $derived(Math.max(MIN_CELL, (width - LABEL_W) / cols));
	const cell = $derived(Math.min(30, colW));
	const gap = 2;
	const max = $derived(Math.max(0, ...data.flat()));
	const total = $derived(data.flat().reduce((s, v) => s + v, 0));
	const H = $derived(7 * cell + 24);

	const hh = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
	const span = (c: number) => `${hh(c * step)}–${hh(c * step + step)}`;

	/** Accent, from the empty colour (nothing counted) to full accent (the busiest cell). */
	function fill(v: number) {
		if (v <= 0 || max <= 0) return 'var(--pxc-track)';
		const t = Math.round(18 + 82 * Math.sqrt(v / max));
		return `color-mix(in oklab, var(--pxc-counted) ${t}%, var(--pxc-track))`;
	}

	let active = $state<{ r: number; c: number } | null>(null);
	let pointer = $state(false);
	const read = (r: number, c: number) =>
		data[r][c] > 0
			? `${DAY_LONG[r]} ${span(c)}: ${exactDuration(data[r][c])} counted in total over ${rangeLabel.toLowerCase()}.`
			: `${DAY_LONG[r]} ${span(c)}: no counted time.`;

	function onKey(e: KeyboardEvent) {
		const at = active ?? { r: 0, c: Math.min(cols - 1, Math.floor(9 / step)) };
		let { r, c } = at;
		if (e.key === 'ArrowLeft') c--;
		else if (e.key === 'ArrowRight') c++;
		else if (e.key === 'ArrowUp') r--;
		else if (e.key === 'ArrowDown') r++;
		else if (e.key === 'Home') c = 0;
		else if (e.key === 'End') c = cols - 1;
		else if (e.key === 'Escape') return void (active = null);
		else return;
		e.preventDefault();
		active = { r: Math.min(6, Math.max(0, r)), c: Math.min(cols - 1, Math.max(0, c)) };
		pointer = false;
	}
	const tip = $derived(
		active && data[active.r]?.[active.c] !== undefined
			? {
					x: Math.max(90, Math.min(width - 90, LABEL_W + active.c * colW + colW / 2)),
					y: 20 + active.r * cell,
					name: `${DAY_LONG[active.r]} ${span(active.c)}`,
					counted: data[active.r][active.c] > 0 ? duration(data[active.r][active.c]) : 'none'
				}
			: undefined
	);
	const hourTicks = $derived(Array.from({ length: cols }, (_, c) => c).filter((c) => (step === 1 ? c % 3 === 0 : c % 2 === 0)));

	const table = $derived({
		caption: `${title}, ${rangeLabel}`,
		columns: ['Weekday', ...Array.from({ length: cols }, (_, c) => span(c))],
		rows: data.map((row, r) => [DAY_LONG[r], ...row.map((v) => (v > 0 ? duration(v) : '–'))])
	});
</script>

<ChartFrame
	{title}
	meta={[rangeLabel]}
	notes={[
		'Each square is counted time, summed over the range. Darker means more.',
		'Hours are in your local time.',
		...(step === 2 ? ['Each column is two hours, so the squares stay readable.'] : []),
		'Hover a square, or focus the chart and use the arrow keys, to read it.'
	]}
	{table}
>
	<div bind:clientWidth={width}>
		{#if total === 0}
			<p class="pxc-readout">No counted time in this range with these filters.</p>
		{:else}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
			<div
				class="pxc-plot wrap"
				role="group"
				tabindex="0"
				aria-label="{title}: counted time by weekday and hour. Use the arrow keys to read each cell."
				onkeydown={onKey}
				onblur={() => !pointer && (active = null)}
			>
				<svg class="pxc-grid" viewBox="0 0 {width} {H}" height={H} aria-hidden="true" onpointerleave={() => ((active = null), (pointer = false))}>
					{#each hourTicks as c (c)}
						<text x={LABEL_W + c * colW} y="11">{hh(c * step)}</text>
					{/each}
					{#each data as row, r (r)}
						<text x={LABEL_W - 8} y={20 + r * cell + cell / 2 + 4} text-anchor="end">{DAYS[r]}</text>
						{#each row as v, c (c)}
							<rect
								data-mark
								data-dim={active && (active.r !== r || active.c !== c) ? '' : undefined}
								x={LABEL_W + c * colW + gap / 2}
								y={20 + r * cell + gap / 2}
								width={colW - gap}
								height={cell - gap}
								rx="5"
								fill={fill(v)}
								stroke={active?.r === r && active?.c === c ? 'var(--pxc-ink)' : 'none'}
								stroke-width="2"
								role="presentation"
								onpointerenter={() => ((active = { r, c }), (pointer = true))}
							/>
						{/each}
					{/each}
				</svg>
				<Tip at={tip}>
					{#snippet children(t)}
						<b>{t.name}</b>
						<div class="row"><span>Counted</span><strong>{t.counted}</strong></div>
					{/snippet}
				</Tip>
				<p class="pxc-sr" aria-live="polite">{active && !pointer ? read(active.r, active.c) : ''}</p>
			</div>
			<div class="key" aria-hidden="true">
				<span>Less</span>
				<i style:background={fill(0)}></i>
				{#each [0.12, 0.35, 0.65, 1] as f (f)}<i style:background={fill(max * f)}></i>{/each}
				<span>More, up to {duration(max)} in one cell</span>
			</div>
		{/if}
	</div>
</ChartFrame>

<style>
	.wrap {
		position: relative;
	}
	.key {
		display: flex;
		align-items: center;
		gap: 0.3rem;
		margin-top: 0.6rem;
		color: var(--pxc-dim);
		font-size: 12px;
	}
	.key i {
		width: 14px;
		height: 14px;
		border-radius: 5px;
	}
	.key span:last-child {
		margin-left: 0.3rem;
	}
</style>
