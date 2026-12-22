<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Card } from '$lib/ui';

	interface Props {
		title?: string;
		note?: string;
		level?: 2 | 3;
		children: Snippet;
	}
	let { title, note, level = 2, children }: Props = $props();
</script>

<Card {title} description={note} {level}>
	{@render children()}
</Card>
