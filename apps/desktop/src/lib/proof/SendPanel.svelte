<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { proofPrepare } from '$lib/ipc';
  import { Button, ErrorState, IconButton, Skeleton, toast } from '$lib/ui';
  import { proof } from '$lib/stores/proof.svelte';
  import { recorder } from '$lib/stores/recorder.svelte';
  import Player from '$lib/recording/Player.svelte';
  import { plural } from '$lib/recording/words';
  import SendPreview from './SendPreview.svelte';
  import type { Prepared, ProofRequest } from './types';
  import { askedWords, dayWords, minuteCount, minuteWords } from './words';

  /** One open request: what would be sent, the editor for those minutes, and Send. */
  let { request, onclose }: { request: ProofRequest; onclose: () => void } = $props();

  let prepared = $state.raw<Prepared | null>(null);
  let error = $state<string | null>(null);
  let editing = $state<string | null>(null);
  let confirming = $state(false);
  let card: HTMLElement | undefined = $state();
  let foot: HTMLElement | undefined = $state();
  let question: HTMLElement | undefined = $state();
  let sentVersion = $state('');

  const sending = $derived(proof.sending?.id === request.id ? proof.sending : null);
  const going = $derived(sending !== null && !sending.done);
  const count = $derived(prepared?.pictures.length ?? 0);
  const enough = $derived(count >= 2);

  let latest = 0;
  async function load() {
    const mine = ++latest;
    try {
      const next = await proofPrepare(request.id);
      if (mine !== latest) return;
      if (confirming && next.version !== prepared?.version) void notNow();
      prepared = next;
      error = null;
    } catch (e) {
      if (mine === latest) error = e instanceof Error ? e.message : 'The app could not look for these pictures.';
    }
  }

  /** Also when, while this is open, pictures arrive or go, something is cut or covered, or a send stops. */
  const rev = $derived(recorder.status?.kept_rev);
  const failed = $derived(sending?.done ? sending.error : null);
  $effect(() => {
    void [rev, proof.edits, failed];
    void load();
  });

  async function ask() {
    confirming = true;
    await tick();
    question?.focus();
  }

  function edit(id: string | null) {
    confirming = false;
    editing = id;
  }

  async function notNow() {
    confirming = false;
    await tick();
    foot?.querySelector('button')?.focus();
  }

  function send() {
    if (!prepared) return;
    confirming = false;
    editing = null;
    sentVersion = prepared.version;
    card?.focus({ preventScroll: true });
    void proof.send(request.id, prepared.version);
  }

  async function nothing() {
    // What an unfinished send left on the server goes too.
    if (request.pictures || sending?.sent) await proof.withdraw(request.id);
    proof.setAside(request.id);
    toast.show({ title: 'Nothing was sent', message: `You can still send until ${dayWords(request.due_ms)}. After that, Parallax staff see it was not sent.` });
    onclose();
  }

  onMount(async () => {
    await tick();
    card?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: 'nearest' });
  });
</script>

<section class="box" aria-labelledby="send-h" tabindex="-1" bind:this={card}>
  <div class="head">
    <h2 id="send-h">Pictures for {askedWords(request)}</h2>
    <IconButton icon="close" label="Close" onclick={onclose} />
  </div>

  {#if error}
    <ErrorState compact message={error} onretry={load} />
  {:else if !prepared}
    <div aria-busy="true"><Skeleton height="260px" /></div>
  {:else}
    <p class="summary" role="status">
      {#if count}
        <b class="num">{plural(count, 'picture')}</b> cover {minuteCount(prepared.covered_ms)} of {minuteWords(request.end_ms - request.start_ms)}.
      {:else}
        <b>No pictures</b> of these minutes can be sent.
      {/if}
      {#if prepared.missing_ms > 0}No recording for {minuteWords(prepared.missing_ms)}.{/if}
      {#if prepared.cut_ms > 0}{minuteWords(prepared.cut_ms)} left out.{/if}
    </p>
    {#if prepared.unreadable}
      <p class="note">{plural(prepared.unreadable, 'recording')} cannot be used, because its cuts cannot be read.</p>
    {/if}

    {#if enough && !editing}
      {#key prepared.version}<SendPreview id={request.id} pictures={prepared.pictures} />{/key}
    {:else if !enough}
      <p class="note">
        At least two pictures are needed. Only minutes you recorded can be sent. You do not have to do anything: not sending changes nothing by itself, and Parallax staff see it was not sent.
      </p>
    {/if}

    {#if prepared.recordings.length && !going}
      <div class="row">
        <span class="note">Cut time or cover areas first:</span>
        {#each prepared.recordings as r (r.id)}
          <Button size="sm" icon="cut" onclick={() => edit(editing === r.id ? null : r.id)}>{editing === r.id ? 'Done with' : 'Edit'} {r.name}</Button>
        {/each}
      </div>
      {#each prepared.recordings.filter((r) => r.id === editing) as r (r.id)}
        <div class="editor"><Player id={r.id} limit={r.range} onedited={load} onclose={() => (editing = null)} /></div>
      {/each}
    {/if}

    <!-- Sending waits until the editor is closed and the preview shows the result. -->
    <div class="foot" bind:this={foot} hidden={editing !== null}>
      {#if going && sending}
        <label class="progress">
          <span role="status">Sending {sending.sent} of {sending.total}</span>
          <progress max={sending.total} value={sending.sent}></progress>
        </label>
      {:else}
        {#if sending?.error}
          <p role="alert">{sending.error} Nothing was handed over.{prepared.version === sentVersion ? ' Sending again goes on where it stopped.' : ''}</p>
        {/if}
        {#if confirming}
          <div class="question" role="group" aria-label="Confirm sending" tabindex="-1" bind:this={question}>
            <p>Parallax staff get these {count} pictures, as you see them here. A program you let review your work can also fetch the ones taken while you worked on a project you haven't hidden, now or later (also one you connect afterwards), and can keep copies, also after you disconnect it. You can take them back until staff answer.</p>
            <div class="row">
              <Button variant="primary" onclick={send}>Send them</Button>
              <Button onclick={notNow}>Not now</Button>
            </div>
          </div>
        {:else}
          <div class="row">
            {#if enough}
              <Button variant="primary" onclick={ask}>Send {count} pictures</Button>
            {/if}
            <Button variant="ghost" onclick={nothing}>{enough ? 'Do not send' : 'I have nothing to send'}</Button>
          </div>
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .box:focus {
    outline: none;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }
  h2 {
    min-width: 0;
    font-size: var(--text-card);
  }
  .summary {
    font-size: 14px;
  }
  .note {
    font-size: 13px;
    color: var(--muted);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .editor {
    border: 1px solid var(--line);
    border-radius: var(--r-card);
  }
  .foot[hidden] {
    display: none;
  }
  .foot {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding-top: var(--s-3);
    border-top: 1px solid var(--line);
    font-size: 14px;
  }
  .question {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  .progress {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }
</style>
