<script lang="ts">
	// A ranked list of one measure, in neutral grey: colour is kept for the split.
	import { duration, percentText } from '$lib/data/format';
	import type { SeriesRow } from './types';

	// `max` is what a full bar stands for, so that lists beside each other share a scale.
	let { rows, empty = '', share = false, max }: { rows: readonly SeriesRow[]; empty?: string; share?: boolean; max?: number } = $props();
	const most = $derived(max ?? Math.max(...rows.map((r) => r.value), 1));
	const total = $derived(rows.reduce((sum, r) => sum + r.value, 0) || 1);
</script>

{#if rows.length === 0}
	<p class="quiet">{empty}</p>
{:else}
	<ul class="series">
		{#each rows as r (r.key)}
			<li title={r.title}>
				<span class="name">
					{#if r.href}<a href={r.href}>{r.label}</a>{:else}{r.label}{/if}
					{#if r.note}<small>{r.note}</small>{/if}
				</span>
				<span class="series-track" aria-hidden="true"><i data-stripe={r.striped ? '' : undefined} style:width="{Math.min(100, (r.value / most) * 100)}%" style:background={r.colour}></i></span>
				<span class="value mono">{r.text ?? duration(r.value)}{#if share}<span class="sr-only">, {percentText((r.value / total) * 100)}</span>{/if}</span>
			</li>
		{/each}
	</ul>
{/if}

<style>
	ul { display: grid; margin: 0; padding: 0; list-style: none; }
	li { display: grid; grid-template-columns: minmax(80px, 160px) minmax(0, 1fr) 64px; align-items: center; gap: var(--s-3); min-height: 34px; border-top: 1px solid var(--line); }
	li:first-child { border-top: 0; }
	.name { min-width: 0; padding: 4px 0; font-weight: 500; line-height: 16px; overflow-wrap: anywhere; }
	a { text-decoration: none; }
	a:hover { text-decoration: underline; }
	small { display: block; color: var(--muted); font-size: 11px; line-height: 14px; font-weight: 400; }
	.series-track { display: block; height: 6px; overflow: hidden; border-radius: var(--r-bar); background: var(--track); }
	i { display: block; height: 100%; min-width: 2px; border-radius: var(--r-bar); background: var(--series); }
	i[data-stripe] { background: var(--hatch-fill); }
	.value { text-align: right; font-size: var(--text-xs); white-space: nowrap; }
	@media (forced-colors: active) {
		i { border: 1px solid CanvasText; }
	}
</style>
