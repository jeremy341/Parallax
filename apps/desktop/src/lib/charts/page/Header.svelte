<script lang="ts">
	import type { Snippet } from 'svelte';
	import { PageHeader } from '$lib/ui';
	import { dashboard } from '$lib/data/dashboard.svelte';

	interface Props {
		title: string;
		lead?: string;
		/** Right-hand side, e.g. a back link. */
		actions?: Snippet;
	}
	let { title, lead, actions }: Props = $props();
</script>

<!-- "Sample data" is shown by PageHeader whenever the numbers come from the mock source. -->
<PageHeader {title} description={lead} sample={dashboard.isSample} {actions} />
