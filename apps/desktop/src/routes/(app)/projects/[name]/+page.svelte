<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { page } from '$app/state';
	import { getSource } from '$lib/data/source';
	import { Loader } from '$lib/data/load.svelte';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { viewQuery } from '$lib/data/view.svelte';
	import { duration, kindInfo, unixDate, unreported } from '$lib/data/format';
	import { manageSource, type ProjectSettings } from '$lib/data/extra';
	import { RankedBars } from '$lib/charts';
	import Mirror from '$lib/charts/Mirror.svelte';
	import { ErrorState, InfoButton, PageHeader, Skeleton } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import { dayColumns, tallest } from '$lib/pages/columns';
	import StatStrip from '$lib/pages/projects/StatStrip.svelte';
	import Section from '$lib/pages/projects/Section.svelte';
	import ProjectSettingsPanel from '$lib/pages/projects/ProjectSettingsPanel.svelte';
	import type { Project } from '$lib/data/types';

	const name = $derived(page.params.name ?? '');
	const loader = new Loader<Project>((signal) => getSource().project(name, signal));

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
	onMount(() => void settings.run());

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

<svelte:head><title>{name} · Projects · Parallax</title></svelte:head>

<div class="page">
	<div class="crumb"><a class="back" href="/projects{viewQuery()}">← All projects</a></div>
	<PageHeader title={name || 'Project'} sample={dashboard.isSample} />

	<PageState state={loader.state} onretry={() => void loader.run()} what="this project">
		{#snippet children(p)}
			{@const days = dayColumns(p.days)}
			<section class="box ink-field" aria-labelledby="project-time">
				<h2 id="project-time" class="sr-only">Time on this project</h2>
				<div class="stats">
					<StatStrip
						items={[
							{ label: 'Counted time, all time', value: duration(p.total_counted_s), counted: true },
							{ label: 'Counted, last 7 days', value: duration(p.week_counted_s) },
							{ label: 'Agent runtime, last 7 days', value: duration(p.week_agent_s) }
						]}
					/>
				</div>
				<Mirror
					columns={days}
					max={tallest(days)}
					label="Counted time and agent runtime per day"
					unit="day"
					height={180}
					title="Last 30 days"
					heading={2}
					notes={[`First seen ${unixDate(p.first_seen)}, last seen ${unixDate(p.last_seen)}. Agent runtime for all time is not reported.`, 'Agent runtime is not added to counted time.']}
				/>
			</section>

			<section class="box split" aria-label="Counted time by kind and by language">
				<RankedBars
					title="Kinds of counted time"
					meta={['Last 30 days']}
					rows={p.classes.map((c) => ({ id: c.id, label: kindInfo(c.id).label, seconds: c.seconds, colour: 'var(--neutral)' }))}
					shareOf={p.classes.reduce((s, c) => s + c.seconds, 0)}
					empty="No counted time in the last 30 days."
				/>
				<RankedBars
					title="Languages"
					meta={['Last 30 days']}
					notes={['Counted time only.']}
					rows={p.languages.map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds, colour: 'var(--neutral)' }))}
					shareOf={p.languages.reduce((s, l) => s + l.seconds, 0)}
					empty="No editor plugin reported a language."
				/>
			</section>

			<Section title="Recent commits" note={dashboard.isSample ? 'Invented sample commits: no repository, no link.' : undefined}>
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
		{/snippet}
	</PageState>
</div>

<style>
	.page {
		display: grid;
		gap: var(--s-4);
		align-content: start;
	}
	.crumb {
		margin-bottom: calc(var(--s-4) * -1);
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
	.stats {
		margin-bottom: var(--s-6);
	}
	.split {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr));
		align-items: start;
		gap: var(--s-6);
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
		font-size: 14px;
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
