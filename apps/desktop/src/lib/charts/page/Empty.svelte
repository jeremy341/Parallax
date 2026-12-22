<script lang="ts">
	import { EmptyState } from '$lib/ui';

	interface Props {
		title: string;
		text?: string;
	}
	let { title, text }: Props = $props();
</script>

<EmptyState {title} description={text} />
