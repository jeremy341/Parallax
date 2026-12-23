<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  type Props = {
    title: string;
    description?: string;
    /** Marks the whole page as sample data (mock source). Honest labelling, see CONTRACT. */
    sample?: boolean;
    /** Small muted word after the title, e.g. "TBA". */
    badge?: string;
    /** Under the description: range, filters, "Updated 3 min ago". */
    meta?: Snippet;
    /** Right side: buttons, Select, Tabs. */
    actions?: Snippet;
  };

  let { title, description, sample = false, badge, meta, actions }: Props = $props();
</script>

<header class="ph">
  <div class="main">
    <div class="line">
      <h1>{title}</h1>
      {#if badge}<span class="badge">{badge}</span>{/if}
    </div>
    {#if description}<p class="desc">{description}</p>{/if}
    {#if sample}
      <p class="sample"><Icon name="info" size={14} />Sample data — not connected to your account yet</p>
    {/if}
    {#if meta}<div class="meta">{@render meta()}</div>{/if}
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
  .ph {
    padding-bottom: var(--s-4);
    border-bottom: 1px solid var(--line);
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: var(--s-5);
    flex-wrap: wrap;
  }
  .main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }
  .line {
    display: flex;
    align-items: baseline;
    gap: var(--s-3);
    flex-wrap: wrap;
  }
  h1 {
    font-size: var(--text-title);
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.15;
  }
  .badge {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .desc {
    font-size: var(--text-md);
    color: var(--muted);
    max-width: 64ch;
  }
  .sample {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .meta {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex-wrap: wrap;
  }
</style>
