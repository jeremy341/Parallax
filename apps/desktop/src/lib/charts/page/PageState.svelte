<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';
	import type { Load } from '$lib/data/load.svelte';
	import { ErrorState, Skeleton } from '$lib/ui';
	import '$lib/charts/charts.css';

	interface Props {
		state: Load<T>;
		onretry: () => void;
		children: Snippet<[T]>;
		/** What is loading, for the screen reader and the skeleton. */
		what?: string;
	}
	let { state, onretry, children, what = 'your data' }: Props = $props();
</script>

{#if state.status === 'loading'}
	<div class="skel" role="status" aria-busy="true" aria-live="polite">
		<span class="pxc-sr">Loading {what}…</span>
		<Skeleton height="56px" width="40%" radius="var(--r-control, 10px)" />
		<Skeleton height="180px" radius="var(--r-card, 16px)" />
		<div class="two"><Skeleton height="120px" radius="var(--r-card, 16px)" /><Skeleton height="120px" radius="var(--r-card, 16px)" /></div>
	</div>
{:else if state.status === 'error'}
	<ErrorState
		title={state.error.kind === 'not-connected' ? 'Not connected yet' : state.error.kind === 'signed-out' ? 'You are signed out' : state.error.kind === 'not-found' ? 'Not found' : `Could not load ${what}`}
		message={state.error.message}
		onretry={state.error.kind === 'not-connected' || state.error.kind === 'not-found' ? undefined : onretry}
	/>
{:else}
	{@render children(state.data)}
{/if}

<style>
	.skel {
		display: grid;
		gap: var(--s-4, 16px);
	}
	.two {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--s-4, 16px);
	}
</style>
