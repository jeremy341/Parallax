<script lang="ts" generics="T extends string">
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

<div class="tabs {variant}" role="tablist" aria-label={label} bind:this={list} {onkeydown} tabindex="-1">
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
      background-color var(--m-out) var(--ease);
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
  /* underline: a hairline under the row, a 2 px ink bar under the current tab */
  .underline {
    gap: var(--s-4);
    box-shadow: inset 0 -1px 0 var(--line);
  }
  .underline button {
    border-radius: 0;
    padding: 0 2px;
  }
  .underline button[aria-selected='true']::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--ink);
  }
  /* segmented: a surface track, the current tab is a raised chip */
  .segmented {
    background: var(--surface);
    box-shadow: inset 0 0 0 1px var(--line);
    border-radius: var(--r-control);
    padding: 3px;
    gap: 2px;
  }
  .segmented button {
    height: calc(var(--control-h) - 6px);
    border-radius: calc(var(--r-control) - 3px);
    padding: 0 var(--s-3);
  }
  .segmented button[aria-selected='true'] {
    background: var(--raised);
    box-shadow: 0 0 0 1px var(--line-strong);
  }
  button:active:not(:disabled) {
    color: var(--ink);
    background: var(--accent-tint);
  }
  @media (forced-colors: active) {
    .underline button[aria-selected='true']::after {
      background: Highlight;
    }
    .segmented button[aria-selected='true'] {
      outline: 1px solid Highlight;
    }
  }
</style>
