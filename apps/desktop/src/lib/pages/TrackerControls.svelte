<script lang="ts">
  import { Button, Toggle } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';

  /** Pause, resume and tracking on or off: the commands the tracker's local API takes. */
  const s = $derived(daemon.status);
  const off = $derived(!!s?.tracking_off);
  const paused = $derived(!off && s?.paused_until != null);

  let on = $state(true);
  $effect(() => {
    on = !off;
  });

  async function setTracking(v: boolean) {
    if (!(await daemon.setTracking(v))) on = !v;
  }
</script>

{#if !s?.reachable}
  <p class="quiet">Pause and tracking controls come back once the app can reach the tracker.</p>
{:else}
  <div class="controls" role="group" aria-label="Tracking controls">
    {#if paused}
      <Button variant="primary" block icon="play" loading={daemon.busy} onclick={() => daemon.resume()}>Resume tracking</Button>
    {:else}
      <div class="seg" role="group" aria-label="Pause tracking">
        <Button size="sm" disabled={daemon.busy || off} onclick={() => daemon.pause('half_hour')}>Pause 30 min</Button>
        <Button size="sm" disabled={daemon.busy || off} onclick={() => daemon.pause('hour')}>1 hour</Button>
        <Button size="sm" disabled={daemon.busy || off} onclick={() => daemon.pause('tomorrow')}>Until tomorrow</Button>
      </div>
    {/if}
    <Toggle bind:checked={on} label="Tracking" description={on ? undefined : 'Off. Nothing is recorded.'} disabled={daemon.busy} onchange={setTracking} />
  </div>
{/if}

<style>
  .controls {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .seg {
    display: grid;
    grid-template-columns: 1.3fr 1fr 1.4fr;
    gap: 6px;
  }
  .seg :global(.btn) {
    padding: 0 6px;
  }
  .quiet {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
</style>
