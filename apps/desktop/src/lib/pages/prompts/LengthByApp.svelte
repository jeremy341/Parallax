<script lang="ts">
	// How long a prompt is in each app: a stem per app to its average, on one scale, with the average of them all marked
	// across. Every number is written, so the colours only say which app.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { intro, stagger } from '$lib/charts/motion';

	interface Props {
		rows: { name: string; prompts: number; words: number; average: number; colour: string }[];
		/** Words per prompt over every app. */
		overall: number;
		/** Apps that sent prompts but no word counts. */
		missing: string[];
		rangeLabel: string;
	}
	let { rows, overall, missing, rangeLabel }: Props = $props();

	const most = $derived(Math.max(1, overall, ...rows.map((r) => r.average)));
	const at = (value: number) => (value / most) * 100;
	const words = (n: number) => Math.round(n).toLocaleString('en-US');

	const table = $derived({
		caption: `Words per prompt by app, ${rangeLabel}`,
		columns: ['App', 'Words per prompt', 'Prompts', 'Words'],
		rows: rows.map((r) => [r.name, words(r.average), r.prompts.toLocaleString('en-US'), words(r.words)])
	});
</script>

<ChartFrame
	title="How long a prompt is"
	heading={2}
	meta={['Average words per prompt']}
	notes={[
		'Each line reaches the average number of words in the prompts one app reported.',
		'The dashed mark is the average over every prompt in the range.',
		'One long pasted text raises an average a lot.'
	]}
	{table}
>
	<ul {@attach intro}>
		{#each rows as r, i (r.name)}
			<li>
				<p class="head">
					<span class="name">{r.name}</span>
					<span class="num value">{words(r.average)} <small>{words(r.average) === '1' ? 'word' : 'words'}</small></span>
				</p>
				<div class="track" aria-hidden="true">
					<i class="stem" data-grow="right" style:width="{at(r.average)}%" style:--c={r.colour} style:--d={stagger(i, rows.length)}></i>
					<i class="dot" style:left="{at(r.average)}%" style:--c={r.colour}></i>
					<i class="overall" style:left="{at(overall)}%"></i>
				</div>
				<p class="from num">{r.prompts.toLocaleString('en-US')} {r.prompts === 1 ? 'prompt' : 'prompts'}</p>
			</li>
		{/each}
	</ul>
	<p class="key"><i aria-hidden="true"></i>All apps together: <b class="num">{words(overall)} words</b></p>
	{#if missing.length}<p class="key">No word counts from {missing.join(', ')}.</p>{/if}
</ChartFrame>

<style>
	ul { display: grid; gap: var(--s-3); margin: 0; padding: 0; list-style: none; }
	p { margin: 0; }
	.head { display: flex; justify-content: space-between; align-items: baseline; gap: var(--s-3); }
	.name { min-width: 0; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	.value { font-weight: 600; white-space: nowrap; }
	small { color: var(--muted); font-size: 11px; font-weight: 400; }
	.track { position: relative; height: 14px; margin: 2px 5px; }
	.track i { position: absolute; top: 50%; display: block; }
	.stem { left: 0; height: 3px; margin-top: -1.5px; border-radius: 2px; background: var(--c); }
	.dot { width: 11px; height: 11px; margin: -5.5px 0 0 -5.5px; border-radius: 50%; background: var(--c); }
	.overall { width: 0; height: 18px; margin-top: -9px; border-left: 1.5px dashed var(--muted); }
	.from { color: var(--muted); font-size: 11px; line-height: 15px; }
	.key { display: flex; align-items: center; gap: 6px; margin-top: var(--s-4); color: var(--muted); font-size: var(--text-xs); }
	.key + .key { margin-top: var(--s-1); }
	.key i { width: 0; height: 12px; border-left: 1.5px dashed var(--muted); }
	.key b { color: var(--ink); font-weight: 600; }
	@media (forced-colors: active) {
		.stem, .dot { background: CanvasText; }
	}
</style>
