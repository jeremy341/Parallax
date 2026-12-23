<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, EmptyState, ErrorState, PageHeader, Skeleton, formatAgo, formatDuration } from '$lib/ui';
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
</script>

<svelte:head><title>Computers · Parallax</title></svelte:head>

<div class="page narrow">
  <PageHeader
    title="Computers"
    description="The computers linked to your account that send time to Parallax, and this one."
    {sample}
  />

  <section class="sec box" aria-labelledby="this-h">
    <div class="head">
      <div>
        <h2 id="this-h">This computer</h2>
        <p class="sub">Read from the tracker running on this computer, not from the server.</p>
      </div>
      {#if daemon.status}<span class="status"><i class={daemon.tone} aria-hidden="true"></i>{daemon.headline}</span>{/if}
    </div>
    {#if !status}
      <div aria-busy={daemon.phase === 'loading'}>
        {#if daemon.phase === 'unknown'}
          <ErrorState compact title="The app cannot read the tracker" message={daemon.detail} onretry={() => void daemon.refresh()} />
        {:else}
          <span class="sr-only" role="status">Checking the tracker</span>
          <Skeleton lines={3} />
        {/if}
      </div>
    {:else}
      <p class="lead">{daemon.detail}</p>
      <dl class="facts">
        <div><dt>System</dt><dd>{info ? `${osName(info.os)} · ${archLabel(info.arch)}` : 'Not available'}</dd></div>
        <div><dt>Tracker version</dt><dd class="mono">{status.version ?? 'Not available'}</dd></div>
        <div><dt>App version</dt><dd class="mono">{info?.app_version ?? 'Not available'}</dd></div>
        <div>
          <dt>Counted today, this device only</dt>
          <dd class="num">{status.reachable ? formatDuration(status.today_secs) : 'Not available'}</dd>
        </div>
        <div>
          <dt>Last upload</dt>
          <dd>
            {#if !status.reachable}Not available
            {:else if status.local_only}Not uploading (local mode)
            {:else if status.last_upload}{formatAgo(status.last_upload)}
            {:else}No upload yet{/if}
          </dd>
        </div>
        <div>
          <dt>Update</dt>
          <dd>
            {#if !status.reachable}Not available
            {:else if status.update_required}Required{status.update_min_version ? ` (minimum ${status.update_min_version})` : ''}
            {:else if status.update}{status.update_latest_version ? `Version ${status.update_latest_version} is available` : 'Available'}
            {:else}None reported{/if}
          </dd>
        </div>
      </dl>
    {/if}
  </section>

  <section aria-labelledby="linked-h" class="sec box">
    <div class="head">
      <div>
        <h2 id="linked-h">Linked computers</h2>
        <p class="sub">“Online” means the server heard from it in the last 10 minutes.</p>
      </div>
    </div>

    <div class="manage">
      <p class="sub">
        <strong>Renaming and unlinking are not available in the app yet.</strong> Do both on the website.
      </p>
      <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#devices')}>Manage computers on the website</Button>
    </div>

    {#if sample}<SampleNote what="The computers, versions and event counts" />{/if}

    <div aria-busy={busy}>
      {#if loader.state.status === 'loading'}
        <span class="sr-only" role="status">Loading computers</span>
        <ul class="list">
          {#each [0, 1] as i (i)}<li class="skel"><Skeleton lines={2} /></li>{/each}
        </ul>
      {:else if loader.state.status === 'error'}
        <ErrorState
          title="Linked computers could not be loaded"
          message="The list from the server did not arrive. This computer's own status above is still read from the tracker."
          detail={loader.state.message}
          onretry={() => void loader.load()}
        />
      {:else if loader.state.data.length === 0}
        <EmptyState level={2}
          icon="computers"
          title="No computers linked yet"
          description="Run parallax login on a computer to connect it. Linked computers show up here once they have sent something."
        />
      {:else}
        <ul class="list">
          {#each loader.state.data as c (c.id)}
            <li><ComputerCard computer={c} /></li>
          {/each}
        </ul>
        <p class="foot">
          The tracker does not tell the server which entry is this computer, so none is marked. The section above is this computer.
        </p>
      {/if}
    </div>
  </section>
</div>

<style>
  .narrow {
    max-width: 960px;
    gap: var(--s-4);
  }
  .sec {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s-4);
    flex-wrap: wrap;
  }
  h2 {
    font-family: var(--font);
    font-size: var(--text-card);
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .sub {
    margin-top: 2px;
    font-size: 13px;
    color: var(--muted);
    max-width: 68ch;
  }
  .manage {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2) var(--s-4);
  }
  .manage strong {
    color: var(--ink);
    font-weight: 600;
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--muted);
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
  .lead {
    color: var(--muted);
    max-width: 70ch;
  }
  .facts {
    margin: 0;
    display: flex;
    flex-direction: column;
  }
  .facts > div {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--s-1) var(--s-6);
    min-height: 48px;
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
    font-size: 14px;
  }
  dt {
    color: var(--ink);
    font-weight: 500;
  }
  dd {
    margin: 0;
    color: var(--muted);
    text-align: right;
    overflow-wrap: anywhere;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  .list > li {
    border-top: 1px solid var(--line);
  }
  .list > li.skel {
    padding: var(--s-3) 0;
  }
  .foot {
    font-size: 13px;
    color: var(--muted);
    max-width: 78ch;
  }
</style>
