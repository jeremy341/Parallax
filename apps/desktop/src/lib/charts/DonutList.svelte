<script lang="ts">
	// Parts of one total: a ring beside a list that prints every number. Past six names the smallest become "Other";
	// the table still lists them all.
	import { OTHER_COLOUR, CATEGORY, MAX_SLICES, TOP_SLICES } from '$lib/data/analytics';
	import { duration, exactDuration, percentText } from '$lib/data/format';
	import ChartFrame from './ChartFrame.svelte';
	import Donut from './Donut.svelte';
	import { Picking } from './picking.svelte';
	import type { RankedRow } from './RankedBars.svelte';

	interface Props {
		title: string;
		/** Largest first. Their own colours are replaced by the category colours. */
		rows: RankedRow[];
		meta?: string[];
		notes?: string[];
		empty?: string;
		/** What the middle of the ring counts, e.g. "counted". */
		unit?: string;
	}
	let { title, rows, meta = [], notes = [], empty = 'Nothing in this range.', unit = 'counted' }: Props = $props();

	const pick = new Picking();
	/** Read out after an arrow key. */
	let said = $state('');
	const total = $derived(rows.reduce((n, r) => n + r.seconds, 0));
	const slices = $derived.by(() => {
		const own = rows.length > MAX_SLICES ? TOP_SLICES : rows.length;
		const shown: RankedRow[] = rows.slice(0, own).map((r, i) => ({ ...r, colour: CATEGORY[i % CATEGORY.length] }));
		const rest = rows.slice(own);
		if (rest.length) shown.push({ id: '\u0000other', label: `${rest.length} others`, seconds: rest.reduce((n, r) => n + r.seconds, 0), colour: OTHER_COLOUR });
		// With more parts than colours, the last one is pale so no two share a fill.
		if (!rest.length && shown.length > CATEGORY.length) shown[shown.length - 1].colour = OTHER_COLOUR;
		return shown;
	});
	const picked = $derived(slices.find((s) => s.id === pick.id));
	const share = (seconds: number) => percentText(total > 0 ? (seconds / total) * 100 : 0);
	const table = $derived({ caption: title, columns: ['Name', 'Time', 'Share'], rows: rows.map((r) => [r.label, exactDuration(r.seconds), share(r.seconds)]) });

	function onkeydown(e: KeyboardEvent) {
		// Keys pressed on a row's link stay with the link.
		if (e.target !== e.currentTarget) return;
		if (e.key === 'Escape') return void (pick.clear(), (said = ''));
		const last = slices.length - 1;
		const at = slices.findIndex((s) => s.id === pick.focus);
		const next =
			e.key === 'ArrowDown' || e.key === 'ArrowRight' ? Math.min(last, at + 1)
			: e.key === 'ArrowUp' || e.key === 'ArrowLeft' ? (at < 0 ? last : Math.max(0, at - 1))
			: e.key === 'Home' ? 0
			: e.key === 'End' ? last
			: null;
		if (next === null) return;
		e.preventDefault();
		const s = slices[next];
		pick.hover = null;
		pick.focus = s.id;
		said = `${s.label}: ${exactDuration(s.seconds)}, ${share(s.seconds)}.`;
	}
</script>

<ChartFrame {title} {meta} {notes} table={rows.length ? table : undefined}>
	{#if rows.length === 0}
		<p class="pxc-readout">{empty}</p>
	{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -- one tab stop, arrow keys inside, a live readout: the composite-widget pattern -->
		<div
			class="wrap pxc-plot"
			role="group"
			tabindex="0"
			aria-label="{title}. Use the arrow keys to read each part."
			{onkeydown}
			onblur={() => ((pick.focus = null), (said = ''))}
		>
			<Donut parts={slices.map((s) => ({ id: s.id, value: s.seconds, colour: s.colour }))} bind:active={() => picked?.id ?? null, (id) => (pick.hover = id)} size={176} thickness={18}>
				{#key picked?.id}
					<div class="figure">
						<b class="mid num">{duration(picked?.seconds ?? total)}</b>
						<span>{picked ? share(picked.seconds) : unit}</span>
					</div>
				{/key}
			</Donut>
			<ul aria-label={title}>
				{#each slices as s (s.id)}
					<li
						class:on={picked?.id === s.id}
						onpointerenter={() => (pick.hover = s.id)}
						onpointerleave={() => (pick.hover = null)}
						onfocusin={() => (pick.focus = s.id)}
						onfocusout={() => (pick.focus = null)}
						title="{s.label}: {exactDuration(s.seconds)}"
					>
						<i data-mark data-dim={picked && picked.id !== s.id ? '' : undefined} style:background={s.colour} aria-hidden="true"></i>
						<span class="name">{#if s.href}<a href={s.href}>{s.label}</a>{:else}{s.label}{/if}</span>
						<b class="num">{duration(s.seconds)}</b>
						<span class="pct num">{share(s.seconds)}</span>
					</li>
				{/each}
			</ul>
			<p class="pxc-sr" aria-live="polite">{said}</p>
		</div>
	{/if}
</ChartFrame>

<style>
	.wrap {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: center;
		gap: var(--s-5);
	}
	.figure {
		display: flex;
		flex-direction: column;
		align-items: center;
	}
	@media (prefers-reduced-motion: no-preference) {
		.figure {
			animation: swap var(--m-in) var(--ease);
		}
		li {
			transition: background-color var(--m-out) var(--ease);
		}
	}
	@keyframes swap {
		from {
			opacity: 0.2;
		}
	}
	.mid {
		font-size: var(--text-xl);
		font-weight: 600;
		letter-spacing: -0.02em;
		white-space: nowrap;
	}
	.wrap :global(.centre span) {
		color: var(--muted);
		font-size: var(--text-xs);
	}
	ul {
		flex: 1 1 18rem;
		min-width: 0;
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: var(--text-md);
	}
	li {
		display: flex;
		align-items: center;
		gap: var(--s-2);
		padding: 5px 8px;
		border-radius: 8px;
	}
	li.on {
		background: var(--hover);
	}
	i {
		width: 10px;
		height: 10px;
		flex: none;
		border-radius: 3px;
	}
	.name {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.name a {
		color: inherit;
		text-underline-offset: 3px;
	}
	li b {
		font-weight: 500;
	}
	li .pct {
		width: 4ch;
		flex: none;
		color: var(--muted);
		text-align: right;
	}
	@media (forced-colors: active) {
		i {
			border: 1px solid CanvasText;
		}
	}
</style>
