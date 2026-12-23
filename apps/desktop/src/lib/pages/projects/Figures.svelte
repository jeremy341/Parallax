<script lang="ts" module>
	export interface Figure {
		label: string;
		value: string;
		note?: string;
		/** Counted time is drawn in the accent colour. */
		counted?: boolean;
		/** The server did not report it. Shows "Not reported", never 0. */
		missing?: boolean;
		/** The one number the page is about. It takes a row of its own. */
		lead?: boolean;
	}
</script>

<script lang="ts">
	/** A row of quiet numbers: small muted label, big tabular figure, one note. Open on the canvas. */
	interface Props {
		items: Figure[];
	}
	let { items }: Props = $props();

	// "4h 07m" -> digits plain, units small.
	const parts = (v: string) => (/^(\d+[a-z%]+\s?)+$/i.test(v.trim()) ? (v.match(/(\d+|[a-z%]+)/gi) ?? [v]) : [v]);
</script>

<dl class="figs">
	{#each items as f (f.label)}
		<div class="fig" class:lead={f.lead}>
			<dt>{f.label}</dt>
			<dd class="v" class:counted={f.counted} class:missing={f.missing} class:long={f.value.length > 11 && !/^\d/.test(f.value)}>
				{#if f.missing}Not reported{:else}{#each parts(f.value) as p, i (i)}{#if /^\d+$/.test(p) || parts(f.value).length === 1}{p}{:else}<span class="u">{p}</span>{/if}{/each}{/if}
			</dd>
			{#if f.note}<dd class="n">{f.note}</dd>{/if}
		</div>
	{/each}
</dl>

<style>
	.figs {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
		gap: var(--s-5) var(--s-6);
		margin: 0;
		padding: var(--s-2) var(--s-1);
	}
	.fig {
		display: grid;
		gap: 4px;
		align-content: start;
		min-width: 0;
	}
	.lead {
		grid-column: 1 / -1;
	}
	.lead .v {
		font-size: clamp(2.75rem, 6vw, 3.75rem);
		letter-spacing: -0.035em;
		line-height: 1;
	}
	.lead .v.missing {
		font-size: 1.25rem;
	}
	.lead .u {
		font-size: 0.4em;
	}
	dt {
		font-size: 12px;
		color: var(--muted);
	}
	dd {
		margin: 0;
	}
	.v {
		font-size: 32px;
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
		font-size: 24px;
	}
	.v.missing {
		font-size: 15px;
		font-weight: 500;
		color: var(--muted);
	}
	.u {
		margin: 0 4px 0 1px;
		font-size: 0.5em;
		font-weight: 500;
		color: var(--muted);
	}
	.n {
		font-size: 12px;
		color: var(--muted);
	}
</style>
