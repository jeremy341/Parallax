<script lang="ts">
  /** The Parallax mark, unaltered. The dark-ground variant is swapped in by theme, not recoloured. */
  let { size = 20 }: { size?: number } = $props();
</script>

<img class="light" src="/parallax-mark.svg" alt="" width={size} height={size} draggable="false" data-tauri-drag-region />
<img class="dark" src="/parallax-mark-dark.svg" alt="" width={size} height={size} draggable="false" data-tauri-drag-region />

<style>
  img {
    display: block;
    flex: none;
  }
  .dark {
    display: none;
  }
  :global(:root[data-theme='dark']) .light {
    display: none;
  }
  :global(:root[data-theme='dark']) .dark {
    display: block;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme='light'])) .light {
      display: none;
    }
    :global(:root:not([data-theme='light'])) .dark {
      display: block;
    }
  }
</style>
