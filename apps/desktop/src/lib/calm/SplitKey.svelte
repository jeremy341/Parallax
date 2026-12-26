<script lang="ts">
	// The bar and its key. Pointing at or focusing a part of the key lights the same part of the bar.
	import { duration } from '$lib/data/format';
	import SplitBar from './SplitBar.svelte';
	import type { Part } from './types';

	let { parts, label }: { parts: readonly Part[]; label: string } = $props();
	let picked = $state<string | null>(null);
	const note = $derived(parts.find((p) => p.id === picked)?.note);
	const notes = $derived(parts.some((p) => p.note));
</script>

<div onpointerleave={() => (picked = null)} role="presentation">
	<SplitBar {parts} {picked} />
	<ul aria-label={label}>
		{#each parts as p (p.id)}
			<li>
				<button type="button" onpointerenter={() => (picked = p.id)} onfocus={() => (picked = p.id)} onblur={() => (picked = null)} onclick={() => (picked = p.id)}>
					<b class="num">{duration(p.seconds)}</b>
					<span><i class="swatch" style:background={p.colour} aria-hidden="true"></i>{p.label}</span>
					{#if p.note}<span class="sr-only">. {p.note}</span>{/if}
				</button>
			</li>
		{/each}
	</ul>
	{#if notes}<p aria-hidden="true">{note ?? ''}</p>{/if}
</div>

<style>
	ul { display: grid; grid-template-columns: repeat(auto-fit, minmax(118px, 1fr)); gap: var(--s-2); margin: var(--s-3) 0 0; padding: 0; list-style: none; }
	button { display: block; width: 100%; margin: -2px -4px; padding: 2px 4px; border: 0; border-radius: var(--r-block); background: none; text-align: left; transition: background-color var(--m-out) var(--ease); }
	@media (hover: hover) {
		button:hover { background: var(--hover); }
	}
	b { display: block; font-size: var(--text-card); line-height: 20px; font-weight: 600; }
	button > span:not(.sr-only) { display: inline-flex; align-items: center; gap: 6px; color: var(--muted); font-size: 11px; line-height: 15px; }
	p { min-height: 16px; margin-top: var(--s-2); color: var(--muted); font-size: var(--text-xs); }
</style>
