<script lang="ts">
	// One project: its counted total and split, its last 30 days, the apps and languages they went on, when it has been
	// worked on (every day and every hour of the day), and its commits.
	import { onMount, untrack } from 'svelte';
	import { page } from '$app/state';
	import { getSource } from '$lib/data/source';
	import { Loader } from '$lib/data/load.svelte';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { viewQuery } from '$lib/data/view.svelte';
	import { countedByDate, stacksOf, totalsBy, weekdayHours } from '$lib/data/analytics';
	import { projectHistory } from '$lib/data/breakdown';
	import { duration, percentText, projectName, unixDate, unreported } from '$lib/data/format';
	import { asTotals, colourOf, mapParts, ringParts } from '$lib/data/parts';
	import Calendar from '$lib/charts/Calendar.svelte';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import HourTotals from '$lib/charts/HourTotals.svelte';
	import Donut from '$lib/charts/Donut.svelte';
	import StackedBars from '$lib/charts/StackedBars.svelte';
	import Treemap from '$lib/charts/Treemap.svelte';
	import OnlyOne from '$lib/pages/languages/OnlyOne.svelte';
	import { manageSource, type ProjectSettings } from '$lib/data/extra';
	import DayColumns from '$lib/calm/DayColumns.svelte';
	import Facts from '$lib/calm/Facts.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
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
		dashboard.refresh(); // the charts by app and by hour come from its history
		await loader.run(true);
		refreshing = false;
	}

	/** This project's hourly history, where the dashboard has one that agrees with the 30 days on this page. */
	function historyOf(p: Project) {
		const data = dashboard.state.status === 'ready' ? dashboard.state.data : undefined;
		if (!data?.history) return undefined;
		const own = projectHistory(data.history, p.name, p.days.map((d) => d.date), p.days.reduce((sum, d) => sum + d.counted_s, 0));
		const since = data.history.reduce((first, e) => (first === '' || e.date < first ? e.date : first), '');
		return own && { ...own, since };
	}

	/** A ring's or a treemap's numbers as a table. */
	function partTable(caption: string, column: string, parts: { label: string; seconds: number }[]) {
		const total = parts.reduce((n, part) => n + part.seconds, 0);
		return { caption, columns: [column, 'Counted', 'Share'], rows: parts.map((part) => [part.label, duration(part.seconds), percentText((part.seconds / total) * 100)]) };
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
			{@const own = historyOf(p)}
			{@const today = p.days[p.days.length - 1]?.date ?? ''}
			<!-- Apart from the app's own report, agent runtime is drawn beside the days, so they aren't stacked by app. -->
			{@const byApp =
				dashboard.isLocal && own
					? stacksOf(
							own.recent.map((e) => ({ date: e.date, name: e.editor, value: e.counted_s })),
							p.days.map((d) => d.date),
							false,
							unreported,
							(app) => colourOf('editor', app, app)
						)
					: undefined}
			{@const appTotals = p.apps ? asTotals(p.apps) : own ? totalsBy(own.recent, 'editor') : []}
			{@const apps = appTotals.some((a) => a.name !== '' && a.counted_s > 0) ? ringParts(appTotals, 'editor', unreported) : []}
			{@const languages = mapParts(asTotals(p.languages))}
			<p class="seen-line mono">{dashboard.isLocal ? 'Counted from' : 'First seen'} {unixDate(p.first_seen)} · {dashboard.isLocal ? 'last on' : 'last seen'} {unixDate(p.last_seen)}</p>

			<section class="hero-card" aria-label="This project">
				<div class="hero-main">
					<p class="hero-label">Counted, last 30 days</p>
					<p class="hero-total num">{duration(month)}</p>
					{#if splitSum(split) > 0}
						<SplitKey label="Counted time by activity, last 30 days" parts={splitParts(split)} />
					{/if}
					{#if p.agent_alone_s !== undefined}
						<p class="uncounted">
							<i class="swatch swatch-stripe" aria-hidden="true"></i>
							<b class="num">{duration(p.agent_alone_s)}</b>
							<span>not counted: an agent ran here while none of your time was being counted</span>
						</p>
					{/if}
				</div>
				<Facts
					items={[
						{ label: 'Last 7 days', value: duration(p.week_counted_s), note: 'counted' },
						...(p.week_agent_s === undefined ? [] : [{ label: 'Agent runtime', value: duration(p.week_agent_s), note: 'last 7 days, not added', striped: true }]),
						{ label: dashboard.isLocal ? 'Last 90 days' : 'All time', value: duration(p.total_counted_s), note: 'counted' },
						{ label: 'Commits', value: String(p.commit_count) },
						...(p.week_agent_s === undefined ? [{ label: 'Days with counted time', value: `${p.days.filter((d) => d.counted_s > 0).length} of ${p.days.length}`, note: 'last 30 days' }] : [])
					]}
				/>
			</section>

			<section class="box" aria-label="The last 30 days">
				{#if byApp}
					<StackedBars series={byApp.series} stacks={byApp.stacks} heading={2} title="Day by day" rangeLabel="Last 30 days" by="app" />
				{:else}
					<div class="card-head"><h2>Last 30 days</h2></div>
					<DayColumns columns={columnsOf(p.days, own?.recent)} label={dashboard.isLocal ? 'Counted time per day' : 'Counted time and agent runtime per day'} noAgent={dashboard.isLocal} />
				{/if}
			</section>

			<!-- This computer's report says which app and which language; a server's history does too, where it has one.
			     A ring or a treemap of one thing says nothing, so a single app or language is put in words. -->
			{#if apps.length === 1 || languages.length === 1}
				<OnlyOne app={apps.length === 1 ? apps[0] : undefined} language={languages.length === 1 ? languages[0] : undefined} when="in the last 30 days" />
			{/if}
			{#if apps.length > 1 || languages.length > 1}
				<div class="pair">
					{#if apps.length > 1}
						<section class="box">
							<ChartFrame title="Apps and editors" heading={2} meta={['Last 30 days']} table={partTable('Counted time by app or editor, last 30 days', 'App or editor', apps)}>
								<Donut label="Counted time by app or editor" parts={apps} />
							</ChartFrame>
						</section>
					{/if}
					{#if languages.length > 1}
						<section class="box">
							<ChartFrame title="Languages" heading={2} meta={['Last 30 days']} table={partTable('Counted time by language, last 30 days', 'Language', languages)}>
								<Treemap label="Counted time by language" parts={languages} />
							</ChartFrame>
						</section>
					{/if}
				</div>
			{:else if !languages.length && month > 0}
				<p class="box muted">No editor plugin reported a language in the last 30 days.</p>
			{/if}

			{#if own}
				<div class="pair">
					<section class="box">
						<Calendar seconds={countedByDate(own.all)} end={today} since={own.since} title="Every day on this project" />
					</section>
					<section class="box">
						<HourTotals hours={weekdayHours(own.all).reduce((sum, day) => sum.map((s, h) => s + day[h]))} rangeLabel={dashboard.isLocal ? 'Last 90 days' : 'Last 12 months'} />
					</section>
				</div>
			{/if}

			<Section title="Recent commits" note={dashboard.isSample ? 'Invented sample commits: no repository, no link.' : dashboard.isLocal ? 'Commits made in this computer’s repositories in the last 90 days. Pulled ones are left out.' : undefined}>
				{#snippet actions()}
					<div class="seen">
						<span class="muted">{p.commit_count} seen</span>
						<InfoButton label="About Recent commits" text={['Commits are context only. They add no time.', 'The bar is the lines a commit changed, on the scale of the largest listed: solid for added, outlined for removed.']} />
					</div>
				{/snippet}
				{@const largest = Math.max(1, ...p.commits.map((c) => c.added + c.removed))}
				{#if p.commits.length === 0}
					<p class="muted">No commits seen yet.</p>
				{:else}
					<div class="scroll">
						<table id="commits">
							<caption class="sr-only">Recent commits</caption>
							<thead><tr><th scope="col">Commit</th><th scope="col">When</th><th scope="col" class="n">Files</th><th scope="col" class="n">Added</th><th scope="col" class="n">Removed</th><th scope="col" class="size" aria-hidden="true">Lines changed</th></tr></thead>
							<tbody>
								{#each allCommits ? p.commits : p.commits.slice(0, FIRST_COMMITS) as c (c.short)}
									<tr>
										<th scope="row"><code>{c.short}</code></th>
										<td>{unixDate(c.at)}</td>
										<td class="n">{c.files}</td>
										<td class="n">+{c.added}</td>
										<td class="n">−{c.removed}</td>
										<!-- The two numbers before it, as a bar: solid for added, outlined for removed. -->
										<td class="size" aria-hidden="true">
											<span style:width="{((c.added + c.removed) / largest) * 100}%">
												{#if c.added > 0}<i style:flex-grow={c.added}></i>{/if}{#if c.removed > 0}<i class="gone" style:flex-grow={c.removed}></i>{/if}
											</span>
										</td>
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
	/* Under the split and apart from it: this time is no part of the total. */
	.uncounted {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 4px 8px;
		margin: var(--s-3) 0 0;
		padding-top: var(--s-3);
		border-top: 1px solid var(--line);
		color: var(--muted);
		font-size: 13px;
	}
	/* Wide enough for the hatching to read as stripes. */
	.uncounted .swatch {
		width: 18px;
		height: 10px;
		align-self: center;
	}
	.uncounted b {
		color: var(--ink);
		font-size: var(--text-md);
		font-weight: 600;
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
	.size {
		width: 24%;
		min-width: 90px;
	}
	.size span {
		display: flex;
		min-width: 2px;
		height: 8px;
		gap: 2px;
	}
	.size i {
		display: block;
		min-width: 2px;
		flex-basis: 0;
		border-radius: 2px;
		background: var(--series);
	}
	.size i.gone {
		min-width: 4px;
		background: none;
		box-shadow: inset 0 0 0 1px var(--series);
	}
	.pair {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--s-3);
	}
	.pair > :only-child {
		grid-column: 1 / -1;
	}
	@media (max-width: 1060px) {
		.pair {
			grid-template-columns: minmax(0, 1fr);
		}
	}
	@media (forced-colors: active) {
		.size i {
			border: 1px solid CanvasText;
		}
	}
</style>
