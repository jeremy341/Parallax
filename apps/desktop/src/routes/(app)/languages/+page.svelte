<script lang="ts">
	// Languages & Tools: the counted total and its kinds, then the apps and the languages it was spent in, how the
	// languages went over the range, and which language went with which app. Agent runtime is not split by either.
	import { page } from '$app/state';
	import { dashboard } from '$lib/data/dashboard.svelte';
	import { select, view } from '$lib/data/view.svelte';
	import { stacksOf, sumTotals, totalsBy, type Total } from '$lib/data/analytics';
	import { appLanguages, topNamed } from '$lib/data/breakdown';
	import { colourOf, mapParts, ringParts } from '$lib/data/parts';
	import { splitOf, splitParts, splitSum } from '$lib/data/split';
	import { duration, percentText, projectName, systemName, unreported } from '$lib/data/format';
	import Facts from '$lib/calm/Facts.svelte';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import SplitKey from '$lib/calm/SplitKey.svelte';
	import type { Fact, SeriesRow } from '$lib/calm/types';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import Donut from '$lib/charts/Donut.svelte';
	import StackedBars from '$lib/charts/StackedBars.svelte';
	import Treemap from '$lib/charts/Treemap.svelte';
	import { PageHeader } from '$lib/ui';
	import PageState from '$lib/charts/page/PageState.svelte';
	import AppLanguages from '$lib/pages/languages/AppLanguages.svelte';
	import OnlyOne from '$lib/pages/languages/OnlyOne.svelte';
	import Filters from '$lib/pages/projects/Filters.svelte';
	import NoResults from '$lib/pages/projects/NoResults.svelte';
	import type { Entry } from '$lib/data/types';

	const PATH = '/languages';
	$effect(() => {
		dashboard.ensure(page.url);
		view.attach(page.url, PATH);
	});

	/** Past this many days the columns are weeks. */
	const DAILY_UP_TO = 62;

	const rowsOf = (items: { id: string; label: string; seconds: number }[]): SeriesRow[] =>
		items.filter((i) => i.seconds > 0).map((i) => ({ key: i.id, label: i.label, value: i.seconds, colour: colourOf('language', i.id, i.label) }));
	const fromTotals = (totals: Total[]) => rowsOf(totals.map((t) => ({ id: t.name, label: unreported(t.name), seconds: t.counted_s })));

	/** A ring's or a treemap's numbers as a table. */
	function partTable(caption: string, column: string, parts: { label: string; seconds: number }[]) {
		const total = parts.reduce((n, p) => n + p.seconds, 0);
		return { caption, columns: [column, 'Counted', 'Share'], rows: parts.map((p) => [p.label, duration(p.seconds), percentText((p.seconds / total) * 100)]) };
	}

	const counted = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

	function facts(entries: Entry[], total: number): Fact[] {
		const apps = totalsBy(entries, 'editor');
		const languages = totalsBy(entries, 'language');
		const share = (t: Total) => `${duration(t.counted_s)} · ${percentText((t.counted_s / total) * 100)}`;
		const leading = (label: string, t: Total | undefined, value = (name: string) => name): Fact =>
			t ? { label, value: value(t.name), note: share(t), title: t.name } : { label, value: 'Not reported', missing: true };
		const named = (list: Total[]) => list.filter((t) => t.name !== '' && t.counted_s > 0).length;
		return [
			leading('Top app', topNamed(apps)),
			leading('Top language', topNamed(languages)),
			leading('Top project', topNamed(totalsBy(entries, 'project')), (name) => projectName(name.slice(name.lastIndexOf('/') + 1))),
			{ label: 'Used in this range', value: counted(named(languages), 'language', 'languages'), note: counted(named(apps), 'app or editor', 'apps and editors') }
		];
	}
</script>

<svelte:head><title>Languages &amp; Tools · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Languages & Tools" help={['Shares of your counted time. Agent runtime is not split by language or editor.']} sample={dashboard.isSample} local={dashboard.note} />

	<PageState state={dashboard.state} onretry={() => dashboard.retry()} what="languages and tools">
		{#snippet children(data)}
			{@const s = select(data)}
			<Filters {data} path={PATH} noRange={!s.entries} filters={data.local ? ['project', 'language', 'editor'] : s.entries ? undefined : ['language']} />

			{#if !s.entries}
				<!-- A server without the detailed history: 30-day totals by language and by kind, and nothing to cross them. -->
				{@const chosen = view.filters.language}
				{@const langs = (chosen?.length ? data.languages.filter((l) => chosen.includes(l.name)) : data.languages).filter((l) => l.seconds > 0)}
				{@const split = splitOf(data.classes.map((c) => ({ kind: c.id, seconds: c.seconds })))}
				<p class="note">Last 30 days, across all projects. The language filter narrows the language list only.</p>
				{@const parts = mapParts(langs.map((l) => ({ name: l.name, counted_s: l.seconds, agent_s: 0 })))}
				{#if !chosen?.length}
					<section class="hero-card solo" aria-label="Counted in the last 30 days">
						<div class="hero-main">
							<p class="hero-label">Counted, last 30 days</p>
							<p class="hero-total num">{duration(data.days.reduce((n, d) => n + d.counted_s, 0))}</p>
							{#if splitSum(split) > 0}<SplitKey label="Counted time by kind" parts={splitParts(split)} />{/if}
						</div>
					</section>
				{:else if splitSum(split) > 0}
					<!-- The filter narrows the languages only, so a total beside them would mislead; the kinds still hold. -->
					<section class="box">
						<div class="card-head"><h2>Kinds of counted time</h2><span class="hint">Last 30 days</span></div>
						<SplitKey label="Counted time by kind" parts={splitParts(split)} />
					</section>
				{/if}
				{#if parts.length === 1}
					<OnlyOne language={parts[0]} when="in the last 30 days" />
				{:else}
					<section class="box">
						{#if parts.length}
							<ChartFrame title="Languages" heading={2} meta={['Last 30 days']} table={partTable('Counted time by language, last 30 days', 'Language', parts)}>
								<Treemap label="Counted time by language" {parts} />
							</ChartFrame>
							<details class="disclosure">
								<summary>Every language</summary>
								<div><SeriesList share rows={rowsOf(langs.map((l) => ({ id: l.name, label: unreported(l.name), seconds: l.seconds })))} /></div>
							</details>
						{:else}
							<div class="card-head"><h2>Languages</h2></div>
							<p class="quiet">No editor plugin reported a language in the last 30 days.</p>
						{/if}
					</section>
				{/if}
				<p class="note">Which editor or system the time was in cannot be told from this server’s totals. That needs the detailed history.</p>
			{:else}
				{@const total = sumTotals(s.entries).counted_s}
				{#if total === 0}
					<NoResults path={PATH} title="Nothing counted in this range" description="No counted time matches this range and these filters." />
				{:else}
					{@const langs = totalsBy(s.entries, 'language')}
					{@const eds = totalsBy(s.entries, 'editor')}
					{@const oss = totalsBy(s.entries, 'os').filter((t) => t.counted_s > 0)}
					{@const split = splitOf(s.entries.map((e) => ({ kind: e.kind, seconds: e.counted_s })))}
					{@const ring = ringParts(eds, 'editor', unreported)}
					{@const map = mapParts(langs)}
					{@const weekly = s.dates.length > DAILY_UP_TO}
					{@const over =
						s.dates.length > 1
							? stacksOf(
									s.entries.map((e) => ({ date: e.date, name: e.language, value: e.counted_s })),
									s.dates,
									weekly,
									unreported,
									(name) => colourOf('language', name, name)
								)
							: undefined}
					{@const cross = appLanguages(s.entries, 5, 6)}

					{#if data.local && !data.local.labels}
						<p class="note">The tracker on this computer is too old to say which app, editor or language the time was in. Run “parallax update”, then open the app again.</p>
					{/if}

					<section class="hero-card" aria-label="Counted in this range">
						<div class="hero-main">
							<p class="hero-label">Counted · {view.rangeLabel}</p>
							<p class="hero-total num">{duration(total)}</p>
							<SplitKey label="Counted time by kind" parts={splitParts(split)} />
						</div>
						<Facts items={facts(s.entries, total)} />
					</section>

					{#snippet heard()}
						{#if data.local?.labels}
							<p class="foot"><a href="/settings?tab=tools">Which editors and agent apps the tracker has heard from</a></p>
						{/if}
					{/snippet}
					{#if ring.length === 1 || map.length === 1}
						<OnlyOne app={ring.length === 1 ? ring[0] : undefined} language={map.length === 1 ? map[0] : undefined} when="in this range">
							{#if ring.length === 1}{@render heard()}{/if}
						</OnlyOne>
					{/if}
					{#if ring.length > 1 || map.length > 1}
						<div class="two-up" class:solo={ring.length < 2 || map.length < 2}>
							{#if ring.length > 1}
								<section class="box ring">
									<ChartFrame title="Apps and editors" heading={2} meta={[view.rangeLabel]} table={partTable('Counted time by app or editor', 'App or editor', ring)}>
										<Donut label="Counted time by app or editor" parts={ring} />
									</ChartFrame>
									{@render heard()}
								</section>
							{/if}
							{#if map.length > 1}
								<section class="box">
									<ChartFrame title="Languages" heading={2} meta={[view.rangeLabel]} table={partTable('Counted time by language', 'Language', map)}>
										<Treemap label="Counted time by language" parts={map} />
									</ChartFrame>
									<details class="disclosure">
										<summary>Every language</summary>
										<div><SeriesList share rows={fromTotals(langs)} /></div>
									</details>
								</section>
							{/if}
						</div>
					{/if}

					{#if over}
						<section class="box">
							<StackedBars series={over.series} stacks={over.stacks} {weekly} heading={2} title={weekly ? 'Languages week by week' : 'Languages day by day'} rangeLabel={view.rangeLabel} by="language" />
						</section>
					{/if}

					<!-- With one app or one language it would only repeat the ring or the treemap. -->
					{#if cross.rows.some((r) => r.id !== '') && cross.columns.some((c) => c.id !== '') && cross.rows.length > 1 && cross.columns.length > 1}
						<section class="box">
							<AppLanguages entries={s.entries} rangeLabel={view.rangeLabel} />
						</section>
					{/if}

					<!-- One system is not a chart. -->
					{#if oss.length > 1}
						{@const systems = ringParts(oss, 'os', systemName)}
						<section class="box">
							<ChartFrame title="Operating systems" heading={2} meta={[view.rangeLabel]} table={partTable('Counted time by operating system', 'System', systems)}>
								<Donut label="Counted time by operating system" parts={systems} />
							</ChartFrame>
						</section>
					{/if}
				{/if}
			{/if}
		{/snippet}
	</PageState>
</div>

<style>
	.page { gap: var(--s-3); }
	.solo { grid-template-columns: minmax(0, 1fr); }
	/* The ring is shorter than the card beside it: keep it in the middle, with its link at the foot. */
	.ring { display: flex; flex-direction: column; }
	.ring > :global(.pxc) { display: flex; flex: 1; flex-direction: column; }
	.ring > :global(.pxc > .donut) { margin-block: auto; }
	.foot { margin-top: var(--s-3); font-size: var(--text-xs); }
	.disclosure { margin-top: var(--s-2); }
	.note { margin: 0; color: var(--muted); font-size: 12px; }
	/* A ring and its key need more room than half a narrow window gives. */
	@media (max-width: 1060px) {
		.two-up { grid-template-columns: minmax(0, 1fr); }
	}
</style>
