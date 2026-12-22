<script lang="ts">
	import FilterMenu from './FilterMenu.svelte';
	import { FILTERS, RANGES, isRangeId, shiftIso, type FilterKey } from '$lib/data/analytics';
	import { osName, shortDate } from '$lib/data/format';
	import { filterChoices, view } from '$lib/data/view.svelte';
	import type { Dashboard } from '$lib/data/types';

	interface Props {
		data: Dashboard;
		/** Which filters make sense on this page. */
		filters?: FilterKey[];
		/** Hide the date range (the Projects list shows its own). */
		noRange?: boolean;
		/** The page's own address, so a change keeps the app on the same page. */
		path: string;
	}
	let { data, filters = ['project', 'language', 'editor', 'os'], noRange = false, path }: Props = $props();

	const hasHistory = $derived(data.history !== undefined);
	const earliest = $derived(shiftIso(data.today.date, -364));
	const choices = (key: FilterKey, none: string) =>
		filterChoices(data, key)
			.map((v) => ({ value: v, label: v === '' ? none : key === 'os' ? osName(v) : v }))
			.sort((a, b) => a.label.localeCompare(b.label));
</script>

<div class="bar" role="group" aria-label="Date range and filters">
	{#if !noRange}
		<label class="range">
			<span class="k">Range</span>
			<select
				value={view.range}
				onchange={(e) => {
					const v = e.currentTarget.value;
					if (isRangeId(v)) view.setRange(v, view.from || shiftIso(data.today.date, -29), view.to || data.today.date, path);
				}}
			>
				{#each RANGES as [id, label] (id)}<option value={id}>{label}</option>{/each}
			</select>
		</label>
		{#if view.range === 'custom'}
			<label class="date"
				><span class="k">From</span><input type="date" min={earliest} max={data.today.date} value={view.from || shiftIso(data.today.date, -29)} onchange={(e) => view.setRange('custom', e.currentTarget.value, view.to || data.today.date, path)} /></label
			>
			<label class="date"
				><span class="k">To</span><input type="date" min={earliest} max={data.today.date} value={view.to || data.today.date} onchange={(e) => view.setRange('custom', view.from || shiftIso(data.today.date, -29), e.currentTarget.value, path)} /></label
			>
		{/if}
	{/if}
	{#each FILTERS.filter(([key]) => filters.includes(key)) as [key, label, none] (key)}
		<FilterMenu
			{label}
			choices={choices(key, none)}
			selected={view.filters[key] ?? []}
			onchange={(values) => view.setFilter(key, values, path)}
			disabled={!hasHistory && (key === 'editor' || key === 'os')}
			disabledNote="{label} needs the detailed activity history, which this server does not send."
		/>
	{/each}
	{#if view.filterCount > 0}
		<button type="button" class="clear" onclick={() => view.clearFilters(path)}>Clear filters</button>
	{/if}
</div>
{#if !hasHistory}
	<p class="note">This server sends daily totals only. Editor and system filters, hourly charts and weekly project bars need the detailed history.</p>
{/if}
{#if !noRange && view.range === 'custom'}
	<p class="note">Custom range, up to 12 months back{view.from && view.to ? `: ${shortDate(view.from)} to ${shortDate(view.to)}` : ''}.</p>
{/if}

<style>
	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 8px;
	}
	.range,
	.date {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 36px;
		padding: 0 4px 0 12px;
		border: 1px solid var(--line);
		border-radius: var(--r-control, 10px);
		background: var(--bg);
		font-size: 13px;
	}
	.k {
		color: var(--muted);
	}
	select,
	input[type='date'] {
		height: 28px;
		border: 0;
		border-radius: 8px;
		background: transparent;
		color: var(--ink);
		font: inherit;
		font-weight: 500;
		color-scheme: light dark;
	}
	select option {
		background: var(--raised);
		color: var(--ink);
	}
	select:focus-visible,
	input[type='date']:focus-visible,
	.clear:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.clear {
		height: 36px;
		padding: 0 8px;
		border: 0;
		border-radius: var(--r-control, 10px);
		background: none;
		color: var(--muted);
		font: inherit;
		font-size: 13px;
		text-decoration: underline;
		text-underline-offset: 3px;
		cursor: pointer;
	}
	.clear:hover {
		color: var(--ink);
	}
	.note {
		margin: 8px 0 0;
		color: var(--muted);
		font-size: 12px;
	}
</style>
