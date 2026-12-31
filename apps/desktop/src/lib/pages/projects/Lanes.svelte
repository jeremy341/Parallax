<script lang="ts">
	// When each project got its time: a lane per project and a square per day (or week) of the range, deeper where more
	// was counted. Every lane is named and totalled; a square is read by pointing at it or with the arrow keys.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { shortNames, type Lanes } from '$lib/data/breakdown';
	import { duration, longDate, projectName, shortDate } from '$lib/data/format';

	interface Props {
		data: Lanes;
		weekly: boolean;
		rangeLabel: string;
		/** A project's own page. */
		href: (name: string) => string;
	}
	let { data, weekly, rangeLabel, href }: Props = $props();

	const count = $derived(data.columns.length);
	// Without the owner where that still tells the projects apart; the whole name is the link's title and in the table.
	const names = $derived(shortNames(data.lanes.map((l) => l.name)).map(projectName));
	// A faint square still says "something": the root keeps short days from vanishing beside a long one.
	const fill = (seconds: number) => (seconds > 0 ? `color-mix(in oklab, var(--accent) ${Math.round(28 + 72 * Math.sqrt(seconds / data.most))}%, var(--track))` : 'var(--track)');
	const when = (i: number) => {
		const c = data.columns[i];
		return weekly ? `Week of ${shortDate(c.date)}${c.days < 7 ? `, ${c.days} of 7 days in range` : ''}` : longDate(c.date);
	};
	const said = (row: number, column: number) => {
		const lane = data.lanes[row];
		const seconds = lane.values[column];
		return `${projectName(lane.name)} · ${when(column)} · ${seconds > 0 ? duration(seconds) : 'nothing'}`;
	};

	let at = $state<{ row: number; column: number } | null>(null);
	let pointer = $state(false);
	// New data (a filter, a refresh) can have fewer lanes or columns than the square being read.
	const read = $derived(at && at.row < data.lanes.length && at.column < count ? at : null);

	function point(row: number, column: number) {
		at = { row, column };
		pointer = true;
	}
	function onKey(e: KeyboardEvent) {
		if (e.target !== e.currentTarget) return; // a project's link has its own keys
		if (e.key === 'Escape') return void (at = null);
		let { row, column } = read ?? { row: 0, column: count - 1 };
		if (e.key === 'ArrowLeft') column--;
		else if (e.key === 'ArrowRight') column++;
		else if (e.key === 'ArrowUp') row--;
		else if (e.key === 'ArrowDown') row++;
		else if (e.key === 'Home') column = 0;
		else if (e.key === 'End') column = count - 1;
		else return;
		e.preventDefault();
		at = { row: Math.max(0, Math.min(data.lanes.length - 1, row)), column: Math.max(0, Math.min(count - 1, column)) };
		pointer = false;
	}

	const table = $derived({
		caption: `Counted time per ${weekly ? 'week' : 'day'} by project, ${rangeLabel}`,
		columns: [weekly ? 'Week starting' : 'Date', ...data.lanes.map((l) => projectName(l.name))],
		rows: data.columns.map((c, i) => [shortDate(c.date), ...data.lanes.map((l) => (l.values[i] > 0 ? duration(l.values[i]) : '–'))])
	});
</script>

<ChartFrame
	title={weekly ? 'When, week by week' : 'When, day by day'}
	heading={2}
	meta={[rangeLabel]}
	notes={[`A row per project and a square per ${weekly ? 'week' : 'day'}. A deeper square means more counted time.`, 'Point at a square, or focus the chart and use the arrow keys, to read it.']}
	{table}
>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
	<div
		class="pxc-plot"
		role="group"
		tabindex="0"
		aria-label="When each project got time. Use the arrow keys to read each square."
		onkeydown={onKey}
		onblur={() => !pointer && (at = null)}
		onpointerleave={() => ((at = null), (pointer = false))}
	>
		<ul>
			{#each data.lanes as lane, row (lane.name)}
				<li data-on={read?.row === row ? '' : undefined}>
					<span class="name">
						{#if lane.name}<a href={href(lane.name)} title={lane.name}>{names[row]}</a>{:else}{names[row]}{/if}
					</span>
					<span class="cells" style:--n={count} aria-hidden="true">
						{#each lane.values as seconds, column (column)}
							<i style:background={fill(seconds)} data-some={seconds > 0 ? '' : undefined} data-at={read?.row === row && read.column === column ? '' : undefined} onpointerenter={() => point(row, column)} role="presentation"></i>
						{/each}
					</span>
					<b class="num">{duration(lane.total)}</b>
				</li>
			{/each}
		</ul>
		<div class="axis" aria-hidden="true">
			<span>{shortDate(data.columns[0].date)}</span>
			{#if count > 6}<span>{shortDate(data.columns[Math.floor(count / 2)].date)}</span>{/if}
			<span>{shortDate(data.columns[count - 1].date)}</span>
		</div>
		<p class="pxc-sr" aria-live="polite">{read && !pointer ? said(read.row, read.column) : ''}</p>
	</div>
	<p class="reading" aria-hidden="true">{read ? said(read.row, read.column) : data.rest.projects ? `${data.rest.projects} more projects, ${duration(data.rest.seconds)}, are in the list below.` : ''}</p>
</ChartFrame>

<style>
	ul { display: grid; gap: 3px; margin: 0; padding: 0; list-style: none; }
	li, .axis { display: grid; grid-template-columns: minmax(84px, 150px) minmax(0, 1fr) 52px; align-items: center; gap: var(--s-3); }
	li { min-height: 24px; border-radius: var(--r-block); }
	li[data-on] { background: var(--hover); }
	.name { min-width: 0; overflow: hidden; font-size: var(--text-xs); font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	.cells { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); gap: 2px; height: 16px; }
	.cells i { display: block; min-width: 0; border-radius: 3px; }
	.cells i[data-at] { outline: 2px solid var(--ink); outline-offset: -1px; }
	b { font-size: var(--text-xs); font-weight: 600; text-align: right; white-space: nowrap; }
	.axis { margin-top: var(--s-2); color: var(--muted); font-size: 11px; line-height: 14px; }
	.axis span { grid-column: 2; grid-row: 1; justify-self: start; white-space: nowrap; }
	.axis span:last-child { justify-self: end; }
	.axis span:nth-child(2):not(:last-child) { justify-self: center; }
	.reading { min-height: 18px; margin-top: var(--s-2); color: var(--muted); font-size: var(--text-xs); }
	@media (forced-colors: active) {
		.cells i { border: 1px solid CanvasText; }
		.cells i[data-some] { background: CanvasText !important; }
	}
</style>
