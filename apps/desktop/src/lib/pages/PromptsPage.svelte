<script lang="ts">
  // Prompts: how many were sent and to which apps, then the same counts day by day, by their length, through the week
  // and in words. Counts and word counts only.
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { dashboard } from '$lib/data/dashboard.svelte';
  import { localPrompts } from '$lib/data/local';
  import { getSource, readLocalReport } from '$lib/data/source';
  import { EmptyState, ErrorState, InfoButton, PageHeader, Select, Skeleton } from '$lib/ui';
  import { extraSource, shortDate, type Prompts } from '$lib/data/extra';
  import { Loader } from './loader.svelte';
  import Facts from '$lib/calm/Facts.svelte';
  import type { Fact } from '$lib/calm/types';
  import StackedBars from '$lib/charts/StackedBars.svelte';
  import { OTHER_COLOUR, stacksOf } from '$lib/data/analytics';
  import { colourOf } from '$lib/data/parts';
  import { appShares, lengthByApp, promptDays, usualWeek, wordsOf, type Words } from '$lib/data/prompts';
  import AppShare from './prompts/AppShare.svelte';
  import LengthByApp from './prompts/LengthByApp.svelte';
  import WeekColumns from './prompts/WeekColumns.svelte';
  import WordsArea from './prompts/WordsArea.svelte';

  type Range = '7' | '14' | '30';
  const RANGES: { value: Range; label: string }[] = [
    { value: '7', label: 'Last 7 days' },
    { value: '14', label: 'Last 14 days' },
    { value: '30', label: 'Last 30 days' }
  ];

  dashboard.ensure(page.url); // settles which source the app reads
  // This computer's log has its own counts. Elsewhere they are the account's, sample data for now.
  const local = getSource().kind === 'local';
  const sample = !local && extraSource.kind === 'sample';
  let range = $state<Range>('30'); // the website's default range

  /** The counts, and the words behind them where the source says which day and app they were in. */
  type Read = { counts: Prompts; words?: Words };
  const read = async (): Promise<Read> => {
    const query = { days: Number(range), project: null };
    if (!local) return { counts: await extraSource.prompts(query) };
    const report = await readLocalReport();
    const counts = localPrompts(report, query, new Date());
    return { counts, words: wordsOf(report.prompts, counts.per_day.map((d) => d.date)) };
  };
  const loader = new Loader<Read>(read);

  onMount(() => void loader.load());

  const count = (n: number) => n.toLocaleString('en-US');
  const rangeLabel = (p: Prompts) => `${shortDate(p.from)} to ${shortDate(p.to)}`;
  const busy = $derived(loader.state.status === 'loading');
  const appColour = (name: string) => (name === ' rest' ? OTHER_COLOUR : colourOf('editor', name, name));

  /** Each day's prompts by app. A source that only counts days gets one series. */
  function byDay(p: Prompts) {
    const rows = p.per_day.flatMap((d) => Object.entries(d.tools ?? { Prompts: d.prompts }).map(([name, value]) => ({ date: d.date, name, value })));
    const named = p.per_day.some((d) => d.tools);
    return stacksOf(rows, p.per_day.map((d) => d.date), false, (name) => name, (name) => (named ? colourOf('editor', name, name) : 'var(--series)'));
  }

  const shares = (p: Prompts) =>
    appShares(p.per_tool).map((a) => ({ id: a.name, label: a.name === ' rest' ? 'Other' : a.name, prompts: a.prompts, colour: appColour(a.name) }));

  function facts(p: Prompts, words: Words | undefined): Fact[] {
    const days = promptDays(p.per_day);
    const written = words?.days.reduce((n, w) => n + w, 0);
    return [
      {
        label: 'Average length',
        value: p.avg_words === null ? 'Not reported' : `${(Math.round(p.avg_words * 10) / 10).toLocaleString('en-US')} words`,
        missing: p.avg_words === null,
        note: p.avg_words === null ? 'No word counts were reported.' : 'per prompt'
      },
      written !== undefined && written > 0
        ? { label: 'Words in prompts', value: count(written), note: 'pasted text included' }
        : { label: 'Words in prompts', value: 'Not reported', missing: true },
      { label: 'Days with a prompt', value: `${days.active} of ${days.days}`, note: 'days in this range' },
      days.busiest
        ? { label: 'Busiest day', value: shortDate(days.busiest.date), note: `${count(days.busiest.prompts)} ${days.busiest.prompts === 1 ? 'prompt' : 'prompts'}` }
        : { label: 'Busiest day', value: 'Not reported', missing: true }
    ];
  }
</script>

<svelte:head><title>Prompts · Parallax</title></svelte:head>

<div class="page">
  <PageHeader
    title="Prompts"
    description="Counts and word counts only. Parallax does not keep the text of a prompt."
    {sample}
    local={local ? { rule: dashboard.note?.rule, busy, onrefresh: () => void loader.reload(read) } : undefined}
  >
    {#snippet actions()}
      <Select label="Range" hideLabel bind:value={range} options={RANGES} onchange={() => void loader.reload(read)} disabled={busy} />
      <InfoButton
        label="About Prompts"
        text={[
          'How many prompts you sent to your AI tools, and how long they were.',
          'Only prompts that a connected tool reported are counted, so prompts from other tools or computers cannot be told. Counted time is not shown or changed here.'
        ]}
      />
    {/snippet}
  </PageHeader>

  <div aria-busy={busy}>
    {#if loader.state.status === 'loading'}
      <span class="sr-only" role="status">Loading prompts</span>
      <div class="stack-cards">
        <div class="box"><Skeleton height="140px" radius="var(--r-bar)" /></div>
        <div class="box"><Skeleton height="260px" radius="var(--r-bar)" /></div>
      </div>
    {:else if loader.state.status === 'error'}
      <ErrorState
        title="Prompts could not be loaded"
        message="The prompt counts did not arrive, so none are shown."
        detail={loader.state.message}
        onretry={() => void loader.load()}
      />
    {:else}
      {@const data = loader.state.data.counts}
      {@const words = loader.state.data.words}
      {#if !data.reported}
        <EmptyState level={2}
          icon="prompts"
          title="Prompt counts are not reported"
          description="Not every computer or tool sends prompt counts. When one does, the totals appear here. This is not zero prompts."
        />
      {:else if data.total_prompts === 0}
        <EmptyState level={2} icon="prompts" title="No prompts in this range" description="No tool reported a prompt from {rangeLabel(data)}." />
      {:else}
        {@const days = byDay(data)}
        {@const apps = shares(data)}
        {@const lengths = words ? lengthByApp(words.apps) : undefined}
        {@const written = words?.days.some((w) => w > 0)}
        <div class="stack-cards">
          <section class="hero-card" aria-label="Prompts in numbers">
            <div class="hero-main">
              <div class="hero-label">
                <h2 id="total-h">Prompts</h2>
                <span>· {rangeLabel(data)}, from connected tools only</span>
              </div>
              <p class="hero-total num">{data.total_prompts === null ? 'Not reported' : count(data.total_prompts)}</p>
              {#if apps.length}<AppShare {apps} />{/if}
            </div>
            <Facts items={facts(data, words)} />
          </section>

          {#if days}
            <section class="box">
              <StackedBars series={days.series} stacks={days.stacks} measure="count" heading={2} title="Prompts per day" rangeLabel={rangeLabel(data)} by="app" name="Prompts" />
            </section>
          {/if}

          <div class="pair">
            {#if lengths?.rows.length && data.avg_words !== null}
              <section class="box">
                <LengthByApp
                  rows={lengths.rows.map((r) => ({ ...r, colour: appColour(r.name) }))}
                  overall={data.avg_words}
                  missing={lengths.missing}
                  rangeLabel={rangeLabel(data)}
                />
              </section>
            {/if}
            <section class="box">
              <WeekColumns week={usualWeek(data.per_day)} rangeLabel={rangeLabel(data)} />
            </section>
          </div>

          {#if words && written}
            <section class="box">
              <WordsArea days={data.per_day.map((d, i) => ({ date: d.date, prompts: d.prompts, words: words.days[i] }))} rangeLabel={rangeLabel(data)} />
            </section>
          {/if}
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .page { gap: var(--s-3); }
  .stack-cards {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s-3); }
  .pair > :only-child { grid-column: 1 / -1; }
  @media (max-width: 1060px) {
    .pair { grid-template-columns: minmax(0, 1fr); }
  }
  h2#total-h { font-size: var(--text-xs); font-weight: 400; letter-spacing: 0; }
  .hero-label { flex-wrap: wrap; }
</style>
