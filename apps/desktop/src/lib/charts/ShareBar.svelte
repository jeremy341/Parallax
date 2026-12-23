<script lang="ts">
	// Shares of one total as a single flat bar with a ruled legend. Same numbers as a donut, read left to right.
	import { duration, percentText } from '$lib/data/format';
	import type { Slice } from '$lib/data/analytics';
	import { intro } from './motion';
	import { Picking } from './picking.svelte';
	import './charts.css';

	let { slices, total, label }: { slices: Slice[]; total: number; label: string } = $props();
	const pick = new Picking();
	const dim = (id: string) => (slices.some((s) => s.id === pick.id) && pick.id !== id ? '' : undefined);
	const share = (s: number) => percentText(total ? (s / total) * 100 : 0);
</script>

<figure class="share">
	<figcaption class="sr-only">{label}</figcaption>
	<div class="bar" aria-hidden="true" data-grow="wipe" onpointerleave={() => (pick.hover = null)} {@attach intro}>
		{#each slices as s (s.id)}
			<i data-mark data-dim={dim(s.id)} style:flex-grow={s.seconds} style:background={s.colour} role="presentation" onpointerenter={() => (pick.hover = s.id)}></i>
		{/each}
	</div>
	<ul onpointerleave={() => (pick.hover = null)}>
		{#each slices as s (s.id)}
			<li>
				<button
					type="button"
					aria-pressed={pick.pinned === s.id}
					class:on={pick.id === s.id}
					onpointerenter={() => (pick.hover = s.id)}
					onfocus={() => (pick.focus = s.id)}
					onblur={() => (pick.focus = null)}
					onclick={() => pick.toggle(s.id)}
					onkeydown={(e) => e.key === 'Escape' && pick.clear()}
				>
					<span class="key" data-mark data-dim={dim(s.id)} style:background={s.colour} aria-hidden="true"></span>
					<span class="name">{s.label}</span>
					<b>{duration(s.seconds)}</b>
					<span class="pct">{share(s.seconds)}</span>
				</button>
			</li>
		{/each}
	</ul>
</figure>

<style>
	.share {
		margin: 0;
	}
	.bar {
		display: flex;
		gap: 2px;
		height: 14px;
		overflow: hidden;
		border-radius: var(--r-bar);
	}
	.bar i {
		flex-basis: 0;
		min-width: 2px;
	}
	ul {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
		column-gap: var(--s-6);
		margin: var(--s-3) 0 0;
		padding: 0;
		list-style: none;
		font-size: var(--text-sm);
		font-variant-numeric: tabular-nums;
	}
	button {
		display: flex;
		align-items: center;
		gap: var(--s-2);
		width: calc(100% + 12px);
		margin: 0 -6px;
		padding: 7px 6px;
		border: 0;
		border-radius: 8px;
		background: none;
		color: inherit;
		font: inherit;
		text-align: left;
		cursor: pointer;
	}
	button.on {
		background: var(--hover);
	}
	@media (prefers-reduced-motion: no-preference) {
		button {
			transition: background-color var(--m-out) var(--ease);
		}
	}
	.key {
		width: 10px;
		height: 10px;
		flex: none;
		border-radius: 4px;
	}
	.name {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	b {
		font-weight: 500;
	}
	.pct {
		width: 3.5ch;
		text-align: right;
		color: var(--muted);
	}
	@media (forced-colors: active) {
		.bar i,
		.key {
			border: 1px solid CanvasText;
		}
	}
</style>
