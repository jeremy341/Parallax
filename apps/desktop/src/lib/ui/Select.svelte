<script lang="ts" generics="T extends string">
  import Icon from './Icon.svelte';
  type Option = { value: T; label: string; disabled?: boolean };

  type Props = {
    value: T;
    options: Option[];
    /** Accessible name. Shown above the control unless `hideLabel`. */
    label: string;
    hideLabel?: boolean;
    size?: 'sm' | 'md';
    disabled?: boolean;
    onchange?: (v: T) => void;
  };

  let { value = $bindable(), options, label, hideLabel = false, size = 'md', disabled = false, onchange }: Props = $props();
  const id = $props.id();
</script>

<div class="field">
  <label for={id} class:sr-only={hideLabel}>{label}</label>
  <div class="wrap {size}">
    <select {id} bind:value {disabled} onchange={() => onchange?.(value)}>
      {#each options as o (o.value)}
        <option value={o.value} disabled={o.disabled}>{o.label}</option>
      {/each}
    </select>
    <span class="caret"><Icon name="chevron-down" size={16} /></span>
  </div>
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  label {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .wrap {
    position: relative;
  }
  select {
    appearance: none;
    width: 100%;
    height: var(--control-h);
    padding: 0 32px 0 var(--s-3);
    background: var(--control-bg);
    border: 1px solid var(--control-line);
    border-radius: var(--r-control);
    font-size: var(--text-md);
    color: var(--ink);
    transition: background-color var(--m-out) var(--ease);
  }
  .sm select {
    height: var(--control-h-sm);
    font-size: var(--text-sm);
  }
  @media (hover: hover) and (pointer: fine) {
    select:hover:not(:disabled) {
      background: var(--control-hover);
    }
  }
  select:disabled {
    opacity: 0.45;
  }
  select option {
    background: var(--bg);
    color: var(--ink);
  }
  .caret {
    position: absolute;
    right: 10px;
    top: 50%;
    translate: 0 -50%;
    color: var(--muted);
    pointer-events: none;
  }
  @media (forced-colors: active) {
    select {
      border: 1px solid ButtonText;
    }
  }
</style>
