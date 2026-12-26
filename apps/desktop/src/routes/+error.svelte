<script lang="ts">
  import { page } from '$app/state';
  import { Button } from '$lib/ui';

  const missing = $derived(page.status === 404);
</script>

<main class="wrap" data-tauri-drag-region>
  <div class="in">
    <h1>{missing ? 'This page is not built yet' : 'Something went wrong'}</h1>
    <p>
      {missing ? `The address ${page.url.pathname} has no screen in this version of the app.` : (page.error?.message ?? 'The app could not show this page.')}
    </p>
    <Button href="/today" variant="primary">Go to Today</Button>
  </div>
</main>

<style>
  .wrap {
    height: 100dvh;
    display: grid;
    place-content: center;
    justify-items: center;
    padding: var(--s-6) var(--s-5);
    overflow: auto;
  }
  .in {
    display: grid;
    justify-items: start;
    gap: var(--s-2);
    width: min(100%, 26rem);
    padding: var(--s-5);
    border-radius: var(--r-card);
    background: var(--surface);
  }
  h1 {
    font-size: var(--text-xl);
    font-weight: 600;
    line-height: 1.3;
  }
  p {
    margin: 0 0 var(--s-2);
    color: var(--muted);
    overflow-wrap: anywhere;
  }
</style>
