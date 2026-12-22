<script lang="ts">
  import type { Snippet } from 'svelte';
  import { domId, type SectionId } from './sections';

  type Props = {
    id: SectionId;
    title: string;
    description?: string;
    /** Right side of the heading, e.g. a status Pill. */
    actions?: Snippet;
    children: Snippet;
  };

  let { id, title, description, actions, children }: Props = $props();

  // A named region per section, so screen readers list the sections as landmarks by name.
  const titleId = $derived(`${domId(id)}-title`);
</script>

<section id={domId(id)} class="set-section" aria-labelledby={titleId}>
  <header class="set-head">
    <div class="set-titles">
      <h2 id={titleId} class="set-title" tabindex="-1">{title}</h2>
      {#if description}<p class="set-desc">{description}</p>{/if}
    </div>
    {#if actions}<div class="set-head-actions">{@render actions()}</div>{/if}
  </header>
  <div class="set-body">{@render children()}</div>
</section>
