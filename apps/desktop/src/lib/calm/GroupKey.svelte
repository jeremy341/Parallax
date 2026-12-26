<script lang="ts">
	// The split's key alone, above rows or columns.
	import { GROUPS, type Split } from '$lib/data/split';

	let { split }: { split?: Split } = $props();
</script>

<p class="chart-key">
	{#each GROUPS.filter((g) => (split ? split[g.id] > 0 : g.id !== 'other')) as g (g.id)}
		<span><i class="swatch" style:background={g.colour} aria-hidden="true"></i>{g.label}</span>
	{/each}
</p>
