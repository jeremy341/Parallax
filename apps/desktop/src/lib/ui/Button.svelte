<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  type Props = {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'sm' | 'md';
    icon?: IconName;
    iconEnd?: IconName;
    /** Renders an <a>. Use for navigation inside the app (an internal path) or an https link (use onclick + openExternal instead). */
    href?: string;
    type?: 'button' | 'submit';
    disabled?: boolean;
    loading?: boolean;
    block?: boolean;
    onclick?: (e: MouseEvent) => void;
    children: Snippet;
  };

  let {
    variant = 'secondary',
    size = 'md',
    icon,
    iconEnd,
    href,
    type = 'button',
    disabled = false,
    loading = false,
    block = false,
    onclick,
    children
  }: Props = $props();
</script>

{#if href && !disabled}
  <a class="btn {variant} {size}" class:block {href} {onclick}>
    {#if icon}<Icon name={icon} size={size === 'sm' ? 16 : 18} />{/if}
    <span class="txt">{@render children()}</span>
    {#if iconEnd}<Icon name={iconEnd} size={size === 'sm' ? 16 : 18} />{/if}
  </a>
{:else}
  <button
    class="btn {variant} {size}"
    class:block
    class:loading
    {type}
    disabled={disabled || loading}
    aria-busy={loading || undefined}
    {onclick}
  >
    {#if loading}
      <span class="spin" aria-hidden="true"></span>
    {:else if icon}
      <Icon name={icon} size={size === 'sm' ? 16 : 18} />
    {/if}
    <span class="txt">{@render children()}</span>
    {#if iconEnd}<Icon name={iconEnd} size={size === 'sm' ? 16 : 18} />{/if}
  </button>
{/if}

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s-2);
    height: var(--control-h);
    padding: 0 var(--s-4);
    border: 1px solid transparent;
    border-radius: var(--r-button, var(--r-control));
    font-size: var(--text-md);
    font-weight: 600;
    line-height: 1;
    white-space: nowrap;
    text-decoration: none;
    transition:
      background-color var(--m-out) var(--ease),
      color var(--m-out) var(--ease),
      translate var(--m-out) var(--ease),
      scale var(--m-out) var(--ease);
  }
  .btn.sm {
    height: var(--control-h-sm);
    padding: 0 var(--s-3);
    font-size: var(--text-sm);
  }
  .btn.block {
    display: flex;
    width: 100%;
  }
  .primary {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
  }
  .secondary {
    background: var(--control-bg);
    border-color: var(--control-line);
    color: var(--ink);
  }
  .ghost {
    background: transparent;
    color: var(--muted);
  }
  .danger {
    background: transparent;
    color: var(--off);
  }

  @media (hover: hover) and (pointer: fine) {
    .primary:hover:not(:disabled) {
      background: var(--accent-hover);
    }
    .secondary:hover:not(:disabled) {
      background: var(--control-hover);
    }
    .ghost:hover:not(:disabled) {
      background: var(--hover);
      color: var(--ink);
    }
    .danger:hover:not(:disabled) {
      background: color-mix(in oklab, var(--off) 10%, transparent);
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    @media (hover: hover) and (pointer: fine) {
      .btn:hover:not(:disabled) {
        translate: var(--lift, none);
        transition-duration: var(--m-in);
      }
    }
    .btn:active:not(:disabled) {
      translate: none;
      scale: 0.97;
      transition-duration: var(--m-press);
    }
  }

  .btn:disabled {
    opacity: 0.45;
  }
  /* Busy, not unavailable: full strength, with a ring turning where the icon sits. */
  .btn.loading:disabled {
    opacity: 1;
  }
  .loading .txt {
    opacity: 0.7;
  }
  .spin {
    width: 14px;
    height: 14px;
    flex: none;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: 50%;
  }
  @media (prefers-reduced-motion: no-preference) {
    .spin {
      animation: spin 0.8s linear infinite;
    }
  }
  @keyframes spin {
    to {
      transform: rotate(1turn);
    }
  }

  @media (forced-colors: active) {
    .btn {
      border: 1px solid ButtonText;
    }
    .btn:disabled {
      opacity: 1;
      border-color: GrayText;
      color: GrayText;
    }
  }
</style>
