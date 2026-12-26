<script lang="ts">
	// Up to four plain facts beside or under a figure.
	import type { Fact } from './types';

	let { items }: { items: readonly Fact[] } = $props();
</script>

<dl class="facts">
	{#each items as f (f.label)}
		<div title={f.title}>
			<dt>{#if f.striped}<i class="swatch swatch-stripe" aria-hidden="true"></i>{/if}{f.label}</dt>
			<dd class="num" data-missing={f.missing ? '' : undefined}>{f.value}</dd>
			{#if f.note}<dd class="fact-note">{f.note}</dd>{/if}
		</div>
	{/each}
</dl>
