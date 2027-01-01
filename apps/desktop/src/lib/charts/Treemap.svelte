<script lang="ts">
	// Parts of one total as areas. A box big enough prints its name and time; every box says them when pointed at or
	// focused, on the line under the chart.
	import type { Part } from '$lib/calm/types';
	import { duration, percentText } from '$lib/data/format';
	import { intro, stagger } from './motion';
	import { squarify } from './treemap';

	/** `ink` is the text colour that reads on the box. Parts come largest first. */
	let { parts, label }: { parts: readonly (Part & { ink: string })[]; label: string } = $props();

	const HEIGHT = 260;
	let width = $state(0);
	let picked = $state<string | null>(null);
	const shown = $derived(parts.filter((p) => p.seconds > 0));
	const total = $derived(shown.reduce((n, p) => n + p.seconds, 0));
	const boxes = $derived(squarify(shown.map((p) => p.seconds), width, HEIGHT));
	const one = $derived(shown.find((p) => p.id === picked));
	const said = (p: Part) => `${p.label}, ${duration(p.seconds)}, ${percentText((p.seconds / total) * 100)}`;
</script>

<div onpointerleave={() => (picked = null)} role="presentation">
	<ul bind:clientWidth={width} style:height="{HEIGHT}px" aria-label={label} {@attach intro}>
		{#each boxes as b, i (shown[i]?.id)}
			{@const p = shown[i]}
			<li style:left="{b.x}px" style:top="{b.y}px" style:width="{b.w}px" style:height="{b.h}px" style:--d={stagger(i, boxes.length)}>
				<button type="button" data-tight={b.w < 60 ? '' : undefined} style:background={p.colour} style:color={p.ink} data-dim={picked && picked !== p.id ? '' : undefined} aria-label={said(p)} onpointerenter={() => (picked = p.id)} onfocus={() => (picked = p.id)} onblur={() => (picked = null)} onclick={() => (picked = p.id)}>
					{#if b.w >= 40 && b.h >= 26}
						<b>{p.label}</b>
						{#if b.h >= 44}<span class="num">{duration(p.seconds)}</span>{/if}
					{/if}
				</button>
			</li>
		{/each}
	</ul>
	<p aria-hidden="true">{one ? said(one).replaceAll(', ', ' · ') : ''}</p>
</div>

<style>
	ul { position: relative; margin: 0 -1.5px; padding: 0; list-style: none; }
	li { position: absolute; padding: 1.5px; }
	button { display: flex; width: 100%; height: 100%; flex-direction: column; align-items: flex-start; overflow: hidden; padding: 0; border: 0; border-radius: var(--r-block); text-align: left; transition: opacity var(--m-in) var(--ease); }
	button[data-dim] { opacity: 0.45; }
	button:focus-visible { outline-offset: -4px; }
	b, span { max-width: 100%; overflow: hidden; padding: 0 var(--s-2); text-overflow: ellipsis; white-space: nowrap; }
	button[data-tight] :is(b, span) { padding-right: 3px; padding-left: 4px; font-size: 11px; }
	b { padding-top: 5px; font-size: 12px; line-height: 15px; font-weight: 600; }
	span { font-size: 11px; line-height: 15px; }
	p { min-height: 16px; margin: var(--s-2) 0 0; color: var(--muted); font-size: var(--text-xs); }
	@media (prefers-reduced-motion: no-preference) {
		ul:global([data-intro]) li { animation: rise 0.5s var(--ease) var(--d) both; }
	}
	@keyframes rise { from { opacity: 0; scale: 0.92; } to { opacity: 1; scale: 1; } }
	@media (forced-colors: active) {
		button { border: 1px solid CanvasText; }
	}
</style>
