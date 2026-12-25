<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  type Props = Omit<HTMLButtonAttributes, 'type' | 'class' | 'title' | 'aria-label' | 'children'> & {
    icon: IconName;
    /** Required. Becomes the accessible name and the tooltip. */
    label: string;
    /** A shorter tooltip when the accessible name has to say more. */
    tooltip?: string;
    variant?: 'ghost' | 'secondary';
    size?: 'sm' | 'md';
    pressed?: boolean;
    /** The button element, for placing things against it. */
    element?: HTMLButtonElement;
  };

  let { icon, label, tooltip, variant = 'ghost', size = 'md', pressed, disabled = false, element = $bindable(), ...rest }: Props = $props();
</script>

<button
  {...rest}
  bind:this={element}
  type="button"
  class="ib {variant} {size}"
  title={tooltip ?? label}
  aria-label={label}
  aria-pressed={pressed}
  {disabled}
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
      opacity var(--m-out) var(--ease),
      scale var(--m-out) var(--ease);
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
  @media (prefers-reduced-motion: no-preference) {
    .ib:active:not(:disabled) {
      scale: 0.92;
      transition-duration: var(--m-press);
    }
  }
  @media (hover: hover) and (pointer: fine) {
    .ib:hover:not(:disabled) {
      background: var(--hover);
      color: var(--ink);
    }
    .secondary:hover:not(:disabled) {
      background: var(--control-hover);
    }
  }
  .ib[aria-pressed='true'],
  .ib[aria-expanded='true'] {
    background: var(--well);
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
