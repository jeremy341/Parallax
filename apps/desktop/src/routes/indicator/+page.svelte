<script lang="ts">
  import { Button } from '$lib/ui';
  import { recorder } from '$lib/stores/recorder.svelte';
  import RecordingDot from '$lib/recording/RecordingDot.svelte';
  import { END_WORDS, GAP_WORDS, stopwatch } from '$lib/recording/words';

  /** The small window that stays on top of everything for as long as a recording is open. Drag it by its words. */
  const line = $derived.by(() => {
    const a = recorder.active;
    if (recorder.ended) return END_WORDS[recorder.ended.reason];
    if (!a) return '';
    if (recorder.gap) return GAP_WORDS[recorder.gap];
    if (a.paused_by === 'auto') return 'Nothing to capture for ten minutes';
    return a.surface.name;
  });
</script>

<svelte:head><title>Parallax is recording</title></svelte:head>

<main data-tauri-drag-region>
  <RecordingDot />
  <div class="words" data-tauri-drag-region>
    <p class="head num" data-tauri-drag-region>
      {#if recorder.ended}Recording over{:else}{recorder.phase === 'paused' ? 'Paused' : recorder.gap ? 'No picture' : 'Recording'} {stopwatch(recorder.captured)}{/if}
    </p>
    <p class="line" title={line} data-tauri-drag-region>{line}</p>
  </div>
  {#if recorder.active}
    {#if recorder.phase === 'paused'}
      <Button size="sm" icon="play" onclick={recorder.resume}>Resume</Button>
    {:else}
      <Button size="sm" icon="pause" onclick={recorder.pause}>Pause</Button>
    {/if}
    <Button size="sm" icon="stop" onclick={recorder.stop}>Stop</Button>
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
    font-weight: 600;
    line-height: 1.3;
  }
  .line {
    font-size: 12px;
    line-height: 1.3;
    color: var(--field-muted);
  }
</style>
