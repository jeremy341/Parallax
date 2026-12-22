<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  type Props = {
    title: string;
    description?: string;
    icon?: IconName;
    /** Say how to fill it: put the one next action here as a Button. */
    children?: Snippet;
  };

  let { title, description, icon, children }: Props = $props();
</script>

<div class="empty">
  {#if icon}<span class="ico"><Icon name={icon} size={20} /></span>{/if}
  <h3>{title}</h3>
  {#if description}<p>{description}</p>{/if}
  {#if children}<div class="act">{@render children()}</div>{/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: var(--s-2);
    padding: var(--s-6) var(--s-5);
    color: var(--muted);
  }
  .ico {
    color: var(--muted);
    margin-bottom: var(--s-1);
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
    color: var(--ink);
  }
  p {
    max-width: 44ch;
    font-size: var(--text-md);
    color: var(--muted);
  }
  .act {
    margin-top: var(--s-3);
  }
</style>
