<script lang="ts" generics="T extends string">
  import { slideSelected } from './slide';

  type Item = { id: T; label: string; count?: number | string; disabled?: boolean };

  type Props = {
    items: Item[];
    value: T;
    /** Accessible name of the tab list, e.g. "Range". */
    label: string;
    variant?: 'underline' | 'segmented';
    /** Tab ids become `${idPrefix}-tab-${id}`; give the panel `aria-labelledby` that and id `${idPrefix}-panel`. */
    idPrefix?: string;
    onchange?: (id: T) => void;
  };

  let { items, value = $bindable(), label, variant = 'underline', idPrefix = 'tabs', onchange }: Props = $props();

  let list: HTMLDivElement | undefined = $state();

  function select(id: T) {
    if (id === value) return;
    value = id;
    onchange?.(id);
  }

  function onkeydown(e: KeyboardEvent) {
    const enabled = items.filter((i) => !i.disabled);
    const idx = enabled.findIndex((i) => i.id === value);
    let next = idx;
    if (e.key === 'ArrowRight') next = (idx + 1) % enabled.length;
    else if (e.key === 'ArrowLeft') next = (idx - 1 + enabled.length) % enabled.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = enabled.length - 1;
    else return;
    e.preventDefault();
    select(enabled[next].id);
    queueMicrotask(() => list?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
</script>

<div class="tabs {variant}" role="tablist" aria-label={label} bind:this={list} use:slideSelected {onkeydown} tabindex="-1">
  {#each items as item (item.id)}
    <button
      type="button"
      role="tab"
      id="{idPrefix}-tab-{item.id}"
      aria-controls="{idPrefix}-panel"
      aria-selected={item.id === value}
      tabindex={item.id === value ? 0 : -1}
      disabled={item.disabled}
      onclick={() => select(item.id)}
    >
      {item.label}{#if item.count !== undefined}<span class="count num">{item.count}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs {
    position: relative;
    display: inline-flex;
    max-width: 100%;
    overflow-x: auto;
    gap: var(--s-1);
  }
  button {
    flex: none;
  }
  /* The list scrolls when narrow, so the focus ring has to stay inside it. */
  button:focus-visible {
    outline-offset: -2px;
  }
  .tabs:focus {
    outline: none;
  }
  button {
    position: relative;
    height: var(--control-h);
    padding: 0 var(--s-3);
    border: 0;
    background: transparent;
    color: var(--muted);
    font-size: var(--text-md);
    font-weight: 500;
    border-radius: var(--r-control);
    transition:
      color var(--m-out) var(--ease),
      background-color var(--m-out) var(--ease),
      scale var(--m-out) var(--ease);
  }
  @media (hover: hover) and (pointer: fine) {
    button:hover:not(:disabled) {
      color: var(--ink);
    }
  }
  button[aria-selected='true'] {
    color: var(--ink);
  }
  button:disabled {
    opacity: 0.4;
  }
  .count {
    margin-left: 6px;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  /* underline: a hard ink rule under the row, and a heavy orange bar on the current tab */
  .underline {
    gap: var(--s-5);
    border-bottom: 2px solid var(--ink);
  }
  .underline button {
    border-radius: 0;
    padding: 0 2px;
  }
  /* The bar slides along the bottom of the list; until it is placed the chosen tab draws its own. */
  .underline:global([data-ind])::before {
    height: 5px;
    translate: var(--ind-x) calc(var(--ind-y) + var(--ind-h) - 5px);
    background: var(--accent);
  }
  .underline:not(:global([data-ind])) button[aria-selected='true']::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 5px;
    background: var(--accent);
  }
  /* segmented: a hard frame, the current tab solid ink inside it */
  .segmented {
    border: 2px solid var(--line-strong);
    border-radius: var(--r-control);
    padding: 2px;
    gap: 2px;
  }
  .segmented button {
    height: calc(var(--control-h) - 8px);
    border-radius: 2px;
    padding: 0 var(--s-3);
  }
  .segmented:global([data-ind])::before {
    border-radius: 2px;
    background: var(--ink);
  }
  .segmented button[aria-selected='true'] {
    color: var(--surface);
    font-weight: 600;
  }
  .segmented:not(:global([data-ind])) button[aria-selected='true'] {
    background: var(--ink);
  }
  button:active:not(:disabled):not([aria-selected='true']) {
    color: var(--ink);
    background: var(--hover);
  }
  @media (prefers-reduced-motion: no-preference) {
    button:active:not(:disabled) {
      scale: 0.97;
      transition-duration: var(--m-press);
    }
  }
  @media (forced-colors: active) {
    .underline:global([data-ind])::before,
    .underline button[aria-selected='true']::after {
      forced-color-adjust: none;
      background: Highlight;
    }
    .segmented button[aria-selected='true'] {
      outline: 1px solid Highlight;
    }
  }
</style>
