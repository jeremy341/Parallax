<script lang="ts" module>
	export interface Stat {
		label: string;
		value: string;
		/** Short words that change what the number means. They stay visible. */
		note?: string;
		/** A key matching the chart: what this number is drawn as. */
		swatch?: 'counted' | 'agent';
		/** The server did not report it. Shows "Not reported", never 0. */
		missing?: boolean;
	}
</script>

<script lang="ts">
	/** A quiet row of figures inside a card. Also used by Trends. */
	let { items, large = false }: { items: Stat[]; large?: boolean } = $props();
</script>

<dl class:large>
	{#each items as s (s.label)}
		<div>
			<dt>{#if s.swatch}<i class={s.swatch} aria-hidden="true"></i>{/if}{s.label}</dt>
			<dd class="v num" class:missing={s.missing}>{s.missing ? 'Not reported' : s.value}</dd>
			{#if s.note && !s.missing}<dd class="n">{s.note}</dd>{/if}
		</div>
	{/each}
</dl>

<style>
	dl {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 9.5rem), 1fr));
		gap: var(--s-4);
		margin: 0;
	}
	div {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}
	dt,
	.n {
		color: var(--muted);
		font-size: var(--text-sm);
	}
	.n {
		font-size: var(--text-xs);
	}
	dd {
		margin: 0;
	}
	.v {
		font-size: var(--text-xl);
		font-weight: 500;
		letter-spacing: -0.02em;
	}
	.large .v {
		font-size: var(--text-2xl);
		letter-spacing: -0.03em;
	}
	.v.missing {
		color: var(--muted);
		font-size: var(--text-md);
		letter-spacing: normal;
	}
	i {
		display: inline-block;
		width: 10px;
		height: 10px;
		margin-right: 6px;
		border-radius: 3px;
	}
	i.counted {
		background: var(--accent);
	}
	i.agent {
		background: var(--hatch-fill);
	}
</style>
