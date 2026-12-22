<script lang="ts">
  import Titlebar from '$lib/shell/Titlebar.svelte';

  let { children } = $props();
</script>

<div class="frame">
  <Titlebar />
  <div class="plate">
    {@render children()}
  </div>
</div>

<style>
  .frame {
    height: 100dvh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    color: var(--ink);
  }
  .plate {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    user-select: text;
    cursor: auto;
  }
</style>
