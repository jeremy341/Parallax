<script lang="ts">
	// One column per day (or week): the counted parts stacked, and agent runtime striped beside them on the same scale.
	// The two are never added. Point at a column, or focus one and use the arrow keys, to read it.
	import type { Column } from '$lib/data/day-columns';
	import { duration } from '$lib/data/format';
	import { emptySplit, splitParts } from '$lib/data/split';

	let { columns, label, weekly = false, noAgent = false }: { columns: Column[]; label: string; weekly?: boolean; /** Agent runtime isn't known for these columns: none is drawn or read out. */ noAgent?: boolean } = $props();

	const buttons: HTMLButtonElement[] = $state([]);
	let picked = $state<number | null>(null);
	let stop = $state<number | null>(null);

	const empty = $derived(columns.every((c) => c.counted_s <= 0 && (noAgent || c.agent_s <= 0)));
	const most = $derived(Math.max(...columns.map((c) => Math.max(c.counted_s, noAgent ? 0 : c.agent_s)), 1));
	const at = $derived(picked !== null ? columns[picked] : undefined);
	const tabStop = $derived(Math.max(0, Math.min(stop ?? columns.length - 1, columns.length - 1)));
	const anySplit = $derived(columns.some((c) => c.split));
	const height = (seconds: number) => `${(seconds / most) * 100}%`;

	function describe(c: Column) {
		const parts = c.split ? splitParts(c.split).filter((p) => p.seconds >= 60).map((p) => `${p.label.toLowerCase()} ${duration(p.seconds)}`) : [];
		return `${duration(c.counted_s)} counted${parts.length ? ` (${parts.join(', ')})` : ''}${noAgent ? '' : `, agent ran ${duration(c.agent_s)}`}`;
	}

	function key(event: KeyboardEvent, i: number) {
		const next = event.key === 'ArrowRight' ? i + 1 : event.key === 'ArrowLeft' ? i - 1 : event.key === 'Home' ? 0 : event.key === 'End' ? columns.length - 1 : null;
		if (next === null) return;
		event.preventDefault();
		buttons[Math.max(0, Math.min(columns.length - 1, next))]?.focus();
	}
</script>

{#if empty}
	<p class="quiet">Nothing in these {columns.length} {weekly ? 'weeks' : 'days'}.</p>
{:else}
	<div onpointerleave={() => (picked = null)} role="presentation">
		<p class="chart-key">
			{#if anySplit}
				{#each splitParts(emptySplit()) as p (p.id)}
					<span><i class="swatch" style:background={p.colour} aria-hidden="true"></i>{p.label}</span>
				{/each}
			{:else}
				<span><i class="swatch" style:background="var(--accent)" aria-hidden="true"></i>Counted</span>
			{/if}
			{#if !noAgent}<span><i class="swatch swatch-stripe" aria-hidden="true"></i>Agent runtime, not added</span>{/if}
		</p>
		<ul aria-label={`${label}. Arrow keys move between columns.`}>
			{#each columns as c, i (c.key)}
				<li>
					<button
						bind:this={buttons[i]}
						type="button"
						data-on={picked === i ? '' : undefined}
						tabindex={i === tabStop ? 0 : -1}
						aria-label={`${weekly ? 'Week from ' : ''}${c.label}: ${describe(c)}`}
						onpointerenter={() => (picked = i)}
						onfocus={() => {
							picked = i;
							stop = i;
						}}
						onblur={() => (picked = null)}
						onclick={() => (picked = i)}
						onkeydown={(event) => key(event, i)}
					>
						<span class="stack" aria-hidden="true">
							{#if c.split}
								{#each splitParts(c.split).filter((p) => p.seconds > 0) as p (p.id)}
									<i style:height={height(p.seconds)} style:background={p.colour}></i>
								{/each}
							{:else if c.counted_s > 0}
								<i style:height={height(c.counted_s)} style:background="var(--accent)"></i>
							{/if}
						</span>
						{#if !noAgent}<span class="agent" aria-hidden="true"><i class="swatch-stripe" style:height={height(c.agent_s)}></i></span>{/if}
					</button>
				</li>
			{/each}
		</ul>
		<div class="axis mono" aria-hidden="true">
			<span>{columns[0].label}</span>
			{#if columns.length > 6}<span>{columns[Math.floor(columns.length / 2)].label}</span>{/if}
			<span>{columns[columns.length - 1].label}</span>
		</div>
		<p class="reading">
			{#if at}<b>{weekly ? `Week from ${at.label}` : at.label}</b> · {describe(at)}{:else}Point at a column to read it.{/if}
		</p>
	</div>
{/if}

<style>
	ul { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 3px; height: 160px; margin: 0; padding: 0; list-style: none; }
	li { display: flex; min-width: 0; height: 100%; }
	button { display: flex; width: 100%; height: 100%; align-items: flex-end; justify-content: center; gap: 1px; padding: 0; border: 0; border-radius: 6px; background: none; transition: opacity var(--m-in) var(--ease), background-color var(--m-in) var(--ease); }
	.stack { display: flex; flex: 1; max-width: 26px; height: 100%; flex-direction: column-reverse; gap: 1px; }
	.stack i { display: block; flex: none; border-radius: 2px; }
	.agent { display: flex; width: 30%; max-width: 8px; height: 100%; align-items: flex-end; }
	.agent i { display: block; width: 100%; border-radius: 2px; }
	ul:hover button { opacity: 0.5; }
	ul button:is(:hover, :focus-visible, [data-on]) { opacity: 1; background: var(--hover); }
	.axis { display: flex; justify-content: space-between; margin-top: var(--s-2); color: var(--muted); font-size: 11px; line-height: 14px; }
	.reading { min-height: 19px; margin-top: var(--s-2); color: var(--muted); }
	.reading b { color: var(--ink); font-weight: 600; }
	@media (prefers-reduced-motion: no-preference) {
		.stack, .agent i { animation: rise 0.7s var(--ease) backwards; }
	}
	@keyframes rise {
		from { clip-path: inset(100% 0 0 0); }
		to { clip-path: inset(0 0 0 0); }
	}
	@media (forced-colors: active) {
		.stack i, .agent i { border: 1px solid CanvasText; }
	}
</style>
