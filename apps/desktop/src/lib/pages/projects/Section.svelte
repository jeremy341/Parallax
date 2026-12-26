<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		note?: string;
		level?: 2 | 3;
		actions?: Snippet;
		children: Snippet;
		/** Draw the card as the dark field (app.css). */
		ink?: boolean;
	}
	let { title, note, level = 2, actions, children, ink = false }: Props = $props();
</script>

<section class={['sec', 'box', ink && 'ink-field']}>
	{#if title || actions}
		<header>
			<div class="t">
				{#if title}<svelte:element this={`h${level}`}>{title}</svelte:element>{/if}
				{#if note}<p>{note}</p>{/if}
			</div>
			{#if actions}<div class="a">{@render actions()}</div>{/if}
		</header>
	{/if}
	<div class="body">{@render children()}</div>
</section>

<style>
	.sec {
		display: grid;
		gap: var(--s-4);
		align-content: start;
	}
	header {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--s-4);
		flex-wrap: wrap;
	}
	h2,
	h3 {
		margin: 0;
		font-size: var(--text-card);
		font-weight: 700;
		letter-spacing: -0.03em;
		color: var(--ink);
	}
	.t p {
		margin: 2px 0 0;
		font-size: 13px;
		color: var(--muted);
		max-width: 64ch;
	}
	.body {
		min-width: 0;
	}
</style>
