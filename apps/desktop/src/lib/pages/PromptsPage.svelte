<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { dashboard } from '$lib/data/dashboard.svelte';
  import { localPrompts } from '$lib/data/local';
  import { getSource, readLocalReport } from '$lib/data/source';
  import { Card, EmptyState, ErrorState, InfoButton, PageHeader, Select, Skeleton } from '$lib/ui';
  import { extraSource, shortDate, type Prompts } from '$lib/data/extra';
  import { Loader } from './loader.svelte';
  import Facts from '$lib/calm/Facts.svelte';
  import Donut from '$lib/charts/Donut.svelte';
  import StackedBars from '$lib/charts/StackedBars.svelte';
  import { stacksOf } from '$lib/data/analytics';
  import { colourOf, ringParts } from '$lib/data/parts';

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
  const read = async () => {
    const query = { days: Number(range), project: null };
    return local ? localPrompts(await readLocalReport(), query, new Date()) : extraSource.prompts(query);
  };
  const loader = new Loader<Prompts>(read);

  onMount(() => void loader.load());

  const count = (n: number) => n.toLocaleString('en-US');
  const rangeLabel = (p: Prompts) => `${shortDate(p.from)} to ${shortDate(p.to)}`;
  const busy = $derived(loader.state.status === 'loading');

  /** Each day's prompts by app. A source that only counts days gets one series. */
  function byDay(p: Prompts) {
    const rows = p.per_day.flatMap((d) => Object.entries(d.tools ?? { Prompts: d.prompts }).map(([name, value]) => ({ date: d.date, name, value })));
    const named = p.per_day.some((d) => d.tools);
    return stacksOf(rows, p.per_day.map((d) => d.date), false, (name) => name, (name) => (named ? colourOf('editor', name, name) : 'var(--series)'));
  }
  const toolTotals = (p: Prompts) => p.per_tool.map((t) => ({ name: t.name, counted_s: t.prompts, agent_s: 0 }));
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
      <Card title="Prompts per day"><Skeleton height="220px" radius="var(--r-bar)" /></Card>
    {:else if loader.state.status === 'error'}
      <ErrorState
        title="Prompts could not be loaded"
        message="The prompt counts did not arrive, so none are shown."
        detail={loader.state.message}
        onretry={() => void loader.load()}
      />
    {:else}
      {@const data = loader.state.data}
      {@const tools = data.per_tool.filter((t) => t.prompts > 0)}
      {#if !data.reported}
        <EmptyState level={2}
          icon="prompts"
          title="Prompt counts are not reported"
          description="Not every computer or tool sends prompt counts. When one does, the totals appear here. This is not zero prompts."
        />
      {:else if data.total_prompts === 0}
        <EmptyState level={2} icon="prompts" title="No prompts in this range" description="No tool reported a prompt between {rangeLabel(data)}." />
      {:else}
        {@const days = byDay(data)}
        <div class="stack-cards">
          <section class="box facts-row" aria-label="Prompts in numbers">
            <Facts
              items={[
              { label: 'Prompts', value: data.total_prompts === null ? '' : count(data.total_prompts), missing: data.total_prompts === null, note: `${rangeLabel(data)}, from connected tools only` },
              {
                label: 'Average length',
                value: data.avg_words === null ? '' : `${(Math.round(data.avg_words * 10) / 10).toLocaleString('en-US')} words`,
                missing: data.avg_words === null,
                note: data.avg_words === null ? 'No word counts were reported.' : 'Words per prompt.'
              }
            ]}
            />
          </section>
          {#if tools.length}
            <section class="box" aria-labelledby="tools-h">
              <div class="card-head"><h2 id="tools-h">Prompts by app</h2><span class="hint">{rangeLabel(data)}</span></div>
              <Donut label="Prompts by app" noun="prompts" format={count} parts={ringParts(toolTotals(data), 'editor', (name) => name)} />
            </section>
          {/if}
          {#if days}
            <section class="box">
              <StackedBars series={days.series} stacks={days.stacks} measure="count" heading={2} title="Prompts per day" rangeLabel={rangeLabel(data)} by="app" name="Prompts" />
            </section>
          {/if}
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .stack-cards {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
</style>
