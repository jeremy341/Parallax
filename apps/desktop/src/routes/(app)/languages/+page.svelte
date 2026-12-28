<script lang="ts">
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { OTHER_COLOUR, TOP_SLICES, topAndRest, totalsBy, type Total } from '$lib/data/analytics';
	import { UNKNOWN_COLOUR, brandColour, inkOn, type BrandKind } from '$lib/data/brand';
	import { splitOf, splitParts } from '$lib/data/split';
	import { duration, kindInfo, projectName, systemName, unreported } from '$lib/data/format';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import type { SeriesRow } from '$lib/calm/types';
	import Donut from '$lib/charts/Donut.svelte';
	import Treemap from '$lib/charts/Treemap.svelte';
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

	/** A language, app or system is drawn in the colour people know it by. Time with no name is pale. */
	const colourOf = (kind: BrandKind, name: string, label: string) => (name === '' ? OTHER_COLOUR : (brandColour(kind, label) ?? UNKNOWN_COLOUR));
	const coloured = (rows: SeriesRow[]) => rows.map((r) => ({ ...r, colour: colourOf('language', r.key, r.label) }));

	function ringParts(totals: Total[], kind: BrandKind, label: (n: string) => string) {
		const { shown, rest } = topAndRest(totals, TOP_SLICES);
		const parts = shown.map((t) => ({ id: t.name, label: label(t.name), seconds: t.counted_s, colour: colourOf(kind, t.name, label(t.name)) }));
		return rest > 0 ? [...parts, { id: ' rest', label: 'Other', seconds: rest, colour: OTHER_COLOUR }] : parts;
	}

	/** Past this many languages the rest share one box, so the others stay big enough to name. */
	const BOXES = 7;
	function mapParts(totals: Total[]) {
		const { shown, rest } = topAndRest(totals, BOXES);
		const parts = shown.map((t) => {
			const colour = colourOf('language', t.name, t.name);
			return { id: t.name, label: unreported(t.name), seconds: t.counted_s, colour, ink: t.name === '' ? 'var(--ink)' : inkOn(colour) };
		});
		return rest > 0 ? [...parts, { id: ' rest', label: 'Other', seconds: rest, colour: OTHER_COLOUR, ink: 'var(--ink)' }] : parts;
	}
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
			<Filters {data} path={PATH} noRange={!s.entries} filters={data.local ? ['project', 'language', 'editor'] : s.entries ? undefined : ['language']} />
			{#if !s.entries}
				{@const langs = rowsOf((view.filters.language?.length ? data.languages.filter((l) => view.filters.language!.includes(l.name)) : data.languages).map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds })))}
				{@const kinds = rowsOf(data.classes.map((c) => ({ id: c.id, label: kindInfo(c.id).label, seconds: c.seconds })))}
				<p class="note">Last 30 days, across all projects. The language filter narrows the language list only.</p>
				{#if !view.filters.language?.length}
					<p class="total"><b class="num">{duration(data.days.reduce((n, d) => n + d.counted_s, 0))}</b> counted · Last 30 days</p>
				{/if}
				<div class="two-up">
					{@render card('Languages', coloured(langs), 'No editor plugin reported a language in the last 30 days.', 'Last 30 days')}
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
					<p class="total">
						<b class="num">{duration(sumOf(fromTotals(kinds, (n) => n)))}</b> counted · {view.rangeLabel}{tp ? ` · Top project: ${projectName(tp.name)}, ${duration(tp.counted_s)}` : ''}
					</p>
					{#if data.local && !data.local.labels}
						<p class="note">The tracker on this computer is too old to say which app, editor or language the time was in. Run “parallax update”, then open the app again.</p>
					{:else if data.local}
						<p class="note"><a href="/settings?tab=tools">Which editors and agent apps the tracker has heard from</a></p>
					{/if}
					<div class="two-up">
						<section class="box">
							<div class="card-head"><h2>Apps and editors</h2><span class="hint">{view.rangeLabel}</span></div>
							<Donut label="Counted time by app or editor" parts={ringParts(eds, 'editor', unreported)} />
						</section>
						<section class="box">
							<div class="card-head"><h2>Languages</h2><span class="hint">{view.rangeLabel}</span></div>
							<Treemap label="Counted time by language" parts={mapParts(langs)} />
							<details class="disclosure">
								<summary>Every language</summary>
								<div><SeriesList share rows={coloured(fromTotals(langs, unreported))} /></div>
							</details>
						</section>
					</div>
					<section class="box">
						<div class="card-head"><h2>Kinds of counted time</h2><span class="hint">{view.rangeLabel}</span></div>
						<SplitKey label="Counted time by kind" parts={splitParts(splitOf(kinds.map((t) => ({ kind: t.name, seconds: t.counted_s }))))} />
					</section>
					<!-- One system is not a chart. -->
					{#if oss.filter((t) => t.counted_s > 0).length > 1}
						<section class="box">
							<div class="card-head"><h2>Operating systems</h2><span class="hint">{view.rangeLabel}</span></div>
							<Donut label="Counted time by operating system" parts={ringParts(oss, 'os', systemName)} />
						</section>
					{/if}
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
	/* The ring is shorter than the card beside it: keep it in the middle. */
	.two-up > .box {
		display: flex;
		flex-direction: column;
	}
	.two-up > .box > :global(.donut) {
		margin-block: auto;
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
