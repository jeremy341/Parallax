<script lang="ts" module>
	export interface ChangeRow {
		key: string;
		label: string;
		href?: string;
		now: number;
		before: number;
	}
</script>

<script lang="ts">
	// What went up and what went down: each project's earlier and later time as two dots on one scale, joined.
	import ChartFrame from './ChartFrame.svelte';
	import { duration } from '$lib/data/format';
	import { minuteChange } from '$lib/data/trends';

	interface Props {
		title: string;
		rows: ChangeRow[];
		/** The two periods in words, e.g. "Dec 24 to Dec 30". */
		now: string;
		before: string;
		/** The later period ends today, which isn't over. */
		partial?: boolean;
		more?: number;
	}
	let { title, rows, now, before, partial = false, more = 0 }: Props = $props();

	const most = $derived(Math.max(1, ...rows.flatMap((r) => [r.now, r.before])));
	const at = (s: number) => `${(s / most) * 100}%`;
	const changed = (r: ChangeRow) => {
		const d = minuteChange(r.now, r.before);
		return d === 0 ? 'no change' : `${d > 0 ? '+' : '−'}${duration(Math.abs(d))}`;
	};
	const table = $derived({
		caption: `${title}: ${now} against ${before}`,
		columns: ['Project', before, now, 'Change'],
		rows: rows.map((r) => [r.label, duration(r.before), duration(r.now), changed(r)])
	});
</script>

<ChartFrame
	{title}
	heading={2}
	meta={[`${now} against ${before}${partial ? '. Today isn’t over.' : ''}`]}
	notes={['Counted time per project in two periods of the same length.', 'The hollow dot is the earlier period and the filled dot the later one. All rows share one scale.', ...(more ? [`${more} smaller ${more === 1 ? 'project is' : 'projects are'} left out.`] : [])]}
	{table}
>
	<ul aria-label={title}>
		{#each rows as row (row.key)}
			<li>
				<p class="top">
					<span class="name">
						{#if row.href}<a href={row.href}>{row.label}</a>{:else}{row.label}{/if}
					</span>
					<b class="num">{changed(row)}</b>
				</p>
				<div class="track" aria-hidden="true">
					<i class="join" class:down={row.now < row.before} style:left={at(Math.min(row.now, row.before))} style:width={at(Math.abs(row.now - row.before))}></i>
					<i class="dot before" style:left={at(row.before)}></i>
					<i class="dot now" style:left={at(row.now)}></i>
				</div>
				<p class="figures num"><span class="sr-only">Earlier </span>{duration(row.before)} <span aria-hidden="true">→</span><span class="sr-only">, later </span> {duration(row.now)}</p>
			</li>
		{/each}
	</ul>
	<ul class="pxc-legend" aria-label="Dots">
		<li><span class="item"><i class="key before" aria-hidden="true"></i>{before}</span></li>
		<li><span class="item"><i class="key now" aria-hidden="true"></i>{now}</span></li>
	</ul>
</ChartFrame>

<style>
	ul:not(.pxc-legend) { display: grid; gap: var(--s-3); margin: 0; padding: 0; list-style: none; }
	.top { display: flex; align-items: baseline; justify-content: space-between; gap: var(--s-3); }
	.name { min-width: 0; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	b { flex: none; font-weight: 600; }
	.track { position: relative; height: 16px; margin: 2px 6px 0; }
	.track::before { content: ''; position: absolute; inset: 7px 0 auto; height: 2px; border-radius: 1px; background: var(--track); }
	.join { position: absolute; top: 6px; height: 4px; background: var(--accent); }
	.join.down { background: var(--gap); }
	.dot { position: absolute; top: 2px; width: 12px; height: 12px; margin-left: -6px; border-radius: 50%; }
	.dot.before, .key.before { border: 2px solid var(--muted); background: var(--surface); }
	.dot.now, .key.now { background: var(--accent); }
	.key { width: 10px; height: 10px; border-radius: 50%; }
	.figures { color: var(--muted); font-size: 11px; line-height: 15px; }
	@media (forced-colors: active) {
		.join, .dot.now, .key.now { background: CanvasText; }
		.dot.before, .key.before { border-color: CanvasText; }
	}
</style>
