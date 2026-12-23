<script lang="ts" module>
	export interface Stat {
		label: string;
		value: string;
		/** Counted time is drawn in the accent colour. */
		counted?: boolean;
		/** The server did not report it. Shows "Not reported", never 0. */
		missing?: boolean;
	}
</script>

<script lang="ts">
	/** A card's headline numbers in one quiet row: small label over a tabular figure, no boxes. */
	let { items }: { items: Stat[] } = $props();
</script>

<dl class="strip">
	{#each items as s (s.label)}
		<div>
			<dt>{s.label}</dt>
			<dd class:counted={s.counted} class:missing={s.missing}>{s.missing ? 'Not reported' : s.value}</dd>
		</div>
	{/each}
</dl>

<style>
	.strip {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--s-3) var(--s-6);
		margin: 0;
		min-width: 0;
	}
	dt {
		font-size: var(--text-xs);
		color: var(--muted);
	}
	dd {
		margin: 0;
		font-size: var(--text-2xl);
		font-weight: 600;
		line-height: 1.3;
		letter-spacing: -0.02em;
		font-variant-numeric: tabular-nums;
		color: var(--ink);
	}
	dd.counted {
		color: var(--accent-text);
	}
	/* Same line height as a figure, so the labels and baselines stay level. */
	dd.missing {
		font-size: var(--text-md);
		font-weight: 500;
		line-height: 36px;
		letter-spacing: normal;
		color: var(--muted);
	}
</style>
