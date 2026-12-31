<script lang="ts">
  // The list of Settings sections: down the left where there is room, and in a row above the section where there is
  // not. It is a tab list: one is in the tab order, the arrow keys choose.
  import { MediaQuery } from 'svelte/reactivity';
  import { Icon } from '$lib/ui';
  import { SECTIONS, type SectionId } from './sections';

  let { value = $bindable(), onchange }: { value: SectionId; onchange: (id: SectionId) => void } = $props();

  const beside = new MediaQuery('min-width: 961px');
  let list: HTMLDivElement | undefined = $state();

  function select(id: SectionId) {
    if (id === value) return;
    value = id;
    onchange(id);
  }

  function onkeydown(e: KeyboardEvent) {
    const at = SECTIONS.findIndex((s) => s.id === value);
    const last = SECTIONS.length - 1;
    const next = { ArrowDown: at + 1, ArrowRight: at + 1, ArrowUp: at - 1, ArrowLeft: at - 1, Home: 0, End: last }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    select(SECTIONS[(next + SECTIONS.length) % SECTIONS.length].id);
    queueMicrotask(() => list?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
</script>

<div class="nav" role="tablist" aria-label="Settings sections" aria-orientation={beside.current ? 'vertical' : 'horizontal'} tabindex="-1" bind:this={list} {onkeydown}>
  {#each SECTIONS as s (s.id)}
    <button
      type="button"
      role="tab"
      id="settings-tab-{s.id}"
      aria-controls="settings-panel"
      aria-selected={s.id === value}
      tabindex={s.id === value ? 0 : -1}
      onclick={() => select(s.id)}
    >
      <Icon name={s.icon} size={18} />
      <span class="words">
        <span class="label">{s.label}</span>
        <span class="hint">{s.hint}</span>
      </span>
    </button>
  {/each}
</div>

<style>
  .nav {
    position: sticky;
    top: var(--s-6);
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .nav:focus {
    outline: none;
  }
  button {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-width: 0;
    padding: var(--s-2) var(--s-3);
    border: 0;
    border-radius: var(--r-control);
    background: none;
    color: var(--muted);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--m-out) var(--ease),
      color var(--m-out) var(--ease);
  }
  button:hover {
    background: var(--hover);
    color: var(--ink);
  }
  button[aria-selected='true'] {
    background: var(--surface);
    color: var(--ink);
  }
  button :global(svg) {
    flex: none;
  }
  button[aria-selected='true'] :global(svg) {
    color: var(--accent-text);
  }
  .words {
    display: grid;
    min-width: 0;
  }
  .label {
    font-size: var(--text-md);
    font-weight: 600;
  }
  .hint {
    overflow: hidden;
    color: var(--muted);
    font-size: 11px;
    line-height: 15px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (max-width: 960px) {
    .nav {
      position: static;
      flex-direction: row;
      flex-wrap: wrap;
    }
    button {
      gap: var(--s-2);
    }
    .hint {
      display: none;
    }
  }
  @media (forced-colors: active) {
    button[aria-selected='true'] {
      outline: 1px solid Highlight;
    }
  }
</style>
