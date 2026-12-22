<script lang="ts">
  import '../app.css';
  import { onMount } from 'svelte';
  import { Toast } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';

  let { children } = $props();

  // One subscription to the daemon for the life of the window, shared by shell, tray and welcome.
  onMount(() => daemon.connect());
</script>

{@render children()}
<Toast />
