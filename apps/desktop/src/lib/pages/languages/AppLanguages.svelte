<script lang="ts">
	// Which language went with which app: a row per app, a column per language, and where they meet a dot in the
	// language's colour whose area is the time, with the time written under it. It is a real table, so it reads as one.
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import { appLanguages } from '$lib/data/breakdown';
	import { duration, unreported } from '$lib/data/format';
	import { OTHER_COLOUR } from '$lib/data/analytics';
	import { colourOf } from '$lib/data/parts';
	import type { Entry } from '$lib/data/types';

	let { entries, rangeLabel }: { entries: Entry[]; rangeLabel: string } = $props();

	const DOT = 36; // the largest dot, px
	const data = $derived(appLanguages(entries, 5, 6));
	const named = (id: string) => (id === ' rest' ? 'Other' : unreported(id));
	const columns = $derived(data.columns.map((c) => ({ ...c, label: named(c.id), colour: c.id === ' rest' ? OTHER_COLOUR : colourOf('language', c.id, c.id) })));
	const rows = $derived(data.rows.map((r) => ({ ...r, label: named(r.id), colour: r.id === ' rest' ? OTHER_COLOUR : colourOf('editor', r.id, r.id) })));
	// Area, not width, follows the time; anything at all is still seen.
	const size = (seconds: number) => Math.max(5, Math.sqrt(seconds / data.most) * DOT);

	let over = $state<number | null>(null);
</script>

<ChartFrame title="Which language, in which app" heading={2} meta={[rangeLabel]} notes={['Where a row and a column meet is the counted time in that app and that language. A bigger dot is more time.']}>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -- it scrolls sideways in a narrow window, so the keyboard has to reach it -->
	<div class="scroll" role="region" aria-label="Counted time by app and language" tabindex="0" onpointerleave={() => (over = null)}>
		<table>
			<caption class="sr-only">Counted time by app or editor and language, {rangeLabel}</caption>
			<thead>
				<tr>
					<th scope="col"><span class="sr-only">App or editor</span></th>
					{#each columns as c, i (c.id)}
						<th scope="col" data-over={over === i ? '' : undefined} onpointerenter={() => (over = i)} title={c.label}><i class="swatch" style:background={c.colour} aria-hidden="true"></i>{c.label}</th>
					{/each}
					<th scope="col" class="all">All</th>
				</tr>
			</thead>
			<tbody>
				{#each rows as r, y (r.id)}
					<tr>
						<th scope="row"><i class="swatch" style:background={r.colour} aria-hidden="true"></i>{r.label}</th>
						{#each columns as c, x (c.id)}
							{@const seconds = data.cells[y][x]}
							<td data-over={over === x ? '' : undefined} onpointerenter={() => (over = x)}>
								{#if seconds > 0}
									<span class="well" aria-hidden="true"><i style:width="{size(seconds)}px" style:height="{size(seconds)}px" style:background={c.colour}></i></span>
									<span class="num">{duration(seconds)}</span>
								{:else}
									<span class="well" aria-hidden="true"><i class="none"></i></span>
									<span class="sr-only">none</span>
								{/if}
							</td>
						{/each}
						<td class="all num">{duration(r.seconds)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</ChartFrame>

<style>
	.scroll { overflow-x: auto; border-radius: var(--r-block); container-type: inline-size; }
	table { width: 100%; min-width: 520px; border-collapse: collapse; table-layout: fixed; font-variant-numeric: tabular-nums; }
	th:first-child { width: 116px; }
	th.all { width: 68px; }
	th { font-size: 11px; font-weight: 500; line-height: 15px; }
	thead th { overflow: hidden; padding: 0 2px var(--s-2); color: var(--muted); text-overflow: ellipsis; vertical-align: bottom; }
	thead th .swatch { margin-right: 5px; }
	tbody th { padding: 0 var(--s-2) 0 0; font-size: var(--text-xs); text-align: left; overflow-wrap: anywhere; }
	tbody th .swatch { margin-right: 7px; }
	tbody tr { border-top: 1px solid var(--line); }
	td { padding: 6px 2px; text-align: center; font-size: 11px; line-height: 14px; vertical-align: middle; }
	.well { display: flex; height: 38px; align-items: center; justify-content: center; }
	.well i { display: block; border-radius: 50%; }
	.well .none { width: 3px; height: 3px; background: var(--faint); }
	td > .num:not(.all) { display: block; min-height: 14px; }
	.all { color: var(--ink); font-size: var(--text-xs); font-weight: 600; text-align: right; }
	th.all { color: var(--muted); font-size: 11px; font-weight: 500; }
	tbody tr:hover, [data-over] { background: var(--hover); }
	/* In a narrow card the swatch goes over its name, so the columns still hold a whole word. */
	@container (max-width: 640px) {
		th:first-child { width: 92px; }
		th.all { width: 52px; }
		thead th { padding-inline: 0; font-size: 10px; }
		thead th .swatch { display: block; margin: 0 auto 3px; }
		tbody th { font-size: 11px; }
	}
	@media (forced-colors: active) {
		.well i { border: 1px solid CanvasText; background: CanvasText !important; }
	}
</style>
