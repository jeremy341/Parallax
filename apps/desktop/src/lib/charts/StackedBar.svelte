<script lang="ts" module>
	export interface BarItem {
		id: string;
		label: string;
		seconds: number;
		colour: string;
		/** What the category includes: shown when it is hovered, focused or pressed. */
		note?: string;
		/** The legend heading it sits under. */
		group?: string;
	}
</script>

<script lang="ts">
	import ChartFrame from './ChartFrame.svelte';
	import { duration, exactDuration } from '$lib/data/format';

	interface Props {
		title: string;
		items: BarItem[];
		/** The sum of the items (they are shares of this). Never includes agent runtime. */
		total: number;
		meta?: string[];
		/** Explanations, behind the info button. */
		notes?: string[];
		/** Legend headings in order. Items without a group come last. */
		groups?: string[];
		/** How to use the legend. Behind the info button. */
		hint?: string;
		/** Show the title as a visible heading. Off by default: the page usually has its own. */
		showTitle?: boolean;
		heading?: 2 | 3;
	}
	let { title, items, total, meta = [], notes = [], groups, showTitle = false, heading, hint = 'Hover, focus or press a category to see what it includes.' }: Props = $props();

	let pressed = $state<string | null>(null);
	let focus = $state<string | null>(null);
	let hover = $state<string | null>(null);
	const selected = $derived(items.find((i) => i.id === (hover ?? focus ?? pressed)));
	const sections = $derived.by(() => {
		const names = groups ?? [...new Set(items.map((i) => i.group ?? ''))];
		return names
			.map((name) => {
				const rows = items.filter((i) => (i.group ?? '') === name);
				return { name, rows, seconds: rows.reduce((s, r) => s + r.seconds, 0) };
			})
			.filter((s) => s.rows.length);
	});
	const toggle = (id: string) => (pressed = pressed === id ? null : id);
	const share = (s: number) => (total > 0 ? Math.round((s / total) * 100) : 0);

	const table = $derived({
		caption: title,
		columns: ['Category', 'Time', 'Share of counted time'],
		rows: items.map((i) => [i.label, exactDuration(i.seconds), `${share(i.seconds)}%`])
	});
</script>

<ChartFrame {title} {heading} {meta} notes={[...notes, hint]} {table} hideTitle={!showTitle}>
	<div class="bar" role="presentation" onmouseleave={() => (hover = null)}>
		{#each items as item (item.id)}
			<span
				class="seg"
				data-dim={selected && selected.id !== item.id ? 'yes' : undefined}
				style:flex-grow={item.seconds}
				style:background={item.colour}
				role="presentation"
				onmouseenter={() => (hover = item.id)}
				onclick={() => toggle(item.id)}
			></span>
		{/each}
	</div>

	<div class="groups">
		{#each sections as section (section.name)}
			<div class="group" role="group" aria-label={section.name ? `${section.name}, ${duration(section.seconds)}` : undefined}>
				{#if section.name}
					<p class="gh">{section.name}<span>{duration(section.seconds)}</span></p>
				{/if}
				<ul class="pxc-legend" aria-label={section.name ? undefined : title} onmouseleave={() => (hover = null)}>
					{#each section.rows as item (item.id)}
						<li>
							<button
								type="button"
								aria-pressed={pressed === item.id}
								data-on={selected?.id === item.id}
								onfocus={() => (focus = item.id)}
								onblur={() => (focus = null)}
								onmouseenter={() => (hover = item.id)}
								onclick={() => toggle(item.id)}
								onkeydown={(e) => {
									if (e.key === 'Escape') pressed = hover = focus = null;
								}}
							>
								<i class="pxc-sw" style:background={item.colour} aria-hidden="true"></i>
								<span>{item.label}</span>
								<b>{duration(item.seconds)}</b>
								<span class="pct" aria-hidden="true">{share(item.seconds)}%</span>
								<span class="pxc-sr">{exactDuration(item.seconds)}, {share(item.seconds)}% of counted time. {item.note ?? ''}</span>
							</button>
						</li>
					{/each}
				</ul>
			</div>
		{/each}
	</div>
	<p class="pxc-readout idle" aria-live="polite">
		{#if selected}
			<b>{selected.label} · {exactDuration(selected.seconds)} · {share(selected.seconds)}% of counted time.</b>
			{selected.note ?? ''}
		{/if}
	</p>
</ChartFrame>

<style>
	.bar {
		display: flex;
		gap: 2px;
		height: 14px;
		overflow: hidden;
		border-radius: var(--r-bar, 6px);
	}
	.seg {
		min-width: 2px;
		flex-basis: 0;
		cursor: pointer;
	}
	@media (prefers-reduced-motion: no-preference) {
		.seg {
			transition: opacity var(--m-in, 150ms) ease-out;
		}
	}
	.seg[data-dim='yes'] {
		opacity: 0.35;
	}
	.groups {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-3, 12px) var(--s-6, 32px);
		margin-top: var(--s-4, 16px);
	}
	.group {
		flex: 1 1 16rem;
		min-width: 0;
	}
	.gh {
		display: flex;
		justify-content: space-between;
		gap: 8px;
		margin: 0 0 2px;
		color: var(--pxc-dim);
		font-size: 12px;
	}
	.gh span {
		color: var(--pxc-ink);
		font-weight: 500;
	}
	.group .pxc-legend {
		margin-top: 0;
		flex-direction: column;
		gap: 0;
	}
	.pxc-legend li {
		display: block;
	}
	.pxc-legend button {
		display: grid;
		grid-template-columns: 10px minmax(0, 1fr) auto 3rem;
		width: calc(100% + 12px);
		gap: 8px;
		padding: 6px;
		cursor: default;
	}
	.pxc-legend .pxc-sw {
		margin: 0;
	}
	.pxc-legend b {
		font-weight: 500;
		text-align: right;
	}
	.pxc-legend .pct {
		color: var(--pxc-dim);
		text-align: right;
	}
</style>
