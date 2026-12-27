<script lang="ts">
	import type { Snippet } from 'svelte';
	import { PageHeader } from '$lib/ui';
	import { dashboard } from '$lib/data/dashboard.svelte';

	interface Props {
		title: string;
		lead?: string;
		/** A small mono line over the title. */
		line?: string;
		/** Right-hand side, e.g. a back link. */
		actions?: Snippet;
	}
	let { title, lead, line, actions }: Props = $props();
</script>

<!-- "Sample data" is shown by PageHeader whenever the numbers come from the mock source. -->
<PageHeader {title} {line} description={lead} sample={dashboard.isSample} local={dashboard.note} {actions} />
