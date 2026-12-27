<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { totalsBy, type Total } from '$lib/data/analytics';
	import { duration, kindInfo, projectName, systemName, unreported } from '$lib/data/format';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import type { SeriesRow } from '$lib/calm/types';
	import { PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';

	const PATH = '/languages';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	const rowsOf = (items: { id: string; label: string; seconds: number }[]): SeriesRow[] => items.filter((i) => i.seconds > 0).map((i) => ({ key: i.id, label: i.label, value: i.seconds }));
	const fromTotals = (totals: Total[], label: (n: string) => string) => rowsOf(totals.map((t) => ({ id: t.name, label: label(t.name), seconds: t.counted_s })));
	const sumOf = (rows: SeriesRow[]) => rows.reduce((n, r) => n + r.value, 0);
</script>

<svelte:head><title>Languages &amp; Tools · Parallax</title></svelte:head>

{#snippet card(title: string, rows: SeriesRow[], none: string, range: string)}
	<section class="box">
		<div class="card-head"><h2>{title}</h2><span class="hint">{range}</span></div>
		<SeriesList share {rows} empty={none} />
	</section>
{/snippet}

<div class="page">
	<PageHeader title="Languages & Tools" help={['Shares of your counted time. Agent runtime is not split by language or editor.']} sample={dashboard.isSample} local={dashboard.note} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="languages and tools">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} noRange={!s.entries} filters={data.local ? ['project'] : s.entries ? undefined : ['language']} />
			{#if data.local && s.entries}
				<!-- The tracker's report says what kind of time it was, not which language or editor. -->
				{@const kinds = fromTotals(totalsBy(s.entries, 'kind'), (n) => kindInfo(n).label)}
				<p class="total"><b class="num">{duration(sumOf(kinds))}</b> counted · {view.rangeLabel}</p>
				<div class="two-up">
					{@render card('Kinds of counted time', kinds, 'No counted time in this range.', view.rangeLabel)}
					<section class="box">
						<div class="card-head"><h2>Languages and editors</h2></div>
						<p class="note">This computer's report doesn't say which language or editor the time was in. Your account on the website does.</p>
						<p class="note"><a href="/settings?tab=tools">Which editors and agent apps the tracker has heard from</a></p>
					</section>
				</div>
			{:else if !s.entries}
				{@const langs = rowsOf((view.filters.language?.length ? data.languages.filter((l) => view.filters.language!.includes(l.name)) : data.languages).map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds })))}
				{@const kinds = rowsOf(data.classes.map((c) => ({ id: c.id, label: kindInfo(c.id).label, seconds: c.seconds })))}
				<p class="note">Last 30 days, across all projects. The language filter narrows the language list only.</p>
				{#if !view.filters.language?.length}
					<p class="total"><b class="num">{duration(data.days.reduce((n, d) => n + d.counted_s, 0))}</b> counted · Last 30 days</p>
				{/if}
				<div class="two-up">
					{@render card('Languages', langs, 'No editor plugin reported a language in the last 30 days.', 'Last 30 days')}
					{@render card('Kinds of counted time', kinds, 'No counted time by kind in the last 30 days.', 'Last 30 days')}
				</div>
				<p class="note">Which editor or system the time was in cannot be told from this server’s totals. That needs the detailed history.</p>
			{:else}
				{@const langs = totalsBy(s.entries, 'language')}
				{@const eds = totalsBy(s.entries, 'editor')}
				{@const oss = totalsBy(s.entries, 'os')}
				{@const kinds = totalsBy(s.entries, 'kind')}
				{@const projects = totalsBy(s.entries, 'project')}
				{#if projects.every((p) => p.counted_s === 0)}
					<NoResults path={PATH} title="Nothing counted in this range" description="No counted time matches this range and these filters." />
				{:else}
					{@const tp = projects.find((p) => p.name !== '' && p.counted_s > 0)}
					{@const lists = [
						{ title: 'Languages', rows: fromTotals(langs, unreported), none: 'No counted time in this range has a language.' },
						{ title: 'Editors', rows: fromTotals(eds, unreported), none: 'No counted time in this range has an editor.' },
						{ title: 'Operating systems', rows: fromTotals(oss, systemName), none: 'No counted time in this range has a system.' },
						{ title: 'Kinds of counted time', rows: fromTotals(kinds, (n) => kindInfo(n).label), none: 'No counted time by kind in this range.' }
					]}
					<p class="total">
						<b class="num">{duration(sumOf(fromTotals(kinds, (n) => n)))}</b> counted · {view.rangeLabel}{tp ? ` · Top project: ${projectName(tp.name)}, ${duration(tp.counted_s)}` : ''}
					</p>
					<div class="two-up">
						{#each lists as d (d.title)}
							{@render card(d.title, d.rows, d.none, view.rangeLabel)}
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
		gap: var(--s-3);
		align-content: start;
	}
	.note {
		margin: 0;
		color: var(--muted);
		font-size: 12px;
	}
	.total {
		margin: 0;
		color: var(--muted);
		overflow-wrap: anywhere;
	}
	.total b {
		margin-right: 2px;
		font-size: var(--text-2xl);
		font-weight: 600;
		letter-spacing: -0.02em;
		color: var(--ink);
	}
</style>
