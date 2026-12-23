<script lang="ts">
  import { recorder } from '$lib/stores/recorder.svelte';

  /** Red while pictures are taken, amber while they are not although a recording is open. Always next to words. */
  const look = $derived(recorder.phase === 'on' && !recorder.gap ? 'on' : recorder.active || recorder.ended ? 'wait' : 'off');
</script>

<i class={look} aria-hidden="true"></i>

<style>
  i {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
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
