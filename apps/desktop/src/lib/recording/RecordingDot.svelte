<script lang="ts">
  import { recorder } from '$lib/stores/recorder.svelte';

  /** Red while pictures are taken, amber while they are not although the buffer is on. Always next to words. */
  const look = $derived(recorder.phase === 'on' && !recorder.gap ? 'on' : recorder.active || recorder.ended ? 'wait' : 'off');
</script>

<i class={look} aria-hidden="true"></i>

<style>
  i {
    flex: none;
    width: 11px;
    height: 11px;
    background: var(--neutral);
  }
  .on {
    background: #ef4b3f;
  }
  .wait {
    background: #e0a043;
  }
  @media (forced-colors: active) {
    i {
      border: 5px solid CanvasText;
    }
  }
</style>
