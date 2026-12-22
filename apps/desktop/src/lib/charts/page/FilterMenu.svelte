<script lang="ts">
	import { tick } from 'svelte';

	interface Choice {
		value: string;
		label: string;
	}
	interface Props {
		label: string;
		choices: Choice[];
		selected: string[];
		onchange: (values: string[]) => void;
		disabled?: boolean;
		disabledNote?: string;
	}
	let { label, choices, selected, onchange, disabled = false, disabledNote }: Props = $props();

	const uid = $props.id();
	let open = $state(false);
	let query = $state('');
	let root: HTMLDivElement | undefined = $state();
	let trigger: HTMLButtonElement | undefined = $state();
	let search: HTMLInputElement | undefined = $state();

	const shown = $derived(choices.filter((c) => c.label.toLowerCase().includes(query.trim().toLowerCase())));
	const summary = $derived(
		selected.length === 0 ? 'All' : selected.length === 1 ? (choices.find((c) => c.value === selected[0])?.label ?? selected[0]) : `${selected.length} chosen`
	);

	function toggle(value: string) {
		onchange(selected.includes(value) ? selected.filter((v) => v !== value) : [...selected, value]);
	}
	async function show() {
		open = true;
		await tick();
		search?.focus();
	}
	function close(refocus = true) {
		open = false;
		query = '';
		if (refocus) trigger?.focus();
	}
	function onWindowPointer(e: PointerEvent) {
		if (open && root && !root.contains(e.target as Node)) close(false);
	}
</script>

<svelte:window onpointerdown={onWindowPointer} />

<!-- svelte-ignore a11y_no_static_element_interactions -- Escape closes the open panel; the buttons inside are the real controls -->
<div class="menu" bind:this={root} onkeydown={(e) => e.key === 'Escape' && open && (e.stopPropagation(), close())}>
	<button
		bind:this={trigger}
		type="button"
		class="trigger"
		class:on={selected.length > 0}
		aria-expanded={open}
		aria-controls="{uid}-panel"
		{disabled}
		title={disabled ? disabledNote : undefined}
		onclick={() => (open ? close() : show())}
	>
		<span class="k">{label}</span>
		<span class="v">{summary}</span>
		<svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 3.5 5 6.5 8 3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
	</button>
	{#if open}
		<div class="panel" id="{uid}-panel" role="group" aria-label="{label} filter">
			<input bind:this={search} class="search" type="search" placeholder="Search {label.toLowerCase()}" aria-label="Search {label.toLowerCase()}" bind:value={query} />
			<ul>
				{#each shown as c (c.value)}
					<li>
						<label>
							<input type="checkbox" checked={selected.includes(c.value)} onchange={() => toggle(c.value)} />
							<span>{c.label}</span>
						</label>
					</li>
				{:else}
					<li class="none">No match</li>
				{/each}
			</ul>
			<div class="foot">
				<span>{selected.length ? `${selected.length} chosen. Several choices are OR.` : 'Nothing chosen means All.'}</span>
				<button type="button" onclick={() => onchange([])} disabled={selected.length === 0}>Clear</button>
			</div>
		</div>
	{/if}
</div>

<style>
	.menu {
		position: relative;
	}
	.trigger {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 36px;
		padding: 0 12px;
		border: 0;
		border-radius: var(--r-control, 10px);
		background: var(--surface);
		color: var(--ink);
		font: inherit;
		font-size: 13px;
		cursor: pointer;
	}
	.trigger:hover:not(:disabled) {
		background: var(--line);
	}
	.trigger:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}
	.trigger:focus-visible,
	.foot button:focus-visible,
	.search:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.k {
		color: var(--muted);
	}
	.v {
		max-width: 9rem;
		overflow: hidden;
		font-weight: 500;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.trigger.on .v {
		color: var(--accent);
	}
	.panel {
		position: absolute;
		z-index: 20;
		top: calc(100% + 6px);
		left: 0;
		display: grid;
		gap: 8px;
		width: 16rem;
		max-width: 80vw;
		padding: 8px;
		border-radius: var(--r-card, 16px);
		background: var(--raised);
		box-shadow: var(--shadow-pop, 0 8px 28px rgb(0 0 0 / 0.18));
	}
	.search {
		height: 32px;
		padding: 0 12px;
		border: 0;
		border-radius: var(--r-control, 10px);
		background: var(--surface);
		color: inherit;
		font: inherit;
		font-size: 13px;
	}
	ul {
		max-height: 13rem;
		margin: 0;
		padding: 0;
		overflow: auto;
		list-style: none;
	}
	label {
		display: flex;
		align-items: center;
		gap: 8px;
		min-height: 32px;
		padding: 0 8px;
		border-radius: 8px;
		font-size: 14px;
		cursor: pointer;
	}
	label:hover {
		background: var(--surface);
	}
	label input {
		accent-color: var(--accent);
	}
	.none {
		padding: 8px;
		color: var(--muted);
		font-size: 13px;
	}
	.foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		padding: 0 4px;
		color: var(--muted);
		font-size: 12px;
	}
	.foot button {
		padding: 4px 8px;
		border: 0;
		border-radius: 8px;
		background: var(--surface);
		color: var(--ink);
		font: inherit;
		cursor: pointer;
	}
	.foot button:disabled {
		opacity: 0.4;
		cursor: default;
	}
</style>
