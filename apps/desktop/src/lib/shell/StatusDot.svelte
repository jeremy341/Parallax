<script lang="ts">
  import type { Tone } from '$lib/stores/daemon.svelte';

  /** Semantic only: the tracker's state. Always sits next to words. */
  let { tone }: { tone: Tone } = $props();
</script>

<span class="dot {tone}" aria-hidden="true"></span>

<style>
  .dot {
    --c: var(--neutral);
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: var(--r-dot, 50%);
    background: var(--c);
  }
  .ok {
    --c: var(--ok);
  }
  .warn {
    --c: var(--warn);
  }
  .danger {
    --c: var(--off);
  }
  @media (forced-colors: active) {
    .dot {
      background: CanvasText;
      forced-color-adjust: none;
    }
  }
</style>
