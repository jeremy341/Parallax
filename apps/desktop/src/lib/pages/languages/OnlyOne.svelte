<script lang="ts">
	// A ring or a treemap of one thing says nothing, so a single app or language is put in words.
	import type { Snippet } from 'svelte';
	import type { Part } from '$lib/calm/types';

	interface Props {
		/** The only app, and the only language, where there is just the one. An empty id is time with no name. */
		app?: Part;
		language?: Part;
		/** e.g. "in this range". */
		when: string;
		/** Under the sentences, such as a link that goes with them. */
		children?: Snippet;
	}
	let { app, language, when, children }: Props = $props();
</script>

<section class="box only">
	{#if app}
		<p><i class="swatch" style:background={app.colour} aria-hidden="true"></i>All counted time {when} was in <b>{app.id ? app.label : 'an app that wasn’t reported'}</b>.</p>
	{/if}
	{#if language}
		<p><i class="swatch" style:background={language.colour} aria-hidden="true"></i>{#if language.id}All counted time {when} was <b>{language.label}</b>.{:else}No editor plugin reported a language {when}.{/if}</p>
	{/if}
	{@render children?.()}
</section>

<style>
	.only { display: flex; flex-wrap: wrap; align-items: baseline; gap: var(--s-2) var(--s-5); color: var(--muted); }
	.swatch { margin-right: var(--s-2); }
	b { color: var(--ink); font-weight: 600; }
</style>
