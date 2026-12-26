<script lang="ts">
  import { goto } from '$app/navigation';
  import { onMount } from 'svelte';
  import { onNavigate } from '$lib/ipc';
  import Titlebar from '$lib/shell/Titlebar.svelte';
  import { WELCOME_DONE_KEY } from '$lib/shell/nav';

  let { children } = $props();

  // Once the first run is done, the tray may send this window to a page from here too.
  onMount(() => {
    const stop = onNavigate((page) => {
      if (localStorage.getItem(WELCOME_DONE_KEY) === '1') void goto('/' + page.replace(/^\//, ''));
    });
    return () => void stop.then((un) => un());
  });
</script>

<div class="frame" data-look="bold">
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
