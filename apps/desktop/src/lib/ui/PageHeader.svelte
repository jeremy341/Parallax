<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import InfoButton from './InfoButton.svelte';

  type Props = {
    title: string;
    description?: string;
    /** A small mono line over the title: the date, or where you are. */
    line?: string;
    /** Explanation behind an info button next to the title. */
    help?: string[];
    /** Marks the whole page as sample data (mock source). Honest labelling, see CONTRACT. */
    sample?: boolean;
    /** Small muted word after the title, e.g. "TBA". */
    badge?: string;
    /** Under the description: range, filters, "Updated 3 min ago". */
    meta?: Snippet;
    /** Right side: buttons, Select, Tabs. */
    actions?: Snippet;
  };

  let { title, description, line, help, sample = false, badge, meta, actions }: Props = $props();
</script>

<header class="ph">
  <div class="main">
    {#if line}<p class="over mono">{line}</p>{/if}
    <div class="line">
      <h1>{title}</h1>
      {#if help}<span class="help"><InfoButton label={`About ${title}`} text={help} /></span>{/if}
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
  .over {
    font-size: var(--text-xs);
    color: var(--muted);
  }
  h1 {
    font-size: var(--text-title);
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 28px;
    overflow-wrap: anywhere;
  }
  .help {
    align-self: center;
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
