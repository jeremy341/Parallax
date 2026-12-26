<script lang="ts">
  import { Button } from '$lib/ui';
  import { recorder } from '$lib/stores/recorder.svelte';
  import RecordingDot from '$lib/recording/RecordingDot.svelte';
  import { END_WORDS, stopwatch } from '$lib/recording/words';

  /** The small window that stays on top of everything for as long as the replay buffer is on. Drag it by its words. */
  const line = $derived.by(() => {
    if (recorder.justSaved) return recorder.justSaved.problem ?? `${stopwatch(recorder.justSaved.captured_ms)} of captured time`;
    if (recorder.ended) return END_WORDS[recorder.ended];
    if (recorder.gapWords) return recorder.gapWords;
    return recorder.keeping ?? recorder.active?.surface.name ?? '';
  });
  const head = $derived.by(() => {
    if (recorder.justSaved) return recorder.justSaved.problem ? 'Not saved' : 'Saved';
    if (recorder.ended) return 'Capture is over';
    return `${recorder.phase === 'paused' ? 'Paused' : recorder.gap ? 'No picture' : 'Recording'} ${stopwatch(recorder.buffered)}`;
  });
</script>

<svelte:head><title>Parallax is recording</title></svelte:head>

<main data-tauri-drag-region>
  <RecordingDot />
  <div class="words" data-tauri-drag-region>
    <p class="head num" role="status" data-tauri-drag-region>{head}</p>
    <p class="line" title={line} data-tauri-drag-region>{line}</p>
  </div>
  {#if recorder.active}
    {#if recorder.phase === 'paused'}
      <Button size="sm" icon="play" onclick={recorder.resume}>Resume</Button>
    {:else}
      <Button size="sm" icon="pause" onclick={recorder.pause}>Pause</Button>
    {/if}
    <Button size="sm" icon="stop" onclick={recorder.stop}>Off<span class="sr-only">: turn the replay buffer off</span></Button>
  {:else if recorder.ended}
    <Button size="sm" onclick={recorder.dismiss}>OK</Button>
  {/if}
</main>

<style>
  main {
    --control-bg: var(--field-button);
    --control-hover: color-mix(in oklab, var(--field-button), var(--field) 12%);
    height: 100dvh;
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: 0 var(--s-3);
    background: var(--field);
    color: var(--field-ink);
  }
  main :global(.btn) {
    flex: none;
    color: var(--field-button-ink);
  }
  .words {
    flex: 1;
    min-width: 0;
    padding-left: 4px;
  }
  p {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head {
    font-size: 14px;
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.3;
  }
  .line {
    font-size: 12px;
    line-height: 1.3;
    color: var(--field-muted);
  }
</style>
