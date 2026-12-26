<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = {
    title?: string;
    description?: string;
    /** Heading level of `title`, so the page outline stays correct. */
    level?: 2 | 3 | 4;
    padding?: 'none' | 'sm' | 'md';
    tone?: 'default' | 'inset';
    /** Right side of the header: buttons, a Pill, a Tabs. */
    actions?: Snippet;
    children?: Snippet;
  };

  let { title, description, level = 2, padding = 'md', tone = 'default', actions, children }: Props = $props();
</script>

<section class="card {tone} pad-{padding}">
  {#if title || actions}
    <header>
      <div class="titles">
        {#if title}
          <svelte:element this={`h${level}`} class="title">{title}</svelte:element>
        {/if}
        {#if description}<p class="desc">{description}</p>{/if}
      </div>
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </header>
  {/if}
  {#if children}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  .card {
    background: var(--surface);
    border-radius: var(--r-card);
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .inset {
    --well: var(--surface);
    --well-on: var(--raised);
    --control-bg: var(--surface);
    --control-hover: color-mix(in oklab, var(--surface), var(--ink) 6%);
    background: var(--raised);
  }
  .pad-none {
    padding: 0;
  }
  .pad-sm {
    padding: var(--s-4);
  }
  .pad-md {
    padding: var(--s-5);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s-2) var(--s-3);
  }
  .titles {
    min-width: 0;
  }
  .title {
    font-size: var(--text-card);
    font-weight: 700;
    line-height: 1.25;
    letter-spacing: -0.03em;
    color: var(--ink);
  }
  .desc {
    margin-top: 2px;
    font-size: var(--text-sm);
    color: var(--muted);
    max-width: 62ch;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex: none;
  }
  .body {
    min-width: 0;
  }
</style>
