<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { totalsBy, type Total } from '$lib/data/analytics';
	import { CLASSES, duration, kindInfo, projectName, systemName, unreported } from '$lib/data/format';
	import type { ClassId } from '$lib/data/types';
	import { RankedBars, type RankedRow } from '$lib/charts';
	import { EmptyState, PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import Figures from '$lib/pages/projects/Figures.svelte';
	import Section from '$lib/pages/projects/Section.svelte';

	const PATH = '/languages';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	const top = (totals: Total[], label: (n: string) => string) => {
		const t = totals.find((x) => x.name !== '' && x.counted_s > 0);
		return t ? { value: label(t.name), note: `${duration(t.counted_s)} counted` } : { value: 'None', note: 'None reported with counted time' };
	};

	/** One neutral fill for every row: the printed time and share carry the ranking, not a colour. */
	const rowsOf = (items: { id: string; label: string; seconds: number }[]): RankedRow[] =>
		items.filter((i) => i.seconds > 0).map((i) => ({ ...i, colour: 'var(--neutral)' }));
	const fromTotals = (totals: Total[], label: (n: string) => string) => rowsOf(totals.map((t) => ({ id: t.name, label: label(t.name), seconds: t.counted_s })));
	const sumOf = (rows: RankedRow[]) => rows.reduce((n, r) => n + r.seconds, 0);
</script>

<svelte:head><title>Languages &amp; Tools · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Languages & Tools" description="Shares of your counted time. Agent runtime is not split by language or editor." sample={dashboard.isSample} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="languages and tools">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} />
			{#if !s.entries}
				{@const langs = rowsOf((view.filters.language?.length ? data.languages.filter((l) => view.filters.language!.includes(l.name)) : data.languages).map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds })))}
				{@const kinds = rowsOf(data.classes.map((c) => ({ id: c.id, label: kindInfo(c.id).label, seconds: c.seconds })))}
				<p class="note">Last 30 days, across all projects. This server does not send editor or system detail.</p>
				<div class="grid2">
					<Section>
						<RankedBars title="Languages" meta={['Last 30 days, counted time']} rows={langs} shareOf={sumOf(langs)} empty="No editor plugin reported a language in the last 30 days." />
					</Section>
					<Section>
						<RankedBars title="Kinds of counted time" meta={['Last 30 days, counted time']} rows={kinds} shareOf={sumOf(kinds)} empty="No counted time by kind in the last 30 days." />
					</Section>
				</div>
				<p class="note">Editors and systems need the detailed history. They appear when the server sends activity with editor names and devices.</p>
			{:else}
				{@const langs = totalsBy(s.entries, 'language')}
				{@const eds = totalsBy(s.entries, 'editor')}
				{@const oss = totalsBy(s.entries, 'os')}
				{@const kinds = totalsBy(s.entries, 'kind')}
				{@const projects = totalsBy(s.entries, 'project')}
				{#if projects.every((p) => p.counted_s === 0)}
					<EmptyState title="Nothing counted in this range" description="No counted time matches this range and these filters." />
				{:else}
					{@const tl = top(langs, unreported)}
					{@const te = top(eds, unreported)}
					{@const to = top(oss, systemName)}
					{@const tp = top(projects, projectName)}
					{@const lists = [
						{ title: 'Languages', rows: fromTotals(langs, unreported), none: 'No counted time in this range has a language.' },
						{ title: 'Editors', rows: fromTotals(eds, unreported), none: 'No counted time in this range has an editor.' },
						{ title: 'Operating systems', rows: fromTotals(oss, systemName), none: 'No counted time in this range has a system.' },
						{ title: 'Kinds of counted time', rows: fromTotals(kinds, (n) => CLASSES[n as ClassId]?.label ?? n), none: 'No counted time by kind in this range.' }
					]}
					<Figures
						items={[
							{ label: 'Top project', value: tp.value, note: tp.note },
							{ label: 'Top language', value: tl.value, note: tl.note },
							{ label: 'Top editor', value: te.value, note: te.note },
							{ label: 'Top system', value: to.value, note: to.note }
						]}
					/>
					<div class="grid2">
						{#each lists as d (d.title)}
							<Section>
								<RankedBars title={d.title} meta={[view.rangeLabel, 'counted time']} rows={d.rows} shareOf={sumOf(d.rows)} empty={d.none} />
							</Section>
						{/each}
					</div>
				{/if}
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page {
		display: grid;
		gap: var(--s-4);
		align-content: start;
	}
	.note {
		margin: calc(var(--s-4) * -1) 0 0;
		color: var(--muted);
		font-size: 12px;
	}
	.grid2 {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--s-4);
	}
	@media (max-width: 960px) {
		.grid2 {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
