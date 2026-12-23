<script lang="ts" module>
	export interface Figure {
		label: string;
		value: string;
		note?: string;
		/** Counted time is drawn in the accent colour. */
		counted?: boolean;
		/** A key matching the chart below: what this number is drawn as. */
		swatch?: 'counted' | 'agent';
		/** The server did not report it. Shows "Not reported", never 0. */
		missing?: boolean;
	}
</script>

<script lang="ts">
	/** Headline numbers, one box each: small label, big tabular figure, one note. */
	interface Props {
		items: Figure[];
	}
	let { items }: Props = $props();

	// "4h 07m" -> digits plain, units small.
	const parts = (v: string) => (/^(\d+[a-z%]+\s?)+$/i.test(v.trim()) ? (v.match(/(\d+|[a-z%]+)/gi) ?? [v]) : [v]);
</script>

<div class="wrap">
<dl class="figs" class:three={items.length % 3 === 0} class:five={items.length === 5}>
	{#each items as f (f.label)}
		<div class="fig">
			<dt>{#if f.swatch}<span class="key {f.swatch}" aria-hidden="true"></span>{/if}{f.label}</dt>
			<dd class="v" class:counted={f.counted} class:missing={f.missing} class:long={f.value.length > 10 && !/^\d/.test(f.value)}>
				{#if f.missing}Not reported{:else}{#each parts(f.value) as p, i (i)}{#if /^\d+$/.test(p) || parts(f.value).length === 1}{p}{:else}<span class="u">{p}</span>{/if}{/each}{/if}
			</dd>
			{#if f.note}<dd class="n">{f.note}</dd>{/if}
		</div>
	{/each}
</dl>
</div>

<style>
	.wrap {
		container-type: inline-size;
	}
	.figs {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--s-3);
		margin: 0;
	}
	.figs.three {
		grid-template-columns: repeat(3, minmax(0, 1fr));
	}
	.figs.five {
		grid-template-columns: repeat(5, minmax(0, 1fr));
	}
	@container (max-width: 52rem) {
		.figs.five {
			grid-template-columns: repeat(3, minmax(0, 1fr));
		}
	}
	@container (max-width: 36rem) {
		.figs.figs {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
	.fig {
		display: grid;
		gap: 6px;
		align-content: start;
		min-width: 0;
		padding: var(--s-4);
		border: 1px solid var(--line);
		border-radius: var(--r-card);
		background: var(--bg);
	}
	.key {
		display: inline-block;
		width: 10px;
		height: 10px;
		margin-right: 6px;
		border-radius: 3px;
	}
	.key.counted {
		background: var(--accent);
	}
	.key.agent {
		background: var(--hatch-fill);
	}
	dt {
		font-size: 12px;
		color: var(--muted);
	}
	dd {
		margin: 0;
	}
	.v {
		font-size: 30px;
		font-weight: 600;
		line-height: 1.1;
		letter-spacing: -0.02em;
		font-variant-numeric: tabular-nums;
		color: var(--ink);
		overflow-wrap: anywhere;
	}
	.v.counted {
		color: var(--accent);
	}
	.v.long {
		font-size: 20px;
	}
	.v.missing {
		font-size: 15px;
		font-weight: 500;
		color: var(--muted);
	}
	.u:last-child {
		margin-right: 0;
	}
	.u {
		margin: 0 5px 0 1px;
		font-size: 0.5em;
		font-weight: 500;
		color: var(--muted);
	}
	.n {
		font-size: 12px;
		color: var(--muted);
	}
</style>
