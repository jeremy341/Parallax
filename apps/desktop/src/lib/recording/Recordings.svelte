<script lang="ts">
  import { Button, Dialog, EmptyState, ErrorState, IconButton, InfoButton, Skeleton, toast } from '$lib/ui';
  import { recordingDelete, recordingList } from '$lib/ipc';
  import { recorder } from '$lib/stores/recorder.svelte';
  import Player from './Player.svelte';
  import type { Recording } from './types';
  import { END_WORDS, fileSize, stopwatch, surfaceName } from './words';

  let list = $state.raw<Recording[] | null>(null);
  let error = $state<string | null>(null);
  let playing = $state<string | null>(null);
  let doomed = $state<Recording | null>(null);
  let asking = $state(false);
  let deleting = $state(false);

  async function load() {
    try {
      list = await recordingList();
      error = null;
    } catch (e) {
      error = e instanceof Error ? e.message : 'The app could not read your recordings.';
    }
  }

  // Again whenever a recording starts or ends.
  const activeId = $derived(recorder.active?.id);
  $effect(() => {
    void activeId;
    void load();
  });

  async function remove() {
    if (!doomed) return;
    deleting = true;
    try {
      if (playing === doomed.id) playing = null;
      recorder.accept(await recordingDelete(doomed.id));
      toast.ok('Recording deleted');
    } catch (e) {
      toast.error('Could not delete the recording', e instanceof Error ? e.message : undefined);
    } finally {
      deleting = asking = false;
      await load();
    }
  }

  const status = $derived(recorder.status);
  const when = (r: Recording) =>
    r.started_at === null ? 'Unknown time' : new Date(r.started_at).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
</script>

{#if playing}
  {#key playing}<Player id={playing} onclose={() => (playing = null)} />{/key}
{/if}

<section class="box" aria-labelledby="recs-h">
  <div class="head">
    <h2 id="recs-h">Your recordings</h2>
    {#if status}
      <span class="space">
        {fileSize(status.used_bytes)} of {fileSize(status.limit_bytes)} used
        <InfoButton label="About the space for recordings">
          <p>All recordings together may use {fileSize(status.limit_bytes)}. When that is full, recording stops. Nothing is deleted to make room, and nothing expires.</p>
          <p>They are ordinary picture files in this folder, with a log that names the screen or window, including its title when you pressed Start. They are not encrypted, so anyone who can use your Windows account can open them.</p>
          <p class="mono path">{status.folder}</p>
        </InfoButton>
      </span>
    {/if}
  </div>

  {#if error}
    <ErrorState compact message={error} onretry={load} />
  {:else if !list}
    <div aria-busy="true"><Skeleton lines={3} height="20px" /></div>
  {:else if !list.length}
    <EmptyState title="No recordings on this computer" description="A recording shows up here once you stop it. You can play it back and delete it." />
  {:else}
    <ul>
      {#each list as r (r.id)}
        <li>
          <div class="what">
            <h3 title={surfaceName(r.surface)}>{surfaceName(r.surface)}</h3>
            <p class="num">{when(r)}, {stopwatch(r.captured_ms)} captured of {stopwatch(r.length_ms)}, {r.frames} {r.frames === 1 ? 'picture' : 'pictures'}, {fileSize(r.bytes)}</p>
            {#if r.end !== 'user'}<p class="end">{END_WORDS[r.end]}</p>{/if}
          </div>
          <Button size="sm" icon="play" disabled={!r.frames} onclick={() => (playing = r.id)}>Play<span class="sr-only"> the recording from {when(r)}</span></Button>
          <IconButton
            icon="trash"
            size="sm"
            label="Delete the recording from {when(r)}"
            tooltip="Delete"
            onclick={() => {
              doomed = r;
              asking = true;
            }}
          />
        </li>
      {/each}
    </ul>
  {/if}
</section>

<Dialog
  bind:open={asking}
  tone="danger"
  title="Delete this recording?"
  description={doomed ? `${when(doomed)}, ${fileSize(doomed.bytes)}. Its pictures and its log are removed from this computer. This cannot be undone.` : undefined}
>
  {#snippet actions()}
    <Button onclick={() => (asking = false)}>Keep it</Button>
    <Button variant="danger" icon="trash" loading={deleting} onclick={remove}>Delete</Button>
  {/snippet}
</Dialog>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2) var(--s-4);
    margin-bottom: var(--s-3);
  }
  h2 {
    font-size: var(--text-card);
    letter-spacing: -0.02em;
  }
  .space {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    font-size: 13px;
    color: var(--muted);
  }
  .path {
    overflow-wrap: anywhere;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
  }
  li:first-child {
    border-top: 0;
  }
  .what {
    flex: 1;
    min-width: 0;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .what p {
    font-size: 13px;
    color: var(--muted);
  }
  .what .end {
    color: var(--ink);
  }
</style>
