<script lang="ts">
	// Shares of one total as a single flat bar with a ruled legend. Same numbers as a donut, read left to right.
	import { duration, percentText } from '$lib/data/format';
	import type { Slice } from '$lib/data/analytics';

	let { slices, total, label }: { slices: Slice[]; total: number; label: string } = $props();
	const share = (s: number) => percentText(total ? (s / total) * 100 : 0);
</script>

<figure class="share">
	<figcaption class="sr-only">{label}</figcaption>
	<div class="bar" aria-hidden="true">
		{#each slices as s (s.id)}
			<i style:flex-grow={s.seconds} style:background={s.colour}></i>
		{/each}
	</div>
	<ul>
		{#each slices as s (s.id)}
			<li>
				<span class="key" style:background={s.colour} aria-hidden="true"></span>
				<span class="name">{s.label}</span>
				<b>{duration(s.seconds)}</b>
				<span class="pct">{share(s.seconds)}</span>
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
	li {
		display: flex;
		align-items: center;
		gap: var(--s-2);
		padding: 7px 0;
		border-bottom: 1px solid var(--line);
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
