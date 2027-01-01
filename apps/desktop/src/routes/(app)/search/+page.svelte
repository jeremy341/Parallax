<script lang="ts">
	// Search over every day this computer has a log for: projects, apps and editors, commits, notes and snapshots.
	// What was asked is kept in the address, so going back to the page finds it again.
	import { onMount, untrack } from 'svelte';
	import { replaceState } from '$app/navigation';
	import { iso, shiftIso } from '$lib/data/analytics';
	import { shortDate } from '$lib/data/format';
	import type { SearchFound, SearchKind } from '$lib/extras/types';
	import { search } from '$lib/ipc';
	import { toolName } from '$lib/pages/agent-apps';
	import { Button, EmptyState, ErrorState, PageHeader, Select, Skeleton } from '$lib/ui';

	const KINDS: Record<SearchKind, string> = { project: 'Project', tool: 'App or editor', commit: 'Commit', note: 'Note', snapshot: 'Snapshot' };
	/** The Day page reads this many days back. */
	const DAY_REACH = 89;

	let text = $state('');
	let project = $state('');
	let from = $state('');
	let to = $state('');
	let found = $state.raw<SearchFound | null>(null);
	let error = $state<string | null>(null);
	let busy = $state(false);
	let ready = $state(false);

	const asked = $derived(!!(text.trim() || project || from || to));
	const oldestDay = shiftIso(iso(new Date()), -DAY_REACH);

	let turn = 0;
	async function run() {
		const mine = ++turn;
		busy = true;
		try {
			const next = await search({ text: text.trim(), project: project || null, from: from || null, to: to || null });
			// A newer search may have started meanwhile.
			if (mine !== turn) return;
			found = next;
			error = null;
		} catch (reason) {
			if (mine === turn) error = reason instanceof Error ? reason.message : String(reason);
		} finally {
			if (mine === turn) busy = false;
		}
	}

	function keep() {
		const query = new URLSearchParams(Object.entries({ q: text.trim(), project, from, to }).filter(([, v]) => v));
		try {
			replaceState(`/search${query.size ? `?${query}` : ''}`, {});
		} catch {
			// The router may not be up yet; the address is only a convenience.
		}
	}

	onMount(() => {
		const query = new URLSearchParams(location.search);
		[text, project, from, to] = ['q', 'project', 'from', 'to'].map((k) => query.get(k) ?? '');
		ready = true;
	});

	// Asked again a moment after the last change.
	$effect(() => {
		void [text, project, from, to];
		if (!ready) return;
		const wait = setTimeout(() => {
			untrack(() => {
				keep();
				void run();
			});
		}, 250);
		return () => clearTimeout(wait);
	});

	const days = $derived.by(() => {
		const out: { date: string; hits: SearchFound['hits'] }[] = [];
		for (const hit of found?.hits ?? []) {
			if (out.at(-1)?.date !== hit.date) out.push({ date: hit.date, hits: [] });
			out.at(-1)!.hits.push(hit);
		}
		return out;
	});
	const dayTitle = (date: string) => `${shortDate(date)}, ${date.slice(0, 4)}`;
	const clear = () => ([text, project, from, to] = ['', '', '', '']);
</script>

<svelte:head><title>Search · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Search" description="Projects, apps and editors, commits, notes and snapshots, on every day this computer has a log for." />

	<search class="box ask">
		<label class="sr-only" for="q">Search for</label>
		<!-- svelte-ignore a11y_autofocus -->
		<input id="q" type="search" placeholder="A project, a commit message, a word from a note" autocomplete="off" autofocus bind:value={text} />
		<div class="filters">
			<Select label="Project" options={[{ value: '', label: 'Every project' }, ...(found?.projects ?? (project ? [project] : [])).map((p) => ({ value: p, label: p }))]} bind:value={project} />
			<label>From<input type="date" max={to || undefined} bind:value={from} /></label>
			<label>To<input type="date" min={from || undefined} bind:value={to} /></label>
			{#if asked}<Button size="sm" icon="x" onclick={clear}>Clear</Button>{/if}
		</div>
	</search>

	<p class="quiet" role="status">
		{#if asked && found && !busy}
			{found.total === 0 ? 'Nothing found.' : found.total > found.hits.length ? `The newest ${found.hits.length} of ${found.total} results. Narrow the dates to see older ones.` : `${found.total} ${found.total === 1 ? 'result' : 'results'}.`}
		{:else if busy && asked}
			Searching.
		{/if}
	</p>

	{#if error}
		<ErrorState title="Search did not work" message={error} onretry={() => void run()} />
	{:else if !found}
		<Skeleton height="120px" />
	{:else if !asked}
		<EmptyState icon="search" title="Type to search" description={found.first_day ? `The log on this computer starts on ${dayTitle(found.first_day)}.` : 'Nothing has been logged on this computer yet.'} />
	{:else if days.length}
		{#each days as day (day.date)}
			<section class="box">
				<div class="card-head">
					<h2>{dayTitle(day.date)}</h2>
					{#if day.date >= oldestDay}<a href="/day?date={day.date}">Open the day</a>{/if}
				</div>
				<ul>
					{#each day.hits as hit, i (i)}
						<li>
							<span class="kind">{KINDS[hit.kind]}</span>
							<span class="text">
								{#if hit.kind === 'project'}
									<a href="/projects/{encodeURIComponent(hit.text)}">{hit.text}</a>
								{:else if hit.kind === 'snapshot'}
									<a href="/snapshots">{hit.text || 'Snapshot without a note'}</a>
								{:else}
									{hit.kind === 'tool' ? toolName(hit.text) : hit.text}
								{/if}
							</span>
							<span class="where">{[hit.kind === 'project' ? null : hit.project, hit.detail].filter(Boolean).join(' · ')}</span>
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	{/if}
</div>

<style>
	.ask {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
	}
	input {
		height: 36px;
		padding: 0 var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--well);
		color: var(--ink);
		font: inherit;
		font-size: var(--text-md);
	}
	input[type='search'] {
		width: 100%;
	}
	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--s-3);
	}
	.filters label {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: var(--text-sm);
		color: var(--muted);
	}
	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	li {
		display: grid;
		grid-template-columns: 100px minmax(0, 1fr) minmax(0, auto);
		align-items: baseline;
		gap: var(--s-3);
		padding: var(--s-2) 0;
		border-top: 1px solid var(--line);
		font-size: var(--text-md);
	}
	li:first-child {
		border-top: 0;
	}
	.kind,
	.where {
		font-size: var(--text-xs);
		color: var(--muted);
	}
	.where {
		text-align: right;
		overflow-wrap: anywhere;
	}
	.text {
		overflow-wrap: anywhere;
		white-space: pre-wrap;
	}
</style>
