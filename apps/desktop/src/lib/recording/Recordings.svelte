<script lang="ts">
  import { Button, Dialog, EmptyState, ErrorState, Icon, IconButton, InfoButton, Skeleton, toast } from '$lib/ui';
  import { recordingDelete, recordingList, recordingSetForever } from '$lib/ipc';
  import { recorder } from '$lib/stores/recorder.svelte';
  import Player from './Player.svelte';
  import type { Recording } from './types';
  import { END_WORDS, fileSize, kindWords, stopwatch, surfaceName } from './words';

  /** Close enough to the limit, or to its date, to say so. */
  const NEARLY_FULL = 0.9;
  const SOON_MS = 24 * 3_600_000;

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

  const rev = $derived(recorder.status?.kept_rev);
  $effect(() => {
    void rev;
    void load();
  });

  async function setForever(r: Recording, on: boolean) {
    try {
      recorder.accept(await recordingSetForever(r.id, on));
    } catch (e) {
      toast.error('Could not change how long it is kept', e instanceof Error ? e.message : undefined);
    }
  }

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
  const date = (ms: number) => new Date(ms).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
  const when = (r: Recording) => (r.started_at === null ? 'Unknown time' : date(r.started_at));
  const nearlyFull = $derived(status ? status.used_bytes > status.limit_bytes * NEARLY_FULL : false);
</script>

{#if playing}
  {#key playing}<Player id={playing} onclose={() => (playing = null)} />{/key}
{/if}

<section class="box" aria-labelledby="recs-h">
  <div class="head">
    <h2 id="recs-h">Kept recordings</h2>
    {#if status}
      <span class="space">
        <i class="used" aria-hidden="true"><i style:width="{Math.min(100, (status.used_bytes / status.limit_bytes) * 100)}%"></i></i>
        {fileSize(status.used_bytes)} of {fileSize(status.limit_bytes)} used
        <InfoButton label="About the space for recordings">
          <p>The buffer and everything kept may use {fileSize(status.limit_bytes)} together. When that is full, the oldest of the buffer goes first, and then capture turns off. What is kept is never deleted to make room.</p>
          <p>
            The pictures and their logs, which name the screen or window, are encrypted by Windows for your account. Another account, or someone with only the disk, cannot open them. Programs you run
            yourself can. Resetting your Windows password from outside makes them unreadable for good.
          </p>
          <p class="mono path">{status.folder}</p>
        </InfoButton>
      </span>
    {/if}
  </div>

  {#if nearlyFull}
    <p class="full" role="status">The space is nearly full. Capture turns off when it is, so delete something you no longer need.</p>
  {/if}

  {#if error}
    <ErrorState compact message={error} onretry={load} />
  {:else if !list}
    <div aria-busy="true"><Skeleton lines={3} height="20px" /></div>
  {:else if !list.length}
    <EmptyState title="Nothing kept yet" description="Clips you save and project sessions show up here. You can play them back, make parts private and delete them." />
  {:else}
    <ul>
      {#each list as r (r.id)}
        <li>
          <span class="kind" aria-hidden="true"><Icon name={r.kind === 'clip' ? 'cut' : r.kind === 'manual' ? 'lock' : 'projects'} size={18} /></span>
          <div class="what">
            <h3 title={surfaceName(r.surface)}>{surfaceName(r.surface)}</h3>
            <p>{kindWords(r)}{r.ongoing ? ', still going on' : ''}</p>
            <dl class="meta num">
              <div><dt>When</dt><dd>{when(r)}</dd></div>
              <div><dt>Captured</dt><dd>{stopwatch(r.captured_ms)} of {stopwatch(r.length_ms)}</dd></div>
              <div><dt>Pictures</dt><dd>{r.frames}</dd></div>
              <div><dt>Size</dt><dd>{fileSize(r.bytes)}</dd></div>
            </dl>
            {#if r.end && r.end !== 'user'}<p class="end">{END_WORDS[r.end]}</p>{/if}
            {#if r.expires_at === null}
              <p>Stays until you delete it</p>
            {:else if !r.ongoing}
              <p class:end={r.expires_at - Date.now() < SOON_MS}>
                Deleted on {date(r.expires_at)}
                <button type="button" class="link" onclick={() => setForever(r, true)}>Keep it<span class="sr-only"> until I delete it, the recording from {when(r)}</span></button>
              </p>
            {/if}
          </div>
          <Button size="sm" icon="play" disabled={!r.frames} onclick={() => (playing = r.id)}>Open<span class="sr-only"> the recording from {when(r)}</span></Button>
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
  description={doomed ? `${when(doomed)}, ${fileSize(doomed.bytes)}. Its pictures and its log are removed from this computer, except what another kept recording shares. This cannot be undone.` : undefined}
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
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-4) 0;
    border-top: 1px solid var(--line);
  }
  .kind {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--r-control);
    background: var(--well);
    color: var(--muted);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-6);
    margin: var(--s-2) 0;
  }
  .meta dt {
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .meta dd {
    margin: 0;
    font-size: var(--text-md);
  }
  .used {
    width: 64px;
    height: 6px;
    margin-right: var(--s-1);
    overflow: hidden;
    border-radius: var(--r-bar);
    background: var(--track);
  }
  .used i {
    display: block;
    min-width: 2px;
    height: 100%;
    background: var(--neutral);
  }
  li:first-child {
    border-top: 0;
    padding-top: var(--s-1);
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
  .link {
    margin-left: var(--s-1);
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    color: var(--accent-text);
    text-decoration: underline;
  }
  .full {
    margin-bottom: var(--s-3);
    font-size: 13px;
  }
</style>
