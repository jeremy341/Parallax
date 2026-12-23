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
	import { ErrorState, PageHeader, Skeleton } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import { dayColumns, tallest } from '$lib/pages/columns';
	import Figures from '$lib/pages/projects/Figures.svelte';
	import Section from '$lib/pages/projects/Section.svelte';
	import ProjectSettingsPanel from '$lib/pages/projects/ProjectSettingsPanel.svelte';
	import type { Project } from '$lib/data/types';

	const name = $derived(page.params.name ?? '');
	const loader = new Loader<Project>((signal) => getSource().project(name, signal));

	$effect(() => {
		dashboard.ensure(page.url); // applies a sample state from the address
		void name;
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
			<Figures
				items={[
					{ label: 'Counted time, all time', value: duration(p.total_counted_s), counted: true, lead: true, note: `First seen ${unixDate(p.first_seen)}, last seen ${unixDate(p.last_seen)}. Agent runtime for all time is not reported.` },
					{ label: 'Counted, last 7 days', value: duration(p.week_counted_s) },
					{ label: 'Agent runtime, last 7 days', value: duration(p.week_agent_s), note: 'Not added to counted time' },
					{ label: 'Commits seen', value: String(p.commit_count), note: 'Context only. They add no time.' }
				]}
			/>

			<Section title="Last 30 days" note="Your counted time above the line, agent runtime below, on one scale. The two are never added.">
				<Mirror columns={days} max={tallest(days)} label="Counted time and agent runtime per day" unit="day" height={180} />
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
			<div class="grid2">
				<Section>
					<RankedBars
						title="Kinds of counted time"
						meta={['Last 30 days']}
						rows={p.classes.map((c) => ({ id: c.id, label: kindInfo(c.id).label, seconds: c.seconds, colour: 'var(--neutral)' }))}
						shareOf={p.classes.reduce((s, c) => s + c.seconds, 0)}
						empty="No counted time in the last 30 days."
					/>
				</Section>
				<Section>
					<RankedBars
						title="Languages"
						meta={['Last 30 days, counted time']}
						rows={p.languages.map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds, colour: 'var(--neutral)' }))}
						shareOf={p.languages.reduce((s, l) => s + l.seconds, 0)}
						empty="No editor plugin reported a language."
					/>
				</Section>
			</div>

			<Section title="Recent commits" note={dashboard.isSample ? 'Invented sample commits: no repository, no link.' : undefined}>
				{#if p.commits.length === 0}
					<p class="muted">No commits seen yet.</p>
				{:else}
					<div class="scroll">
						<table>
							<caption class="sr-only">Recent commits</caption>
							<thead><tr><th scope="col">Commit</th><th scope="col">When</th><th scope="col" class="n">Files</th><th scope="col" class="n">Added</th><th scope="col" class="n">Removed</th></tr></thead>
							<tbody>
								{#each p.commits as c (c.short)}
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
	.back {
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
	.grid2 {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
		gap: var(--s-4);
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
		background: var(--surface);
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
