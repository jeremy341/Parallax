<script lang="ts">
  import { Button, Dialog } from '$lib/ui';
  import { recorder } from '$lib/stores/recorder.svelte';
  import RecordingDot from './RecordingDot.svelte';
  import SourcePicker from './SourcePicker.svelte';
  import { END_WORDS, expiringWords, minutes, pictureEvery, stopwatch } from './words';

  /** The first card of the Recording page: whether the replay buffer is on, what it holds, and the switches for it. */
  let picking = $state(false);
  let discarding = $state(false);

  const status = $derived(recorder.status);
  const active = $derived(recorder.active);
  const supported = $derived(status?.supported !== false);
  const settings = $derived(status?.settings);
  const waiting = $derived(!active && recorder.buffered > 0);
  const shortcut = $derived(status?.shortcut_problem ? null : settings?.shortcut);
  /** How much of the buffer's length is filled, in percent. */
  const filled = $derived(settings ? Math.min(100, (recorder.buffered / (settings.buffer_min * 60_000)) * 100) : 0);

  const date = (ms: number) => new Date(ms).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
  const expiring = $derived(status ? expiringWords(status, date) : null);

  async function discard() {
    if (await recorder.discard()) discarding = false;
  }
</script>

<section class="panel box" aria-labelledby="rec-h">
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
        {supported ? 'Replay buffer off' : 'Recording is not available here'}
      {:else}
        Checking the recorder
      {/if}
    </h2>

    {#if active || waiting}
      <p class="time num" aria-label="Ready to save: {stopwatch(recorder.buffered)}">{stopwatch(recorder.buffered)}</p>
      {#if settings}
        <div class="meter" aria-hidden="true">
          <span class="bar"><i class:paused={recorder.phase !== 'on'} style:width="{filled}%"></i></span>
          <span class="num">{settings.buffer_min} min</span>
        </div>
      {/if}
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
      <p class="line">{status?.unavailable}</p>
    {:else if recorder.phase === 'off'}
      <p class="line">
        Pick a screen or a window. Parallax then takes a picture of it {status ? pictureEvery(status.interval_ms) : ''} and holds the last {settings?.buffer_min} minutes, so you can save something after it happened.
        It never turns on by itself.
      </p>
    {/if}
    {#if recorder.ended}
      <p class="line strong">Capture is over. {END_WORDS[recorder.ended]}.</p>
    {/if}
    {#if status?.sealed_away}
      <p class="line strong">Your recordings cannot be opened right now, so they are not listed. {status.sealed_away}</p>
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

  {#if supported && settings && status}
    <dl class="specs">
      <div><dt>Holds the last</dt><dd>{settings.buffer_min} minutes</dd></div>
      <div><dt>A picture</dt><dd>{pictureEvery(status.interval_ms)}</dd></div>
      <div><dt>Save shortcut</dt><dd>{status.shortcut_problem ? 'Not working' : (settings.shortcut ?? 'Off')}</dd></div>
      <div><dt>Project sessions</dt><dd>{settings.keep_sessions ? 'Kept for a week' : 'Not kept'}</dd></div>
    </dl>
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
  .panel {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4) var(--s-5);
    padding: var(--s-5);
    border-radius: var(--r-card);
    background: var(--surface);
  }
  .words {
    flex: 1 1 320px;
    min-width: 0;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: var(--text-xl);
    font-weight: 600;
    line-height: 24px;
  }
  .meter {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    max-width: 420px;
    margin-top: var(--s-2);
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .bar {
    flex: 1;
    height: 8px;
    overflow: hidden;
    border-radius: var(--r-bar);
    background: var(--track);
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width var(--m-in) var(--ease);
  }
  .bar i.paused {
    background: var(--neutral);
  }
  .specs {
    flex-basis: 100%;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--s-3) var(--s-4);
    margin: 0;
    padding-top: var(--s-4);
    border-top: 1px solid var(--line);
  }
  .specs dt {
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .specs dd {
    margin: 2px 0 0;
    font-size: var(--text-card);
    font-weight: 600;
  }
  .time {
    margin-top: var(--s-2);
    font-size: var(--text-4xl);
    font-weight: 600;
    line-height: 1.1;
    letter-spacing: -0.04em;
  }
  .line {
    margin-top: var(--s-2);
    max-width: 62ch;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    text-wrap: pretty;
  }
  .strong {
    color: var(--ink);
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
    font-size: var(--text-xs);
  }
  @media (max-width: 980px) {
    .specs {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  @media (forced-colors: active) {
    .panel {
      border: 1px solid CanvasText;
    }
    .bar {
      border: 1px solid CanvasText;
    }
    .bar i {
      background: Highlight;
    }
  }
</style>
