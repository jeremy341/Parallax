<script lang="ts">
	import { view } from '$lib/data/view.svelte';
	import { Button, EmptyState } from '$lib/ui';

	interface Props {
		title: string;
		description: string;
		/** The page's own address, for clearing the filters. */
		path: string;
		/** false when the page does not apply the remembered filters. */
		filtered?: boolean;
	}
	let { title, description, path, filtered = view.filterCount > 0 }: Props = $props();
</script>

<div class="box">
	{#if filtered}
		<EmptyState level={2} {title} {description}>
			<Button size="sm" onclick={() => view.clearFilters(path)}>Clear filters</Button>
		</EmptyState>
	{:else}
		<EmptyState level={2} {title} {description} />
	{/if}
</div>
