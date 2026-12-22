<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Button, Dialog, EmptyState, ErrorState, PageHeader, Skeleton, formatAgo, formatDuration, toast } from '$lib/ui';
  import { extraSource, manageSource, osName, SAMPLE_NOTICE, type ManagedComputer } from '$lib/data/extra';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { Loader, messageOf } from './loader.svelte';
  import SampleNote from './SampleNote.svelte';
  import ComputerCard from './computers/ComputerCard.svelte';

  const sample = extraSource.kind === 'sample';
  const loader = new Loader<ManagedComputer[]>(() => manageSource.computers());
  onMount(() => void loader.load());

  const status = $derived(daemon.status);
  const info = $derived(daemon.info);
  const busy = $derived(loader.state.status === 'loading');

  const archLabel = (arch: string) => (arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'ARM64' : arch);

  /** What the screen reader and the toast say about the last result. */
  let notice = $state('');

  type Pending = { kind: 'unlink' | 'revoke'; computer: ManagedComputer };
  let pending = $state<Pending | null>(null);
  let dialogOpen = $state(false);
  let confirming = $state(false);
  let confirmError = $state('');

  const dialogTitle = $derived(
    pending?.kind === 'revoke'
      ? `Revoke access for “${pending.computer.name}”?`
      : pending
        ? `Unlink “${pending.computer.name}”?`
        : 'Unlink this computer?'
  );
  const dialogText = $derived(
    pending?.kind === 'revoke'
      ? 'Parallax will stop accepting activity from this computer straight away. Its past activity is kept. This cannot be undone in the app.'
      : 'This computer will stop sending future activity to Parallax. Its past activity is kept. This cannot be undone in the app.'
  );

  function replaceComputer(next: ManagedComputer) {
    if (loader.state.status !== 'ready') return;
    loader.state = { status: 'ready', data: loader.state.data.map((c) => (c.id === next.id ? next : c)) };
  }

  function done(title: string) {
    notice = title;
    if (sample) toast.show({ tone: 'info', title, message: SAMPLE_NOTICE });
    else toast.ok(title);
  }

  async function rename(computer: ManagedComputer, name: string) {
    const next = await manageSource.renameComputer(computer.id, name);
    replaceComputer(next);
    done(`Renamed to “${next.name}”`);
  }

  function openAction(kind: 'unlink' | 'revoke', computer: ManagedComputer) {
    confirmError = '';
    pending = { kind, computer };
    dialogOpen = true;
  }

  async function confirmAction() {
    if (!pending || confirming) return;
    const { kind, computer } = pending;
    confirming = true;
    confirmError = '';
    try {
      const next = kind === 'unlink' ? await manageSource.unlinkComputer(computer.id) : await manageSource.revokeComputer(computer.id);
      replaceComputer(next);
      pending = null;
      dialogOpen = false;
      done(kind === 'unlink' ? `Unlinked “${next.name}”` : `Revoked “${next.name}”`);
      // The buttons that opened the dialog are gone now, so move focus to the computer's name.
      await tick();
      document.querySelector<HTMLElement>(`#computer-${computer.id} h3`)?.focus();
    } catch (reason) {
      confirmError = messageOf(reason);
    } finally {
      confirming = false;
    }
  }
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
        <div><dt>Tracker version</dt><dd class="mono">{status.version ?? 'Not running'}</dd></div>
        <div><dt>App version</dt><dd class="mono">{info?.app_version ?? 'Not available'}</dd></div>
        <div>
          <dt>Counted today, this device only</dt>
          <dd class="num">{status.reachable ? formatDuration(status.today_secs) : 'Not available'}</dd>
        </div>
        <div>
          <dt>Last upload</dt>
          <dd>
            {#if status.local_only}Not uploading (local mode)
            {:else if status.last_upload}{formatAgo(status.last_upload)}
            {:else}No upload yet{/if}
          </dd>
        </div>
        <div>
          <dt>Update</dt>
          <dd>
            {#if status.update_required}Required{status.update_min_version ? ` (minimum ${status.update_min_version})` : ''}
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
        <p class="sub">“Online” means the server heard from it in the last 10 minutes. Rename, unlink and revoke are on each computer.</p>
      </div>
    </div>

    {#if sample}<SampleNote what="The computers, versions, event counts and any change you make here" />{/if}
    <p class="sr-only" aria-live="polite">{notice}</p>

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
        <EmptyState
          icon="computers"
          title="No computers linked yet"
          description="Run parallax login on a computer to connect it. Linked computers show up here once they have sent something."
        />
      {:else}
        <ul class="list">
          {#each loader.state.data as c (c.id)}
            <li id="computer-{c.id}">
              <ComputerCard
                computer={c}
                onrename={(name) => rename(c, name)}
                onaction={(kind) => openAction(kind, c)}
              />
            </li>
          {/each}
        </ul>
        <p class="foot">
          The tracker does not tell the server which entry is this computer, so none is marked. The section above is this computer.
        </p>
      {/if}
    </div>
  </section>
</div>

<Dialog
  bind:open={dialogOpen}
  title={dialogTitle}
  description={dialogText}
  tone={pending?.kind === 'revoke' ? 'danger' : 'default'}
  onclose={() => {
    pending = null;
    confirmError = '';
  }}
>
  {#if confirmError}
    <p class="err" role="alert">{confirmError}</p>
  {/if}
  {#snippet actions()}
    <Button disabled={confirming} onclick={() => (dialogOpen = false)}>Cancel</Button>
    <Button
      variant={pending?.kind === 'revoke' ? 'danger' : 'primary'}
      loading={confirming}
      onclick={() => void confirmAction()}
    >
      {confirmError ? 'Try again' : pending?.kind === 'revoke' ? 'Revoke access' : 'Unlink computer'}
    </Button>
  {/snippet}
</Dialog>

<style>
  .narrow {
    max-width: 960px;
    gap: var(--s-4);
  }
  .sec {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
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
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .sub {
    margin-top: 2px;
    font-size: 13px;
    color: var(--muted);
    max-width: 68ch;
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
  .err {
    margin: 0;
    font-size: 13px;
    color: var(--off);
  }
</style>
