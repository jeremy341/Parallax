<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Dialog, Icon, Toggle, formatAgo, splitDuration, toast } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { hideTrayWindow, onActionError, openMainWindow, quitApp } from '$lib/ipc';
  import StatusDot from '$lib/shell/StatusDot.svelte';

  const s = $derived(daemon.status);
  const reachable = $derived(!!s?.reachable);
  const paused = $derived(daemon.phase === 'paused');

  // The first issue the user can act on gets its button right under the status sentence.
  const primary = $derived(daemon.issues.find((i) => i.action && i.tone === 'danger') ?? daemon.issues.find((i) => i.action));
  const notices = $derived(daemon.issues.filter((i) => ['tracking-error', 'upload-error', 'update'].includes(i.id)));

  // A command from the native tray menu that failed: Rust opens this window and says why.
  onMount(() => {
    const stop = onActionError((title, message) => toast.error(title, message));
    return () => void stop.then((un) => un());
  });

  // Required update: only the numbers the daemon reports, so the user can see how far behind this copy is.
  const requiredFacts = $derived.by(() => {
    if (!s?.reachable || !s.update_required) return null;
    const parts = [`installed ${s.version ?? 'unknown'}`];
    if (s.update_min_version) parts.push(`minimum ${s.update_min_version}`);
    if (s.update_latest_version) parts.push(`latest ${s.update_latest_version}`);
    const line = parts.join(', ') + '.';
    return line.charAt(0).toUpperCase() + line.slice(1);
  });

  let on = $state(true);
  $effect(() => {
    on = !(s?.tracking_off ?? false);
  });

  async function setTracking(v: boolean) {
    if (!(await daemon.setTracking(v))) on = !v;
  }

  async function open(page = 'today') {
    try {
      await openMainWindow(page);
      await hideTrayWindow();
    } catch (e) {
      toast.error('Could not open Parallax', e instanceof Error ? e.message : undefined);
    }
  }

  // Quit: behind a confirm, because it closes the app (not the tracker).
  let quitOpen = $state(false);
  let quitting = $state(false);
  async function quit() {
    quitting = true;
    try {
      await quitApp();
    } catch (e) {
      toast.error('Could not quit Parallax', e instanceof Error ? e.message : undefined);
    } finally {
      quitting = false;
      quitOpen = false;
    }
  }

  // Start on the first enabled control once the status is known, so keyboard users land on something useful.
  let main: HTMLElement | undefined = $state();
  let startFocusDone = false;
  $effect(() => {
    if (startFocusDone || !main || !s) return;
    const region = main;
    // A macrotask later: the control rows for this status are in the DOM by then.
    setTimeout(() => {
      if (startFocusDone) return;
      const target = region.querySelector<HTMLElement>('button:not(:disabled), input:not(:disabled)');
      if (!target) return;
      startFocusDone = true;
      target.focus();
    });
  });

  const dur = $derived(splitDuration(s?.today_secs));

  function onkeydown(e: KeyboardEvent) {
    // While the quit confirm is open, Escape belongs to that dialog.
    if (e.key === 'Escape' && !quitOpen) void hideTrayWindow();
  }
</script>

<svelte:window {onkeydown} />
<svelte:head><title>Parallax</title></svelte:head>

<div class="tray">
  <main bind:this={main}>
    <!-- One dark field: status and today's time -->
    <section class="field" aria-label="Status">
      <div class="head">
        <StatusDot tone={daemon.tone} />
        <h1 id="st" role="status">{daemon.headline}</h1>
      </div>
      <p class="detail">{daemon.detail}</p>

      <div class="today" aria-label="Today, this device">
        <div class="label">Today, this device</div>
        {#if reachable}
          <div class="big num" aria-label="{dur.h} hours {dur.m} minutes">
            <span>{dur.h}</span><span class="u">h</span><span>{dur.m}</span><span class="u">m</span>
          </div>
        {:else}
          <div class="big miss">Not available</div>
        {/if}
        <div class="label" title="The account total comes from the server. The app is not connected to it yet.">Account total: not connected yet</div>
      </div>
    </section>

    <!-- Controls -->
    <section class="controls" aria-label="Tracking controls">
      {#if primary?.action}
        {@const a = primary.action}
        <Button variant="primary" block loading={daemon.busy} onclick={() => daemon.act(a, () => open('settings?tab=account'))}
          >{a.label}</Button
        >
      {/if}
      {#if !reachable}
        <p class="quiet">Pause and tracking controls come back once the app can reach the tracker.</p>
      {:else}
        {#if paused}
          <Button variant="primary" block icon="play" loading={daemon.busy} onclick={() => daemon.resume()}>Resume tracking</Button>
        {:else}
          <div class="seg" role="group" aria-label="Pause tracking">
            <Button size="sm" disabled={daemon.busy || daemon.phase === 'off'} onclick={() => daemon.pause('half_hour')}>Pause 30 min</Button>
            <Button size="sm" disabled={daemon.busy || daemon.phase === 'off'} onclick={() => daemon.pause('hour')}>1 hour</Button>
            <Button size="sm" disabled={daemon.busy || daemon.phase === 'off'} onclick={() => daemon.pause('tomorrow')}>Until tomorrow</Button>
          </div>
        {/if}
        <Toggle bind:checked={on} label="Tracking" description={on ? undefined : 'Off. Nothing is recorded.'} disabled={daemon.busy} onchange={setTracking} />
      {/if}
    </section>

    <ul class="lines" aria-label="Notices">
      {#if requiredFacts}
        <li><StatusDot tone="danger" /><span>{requiredFacts}</span></li>
      {/if}
      {#each notices as n (n.id)}
        <li><StatusDot tone={n.tone === 'info' ? 'neutral' : n.tone === 'warn' ? 'warn' : 'danger'} /><span><strong>{n.title}.</strong> {n.body}</span></li>
      {/each}
      <li class="when">
        {#if !reachable}
          <span>Upload status not available</span>
        {:else if s?.last_upload}
          <span>Last upload {formatAgo(s.last_upload)}</span>
        {:else if s?.local_only}
          <span>Local only, nothing uploaded</span>
        {:else}
          <span>No upload yet</span>
        {/if}
      </li>
    </ul>
  </main>

  <footer>
    <Button variant="ghost" size="sm" icon="power" onclick={() => (quitOpen = true)}>Quit <span class="sr-only">Parallax</span></Button>
    <Button variant="secondary" iconEnd="arrow-right" onclick={() => open('today')}>Open Parallax</Button>
  </footer>
</div>

<Dialog
  bind:open={quitOpen}
  title="Quit Parallax?"
  description="Tracking keeps running in the background. Only this app closes."
>
  {#snippet actions()}
    <Button variant="secondary" onclick={() => (quitOpen = false)}>Cancel</Button>
    <Button variant="primary" icon="power" loading={quitting} onclick={quit}>Quit Parallax</Button>
  {/snippet}
</Dialog>

<style>
  .tray {
    height: 100dvh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    color: var(--ink);
    overflow: hidden;
  }
  main {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-3) var(--s-3) 0;
  }
  .field {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: var(--s-4);
    background: var(--field);
    color: var(--field-ink);
    border-radius: var(--r-card);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  h1 {
    font-size: 16px;
    font-weight: 600;
    line-height: 1.2;
    text-wrap: pretty;
  }
  .detail {
    margin: 0;
    padding-left: 18px;
    font-size: 13px;
    color: var(--field-muted);
    text-wrap: pretty;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .today {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: var(--s-3);
    padding-top: var(--s-3);
    border-top: 1px solid var(--field-line);
  }
  .label {
    font-size: 12px;
    color: var(--field-muted);
  }
  .big {
    font-size: 44px;
    font-weight: 600;
    line-height: 1.05;
    letter-spacing: -0.03em;
    color: var(--field-ink);
  }
  .big .u {
    font-size: 0.36em;
    font-weight: 500;
    color: var(--field-muted);
    margin: 0 0.4em 0 0.1em;
  }
  .big .u:last-child {
    margin-right: 0;
  }
  .big.miss {
    font-size: 18px;
    font-weight: 500;
    color: var(--field-muted);
    letter-spacing: 0;
    padding: 8px 0;
  }
  .controls {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .quiet {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .seg {
    display: grid;
    grid-template-columns: 1.3fr 1fr 1.4fr;
    gap: 6px;
  }
  .seg :global(.btn) {
    padding: 0 6px;
  }
  .lines {
    list-style: none;
    margin: 0;
    padding: 0 0 var(--s-2);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .lines li {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .lines li :global(.dot) {
    transform: translateY(-1px);
  }
  .lines strong {
    color: var(--ink);
    font-weight: 600;
  }
  .when {
    padding-left: 0;
  }
  footer {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-3);
    border-top: 1px solid var(--line);
  }
</style>
