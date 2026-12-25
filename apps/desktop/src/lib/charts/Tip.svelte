<script lang="ts" generics="T extends { x: number; y: number }">
	// The floating chip over a mark. It fades in and out and glides between marks. It only repeats what the table and
	// the live region already say, so it is hidden from screen readers.
	import type { Snippet } from 'svelte';
	import { softFade } from './motion';

	interface Props {
		/** What is being read and where, in pixels inside the chart; undefined when nothing is. */
		at: T | undefined;
		children: Snippet<[T]>;
	}
	let { at, children }: Props = $props();

	// While fading out there is nothing being read any more: keep showing the last reading where it was.
	let kept: T | undefined;
	const last = $derived.by(() => (kept = at ?? kept));
</script>

{#if at && last}
	<div class="pxc-tip" aria-hidden="true" transition:softFade style:left="{last.x}px" style:top="{last.y}px">
		{@render children(last)}
	</div>
{/if}
