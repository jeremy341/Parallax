<script lang="ts">
  import type { Snippet } from 'svelte';
  import { InfoButton } from '$lib/ui';
  import { domId } from './sections';

  type Props = {
    id: string;
    title: string;
    /** Explanations, behind the info button. */
    about?: string[];
    /** Right side of the heading, e.g. a status Pill. */
    actions?: Snippet;
    children: Snippet;
  };

  let { id, title, about, actions, children }: Props = $props();

  // A named region per section, so screen readers list the sections as landmarks by name.
  const titleId = $derived(`${domId(id)}-title`);
</script>

<section id={domId(id)} class="set-section" aria-labelledby={titleId}>
  <header class="set-head">
    <h2 id={titleId} class="set-title">{title}</h2>
    {#if actions || about}
      <div class="set-head-actions">
        {@render actions?.()}
        {#if about}<InfoButton label="About {title}" text={about} />{/if}
      </div>
    {/if}
  </header>
  <div class="set-body">{@render children()}</div>
</section>
