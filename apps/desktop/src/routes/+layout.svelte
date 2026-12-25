<script lang="ts">
  import '../app.css';
  // Every window follows the theme choice, including ones with no theme control.
  import '$lib/theme.svelte';
  import { onMount } from 'svelte';
  import { Toast } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { recorder } from '$lib/stores/recorder.svelte';

  let { children } = $props();

  // One subscription to the daemon for the life of the window, shared by shell, tray and welcome.
  onMount(() => daemon.connect());
  onMount(() => recorder.connect());
</script>

{@render children()}
<Toast />
