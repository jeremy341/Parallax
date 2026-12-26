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
    /** Heading level of `title`: 2 when it stands directly under the page h1. */
    level?: 2 | 3;
  };

  let { title, description, icon, children, level = 3 }: Props = $props();
</script>

<div class="empty">
  {#if icon}<span class="ico"><Icon name={icon} size={20} /></span>{/if}
  <svelte:element this={`h${level}`} class="title">{title}</svelte:element>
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
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-bottom: var(--s-3);
    background: var(--accent);
    box-shadow: 5px 5px 0 var(--accent-deep);
    color: var(--accent-ink);
  }
  .title {
    margin: 0;
    font-size: var(--text-2xl);
    font-weight: 800;
    line-height: 1.1;
    letter-spacing: -0.04em;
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
