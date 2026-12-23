<script lang="ts">
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  type Props = {
    icon: IconName;
    /** Required. Becomes the accessible name and the tooltip. */
    label: string;
    variant?: 'ghost' | 'secondary';
    size?: 'sm' | 'md';
    pressed?: boolean;
    disabled?: boolean;
    onclick?: (e: MouseEvent) => void;
  };

  let { icon, label, variant = 'ghost', size = 'md', pressed, disabled = false, onclick }: Props = $props();
</script>

<button
  type="button"
  class="ib {variant} {size}"
  title={label}
  aria-label={label}
  aria-pressed={pressed}
  {disabled}
  {onclick}
>
  <Icon name={icon} size={size === 'sm' ? 16 : 18} />
</button>

<style>
  .ib {
    display: inline-grid;
    place-items: center;
    width: var(--control-h);
    height: var(--control-h);
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--r-control);
    background: transparent;
    color: var(--muted);
    transition:
      background-color var(--m-out) var(--ease),
      color var(--m-out) var(--ease),
      transform var(--m-press) var(--ease);
  }
  .ib.sm {
    width: var(--control-h-sm);
    height: var(--control-h-sm);
  }
  .secondary {
    background: var(--control-bg);
    border-color: var(--control-line);
    color: var(--ink);
  }
  .ib:active:not(:disabled) {
    transform: scale(0.95);
  }
  @media (hover: hover) and (pointer: fine) {
    .ib:hover:not(:disabled) {
      background: var(--surface);
      color: var(--ink);
    }
    .secondary:hover:not(:disabled) {
      background: var(--control-hover);
    }
  }
  .ib[aria-pressed='true'] {
    background: var(--surface);
    color: var(--ink);
  }
  .ib:disabled {
    opacity: 0.4;
  }
  @media (forced-colors: active) {
    .ib {
      border: 1px solid ButtonText;
    }
  }
</style>
