<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = {
    label: string;
    /** Pre-formatted, e.g. "4h 07m", "12", "31%". Letters in it are drawn as small units. */
    value: string;
    /** One line under the number: range, source, caveat. */
    note?: string;
    tone?: 'neutral' | 'counted' | 'agent' | 'you';
    size?: 'md' | 'lg' | 'xl';
    /** The server did not report it. Shows "Not reported" instead of a number, never a zero. */
    missing?: boolean;
    /** Extra content under the note (a link, a Pill). */
    extra?: Snippet;
  };

  let { label, value, note, tone = 'neutral', size = 'md', missing = false, extra }: Props = $props();

  // "4h 07m" -> [["4","h"],["07","m"]]; anything else is shown as is.
  const parts = $derived(
    /^(\d+[a-z%]+\s?)+$/i.test(value.trim()) ? (value.match(/(\d+|[a-z%]+)/gi) ?? [value]) : [value]
  );
</script>

<div class="stat {tone} {size}">
  <div class="label">{label}</div>
  <div class="value num" class:missing>
    {#if missing}
      Not reported
    {:else}
      {#each parts as p, i (i)}{#if /^\d+$/.test(p)}<span>{p}</span>{:else if parts.length > 1}<span class="u">{p}</span>{:else}<span>{p}</span>{/if}{/each}
    {/if}
  </div>
  {#if note}<div class="note">{note}</div>{/if}
  {#if extra}<div class="extra">{@render extra()}</div>{/if}
</div>

<style>
  .stat {
    --c: var(--ink);
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    min-width: 0;
  }
  .counted {
    --c: var(--accent);
  }
  .agent {
    --c: var(--muted);
  }
  .you {
    --c: var(--ink);
  }
  .label {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .value {
    color: var(--c);
    font-weight: 600;
    line-height: 1.05;
    letter-spacing: -0.03em;
    font-size: var(--text-2xl);
  }
  .lg .value {
    font-size: var(--text-3xl);
  }
  .xl .value {
    font-size: 4rem;
    letter-spacing: -0.04em;
  }
  .value .u {
    font-size: 0.4em;
    font-weight: 500;
    letter-spacing: 0;
    color: var(--muted);
    margin: 0 0.4em 0 0.15em;
  }
  .value .u:last-child {
    margin-right: 0;
  }
  .value.missing {
    font-size: var(--text-lg);
    font-weight: 500;
    color: var(--muted);
    letter-spacing: 0;
    line-height: 1.3;
  }
  .note {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .extra {
    margin-top: 2px;
  }
</style>
