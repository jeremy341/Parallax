<script lang="ts">
  import { page } from '$app/state';
  import { Button, EmptyState } from '$lib/ui';
</script>

<div class="wrap">
  {#if page.status === 404}
    <EmptyState icon="rows" title="This page is not built yet" description="The address {page.url.pathname} has no screen in this version of the app.">
      <Button href="/today" variant="primary">Go to Today</Button>
    </EmptyState>
  {:else}
    <EmptyState icon="error" title="Something went wrong" description={page.error?.message ?? 'The app could not show this page.'}>
      <Button href="/today" variant="primary">Go to Today</Button>
    </EmptyState>
  {/if}
</div>

<style>
  .wrap {
    min-height: 100dvh;
    display: grid;
    place-items: center;
    padding: var(--s-6);
    background: var(--bg);
    color: var(--ink);
  }
  .wrap :global(.empty) {
    max-width: 480px;
  }
</style>
