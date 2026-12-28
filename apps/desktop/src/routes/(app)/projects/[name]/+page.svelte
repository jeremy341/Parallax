<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { page } from '$app/state';
	import { getSource } from '$lib/data/source';
	import { Loader } from '$lib/data/load.svelte';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { viewQuery } from '$lib/data/view.svelte';
	import { duration, projectName, unixDate, unreported } from '$lib/data/format';
	import { asTotals, mapParts, ringParts } from '$lib/data/parts';
	import Donut from '$lib/charts/Donut.svelte';
	import Treemap from '$lib/charts/Treemap.svelte';
	import { manageSource, type ProjectSettings } from '$lib/data/extra';
	import DayColumns from '$lib/calm/DayColumns.svelte';
	import Facts from '$lib/calm/Facts.svelte';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import { brandColour } from '$lib/data/brand';
	import { columnsOf } from '$lib/data/day-columns';
	import { splitOf, splitParts, splitSum } from '$lib/data/split';
	import { ErrorState, InfoButton, PageHeader, Skeleton } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Section from '$lib/pages/projects/Section.svelte';
	import ProjectSettingsPanel from '$lib/pages/projects/ProjectSettingsPanel.svelte';
	import type { Project } from '$lib/data/types';

	const name = $derived(page.params.name ?? '');
	const loader = new Loader<Project>(
		(signal) => getSource().project(name, signal),
		() => getSource().timeoutMs
	);

	/** The commit table starts short; the rest is one button away. */
	const FIRST_COMMITS = 5;
	let allCommits = $state(false);

	$effect(() => {
		dashboard.ensure(page.url); // applies a sample state from the address
		void name;
		allCommits = false;
		untrack(() => void loader.run());
		return () => loader.cancel();
	});

	/** Archive and repository for this project. Loaded once on open; changes replace one entry in place. */
	const settings = new Loader<ProjectSettings[]>(() => manageSource.projectSettings());
	onMount(() => {
		if (!dashboard.isLocal) void settings.run();
	});

	let refreshing = $state(false);
	async function refresh() {
		refreshing = true;
		await loader.run(true);
		refreshing = false;
	}

	/** A project with no saved settings yet: the server's own values, not zeros. */
	function currentSettings(p: Project, list: ProjectSettings[]): ProjectSettings {
		return (
			list.find((s) => s.name === p.name) ?? {
				name: p.name,
				archived: p.archived ?? false,
				repo_url: p.repo_url,
				repo_suggested: p.repo_suggested ?? false
			}
		);
	}

	function changed(next: ProjectSettings) {
		if (settings.state.status !== 'ready') return;
		const list = settings.state.data;
		settings.state = {
			status: 'ready',
			data: list.some((s) => s.name === next.name) ? list.map((s) => (s.name === next.name ? next : s)) : [...list, next]
		};
	}
</script>

<svelte:head><title>{projectName(name)} · Projects · Parallax</title></svelte:head>

<div class="page">
	<div class="crumb"><a class="back" href="/projects{viewQuery()}">← All projects</a></div>
	<PageHeader title={name ? projectName(name) : 'Project'} sample={dashboard.isSample} local={dashboard.isLocal ? { rule: dashboard.note?.rule, busy: refreshing || loader.state.status === 'loading', onrefresh: () => void refresh() } : undefined} />

	<PageState state={loader.state} onretry={() => void loader.run()} what="this project">
		{#snippet children(p)}
			{@const split = splitOf(p.classes.map((c) => ({ kind: c.id, seconds: c.seconds })))}
			{@const month = p.days.reduce((sum, d) => sum + d.counted_s, 0)}
			<p class="seen-line mono">{dashboard.isLocal ? 'Counted from' : 'First seen'} {unixDate(p.first_seen)} · {dashboard.isLocal ? 'last on' : 'last seen'} {unixDate(p.last_seen)}</p>

			<section class="hero-card" aria-label="This project">
				<div class="hero-main">
					<p class="hero-label">Counted, last 30 days</p>
					<p class="hero-total num">{duration(month)}</p>
					{#if splitSum(split) > 0}
						<SplitKey label="Counted time by activity, last 30 days" parts={splitParts(split)} />
					{/if}
				</div>
				<Facts
					items={[
						{ label: 'Last 7 days', value: duration(p.week_counted_s), note: 'counted' },
						...(p.week_agent_s === undefined ? [] : [{ label: 'Agent runtime', value: duration(p.week_agent_s), note: 'last 7 days, not added', striped: true }]),
						{ label: dashboard.isLocal ? 'Last 90 days' : 'All time', value: duration(p.total_counted_s), note: 'counted' },
						{ label: 'Commits', value: String(p.commit_count) }
					]}
				/>
			</section>

			<section class="box" aria-labelledby="days-h">
				<div class="card-head"><h2 id="days-h">Last 30 days</h2></div>
				<DayColumns columns={columnsOf(p.days)} label={dashboard.isLocal ? 'Counted time per day' : 'Counted time and agent runtime per day'} noAgent={dashboard.isLocal} />
			</section>

			<!-- This computer's report says which app and which language; a server says languages only. -->
			{#if p.apps?.length}
				<div class="two-up">
					<section class="box" aria-labelledby="apps-h">
						<div class="card-head"><h2 id="apps-h">Apps and editors</h2><span class="hint">Last 30 days</span></div>
						<Donut label="Counted time by app or editor" parts={ringParts(asTotals(p.apps), 'editor', unreported)} />
					</section>
					<section class="box" aria-labelledby="languages-h">
						<div class="card-head"><h2 id="languages-h">Languages</h2><span class="hint">Last 30 days</span></div>
						<Treemap label="Counted time by language" parts={mapParts(asTotals(p.languages))} />
					</section>
				</div>
			{:else if !dashboard.isLocal}
				<section class="box" aria-labelledby="languages-h">
					<div class="card-head"><h2 id="languages-h">Languages</h2><span class="hint">Last 30 days</span></div>
					<SeriesList rows={p.languages.map((l) => ({ key: l.name, label: unreported(l.name), value: l.seconds, colour: brandColour('language', l.name) }))} empty="No editor plugin reported a language." />
				</section>
			{/if}

			<Section title="Recent commits" note={dashboard.isSample ? 'Invented sample commits: no repository, no link.' : dashboard.isLocal ? 'Commits made in this computer’s repositories in the last 90 days. Pulled ones are left out.' : undefined}>
				{#snippet actions()}
					<div class="seen">
						<span class="muted">{p.commit_count} seen</span>
						<InfoButton label="About Recent commits" text={['Commits are context only. They add no time.']} />
					</div>
				{/snippet}
				{#if p.commits.length === 0}
					<p class="muted">No commits seen yet.</p>
				{:else}
					<div class="scroll">
						<table id="commits">
							<caption class="sr-only">Recent commits</caption>
							<thead><tr><th scope="col">Commit</th><th scope="col">When</th><th scope="col" class="n">Files</th><th scope="col" class="n">Added</th><th scope="col" class="n">Removed</th></tr></thead>
							<tbody>
								{#each allCommits ? p.commits : p.commits.slice(0, FIRST_COMMITS) as c (c.short)}
									<tr>
										<th scope="row"><code>{c.short}</code></th>
										<td>{unixDate(c.at)}</td>
										<td class="n">{c.files}</td>
										<td class="n">+{c.added}</td>
										<td class="n">−{c.removed}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					{#if p.commits.length > FIRST_COMMITS}
						<button type="button" class="more" aria-expanded={allCommits} aria-controls="commits" onclick={() => (allCommits = !allCommits)}>
							{allCommits ? 'Show fewer' : `Show ${p.commits.length - FIRST_COMMITS} more`}
						</button>
					{/if}
				{/if}
			</Section>

			{#if !dashboard.isLocal}
			<Section title="Project settings" note="Until this app is connected to your account, changes here only change sample data.">
				{#if settings.state.status === 'loading'}
					<div aria-busy="true">
						<span class="sr-only" role="status">Loading project settings</span>
						<Skeleton lines={2} />
					</div>
				{:else if settings.state.status === 'error'}
					<ErrorState
						title="Project settings could not be loaded"
						message="The archive status and repository link cannot be shown until they arrive."
						detail={settings.state.error.message}
						onretry={() => void settings.run()}
					/>
				{:else}
					<ProjectSettingsPanel settings={currentSettings(p, settings.state.data)} onchange={changed} />
				{/if}
			</Section>
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page {
		display: grid;
		gap: var(--s-3);
		align-content: start;
	}
	.crumb {
		margin-bottom: calc(var(--s-3) * -1);
	}
	/* Above the title, whose letters reach past its tight line box. */
	.back {
		position: relative;
		z-index: 1;
		color: var(--muted);
		font-size: 13px;
		text-decoration: none;
		border-radius: 6px;
	}
	.back:hover {
		color: var(--ink);
	}
	.back:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.muted {
		margin: 0;
		font-size: 13px;
		color: var(--muted);
	}
	.seen {
		display: flex;
		align-items: center;
		gap: var(--s-1);
	}
	.seen-line {
		margin: calc(var(--s-3) * -1) 0 0;
		color: var(--muted);
		font-size: var(--text-xs);
	}
	.more {
		margin-top: var(--s-2);
		padding: var(--s-1) 0;
		border: 0;
		border-radius: 6px;
		background: none;
		color: var(--muted);
		font-size: 13px;
		cursor: pointer;
	}
	.more:hover {
		color: var(--ink);
	}
	.scroll {
		overflow-x: auto;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-md);
		font-variant-numeric: tabular-nums;
	}
	th,
	td {
		padding: 12px var(--s-3);
		text-align: left;
		white-space: nowrap;
	}
	thead th {
		padding-top: 0;
		color: var(--muted);
		font-size: 13px;
		font-weight: 500;
	}
	tbody tr {
		border-top: 1px solid var(--line);
	}
	tbody tr:hover {
		background: var(--hover);
	}
	tbody th {
		font-weight: 500;
	}
	.n {
		text-align: right;
	}
	code {
		font-family: var(--mono);
		font-size: 13px;
	}
</style>
