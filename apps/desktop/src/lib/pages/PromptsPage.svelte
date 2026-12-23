<script lang="ts">
  import { onMount } from 'svelte';
  import { Card, EmptyState, ErrorState, PageHeader, Select, Skeleton, Stat } from '$lib/ui';
  import { extraSource, shortDate, type Prompts } from '$lib/data/extra';
  import { Loader } from './loader.svelte';
  import PerDayBars from './PerDayBars.svelte';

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
</script>

<svelte:head><title>Prompts · Parallax</title></svelte:head>

<div class="page narrow">
  <PageHeader
    title="Prompts"
    description="How many prompts you sent to your AI tools, and how long they were. Counts and word counts only. Parallax does not keep the text of a prompt."
    {sample}
  >
    {#snippet actions()}
      <Select label="Range" bind:value={range} options={RANGES} onchange={() => void loader.reload(read)} disabled={busy} />
    {/snippet}
  </PageHeader>

  <div aria-busy={busy}>
    {#if loader.state.status === 'loading'}
      <span class="sr-only" role="status">Loading prompts</span>
      <div class="stats">
        {#each [0, 1, 2] as i (i)}
          <div><Skeleton width="40%" height="12px" /><div class="gap"></div><Skeleton width="55%" height="36px" /></div>
        {/each}
      </div>
      <div class="gap-lg"></div>
      <Card title="Prompts per day"><Skeleton height="150px" radius="var(--r-bar)" /></Card>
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
      <div class="stats">
        <div class="lead">
          <Stat
            label="Prompts"
            size="xl"
            value={data.total_prompts === null ? '' : count(data.total_prompts)}
            missing={!data.reported || data.total_prompts === null}
            note={data.reported ? rangeLabel(data) : 'No prompt data for this range.'}
          />
        </div>
        <Stat
          label="Average length"
          value={data.avg_words === null ? '' : `${(Math.round(data.avg_words * 10) / 10).toLocaleString('en-US')} words`}
          missing={!data.reported || data.avg_words === null}
          note={!data.reported ? 'No prompt data for this range.' : data.total_prompts === 0 ? 'No prompts, so there is no average.' : data.avg_words === null ? 'No word counts were reported.' : 'Words per prompt.'}
        />
        <Stat
          label="Tools that sent prompts"
          value={String(tools.length)}
          missing={!data.reported}
          note={data.reported ? undefined : 'No prompt data for this range.'}
        />
      </div>

      <div class="gap-lg"></div>

      {#if !data.reported}
        <EmptyState level={2}
          icon="prompts"
          title="Prompt counts are not reported"
          description="Not every computer or tool sends prompt counts. When one does, the totals appear here. This is not zero prompts."
        />
      {:else if data.total_prompts === 0}
        <EmptyState level={2} icon="prompts" title="No prompts in this range" description="No tool reported a prompt between {rangeLabel(data)}." />
      {:else}
        <Card title="Prompts per day" description="Every day in the range, oldest first. A flat line is a day with none.">
          <PerDayBars days={data.per_day} caption="Prompts per day, {rangeLabel(data)}" />
        </Card>

        <div class="gap-lg"></div>

        <section class="tbl box" aria-labelledby="tool-h">
          <h2 id="tool-h">Prompts per tool</h2>
          <p class="sub">Largest first.</p>
          <table>
            <thead>
              <tr><th scope="col">Tool</th><th scope="col" class="r">Prompts</th></tr>
            </thead>
            <tbody>
              {#each [...tools].sort((a, b) => b.prompts - a.prompts) as t (t.id)}
                <tr><th scope="row">{t.name}</th><td class="r num">{count(t.prompts)}</td></tr>
              {/each}
            </tbody>
          </table>
        </section>

      {/if}

      <p class="foot">
        Only prompts that a connected tool reported are counted, so prompts from other tools or computers cannot be told. Counted time is not shown or changed here.
      </p>
    {/if}
  </div>
</div>

<style>
  .narrow {
    max-width: 1040px;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: var(--s-5) var(--s-6);
    padding: var(--s-2) var(--s-1);
  }
  .lead {
    grid-column: 1 / -1;
  }
  .gap {
    height: var(--s-3);
  }
  .gap-lg {
    height: var(--s-4);
  }
  .tbl h2 {
    font-family: var(--font);
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .sub {
    margin-top: 2px;
    font-size: 13px;
    color: var(--muted);
  }
  table {
    width: 100%;
    margin-top: var(--s-3);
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
  thead th {
    border-top: 0;
    padding-block: 6px;
    font-size: 12px;
    color: var(--muted);
  }
  tbody th {
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  tbody tr:hover {
    background: var(--surface);
  }
  .r {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .foot {
    margin-top: var(--s-6);
    font-size: 13px;
    color: var(--muted);
    max-width: 78ch;
  }
</style>
