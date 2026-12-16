<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  type Props = {
    /** Quiet status text: a dot and a word, no capsule. counted = accent, agent = hatched grey, you = ink. */
    tone?: 'neutral' | 'ok' | 'warn' | 'danger' | 'brand' | 'counted' | 'agent' | 'you';
    icon?: IconName;
    size?: 'sm' | 'md';
    children: Snippet;
  };

  let { tone = 'neutral', icon, size = 'md', children }: Props = $props();
</script>

<span class="pill {tone} {size}">
  {#if icon}
    <Icon name={icon} size={size === 'sm' ? 12 : 14} />
  {:else}
    <span class="dot" aria-hidden="true"></span>
  {/if}
  {@render children()}
</span>

<style>
  .pill {
    --c: var(--muted);
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-sm);
    font-weight: 500;
    line-height: 1.3;
    color: var(--ink);
    white-space: nowrap;
  }
  .pill.sm {
    font-size: var(--text-xs);
    gap: 5px;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--c);
  }
  .pill :global(svg) {
    color: var(--c);
  }
  .ok {
    --c: var(--ok);
  }
  .warn {
    --c: var(--warn);
  }
  .danger {
    --c: var(--off);
  }
  .brand,
  .counted {
    --c: var(--accent);
  }
  .you {
    --c: var(--ink);
  }
  /* agent runtime: hatched grey, never a colour */
  .agent .dot {
    background:
      repeating-linear-gradient(135deg, var(--hatch) 0 1.5px, transparent 1.5px 3px),
      var(--faint);
  }
  .agent :global(svg) {
    color: var(--muted);
  }
  .warn,
  .danger {
    color: var(--ink);
  }
  @media (forced-colors: active) {
    .dot {
      background: CanvasText;
      forced-color-adjust: none;
    }
  }
</style>
