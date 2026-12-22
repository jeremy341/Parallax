<script lang="ts">
  import type { MarkerShape } from '../recording-plan';

  type Props = {
    shape: MarkerShape;
    /** px */
    size?: number;
  };

  let { shape, size = 14 }: Props = $props();
</script>

<!-- Decorative: the marker's name and shape are always written next to it. Colour is inherited, never the only cue. -->
<svg width={size} height={size} viewBox="0 0 14 14" aria-hidden="true" focusable="false" class="glyph">
  {#if shape === 'circle'}
    <circle cx="7" cy="7" r="5" fill="currentColor" />
  {:else if shape === 'band'}
    <rect x="1" y="3" width="12" height="8" fill="currentColor" fill-opacity="0.35" stroke="currentColor" stroke-width="1.5" />
  {:else}
    <path d="M7 1.5 L13 12.5 H1 Z" fill="currentColor" />
  {/if}
</svg>

<style>
  .glyph {
    flex: none;
    display: block;
  }
</style>
