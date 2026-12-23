<script lang="ts">
  import { onMount } from 'svelte';
  import { Card, EmptyState, ErrorState, InfoButton, PageHeader, Select, Skeleton } from '$lib/ui';
  import { extraSource, shortDate, type Prompts } from '$lib/data/extra';
  import { Loader } from './loader.svelte';
  import PerDayBars from './PerDayBars.svelte';
  import MoreButton from './MoreButton.svelte';
  import Summary from './Summary.svelte';

  type Range = '7' | '14' | '30';
  const RANGES: { value: Range; label: string }[] = [
    { value: '7', label: 'Last 7 days' },
    { value: '14', label: 'Last 14 days' },
    { value: '30', label: 'Last 30 days' }
  ];

  const sample = extraSource.kind === 'sample';
  let range = $state<Range>('30'); // the website's default range
  const read = () => extraSource.prompts({ days: Number(range), project: null });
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
          <Summary
            label="Prompts in numbers"
            items={[
              { label: 'Prompts', value: data.total_prompts === null ? '' : count(data.total_prompts), missing: data.total_prompts === null, note: `${rangeLabel(data)}, from connected tools only` },
              {
                label: 'Average length',
                value: data.avg_words === null ? '' : `${(Math.round(data.avg_words * 10) / 10).toLocaleString('en-US')} words`,
                missing: data.avg_words === null,
                note: data.avg_words === null ? 'No word counts were reported.' : 'Words per prompt.'
              }
            ]}
          >
            <PerDayBars title="Prompts per day" days={data.per_day} caption="Prompts per day, {rangeLabel(data)}" />
          </Summary>

          {#if tools.length}
            {@const sorted = [...tools].sort((a, b) => b.prompts - a.prompts)}
            {@const long = sorted.length > SHOWN + 1}
            <Card title="Prompts per tool">
              <table>
                <caption class="sr-only">Prompts per tool, largest first</caption>
                <thead class="sr-only">
                  <tr><th scope="col">Tool</th><th scope="col">Prompts</th></tr>
                </thead>
                <tbody>
                  {#each long && !allTools ? sorted.slice(0, SHOWN) : sorted as t (t.id)}
                    <tr><th scope="row">{t.name}</th><td class="r num">{count(t.prompts)}</td></tr>
                  {/each}
                </tbody>
              </table>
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
    gap: var(--s-4);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }
  th,
  td {
    padding: 10px 0;
    text-align: left;
    font-weight: 400;
    border-top: 1px solid var(--line);
  }
  tbody tr:first-child > * {
    border-top: 0;
  }
  tbody th {
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  tbody tr:hover {
    background: var(--hover);
  }
  .r {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
