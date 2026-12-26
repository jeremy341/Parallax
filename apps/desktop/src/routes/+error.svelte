<script lang="ts">
  import { page } from '$app/state';
  import { Button } from '$lib/ui';
  import { dither } from '$lib/ui/dither';

  const missing = $derived(page.status === 404);
</script>

<!-- A dead end is the one screen with room for the whole orange field and the logo. -->
<main class="wrap" data-dither-host data-tauri-drag-region>
  <div class="fx" aria-hidden="true"><canvas {@attach dither({ edge: 56 })}></canvas></div>
  <div class="mark" data-dither-mark aria-hidden="true"></div>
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
    position: relative;
    height: 100dvh;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: var(--s-6) clamp(24px, 7vw, 96px) 72px;
    overflow: auto;
    background: var(--hero);
    color: var(--hero-ink);
  }
  .fx {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  canvas {
    position: absolute;
    top: 0;
    left: 0;
    image-rendering: pixelated;
  }
  .mark {
    position: absolute;
    top: 0;
    bottom: 72px;
    right: clamp(24px, 7vw, 96px);
    margin-block: auto;
    width: min(38%, 452px);
    aspect-ratio: 56 / 36;
    pointer-events: none;
  }
  .in {
    position: relative;
    max-width: min(54%, 30rem);
  }
  h1 {
    font-size: clamp(2.5rem, 7vw, 4.5rem);
    font-weight: 800;
    line-height: 1.02;
    letter-spacing: -0.048em;
    color: var(--hero-paper);
  }
  p {
    margin: var(--s-4) 0 var(--s-5);
    font-size: 17px;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .in :global(.btn.primary) {
    background: var(--hero-ink);
    color: var(--hero-paper);
  }
  .in :global(:focus-visible) {
    outline-color: var(--hero-ink);
  }
  @media (max-width: 640px) {
    .mark {
      display: none;
    }
    .in {
      max-width: 100%;
    }
  }
  @media (forced-colors: active) {
    .fx {
      display: none;
    }
  }
</style>
