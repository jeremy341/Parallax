<script lang="ts">
  // Computers: this one first, read from its tracker, and under it the computers linked to the account.
  import { onMount } from 'svelte';
  import { Button, EmptyState, ErrorState, InfoButton, PageHeader, Skeleton, formatAgo, formatDuration } from '$lib/ui';
  import Facts from '$lib/calm/Facts.svelte';
  import type { Fact } from '$lib/calm/types';
  import type { DaemonStatus } from '$lib/ipc';
  import { extraSource, osName, type Computer } from '$lib/data/extra';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { Loader } from './loader.svelte';
  import SampleNote from './SampleNote.svelte';
  import ComputerCard from './computers/ComputerCard.svelte';
  import { openWebsite } from './settings/site';

  const sample = extraSource.kind === 'sample';
  const loader = new Loader<Computer[]>(() => extraSource.computers());
  onMount(() => void loader.load());

  const status = $derived(daemon.status);
  const info = $derived(daemon.info);
  const busy = $derived(loader.state.status === 'loading');

  const archLabel = (arch: string) => (arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'ARM64' : arch);

  function facts(s: DaemonStatus): Fact[] {
    const unknown = (label: string): Fact => ({ label, value: 'Not available', missing: true });
    const upload: Fact = !s.reachable
      ? unknown('Last upload')
      : s.local_only
        ? { label: 'Last upload', value: 'Not uploading', note: 'local mode' }
        : s.last_upload
          ? { label: 'Last upload', value: formatAgo(s.last_upload) }
          : { label: 'Last upload', value: 'No upload yet', missing: true };
    const update: Fact = !s.reachable
      ? unknown('Update')
      : s.update_required
        ? { label: 'Update', value: 'Required', note: s.update_min_version ? `minimum ${s.update_min_version}` : undefined }
        : s.update
          ? { label: 'Update', value: s.update_latest_version ?? 'Available', note: s.update_latest_version ? 'is available' : undefined }
          : { label: 'Update', value: 'None reported' };
    return [
      upload,
      update,
      s.version ? { label: 'Tracker version', value: s.version, note: info ? `app ${info.app_version}` : undefined } : unknown('Tracker version'),
      info ? { label: 'System', value: osName(info.os), note: archLabel(info.arch) } : unknown('System')
    ];
  }
</script>

<svelte:head><title>Computers · Parallax</title></svelte:head>

<div class="page">
  <PageHeader title="Computers" help={['The computers linked to your account that send time to Parallax, and this one.']} {sample} />

  {#if !status}
    <section class="box" aria-labelledby="this-h">
      <h2 id="this-h">This computer</h2>
      <div aria-busy={daemon.phase === 'loading'}>
        {#if daemon.phase === 'unknown'}
          <ErrorState compact title="The app cannot read the tracker" message={daemon.detail} onretry={() => void daemon.refresh()} />
        {:else}
          <span class="sr-only" role="status">Checking the tracker</span>
          <Skeleton lines={3} />
        {/if}
      </div>
    </section>
  {:else}
    <section class="hero-card" aria-labelledby="this-h">
      <div class="hero-main">
        <div class="hero-label">
          <h2 id="this-h" class="this">This computer</h2>
          <InfoButton label="About This computer" text={['Read from the tracker running on this computer, not from the server.']} />
          <span class="status"><i class={daemon.tone} aria-hidden="true"></i>{daemon.headline}</span>
        </div>
        <p class="hero-total num" class:none={!status.reachable}>{status.reachable ? formatDuration(status.today_secs) : 'Not available'}</p>
        <p class="caption">Counted today, this device only</p>
        <p class="lead">{daemon.detail}</p>
      </div>
      <Facts items={facts(status)} />
    </section>
  {/if}

  <section aria-labelledby="linked-h" class="linked">
    <div class="head">
      <h2 id="linked-h">Linked computers</h2>
      <div class="tools">
        <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#devices')}>Manage computers on the website</Button>
        <InfoButton
          label="About Linked computers"
          text={[
            '“Online” means the server heard from it in the last 10 minutes.',
            'Renaming and unlinking are not available in the app yet. Do both on the website.',
            'The tracker does not tell the server which entry is this computer, so none is marked. The section above is this computer.'
          ]}
        />
      </div>
    </div>

    {#if sample}<SampleNote what="The computers, versions and event counts" />{/if}

    <div aria-busy={busy}>
      {#if loader.state.status === 'loading'}
        <span class="sr-only" role="status">Loading computers</span>
        <ul class="grid">
          {#each [0, 1] as i (i)}<li class="box"><Skeleton lines={4} /></li>{/each}
        </ul>
      {:else if loader.state.status === 'error'}
        <ErrorState
          title="Linked computers could not be loaded"
          message="The list from the server did not arrive. This computer's own status above is still read from the tracker."
          detail={loader.state.message}
          onretry={() => void loader.load()}
        />
      {:else if loader.state.data.length === 0}
        <div class="box">
          <EmptyState level={2}
            icon="computers"
            title="No computers linked yet"
            description="Run parallax login on a computer to connect it. Linked computers show up here once they have sent something."
          />
        </div>
      {:else}
        <ul class="grid">
          {#each loader.state.data as c (c.id)}
            <li class="box"><ComputerCard computer={c} /></li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>
</div>

<style>
  .page {
    gap: var(--s-3);
  }
  h2 {
    font-family: var(--font);
    font-size: var(--text-card);
    font-weight: 600;
  }
  h2.this {
    color: var(--ink);
    font-size: var(--text-card);
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
    color: var(--ink);
    font-size: var(--text-xs);
    font-weight: 500;
  }
  .status i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--faint);
  }
  .status i.ok {
    background: var(--ok);
  }
  .status i.warn {
    background: var(--warn);
  }
  .status i.danger {
    background: var(--off);
  }
  .hero-total {
    margin: var(--s-4) 0 0;
  }
  .hero-total.none {
    color: var(--muted);
    font-size: var(--text-3xl);
  }
  .caption {
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .lead {
    margin-top: var(--s-3);
    max-width: 60ch;
    overflow-wrap: anywhere;
  }
  .linked {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-top: var(--s-4);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-4);
  }
  .tools {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-3);
    margin-left: auto;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .grid > li {
    display: flex;
    flex-direction: column;
  }
  .grid > li:only-child {
    grid-column: 1 / -1;
  }
  @media (max-width: 720px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
