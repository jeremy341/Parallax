<script lang="ts">
  import { EmptyState, Icon, IconButton, Toggle, Button } from '$lib/ui';
  import { privacyDraft, MAX_EXCLUDED_FOLDERS } from './draft.svelte';

  type Props = {
    /** Smaller spacing, no pause notes, shorter explanations. The draft notice always stays. */
    compact?: boolean;
  };

  let { compact = false }: Props = $props();

  const uid = $props.id();
  let input = $state('');
  let error = $state<string | null>(null);
  let announce = $state('');
  let inputEl: HTMLInputElement | undefined = $state();

  const draft = $derived(privacyDraft.draft);
  const count = $derived(privacyDraft.folderCount);

  function add(e: SubmitEvent) {
    e.preventDefault();
    const r = privacyDraft.addFolder(input);
    if (r.ok) {
      input = '';
      error = null;
      announce = `Added ${r.path} to the draft list.`;
    } else {
      error = r.message;
      announce = '';
    }
  }

  function remove(path: string) {
    privacyDraft.removeFolder(path);
    announce = `Removed ${path} from the draft list.`;
    // The button that had focus is gone; keep keyboard users where they were.
    inputEl?.focus();
  }

  function onInput() {
    if (error) error = null;
  }
</script>

<div class="choices" class:compact>
  <p class="notice" role="note">
    <strong>Saved in this app only. The tracker does not use these yet.</strong>
    Nothing here is sent to the tracker, so its settings and its counting do not change from this page.
  </p>

  {#if privacyDraft.status === 'reset'}
    <div class="warn" role="status">
      <Icon name="warning" size={16} />
      <span>The saved draft could not be read, so the defaults are shown. Your next change replaces it.</span>
    </div>
  {/if}

  {#if privacyDraft.saveError}
    <div class="warn" role="alert">
      <Icon name="error" size={16} />
      <span>{privacyDraft.saveError}</span>
    </div>
  {/if}

  <section class="block" aria-labelledby="{uid}-folders">
    <h3 id="{uid}-folders">Excluded folders</h3>
    <p class="desc">
      Work inside a listed folder, including its subfolders, will not be recorded once the tracker uses this list.
    </p>

    <form class="add" onsubmit={add} novalidate>
      <div class="field">
        <label for="{uid}-path">Folder path</label>
        <div class="row">
          <input
            id="{uid}-path"
            type="text"
            bind:this={inputEl}
            bind:value={input}
            oninput={onInput}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            placeholder="Full path to the folder"
            aria-invalid={error ? 'true' : undefined}
            aria-describedby={error ? `${uid}-hint ${uid}-err` : `${uid}-hint`}
            disabled={privacyDraft.folderLimitReached}
          />
          <Button type="submit" variant="secondary" disabled={privacyDraft.folderLimitReached}>Add folder</Button>
        </div>
        <p id="{uid}-hint" class="hint">
          A whole drive or your whole home folder cannot be excluded. The tracker checks each path when it applies the list.
        </p>
        {#if error}
          <p id="{uid}-err" class="err" role="alert">{error}</p>
        {/if}
      </div>
    </form>

    <p class="count num" aria-live="off">{count} of {MAX_EXCLUDED_FOLDERS} folders{privacyDraft.folderLimitReached ? ', the limit' : ''}</p>

    {#if count === 0}
      <EmptyState title="No folders excluded" description="Nothing is left out yet. Type a folder path above to add one to the draft." icon="shield" />
    {:else}
      <ul class="folders" aria-label="Excluded folders in the draft">
        {#each draft.excludedFolders as path (path)}
          <li>
            <span class="path mono selectable">{path}</span>
            <IconButton icon="close" label="Remove {path}" size="sm" onclick={() => remove(path)} />
          </li>
        {/each}
      </ul>
    {/if}
    <p class="sr-only" role="status">{announce}</p>
  </section>

  <section class="block" aria-labelledby="{uid}-reading">
    <h3 id="{uid}-reading">Reading estimate</h3>
    <Toggle
      label="Reading estimate"
      description="Reading and thinking time is estimated, never measured."
      checked={draft.readingEstimate}
      onchange={(on) => privacyDraft.setReadingEstimate(on)}
    />
    {#if !compact}
      <p class="desc">
        It is an inferred interval, not measured attention. It needs evidence such as a completed agent reply, a Markdown
        file, or an answered question, and that evidence caps it.
      </p>
      <p class="desc">
        Turning it off means this draft asks for reading estimates to be left out. Which estimates that covers is not
        confirmed yet, and the tracker does not take this setting yet, so counting does not change from this switch.
      </p>
    {/if}
  </section>

  {#if !compact}
    <section class="block" aria-labelledby="{uid}-pause">
      <h3 id="{uid}-pause">Pausing</h3>
      <p class="desc">
        Pause is started from the tray menu: 30 minutes, 1 hour, or until tomorrow. Here it is information only, not a setting.
      </p>
      <ul class="facts">
        <li>While paused, nothing is recorded.</li>
        <li>A commit made while paused is dropped. It does not come back when you resume.</li>
      </ul>
    </section>
  {/if}
</div>

<style>
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    min-width: 0;
  }
  .choices.compact {
    gap: var(--s-4);
  }

  /* One quiet line. The first sentence is the notice; it is never hidden. */
  .notice {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    max-width: 68ch;
  }
  .notice strong {
    color: var(--muted);
    font-weight: 600;
  }

  .warn {
    display: flex;
    gap: var(--s-2);
    align-items: center;
    padding-left: var(--s-3);
    border-left: 2px solid var(--warn);
    color: var(--ink);
    font-size: 14px;
  }
  .warn :global(svg) {
    color: var(--warn);
    flex: none;
  }

  .block {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    min-width: 0;
  }
  .block h3 {
    font-family: var(--font);
    font-size: 14px;
    font-weight: 600;
    color: var(--ink);
  }
  .desc {
    font-size: 13px;
    color: var(--muted);
    max-width: 62ch;
    text-wrap: pretty;
  }

  .add {
    display: flex;
    flex-direction: column;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    min-width: 0;
  }
  .field > label {
    font-size: 13px;
    font-weight: 500;
    color: var(--ink);
  }
  .row {
    display: flex;
    gap: var(--s-2);
    min-width: 0;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 36px;
    padding: 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-control);
    background: var(--raised);
    color: var(--ink);
    font-family: var(--mono);
    font-size: 13px;
  }
  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  input::placeholder {
    color: var(--faint);
    opacity: 1;
  }
  input[aria-invalid='true'] {
    border-color: var(--off);
  }
  input:disabled {
    opacity: 0.5;
  }
  .hint {
    font-size: 12px;
    color: var(--muted);
    max-width: 66ch;
  }
  .err {
    font-size: 13px;
    color: var(--off);
    font-weight: 500;
  }

  .count {
    font-size: 12px;
    color: var(--muted);
  }

  .folders {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  .folders li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-1) 0;
    min-height: 44px;
    border-top: 1px solid var(--line);
  }
  .folders li:first-child {
    border-top: 0;
  }
  .path {
    font-size: 13px;
    color: var(--ink);
    overflow-wrap: anywhere;
    min-width: 0;
  }

  .facts {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 14px;
    color: var(--muted);
    display: flex;
    flex-direction: column;
  }
  .facts li {
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .facts li:first-child {
    border-top: 0;
  }
</style>
