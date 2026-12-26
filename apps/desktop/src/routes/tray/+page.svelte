<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Dialog, formatAgo, splitDuration, toast } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { dither } from '$lib/ui/dither';
  import { recorder } from '$lib/stores/recorder.svelte';
  import RecordingDot from '$lib/recording/RecordingDot.svelte';
  import { END_WORDS, GAP_WORDS, minutes, stopwatch } from '$lib/recording/words';
  import { hideTrayWindow, onActionError, openMainWindow, quitApp } from '$lib/ipc';
  import StatusDot from '$lib/shell/StatusDot.svelte';
  import TrackerControls from '$lib/pages/TrackerControls.svelte';

  const s = $derived(daemon.status);
  const reachable = $derived(!!s?.reachable);
  // The field is orange only while time is being counted here, so the window says which at a glance.
  const counting = $derived(
    !!s?.reachable && !s.problem && !s.tracking_off && !s.tracking_error && !s.update_required && s.paused_until == null
  );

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
    {#if recorder.active || recorder.ended}
      <section class="rec" aria-label="Screen recording">
        <p role="status">
          <RecordingDot />
          <span>
            {#if recorder.ended}
              Capture is over. {END_WORDS[recorder.ended]}.
            {:else if recorder.phase === 'paused'}
              Screen recording paused
            {:else if recorder.gap}
              Screen recording is on. {GAP_WORDS[recorder.gap]}.
            {:else}
              {recorder.keeping ?? 'Recording the screen'}, <span class="num">{stopwatch(recorder.buffered)}</span> ready to save
            {/if}
          </span>
        </p>
        {#if recorder.ended}
          <Button size="sm" onclick={recorder.dismiss}>OK</Button>
        {:else}
          {#if recorder.phase === 'paused'}
            <Button size="sm" icon="play" onclick={recorder.resume}>Resume</Button>
          {:else}
            <Button size="sm" icon="pause" onclick={recorder.pause}>Pause</Button>
          {/if}
          <Button size="sm" icon="stop" onclick={recorder.stop}>Turn off</Button>
        {/if}
      </section>
      {#if recorder.status && recorder.active}
        <Button size="sm" icon="download" disabled={recorder.busy || !recorder.buffered} onclick={recorder.save}>
          {#if recorder.justSaved}
            {recorder.justSaved.problem ? 'Not saved' : `Saved ${stopwatch(recorder.justSaved.captured_ms)}`}
          {:else}
            Save the last {minutes(recorder.status.settings.save_min)}
          {/if}
        </Button>
      {/if}
    {/if}

    <!-- One flat field: status and today's time. Orange while counting, ink when not. -->
    <section class="field" class:counting data-dither-host aria-label="Status">
      <div class="fx" aria-hidden="true"><canvas {@attach dither({ edge: 30 })}></canvas></div>
      {#if counting}<div class="mark" data-dither-mark aria-hidden="true"></div>{/if}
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
      <TrackerControls />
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
  description={recorder.active || recorder.buffered
    ? 'Screen recording turns off and the minutes you have not saved are deleted. What is kept stays. Tracking keeps running in the background.'
    : 'Tracking keeps running in the background. Only this app closes.'}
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
  }
  main > :global(:not(.field)) {
    margin-inline: var(--s-3);
  }
  .rec {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding-top: var(--s-3);
    font-size: 13px;
  }
  .rec p {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .field {
    position: relative;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: var(--s-4) var(--s-4) 34px;
    overflow: hidden;
    background: var(--field);
    color: var(--field-ink);
    --sub: var(--field-muted);
    --big: var(--field-ink);
    --rule: var(--field-line);
  }
  /* The website's orange: white for the large time, ink for everything small. */
  .field.counting {
    background: var(--hero);
    color: var(--hero-ink);
    --sub: var(--hero-ink);
    --big: var(--hero-paper);
    --rule: var(--hero-ink);
  }
  .counting .head :global(.dot) {
    background: var(--hero-ink);
  }
  .fx {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  canvas {
    position: absolute;
    top: 0;
    left: 0;
    image-rendering: pixelated;
  }
  .mark {
    position: absolute;
    right: var(--s-2);
    bottom: 40px;
    width: 168px;
    aspect-ratio: 56 / 36;
    pointer-events: none;
  }
  .head,
  .detail,
  .today {
    position: relative;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  h1 {
    font-size: 18px;
    font-weight: 800;
    letter-spacing: -0.03em;
    line-height: 1.2;
    text-wrap: pretty;
  }
  .detail {
    margin: 0;
    padding-left: 18px;
    font-size: 13px;
    font-weight: 500;
    color: var(--sub);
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
    padding-top: var(--s-2);
    border-top: 2px solid var(--rule);
  }
  .label {
    font-size: 12px;
    font-weight: 500;
    color: var(--sub);
  }
  .big {
    font-size: 64px;
    font-weight: 800;
    line-height: 1;
    letter-spacing: -0.055em;
    color: var(--big);
  }
  .big .u {
    font-size: 0.42em;
    font-weight: 800;
    letter-spacing: -0.03em;
    margin: 0 0.2em 0 0.04em;
  }
  .big .u:last-child {
    margin-right: 0;
  }
  .big.miss {
    font-size: 18px;
    font-weight: 600;
    color: var(--sub);
    letter-spacing: 0;
    padding: 8px 0;
  }
  .controls {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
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
  @media (forced-colors: active) {
    .field {
      border-bottom: 1px solid CanvasText;
    }
    .fx {
      display: none;
    }
  }
</style>
