<script lang="ts">
	import { tick } from 'svelte';
	import { FILTERS, RANGES, isRangeId, shiftIso, type FilterKey } from '$lib/data/analytics';
	import { osName, shortDate } from '$lib/data/format';
	import { filterChoices, view } from '$lib/data/view.svelte';
	import type { Dashboard } from '$lib/data/types';
	import { Icon } from '$lib/ui';

	interface Props {
		data: Dashboard;
		/** The page's own address, so a change keeps the app on the same page. */
		path: string;
		filters?: FilterKey[];
		/** Hide the date range (the Projects list may show its own). */
		noRange?: boolean;
	}
	let { data, path, filters = ['project', 'language', 'editor', 'os'], noRange = false }: Props = $props();

	const uid = $props.id();
	const hasHistory = $derived(data.history !== undefined);
	const earliest = $derived(shiftIso(data.today.date, -364));
	const defaults = $derived({ from: view.from || shiftIso(data.today.date, -29), to: view.to || data.today.date });
	const active = $derived(FILTERS.filter(([key]) => filters.includes(key)));

	const choices = (key: FilterKey, none: string) =>
		filterChoices(data, key)
			.map((v) => ({ value: v, label: v === '' ? none : key === 'os' ? osName(v) : v }))
			.sort((a, b) => a.label.localeCompare(b.label));
	const labelOf = (key: FilterKey, value: string, none: string) => (value === '' ? none : key === 'os' ? osName(value) : value);

	const PANEL_PX = 256; // the panel's width
	const backwards = $derived(view.range === 'custom' && defaults.from > defaults.to);

	/** A date input reports every keystroke of a year, so only a date inside the history is taken. */
	function setDate(which: 'from' | 'to', value: string) {
		if (value && (value < earliest || value > data.today.date)) return;
		const next = { ...defaults, [which]: value };
		view.setRange('custom', next.from, next.to, path);
	}

	let openKey = $state<FilterKey | null>(null);
	let query = $state('');
	let root: HTMLDivElement | undefined = $state();
	let search: HTMLInputElement | undefined = $state();

	/** Opens towards the left when the panel would run past the right edge of the bar. */
	let flip = $state(false);
	function place(key: FilterKey) {
		const at = root?.querySelector<HTMLElement>(`[data-key="${key}"]`)?.getBoundingClientRect();
		const bar = root?.getBoundingClientRect();
		flip = !!at && !!bar && at.left + PANEL_PX > bar.right && at.right - PANEL_PX >= bar.left;
	}
	async function show(key: FilterKey) {
		place(key);
		openKey = key;
		query = '';
		await tick();
		search?.focus();
	}
	function close(refocus = true) {
		const key = openKey;
		openKey = null;
		query = '';
		if (refocus && key) root?.querySelector<HTMLButtonElement>(`[data-key="${key}"]`)?.focus();
	}
	async function toggle(key: FilterKey, value: string) {
		const now = view.filters[key] ?? [];
		view.setFilter(key, now.includes(value) ? now.filter((v) => v !== value) : [...now, value], path);
		await tick();
		place(key); // the button's new summary can move it to another line
	}
	function onWindowPointer(e: PointerEvent) {
		if (openKey && root && !root.contains(e.target as Node)) close(false);
	}
	const chips = $derived(
		FILTERS.flatMap(([key, label, none]) => (filters.includes(key) ? (view.filters[key] ?? []).map((v) => ({ key, label, text: labelOf(key, v, none), value: v })) : []))
	);
	function remove(key: FilterKey, value: string) {
		view.setFilter(key, (view.filters[key] ?? []).filter((v) => v !== value), path);
	}
</script>

<svelte:window onpointerdown={onWindowPointer} />

<!-- svelte-ignore a11y_no_static_element_interactions -- Escape closes the open panel; the buttons inside are the real controls -->
<div class="wrap" bind:this={root} onkeydown={(e) => e.key === 'Escape' && openKey && (e.stopPropagation(), close())}>
	<div class="bar" role="group" aria-label="Date range and filters">
		{#if !noRange}
			<label class="ctl">
				<span class="k">Range</span>
				<select
					value={view.range}
					onchange={(e) => {
						const v = e.currentTarget.value;
						if (isRangeId(v)) view.setRange(v, defaults.from, defaults.to, path);
					}}
				>
					{#each RANGES as [id, label] (id)}<option value={id}>{label}</option>{/each}
				</select>
				<Icon name="chevron-down" size={14} />
			</label>
			{#if view.range === 'custom'}
				<label class="ctl">
					<span class="k">From</span>
					<input type="date" min={earliest} max={data.today.date} value={defaults.from} onchange={(e) => setDate('from', e.currentTarget.value)} />
				</label>
				<label class="ctl">
					<span class="k">To</span>
					<input type="date" min={earliest} max={data.today.date} value={defaults.to} onchange={(e) => setDate('to', e.currentTarget.value)} />
				</label>
			{/if}
		{/if}
		{#each active as [key, label, none] (key)}
			{@const off = !hasHistory && (key === 'editor' || key === 'os')}
			{@const picked = view.filters[key] ?? []}
			<div class="menu">
				<button
					type="button"
					class="ctl"
					data-key={key}
					aria-expanded={openKey === key}
					aria-controls="{uid}-{key}"
					disabled={off}
					title={off ? `${label} needs the detailed activity history, which this server does not send.` : undefined}
					onclick={() => (openKey === key ? close() : void show(key))}
				>
					<span class="k">{label}</span>
					<span class="v">{picked.length === 0 ? 'All' : `${picked.length} chosen`}</span>
					<Icon name="chevron-down" size={14} />
				</button>
				{#if openKey === key}
					{@const shown = choices(key, none).filter((c) => c.label.toLowerCase().includes(query.trim().toLowerCase()))}
					<div class="panel" class:flip id="{uid}-{key}" role="group" aria-label="{label} filter">
						<input bind:this={search} class="search" type="search" placeholder="Search {label.toLowerCase()}" aria-label="Search {label.toLowerCase()}" bind:value={query} />
						<ul>
							{#each shown as c (c.value)}
								<li>
									<label>
										<input type="checkbox" checked={picked.includes(c.value)} onchange={() => toggle(key, c.value)} />
										<span>{c.label}</span>
									</label>
								</li>
							{:else}
								<li class="none">No match</li>
							{/each}
						</ul>
						<p class="foot">{picked.length ? 'Several choices are OR.' : 'Nothing chosen means All.'}</p>
					</div>
				{/if}
			</div>
		{/each}
	</div>

	{#if chips.length > 0}
		<ul class="chips" aria-label="Active filters">
			{#each chips as c (c.key + c.value)}
				<li>
					<span class="chip">{c.label}: {c.text}</span><button type="button" class="x" aria-label="Remove {c.label} filter {c.text}" onclick={() => remove(c.key, c.value)}>
						<Icon name="close" size={12} />
					</button>
				</li>
			{/each}
			<li><button type="button" class="clear" onclick={() => view.clearFilters(path)}>Clear all</button></li>
		</ul>
	{/if}

	{#if !hasHistory}
		<p class="note">This server sends daily totals only, so some filters and breakdowns are not available.</p>
	{/if}
	{#if !noRange && backwards}
		<p class="note warn" role="alert">“From” is after “To”, so no days are selected.</p>
	{:else if !noRange && view.range === 'custom'}
		<p class="note">Custom range, up to 12 months back: {shortDate(defaults.from)} to {shortDate(defaults.to)}.</p>
	{/if}
</div>

<style>
	.wrap {
		display: grid;
		gap: var(--s-2);
		padding: var(--s-2) var(--s-3);
		border: 1px solid var(--line);
		border-radius: var(--r-card);
		background: var(--bg);
	}
	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--s-1);
	}
	.menu {
		position: relative;
	}
	.ctl {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: var(--control-h);
		padding: 0 var(--s-3);
		border: 1px solid var(--control-line);
		border-radius: 999px;
		background: var(--control-bg);
		color: var(--muted);
		font: inherit;
		font-size: 13px;
		cursor: pointer;
		transition: background var(--m-in) var(--ease);
	}
	.ctl:hover:not(:disabled) {
		background: var(--control-hover);
	}
	.ctl:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}
	.ctl:focus-visible,
	.ctl:has(:focus-visible),
	.x:focus-visible,
	.clear:focus-visible,
	.search:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.ctl :global(svg) {
		color: var(--faint);
	}
	.v,
	select,
	input[type='date'] {
		color: var(--ink);
		font: inherit;
		font-weight: 500;
	}
	select,
	input[type='date'] {
		border: 0;
		background: transparent;
		padding: 0;
		cursor: pointer;
		color-scheme: light dark;
		appearance: none;
		field-sizing: content;
	}
	select:focus-visible,
	input[type='date']:focus-visible {
		outline: none;
	}
	select option {
		background: var(--raised);
		color: var(--ink);
	}
	.panel {
		position: absolute;
		z-index: 20;
		top: calc(100% + 4px);
		left: 0;
		display: grid;
		gap: var(--s-2);
		width: 16rem;
		max-width: 80vw;
		padding: var(--s-2);
		border-radius: 8px;
		background: var(--raised);
		box-shadow: 0 0 0 1px var(--line), var(--shadow-pop, 0 8px 24px rgb(0 0 0 / 0.14));
	}
	.panel.flip {
		left: auto;
		right: 0;
	}
	.search {
		height: var(--control-h);
		padding: 0 var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--surface);
		color: var(--ink);
		font: inherit;
		font-size: 13px;
	}
	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.panel ul {
		max-height: 13rem;
		overflow: auto;
	}
	.panel label {
		display: flex;
		align-items: center;
		gap: var(--s-2);
		min-height: 32px;
		padding: 0 var(--s-2);
		border-radius: 8px;
		font-size: 13px;
		color: var(--ink);
		cursor: pointer;
	}
	.panel label:hover {
		background: var(--surface);
	}
	.panel label input {
		accent-color: var(--accent);
	}
	.none {
		padding: var(--s-2);
		color: var(--muted);
		font-size: 13px;
	}
	.foot {
		margin: 0;
		padding: 0 var(--s-2);
		color: var(--muted);
		font-size: 12px;
	}
	.chips {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--s-3);
		font-size: 13px;
	}
	.chips li {
		display: inline-flex;
		align-items: center;
		gap: 2px;
	}
	.chip {
		color: var(--ink);
	}
	.x,
	.clear {
		display: inline-flex;
		align-items: center;
		padding: 2px;
		border: 0;
		border-radius: 6px;
		background: none;
		color: var(--muted);
		font: inherit;
		cursor: pointer;
	}
	.clear {
		padding: 2px 4px;
		text-decoration: underline;
		text-underline-offset: 3px;
	}
	.x:hover,
	.clear:hover {
		color: var(--ink);
	}
	.note {
		margin: 0;
		color: var(--muted);
		font-size: 12px;
	}
	.note.warn {
		color: var(--warn);
	}
</style>
