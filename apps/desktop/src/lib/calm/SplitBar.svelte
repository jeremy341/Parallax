<script lang="ts">
	// One bar in parts: counted time by kind. The key or the row beside it says the numbers, so the bar is decoration.
	import type { Part } from './types';

	let { parts, picked = null }: { parts: readonly Part[]; picked?: string | null } = $props();
</script>

<span class="split-bar" data-picked={picked ? '' : undefined} aria-hidden="true">
	{#each parts.filter((p) => p.seconds > 0) as p (p.id)}
		<i data-on={picked === p.id ? '' : undefined} style:flex-grow={p.seconds} style:background={p.colour}></i>
	{/each}
</span>

<style>
	.split-bar { display: flex; width: 100%; height: 10px; gap: 2px; transition: opacity var(--m-in) var(--ease); }
	i { display: block; min-width: 2px; flex-basis: 0; border-radius: var(--r-bar); transition: opacity var(--m-in) var(--ease); }
	.split-bar[data-picked] i:not([data-on]) { opacity: 0.4; }
	@media (forced-colors: active) {
		i { border: 1px solid CanvasText; }
	}
</style>
