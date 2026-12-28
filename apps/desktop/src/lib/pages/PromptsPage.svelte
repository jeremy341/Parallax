<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { dashboard } from '$lib/data/dashboard.svelte';
  import { localPrompts } from '$lib/data/local';
  import { getSource, readLocalReport } from '$lib/data/source';
  import { Card, EmptyState, ErrorState, InfoButton, PageHeader, Select, Skeleton } from '$lib/ui';
  import { extraSource, shortDate, type Prompts } from '$lib/data/extra';
  import { Loader } from './loader.svelte';
  import PerDayBars from './PerDayBars.svelte';
  import MoreButton from './MoreButton.svelte';
  import Facts from '$lib/calm/Facts.svelte';
  import SeriesList from '$lib/calm/SeriesList.svelte';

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

  const SHOWN = 5;
  let allTools = $state(false);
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
          <section class="box">
            <PerDayBars title="Prompts per day" days={data.per_day} caption="Prompts per day, {rangeLabel(data)}" />
          </section>

          {#if tools.length}
            {@const sorted = [...tools].sort((a, b) => b.prompts - a.prompts)}
            {@const long = sorted.length > SHOWN + 1}
            <Card title="Prompts per tool">
              <SeriesList rows={(long && !allTools ? sorted.slice(0, SHOWN) : sorted).map((t) => ({ key: t.id, label: t.name, value: t.prompts, text: count(t.prompts) }))} />
              {#if long}
                <MoreButton open={allTools} more="Show {sorted.length - SHOWN} more" onclick={() => (allTools = !allTools)} />
              {/if}
            </Card>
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
