<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { totalsBy, type Total } from '$lib/data/analytics';
	import { duration, kindInfo, projectName, systemName, unreported } from '$lib/data/format';
	import type { RankedRow } from '$lib/charts';
	import { PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import DonutList from '$lib/charts/DonutList.svelte';
	import ShortRanked from '$lib/pages/ShortRanked.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import Section from '$lib/pages/projects/Section.svelte';

	const PATH = '/languages';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	/** One neutral fill for every row: the printed time and share carry the ranking, not a colour. */
	const rowsOf = (items: { id: string; label: string; seconds: number }[]): RankedRow[] =>
		items.filter((i) => i.seconds > 0).map((i) => ({ ...i, colour: 'var(--neutral)' }));
	const fromTotals = (totals: Total[], label: (n: string) => string) => rowsOf(totals.map((t) => ({ id: t.name, label: label(t.name), seconds: t.counted_s })));
	const sumOf = (rows: RankedRow[]) => rows.reduce((n, r) => n + r.seconds, 0);
</script>

<svelte:head><title>Languages &amp; Tools · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Languages & Tools" help={['Shares of your counted time. Agent runtime is not split by language or editor.']} sample={dashboard.isSample} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="languages and tools">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} noRange={!s.entries} filters={s.entries ? undefined : ['language']} />
			{#if !s.entries}
				{@const langs = rowsOf((view.filters.language?.length ? data.languages.filter((l) => view.filters.language!.includes(l.name)) : data.languages).map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds })))}
				{@const kinds = rowsOf(data.classes.map((c) => ({ id: c.id, label: kindInfo(c.id).label, seconds: c.seconds })))}
				<p class="note">Last 30 days, across all projects. The language filter narrows the language list only.</p>
				{#if !view.filters.language?.length}
					<p class="total"><b class="num">{duration(data.days.reduce((n, d) => n + d.counted_s, 0))}</b> counted · Last 30 days</p>
				{/if}
				<div class="grid2">
					<Section>
						<ShortRanked title="Languages" shareOf={sumOf(langs)} meta={['Last 30 days']} notes={['Counted time only.']} rows={langs} empty="No editor plugin reported a language in the last 30 days." />
					</Section>
					<Section>
						<ShortRanked title="Kinds of counted time" shareOf={sumOf(kinds)} meta={['Last 30 days']} notes={['Counted time only.']} rows={kinds} empty="No counted time by kind in the last 30 days." />
					</Section>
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
					<div class="grid2">
						{#each lists as d (d.title)}
							<Section>
								<!-- A ring reads for a few parts of one total; longer lists compare better as bars. -->
								{#if d.rows.length <= 4}
									<DonutList title={d.title} meta={[view.rangeLabel]} notes={['Counted time only.']} rows={d.rows} empty={d.none} />
								{:else}
									<ShortRanked title={d.title} meta={[view.rangeLabel]} notes={['Counted time only.']} rows={d.rows} shareOf={sumOf(d.rows)} empty={d.none} />
								{/if}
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
		color: var(--accent);
	}
	/* Two cards only while each keeps room for its bars: the sidebar takes part of the window. */
	.grid2 {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
		gap: var(--s-4);
	}
</style>
