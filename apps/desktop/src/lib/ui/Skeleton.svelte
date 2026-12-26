<script lang="ts">
  type Props = {
    /** CSS size, e.g. "120px" or "60%". */
    width?: string;
    height?: string;
    /** More than one renders that many text-like lines, the last one shorter. */
    lines?: number;
    radius?: string;
  };

  let { width = '100%', height = '14px', lines = 1, radius = 'var(--r-block)' }: Props = $props();
</script>

<!-- Decorative: the surrounding region should carry aria-busy="true" while loading. -->
<div class="sk" aria-hidden="true">
  {#each Array(lines) as _, i (i)}
    <span style:width={lines > 1 && i === lines - 1 ? '62%' : width} style:height style:border-radius={radius}></span>
  {/each}
</div>

<style>
  .sk {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  span {
    display: block;
    background: var(--raised);
    max-width: 100%;
  }
  @media (prefers-reduced-motion: no-preference) {
    span {
      animation: pulse 1.6s ease-in-out infinite;
    }
  }
  @keyframes pulse {
    50% {
      opacity: 0.55;
    }
  }
</style>
