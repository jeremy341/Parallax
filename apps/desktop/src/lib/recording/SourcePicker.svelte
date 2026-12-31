<script lang="ts">
  import { Button, Dialog, ErrorState, Icon, Skeleton } from '$lib/ui';
  import { recordingSources } from '$lib/ipc';
  import { recorder } from '$lib/stores/recorder.svelte';
  import type { RecordingSource } from './types';

  /** The one place capture turns on: pick a screen or window, then press Start. Nothing is picked beforehand. */
  let { open = $bindable() }: { open: boolean } = $props();
  const uid = $props.id();

  let sources = $state<RecordingSource[] | null>(null);
  let error = $state<string | null>(null);
  let picked = $state<string | null>(null);

  const groups = $derived([
    { title: 'Screens', items: (sources ?? []).filter((s) => s.kind === 'screen') },
    { title: 'Windows', items: (sources ?? []).filter((s) => s.kind === 'window') }
  ]);

  async function load() {
    sources = error = picked = null;
    try {
      sources = await recordingSources();
    } catch (e) {
      error = e instanceof Error ? e.message : 'The app could not list your screens and windows.';
    }
  }

  $effect(() => {
    if (open) void load();
  });

  async function start() {
    if (picked && (await recorder.start(picked))) open = false;
    else await load();
  }

  const screensOff = $derived(recorder.status?.screens_off);
  // Only Windows can keep a window of its own out of a picture of the screen.
  const indicator = $derived(recorder.status && recorder.status.system !== 'windows' ? ' The small recording indicator is in pictures of a screen.' : '');

  const about = (s: RecordingSource) =>
    [s.kind === 'screen' ? `${s.width} × ${s.height}` : s.app, s.primary && 'main screen', s.minimized && 'minimized', s.excluded && 'never captured'].filter(Boolean).join(', ');
</script>

<Dialog
  bind:open
  title="What should the replay buffer capture?"
  description="Everything visible there is captured, including messages, names and passwords on show. While an app you excluded is on a captured screen, no picture is taken. A window is captured even while others cover it. Nothing from before you press Start is in the buffer.{indicator}"
>
  {#if error}
    <ErrorState compact message={error} onretry={load} />
  {:else if !sources}
    <div aria-busy="true"><Skeleton lines={4} height="20px" /></div>
  {:else}
    <div class="lists">
      {#each groups as g (g.title)}
        <fieldset>
          <legend>{g.title}</legend>
          {#each g.items as s (s.id)}
            <label>
              <input type="radio" name="{uid}-source" value={s.id} disabled={s.excluded} bind:group={picked} />
              <Icon name={s.kind === 'screen' ? 'monitor' : 'layers'} size={16} />
              <span class="name" title={s.name}>{s.name}</span>
              <span class="about">{about(s)}</span>
            </label>
          {:else}
            <p class="none">{(g.title === 'Screens' && screensOff) || 'None open.'}</p>
          {/each}
        </fieldset>
      {/each}
    </div>
  {/if}
  {#snippet actions()}
    <Button variant="ghost" icon="refresh" onclick={load}>Refresh</Button>
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant="primary" icon="recording" disabled={!picked} loading={recorder.busy} onclick={start}>Start capture</Button>
  {/snippet}
</Dialog>

<style>
  .lists {
    max-height: min(320px, 42vh);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0 0 var(--s-1);
    font-size: 13px;
    font-weight: 600;
  }
  label {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: 8px var(--s-2);
    border-radius: var(--r-control);
    font-size: 14px;
  }
  label:hover {
    background: var(--hover);
  }
  label:has(:disabled) {
    background: none;
    color: var(--muted);
  }
  label:has(:checked) {
    background: var(--accent-tint);
  }
  input {
    flex: none;
    margin: 0;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .about {
    flex: none;
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12.5px;
    color: var(--muted);
  }
  .none {
    font-size: 13px;
    color: var(--muted);
  }
</style>
