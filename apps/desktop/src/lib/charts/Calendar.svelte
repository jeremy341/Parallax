<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import Tip from './Tip.svelte';
	import { duration, exactDuration, longDate } from '$lib/data/format';
	import { fromIso, shiftIso } from '$lib/data/analytics';

	interface Props {
		/** Counted seconds per date. Dates missing from the map had nothing counted. */
		seconds: Map<string, number>;
		/** The newest date shown (today). */
		end: string;
		title?: string;
		/** The first date with history. Earlier squares are drawn empty, not as days with nothing counted. */
		since?: string;
	}
	let { seconds, end, since = '', title }: Props = $props();

	const withYear = (d: string) => fromIso(d).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
	const LABEL_W = 30;
	const GAP = 3;
	let width = $state(720);

	// Sunday-first weeks, from the month the history starts in and at most a year back. Where the cells would get under
	// 11 px, only the newest weeks are shown.
	const lastSunday = $derived(shiftIso(end, -fromIso(end).getDay()));
	const tracked = $derived.by(() => {
		if (!since) return 53;
		const month = `${since.slice(0, 7)}-01`;
		const sunday = shiftIso(month, -fromIso(month).getDay());
		return Math.min(53, Math.max(1, Math.round((fromIso(lastSunday).getTime() - fromIso(sunday).getTime()) / (7 * 86_400_000)) + 1));
	});
	const fits = $derived(Math.max(8, Math.floor((width - LABEL_W) / 14)));
	const maxWeeks = $derived(Math.min(tracked, fits));
	// A few weeks get larger squares than a year of them.
	const cell = $derived(Math.max(4, Math.min(maxWeeks <= 26 ? 24 : 18, Math.floor((width - LABEL_W) / maxWeeks) - GAP)));
	const heading = $derived(
		title ?? (tracked < 53 ? `Counted time per day since ${fromIso(since).toLocaleDateString('en-US', { month: 'long' })}` : 'Counted time per day, last 12 months')
	);
	const firstSunday = $derived(shiftIso(lastSunday, -7 * (maxWeeks - 1)));
	const weeks = $derived(Array.from({ length: maxWeeks }, (_, w) => shiftIso(firstSunday, w * 7)));
	const max = $derived(Math.max(1, ...[...seconds.entries()].filter(([d]) => d >= firstSunday && d <= end).map(([, v]) => v)));
	const H = $derived(7 * (cell + GAP) + 22);
	const DAY = ['', 'Mon', '', 'Wed', '', 'Fri', ''];

	function fill(v: number) {
		if (v <= 0) return 'var(--pxc-track)';
		return `color-mix(in oklab, var(--pxc-counted) ${Math.round(20 + 80 * Math.sqrt(v / max))}%, var(--pxc-track))`;
	}
	const dateAt = (w: number, r: number) => shiftIso(weeks[w], r);

	let active = $state<{ w: number; r: number } | null>(null);
	let pointer = $state(false);
	const activeDate = $derived(active ? dateAt(active.w, active.r) : undefined);
	const inRange = (d: string) => d >= firstSunday && d <= end;
	const tip = $derived(
		active && activeDate
			? {
					x: Math.max(80, Math.min(width - 80, LABEL_W + active.w * (cell + GAP) + cell / 2)),
					y: 18 + active.r * (cell + GAP),
					name: longDate(activeDate),
					counted: activeDate < since ? 'no history' : (seconds.get(activeDate) ?? 0) > 0 ? duration(seconds.get(activeDate)!) : 'none'
				}
			: undefined
	);
	const read = (d: string) =>
		d < since ? `${longDate(d)}: before your history starts.` : `${longDate(d)}: ${(seconds.get(d) ?? 0) > 0 ? exactDuration(seconds.get(d)!) : 'nothing'} counted.`;

	function onKey(e: KeyboardEvent) {
		const lastW = weeks.length - 1;
		let { w, r } = active ?? { w: lastW, r: fromIso(end).getDay() };
		if (e.key === 'ArrowLeft') w--;
		else if (e.key === 'ArrowRight') w++;
		else if (e.key === 'ArrowUp') r--;
		else if (e.key === 'ArrowDown') r++;
		else if (e.key === 'Home') w = 0;
		else if (e.key === 'End') (w = lastW), (r = fromIso(end).getDay());
		else if (e.key === 'Escape') return void (active = null);
		else return;
		e.preventDefault();
		w = Math.min(lastW, Math.max(0, w));
		r = Math.min(6, Math.max(0, r));
		if (dateAt(w, r) > end) r = fromIso(end).getDay();
		active = { w, r };
		pointer = false;
	}
	const months = $derived(
		weeks.flatMap((s, w) => {
			const d = fromIso(shiftIso(s, 3));
			const prev = w > 0 ? fromIso(shiftIso(weeks[w - 1], 3)) : undefined;
			// A first month with only a week or two on screen gets no label: it would run into the next one.
			if (!prev && fromIso(shiftIso(s, 17)).getMonth() !== d.getMonth()) return [];
			return !prev || prev.getMonth() !== d.getMonth() ? [{ w, name: d.toLocaleDateString('en-US', { month: 'short' }) }] : [];
		})
	);
	const table = $derived({
		caption: heading,
		columns: ['Date', 'Counted'],
		rows: weeks.flatMap((s) => Array.from({ length: 7 }, (_, r) => shiftIso(s, r))).filter((d) => d <= end && (seconds.get(d) ?? 0) > 0).map((d) => [d, exactDuration(seconds.get(d)!)])
	});
</script>

<ChartFrame
	title={heading}
	meta={[`${withYear(firstSunday)} to ${withYear(end)}`]}
	notes={[
		'Each square is the counted time of one day. Darker means more.',
		'Weeks start on Sunday. The calendar follows the filters, not the date range.',
		...(maxWeeks < tracked ? ['Only the newest weeks are shown so the squares stay readable.'] : []),
		'Hover a square, or focus the chart and use the arrow keys, to read one day.'
	]}
	{table}
>
	<div bind:clientWidth={width}>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div class="pxc-plot rel" role="group" tabindex="0" aria-label="{heading}. Use the arrow keys to read each day." onkeydown={onKey} onblur={() => !pointer && (active = null)}>
			<svg class="pxc-grid" viewBox="0 0 {width} {H}" height={H} aria-hidden="true" onpointerleave={() => ((active = null), (pointer = false))}>
				{#each months as m (m.w)}<text x={LABEL_W + m.w * (cell + GAP)} y="10">{m.name}</text>{/each}
				{#each DAY as name, r (r)}{#if name}<text x={LABEL_W - 6} y={22 + r * (cell + GAP) + cell / 2 + 4} text-anchor="end">{name}</text>{/if}{/each}
				{#each weeks as _, w (w)}
					{#each { length: 7 } as __, r (r)}
						{@const d = dateAt(w, r)}
						{#if inRange(d)}
							<rect
								data-mark
								data-dim={activeDate && activeDate !== d ? '' : undefined}
								x={LABEL_W + w * (cell + GAP)}
								y={18 + r * (cell + GAP)}
								width={cell}
								height={cell}
								rx="0"
								fill={d < since ? 'transparent' : fill(seconds.get(d) ?? 0)}
								stroke={activeDate === d ? 'var(--pxc-ink)' : d < since ? 'var(--pxc-line)' : 'none'}
								stroke-width={activeDate === d ? 2 : 1}
								role="presentation"
								onpointerenter={() => ((active = { w, r }), (pointer = true))}
							/>
						{/if}
					{/each}
				{/each}
			</svg>
			<Tip at={tip}>
				{#snippet children(t)}
					<b>{t.name}</b>
					<div class="row"><span>Counted</span><strong>{t.counted}</strong></div>
				{/snippet}
			</Tip>
			<p class="pxc-sr" aria-live="polite">{activeDate && !pointer ? read(activeDate) : ''}</p>
		</div>
		<div class="key" aria-hidden="true">
			<span>Less</span><i style:background={fill(0)}></i>{#each [0.12, 0.35, 0.65, 1] as f (f)}<i style:background={fill(max * f)}></i>{/each}<span>More, up to {duration(max)} in a day</span>
		</div>
	</div>
</ChartFrame>

<style>
	.rel {
		position: relative;
	}
	.key {
		display: flex;
		align-items: center;
		gap: 0.3rem;
		margin-top: 0.5rem;
		color: var(--pxc-dim);
		font-size: 12px;
	}
	.key i {
		width: 12px;
		height: 12px;
		border-radius: 0;
	}
	.key span:last-child {
		margin-left: 0.3rem;
	}
</style>
