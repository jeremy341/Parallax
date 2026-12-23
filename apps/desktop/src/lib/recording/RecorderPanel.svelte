<script lang="ts">
  import { Button } from '$lib/ui';
  import { recorder } from '$lib/stores/recorder.svelte';
  import RecordingDot from './RecordingDot.svelte';
  import SourcePicker from './SourcePicker.svelte';
  import { END_WORDS, GAP_WORDS, stopwatch } from './words';

  /** The dark panel of the Recording page: whether the screen is being recorded, and the switch for it. */
  let picking = $state(false);

  const active = $derived(recorder.active);
  const supported = $derived(recorder.status?.supported !== false);
  const pictures = (n: number) => `${n} ${n === 1 ? 'picture' : 'pictures'}`;
</script>

<section class="field" aria-labelledby="rec-h">
  <div class="words">
    <h2 id="rec-h" role="status">
      <RecordingDot />
      {#if recorder.phase === 'on'}
        {recorder.gap ? 'Recording, but no picture right now' : 'Recording'}
      {:else if recorder.phase === 'paused'}
        Recording paused
      {:else if recorder.phase === 'unknown'}
        Whether the screen is being recorded is not known
      {:else if recorder.phase === 'off'}
        {supported ? 'Not recording' : 'Not available on this system yet'}
      {:else}
        Checking the recorder
      {/if}
    </h2>

    {#if active}
      <p class="time num" aria-label="Captured so far: {stopwatch(recorder.captured)}">{stopwatch(recorder.captured)}</p>
      <p class="line" title={active.surface.name}>{active.surface.name}, {pictures(active.frames)}</p>
      {#if recorder.gap}
        <p class="line strong">{GAP_WORDS[recorder.gap]}. Recording goes on as soon as there is something to capture.</p>
      {:else if active.paused_by === 'auto'}
        <p class="line strong">Nothing could be captured for ten minutes, so it is waiting for you.</p>
      {/if}
    {:else if recorder.phase === 'unknown'}
      <p class="line">{recorder.error}</p>
    {:else if !supported}
      <p class="line">Recording works on Windows only for now. macOS and Linux need their own way to capture a screen, and that is not built.</p>
    {:else if recorder.phase === 'off'}
      <p class="line">Pick a screen or a window and Parallax takes a picture of it every ten seconds. It never starts by itself.</p>
    {/if}
    {#if recorder.ended}
      <p class="line strong">The last recording is over. {END_WORDS[recorder.ended.reason]}, after {pictures(recorder.ended.frames)}.</p>
    {/if}
  </div>

  <div class="act">
    {#if active}
      {#if recorder.phase === 'paused'}
        <Button icon="play" disabled={recorder.busy} onclick={recorder.resume}>Resume</Button>
      {:else}
        <Button icon="pause" disabled={recorder.busy} onclick={recorder.pause}>Pause</Button>
      {/if}
      <Button icon="stop" disabled={recorder.busy} onclick={recorder.stop}>Stop and save</Button>
    {:else if recorder.phase === 'unknown'}
      <Button icon="refresh" onclick={() => recorder.refresh()}>Try again</Button>
    {:else}
      {#if recorder.ended}<Button onclick={recorder.dismiss}>OK</Button>{/if}
      <Button variant="primary" icon="recording" disabled={recorder.phase !== 'off' || !supported} onclick={() => (picking = true)}>Choose what to record</Button>
    {/if}
  </div>
</section>

<SourcePicker bind:open={picking} />

<style>
  .field {
    --control-bg: var(--field-button);
    --control-hover: color-mix(in oklab, var(--field-button), var(--field) 12%);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4) var(--s-5);
    padding: var(--s-5);
    border-radius: var(--r-card);
    background: var(--field);
    color: var(--field-ink);
  }
  /* White buttons on the dark panel, in both themes. */
  .act :global(.btn.secondary) {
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
    font-size: 16px;
    font-weight: 600;
  }
  .time {
    margin-top: var(--s-2);
    font-size: 44px;
    font-weight: 600;
    line-height: 1.1;
    letter-spacing: -0.03em;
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
</style>
