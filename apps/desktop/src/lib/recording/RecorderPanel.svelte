<script lang="ts">
  import { Button, Dialog } from '$lib/ui';
  import { recorder } from '$lib/stores/recorder.svelte';
  import RecordingDot from './RecordingDot.svelte';
  import SourcePicker from './SourcePicker.svelte';
  import { END_WORDS, expiringWords, minutes, pictureEvery, stopwatch } from './words';

  /** The dark panel of the Recording page: whether the replay buffer is on, what it holds, and the switches for it. */
  let picking = $state(false);
  let discarding = $state(false);

  const status = $derived(recorder.status);
  const active = $derived(recorder.active);
  const supported = $derived(status?.supported !== false);
  const settings = $derived(status?.settings);
  const waiting = $derived(!active && recorder.buffered > 0);
  const shortcut = $derived(status?.shortcut_problem ? null : settings?.shortcut);

  const date = (ms: number) => new Date(ms).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
  const expiring = $derived(status ? expiringWords(status, date) : null);

  async function discard() {
    if (await recorder.discard()) discarding = false;
  }
</script>

<section class="field" aria-labelledby="rec-h">
  <div class="words">
    <h2 id="rec-h" role="status">
      <RecordingDot />
      {#if recorder.phase === 'on'}
        {recorder.gap ? 'Replay buffer on, but no picture right now' : 'Replay buffer on'}
      {:else if recorder.phase === 'paused'}
        Replay buffer paused
      {:else if recorder.phase === 'unknown'}
        Whether the screen is being captured is not known
      {:else if recorder.phase === 'off'}
        {supported ? 'Replay buffer off' : 'Not available on this system yet'}
      {:else}
        Checking the recorder
      {/if}
    </h2>

    {#if active || waiting}
      <p class="time num" aria-label="Ready to save: {stopwatch(recorder.buffered)}">{stopwatch(recorder.buffered)}</p>
    {/if}
    {#if active && settings}
      <p class="line" title={active.surface.name}>ready to save, from {active.surface.name}</p>
      {#if recorder.gap}
        <p class="line strong">{recorder.gapWords}. It goes on as soon as {recorder.gap === 'private' ? 'it is minimized or closed' : 'there is something to capture'}.</p>
      {/if}
      {#if recorder.keeping}
        <p class="line strong">{recorder.keeping}.</p>
      {:else}
        <p class="line">Anything older than {settings.buffer_min} minutes is deleted, unless you or a project session keeps it.</p>
      {/if}
    {:else if waiting}
      <p class="line">still in the buffer from before. It is deleted once it is {settings?.buffer_min} minutes old.</p>
    {:else if recorder.phase === 'unknown'}
      <p class="line">{recorder.error}</p>
    {:else if !supported}
      <p class="line">This works on Windows only for now. macOS and Linux need their own way to capture a screen, and that is not built.</p>
    {:else if recorder.phase === 'off'}
      <p class="line">
        Pick a screen or a window. Parallax then takes a picture of it {status ? pictureEvery(status.interval_ms) : ''} and holds the last {settings?.buffer_min} minutes, so you can save something after it happened.
        It never turns on by itself.
      </p>
    {/if}
    {#if recorder.ended}
      <p class="line strong">Capture is over. {END_WORDS[recorder.ended]}.</p>
    {/if}
    {#if expiring}
      <p class="line strong">{expiring}</p>
    {/if}
    {#if recorder.justSaved}
      <p class="line strong" role="status">
        {recorder.justSaved.problem ?? `Saved ${stopwatch(recorder.justSaved.captured_ms)} of captured time. It is in the list below.`}
      </p>
    {/if}
  </div>

  <div class="act">
    {#if (active || waiting) && settings}
      <Button variant="primary" icon="download" disabled={recorder.busy || !recorder.buffered} onclick={recorder.save}>Save the last {minutes(settings.save_min)}</Button>
    {/if}
    {#if active}
      {#if recorder.phase === 'paused'}
        <Button icon="play" disabled={recorder.busy} onclick={recorder.resume}>Resume</Button>
      {:else}
        <Button icon="pause" disabled={recorder.busy} onclick={recorder.pause}>Pause</Button>
      {/if}
      <Button icon="stop" disabled={recorder.busy} onclick={recorder.stop}>Turn off</Button>
    {:else if recorder.phase === 'unknown'}
      <Button icon="refresh" onclick={() => recorder.refresh()}>Try again</Button>
    {:else}
      {#if recorder.ended}<Button onclick={recorder.dismiss}>OK</Button>{/if}
      <Button variant={waiting ? 'secondary' : 'primary'} icon="recording" disabled={recorder.phase !== 'off' || !supported} onclick={() => (picking = true)}>Turn on</Button>
    {/if}
  </div>

  {#if active || waiting}
    <div class="more">
      {#if active}
        <Button size="sm" disabled={recorder.busy} onclick={() => recorder.hold(!recorder.holding)}>{recorder.holding ? 'Stop keeping everything' : 'Keep everything from now on'}</Button>
      {/if}
      <Button size="sm" icon="trash" disabled={recorder.busy || !recorder.buffered} onclick={() => (discarding = true)}>Delete the buffer</Button>
      {#if active && status?.shortcut_problem}
        <p class="line strong">{status.shortcut_problem} Pick another one below.</p>
      {:else if active && shortcut}
        <p class="line">{shortcut} saves from any app.</p>
      {/if}
    </div>
  {/if}
</section>

<SourcePicker bind:open={picking} />

<Dialog
  bind:open={discarding}
  tone="danger"
  title="Delete the buffer?"
  description="The minutes you have not saved are removed from this computer. What you or a session kept stays. This cannot be undone."
>
  {#snippet actions()}
    <Button onclick={() => (discarding = false)}>Cancel</Button>
    <Button variant="danger" icon="trash" loading={recorder.busy} onclick={discard}>Delete</Button>
  {/snippet}
</Dialog>

<style>
  .field {
    --control-bg: var(--field-button);
    --control-hover: color-mix(in oklab, var(--field-button), var(--field) 12%);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4) var(--s-5);
    padding: var(--s-6) var(--s-5);
    border-radius: var(--r-card);
    background: var(--field);
    color: var(--field-ink);
  }
  /* White buttons on the dark panel, in both themes. */
  .act :global(.btn.secondary),
  .more :global(.btn.secondary) {
    color: var(--field-button-ink);
  }
  .words {
    flex: 1 1 320px;
    min-width: 0;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 24px;
    font-weight: 800;
    line-height: 1.15;
    letter-spacing: -0.035em;
  }
  .time {
    margin-top: var(--s-2);
    font-size: 72px;
    font-weight: 800;
    line-height: 1;
    letter-spacing: -0.055em;
  }
  .line {
    margin-top: var(--s-2);
    max-width: 62ch;
    font-size: 14px;
    color: var(--field-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    text-wrap: pretty;
  }
  .strong {
    color: var(--field-ink);
  }
  .act {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
  .more {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .more .line {
    margin: 0 0 0 var(--s-2);
    font-size: 13px;
  }
</style>
