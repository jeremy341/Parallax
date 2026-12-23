<script lang="ts">
	// A ring of parts with room for a figure in the middle. It is a picture only: whoever uses it prints the numbers.
	import type { Snippet } from 'svelte';

	interface Props {
		parts: { id: string; value: number; colour: string }[];
		/** The part being pointed at; the others step back. */
		active?: string | null;
		size?: number;
		thickness?: number;
		children?: Snippet;
	}
	let { parts, active = $bindable(null), size = 200, thickness = 12, children }: Props = $props();

	const total = $derived(parts.reduce((n, p) => n + Math.max(0, p.value), 0));
	/** Each part as a stretch of a circle 100 long, a small gap left between neighbours. */
	const arcs = $derived.by(() => {
		let at = 0;
		const shown = parts.filter((p) => p.value > 0);
		return shown.map((p) => {
			const length = (p.value / total) * 100;
			const gap = shown.length > 1 ? Math.min(0.8, length / 3) : 0;
			const arc = { ...p, start: at, length: length - gap };
			at += length;
			return arc;
		});
	});
</script>

<div class="donut" style:width="{size}px" style:--t="{thickness}">
	<svg viewBox="0 0 {size} {size}" aria-hidden="true">
		<circle class="track" cx={size / 2} cy={size / 2} r={(size - thickness) / 2} />
		{#each arcs as a (a.id)}
			<circle
				class:dim={active !== null && active !== a.id}
				cx={size / 2}
				cy={size / 2}
				r={(size - thickness) / 2}
				stroke={a.colour}
				pathLength="100"
				stroke-dasharray="{a.length} {100 - a.length}"
				stroke-dashoffset={-a.start}
				transform="rotate(-90 {size / 2} {size / 2})"
				role="presentation"
				onpointerenter={() => (active = a.id)}
				onpointerleave={() => (active = null)}
			/>
		{/each}
	</svg>
	{#if children}<div class="centre">{@render children()}</div>{/if}
</div>

<style>
	.donut {
		position: relative;
		max-width: 100%;
		aspect-ratio: 1;
		flex: none;
	}
	svg {
		display: block;
		width: 100%;
		height: 100%;
	}
	circle {
		fill: none;
		stroke-width: var(--t);
	}
	.track {
		stroke: var(--well);
	}
	circle.dim {
		opacity: 0.35;
	}
	.centre {
		position: absolute;
		inset: calc(var(--t) * 1px + 4px);
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		text-align: center;
		pointer-events: none;
	}
	@media (prefers-reduced-motion: no-preference) {
		circle {
			transition: opacity var(--m-in) ease-out;
		}
	}
	@media (forced-colors: active) {
		circle:not(.track) {
			stroke: CanvasText;
		}
	}
</style>
