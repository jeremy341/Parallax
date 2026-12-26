<script lang="ts">
  import { goto } from '$app/navigation';
  import { Button } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import StatusDot from './StatusDot.svelte';
  import { SIGN_IN_HREF } from './nav';

  // Show the worst two at once; the rest wait behind a count so the content never gets pushed off screen.
  let all = $state(false);
  const shown = $derived(all ? daemon.issues : daemon.issues.slice(0, 2));
  const hidden = $derived(daemon.issues.length - shown.length);
</script>

{#if daemon.issues.length > 0}
  <div class="banners" role="region" aria-label="Tracker notices">
    {#each shown as issue (issue.id)}
      <div class="b" role={issue.tone === 'danger' ? 'alert' : 'status'}>
        <StatusDot tone={issue.tone === 'danger' ? 'danger' : issue.tone === 'warn' ? 'warn' : 'neutral'} />
        <p class="txt"><strong>{issue.title}.</strong> {issue.body}</p>
        {#if issue.action}
          {@const a = issue.action}
          <Button size="sm" variant={issue.tone === 'danger' ? 'primary' : 'secondary'} disabled={daemon.busy} onclick={() => daemon.act(a, () => goto(SIGN_IN_HREF))}>
            {a.label}
          </Button>
        {/if}
      </div>
    {/each}
    {#if hidden > 0}
      <button type="button" class="more" onclick={() => (all = true)}>{hidden} more notice{hidden === 1 ? '' : 's'}</button>
    {/if}
  </div>
{/if}

<style>
  .banners {
    /* Text lines up with the page column below it. */
    --edge: max(var(--page-pad), (100% - var(--page-w)) / 2);
    position: relative;
    z-index: var(--z-banner);
    flex: none;
    background: var(--surface);
    border-block: 1px solid var(--line-strong);
  }
  .b {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: 10px var(--edge);
    font-size: var(--text-sm);
  }
  .b + .b,
  .b + .more {
    border-top: 1px solid var(--line);
  }
  .txt {
    flex: 1;
    min-width: 0;
    margin: 0;
    color: var(--muted);
    user-select: text;
  }
  .txt strong {
    color: var(--ink);
    font-weight: 600;
  }
  .more {
    display: block;
    width: 100%;
    padding: 8px var(--edge);
    text-align: left;
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .more:hover {
    color: var(--ink);
  }
  .more:focus-visible {
    outline-offset: -2px;
  }
</style>
