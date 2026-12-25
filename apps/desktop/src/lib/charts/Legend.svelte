<script lang="ts">
	// A legend that can be used: pointing at or focusing a name fades the other series back; pressing keeps it that way.
	import type { Picking } from './picking.svelte';

	interface Props {
		label: string;
		items: { id: string; label: string; colour: string; value?: string; mark?: 'square' | 'line' | 'dashed' }[];
		pick: Picking;
	}
	let { label, items, pick }: Props = $props();
</script>

<ul class="pxc-legend" aria-label={label}>
	{#each items as item (item.id)}
		<li>
			<button
				type="button"
				aria-pressed={pick.pinned === item.id}
				data-on={pick.id === item.id}
				onpointerenter={() => (pick.hover = item.id)}
				onpointerleave={() => (pick.hover = null)}
				onfocus={() => (pick.focus = item.id)}
				onblur={() => (pick.focus = null)}
				onclick={() => pick.toggle(item.id)}
				onkeydown={(e) => e.key === 'Escape' && pick.clear()}
			>
				<i class={['pxc-sw', item.mark]} style:--c={item.colour} aria-hidden="true" data-mark data-dim={pick.dims(item.id) ? '' : undefined}></i>
				{item.label}
				{#if item.value}<span class="t">{item.value}</span>{/if}
			</button>
		</li>
	{/each}
</ul>
