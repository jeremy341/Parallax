<script lang="ts">
  import { tick } from 'svelte';
  import { Button } from '$lib/ui';
  import { ago, checkComputerName, isBlind, osName, type ManagedComputer } from '$lib/data/extra';
  import { messageOf } from '$lib/pages/loader.svelte';

  type Props = {
    computer: ManagedComputer;
    /** Resolves when the new name is saved. Rejects with a readable message otherwise. */
    onrename: (name: string) => Promise<void>;
    onaction: (kind: 'unlink' | 'revoke') => void;
  };

  let { computer, onrename, onaction }: Props = $props();

  const uid = $props.id();
  const nameId = $derived(`${uid}-name`);
  const errorId = $derived(`${uid}-error`);

  let editing = $state(false);
  let draft = $state('');
  let saving = $state(false);
  let error = $state('');
  let failed = $state(false);
  let input: HTMLInputElement | undefined = $state();
  let heading: HTMLElement | undefined = $state();

  const linked = $derived(computer.link === 'linked');

  async function startEdit() {
    draft = computer.name;
    error = '';
    failed = false;
    editing = true;
    await tick();
    input?.focus();
    input?.select();
  }

  async function stopEdit() {
    editing = false;
    error = '';
    failed = false;
    await tick();
    heading?.focus();
  }

  function cancel() {
    if (!saving) void stopEdit();
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      cancel();
    }
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (saving) return;
    const checked = checkComputerName(draft);
    if (!checked.ok) {
      error = checked.message;
      failed = false;
      input?.focus();
      return;
    }
    saving = true;
    error = '';
    failed = false;
    try {
      await onrename(checked.value);
      editing = false;
      await tick();
      heading?.focus();
    } catch (reason) {
      error = messageOf(reason);
      failed = true;
    } finally {
      saving = false;
    }
  }

  const describedBy = $derived(error ? errorId : undefined);
</script>

<div class="row">
  <div class="main">
    {#if editing}
      <form class="rename" onsubmit={submit} novalidate>
        <label class="lbl" for="{uid}-input">New name</label>
        <div class="field">
          <input
            id="{uid}-input"
            bind:this={input}
            bind:value={draft}
            type="text"
            autocomplete="off"
            spellcheck="false"
            disabled={saving}
            aria-invalid={error ? 'true' : undefined}
            aria-describedby={describedBy}
            onkeydown={onkey}
          />
          <Button type="submit" variant="primary" size="sm" loading={saving}>{saving ? 'Saving…' : failed ? 'Try again' : 'Save'}</Button>
          <Button size="sm" variant="ghost" disabled={saving} onclick={cancel}>Cancel</Button>
        </div>
        {#if error}
          <p id={errorId} class="err" role="alert">{error}</p>
        {/if}
      </form>
    {:else}
      <h3 id={nameId} bind:this={heading} tabindex="-1">{computer.name}</h3>
    {/if}
    <p class="meta">{osName(computer.os)}{computer.version ? ` · version ${computer.version}` : ' · version not reported'}</p>
  </div>

  <div class="state">
    {#if computer.link === 'unlinked'}
      <span class="st"><i class="off" aria-hidden="true"></i>Unlinked</span>
    {:else if computer.link === 'revoked'}
      <span class="st"><i class="bad" aria-hidden="true"></i>Revoked</span>
    {:else if computer.online}
      <span class="st"><i class="ok" aria-hidden="true"></i>Online</span>
    {:else if computer.last_seen_s_ago === null}
      <span class="st"><i class="off" aria-hidden="true"></i>Never seen</span>
    {:else}
      <span class="st"><i class="off" aria-hidden="true"></i>Last seen {ago(computer.last_seen_s_ago)}</span>
    {/if}
    {#if linked && computer.needs_update}
      <span class="st"><i class="warn" aria-hidden="true"></i>Update needed{computer.min_version ? ` (minimum ${computer.min_version})` : ''}</span>
    {/if}
    {#if linked && isBlind(computer)}
      <span class="st"><i class="warn" aria-hidden="true"></i>Some activity may be missing</span>
    {/if}
  </div>

  <dl class="side">
    <div><dt>Events received</dt><dd class="num">{computer.events.toLocaleString('en-US')}</dd></div>
    <div>
      <dt>Windows and input</dt>
      <dd>{isBlind(computer) ? 'Not both reported' : 'Both reported'}</dd>
    </div>
  </dl>

  {#if linked && !editing}
    <div class="actions">
      <button type="button" class="txt" onclick={startEdit}>Rename<span class="sr-only"> {computer.name}</span></button>
      <button type="button" class="txt" onclick={() => onaction('unlink')}>Unlink<span class="sr-only"> {computer.name}</span></button>
      <button type="button" class="txt bad" onclick={() => onaction('revoke')}>Revoke<span class="sr-only"> {computer.name}</span></button>
    </div>
  {/if}

  {#if computer.link !== 'linked'}
    <p class="why">
      {computer.link === 'unlinked'
        ? 'This computer is unlinked. It no longer sends activity to Parallax. Its past activity is kept.'
        : 'This computer is revoked. Parallax no longer accepts activity from it. Its past activity is kept.'}
    </p>
  {:else if isBlind(computer)}
    <p class="why">This computer does not report both the active window and input signals, so Parallax may miss some activity on it.</p>
  {/if}
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) auto auto;
    gap: var(--s-2) var(--s-5);
    align-items: center;
    padding: var(--s-3) 0;
  }
  .main {
    min-width: 0;
  }
  h3 {
    font-family: var(--font);
    font-size: 14px;
    font-weight: 600;
    overflow-wrap: anywhere;
    border-radius: 6px;
  }
  h3:focus {
    outline: none;
  }
  h3:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .meta {
    color: var(--muted);
    font-size: 13px;
    margin-top: 1px;
  }
  .state {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--muted);
  }
  .st {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .st i {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--faint);
  }
  .st i.ok {
    background: var(--ok);
  }
  .st i.warn {
    background: var(--warn);
  }
  .st i.bad {
    background: var(--off);
  }
  .side {
    margin: 0;
    display: grid;
    gap: 2px;
    text-align: right;
    font-size: 13px;
  }
  .side > div {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    color: var(--ink);
  }
  .actions {
    display: flex;
    gap: var(--s-3);
    justify-content: flex-end;
  }
  .txt {
    min-height: 32px;
    padding: 0 4px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
  }
  .txt:hover {
    background: var(--surface);
  }
  .txt.bad {
    color: var(--off);
  }
  .txt:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .why {
    grid-column: 1 / -1;
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    max-width: 70ch;
  }
  .rename {
    display: grid;
    gap: var(--s-2);
    max-width: 520px;
  }
  .lbl {
    font-size: 12px;
    color: var(--muted);
  }
  .field {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    align-items: center;
  }
  .field input {
    flex: 1 1 200px;
    min-width: 0;
    height: 36px;
    padding: 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-control);
    background: var(--raised);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
  }
  .field input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .field input[aria-invalid='true'] {
    border-color: var(--off);
  }
  .err {
    margin: 0;
    font-size: 13px;
    color: var(--off);
  }
  @media (max-width: 860px) {
    .row {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .state,
    .side {
      grid-column: 1 / -1;
      text-align: left;
    }
    .side > div {
      justify-content: flex-start;
    }
    .actions {
      justify-content: flex-start;
      grid-column: 1 / -1;
    }
  }
</style>
