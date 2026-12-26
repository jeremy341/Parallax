<script lang="ts">
  import { afterNavigate, goto } from '$app/navigation';
  import { onMount } from 'svelte';
  import { isMock, onNavigate } from '$lib/ipc';
  import Titlebar from '$lib/shell/Titlebar.svelte';
  import Sidebar from '$lib/shell/Sidebar.svelte';
  import Banner from '$lib/shell/Banner.svelte';
  import CommandPalette from '$lib/shell/CommandPalette.svelte';
  import { NAV, WELCOME_DONE_KEY } from '$lib/shell/nav';
  import { pageShortcut } from '$lib/shell/shortcuts';

  let { children } = $props();

  let main: HTMLElement | undefined = $state();
  let scroller: HTMLElement | undefined = $state();
  let scrolled = $state(false);

  onMount(() => {
    // First run in the real app: show the welcome flow once. The browser mock is never redirected,
    // so every page stays reachable for screenshots.
    if (!isMock && localStorage.getItem(WELCOME_DONE_KEY) !== '1') void goto('/welcome', { replaceState: true });

    // The tray menu or a second launch asks this window to show a page.
    let un: (() => void) | undefined;
    void onNavigate((p) => goto('/' + p.replace(/^\//, ''))).then((u) => (un = u));
    return () => un?.();
  });

  function onShortcut(e: KeyboardEvent) {
    const i = pageShortcut(e);
    if (i === null || !NAV[i]) return;
    e.preventDefault();
    void goto(NAV[i].href);
  }

  // Keyboard users and screen readers land on the new page, not on the link they pressed.
  afterNavigate((nav) => {
    if (nav.type !== 'enter' && nav.from?.url.pathname !== nav.to?.url.pathname) {
      scroller?.scrollTo({ top: 0 });
      main?.focus({ preventScroll: true });
    }
  });
</script>

<svelte:window onkeydown={onShortcut} />

<div class="shell">
  <a class="skip" href="#main">Skip to content</a>
  <Sidebar />
  <div class="column">
    <Titlebar brand={false} />
    <Banner />
    <div class="scroll" class:scrolled bind:this={scroller} onscroll={() => (scrolled = (scroller?.scrollTop ?? 0) > 0)}>
      <main id="main" tabindex="-1" bind:this={main}>
        {@render children()}
      </main>
    </div>
  </div>
  <CommandPalette />
</div>

<style>
  .shell {
    height: 100dvh;
    display: flex;
    background: var(--bg);
    color: var(--ink);
    min-width: 0;
  }
  .column {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  /* The title bar lies over the top of the column, so a page's orange field can run up under the window buttons. */
  .column > :global(.bar) {
    position: absolute;
    inset: 0 0 auto;
  }
  .scroll {
    --page-top: calc(var(--titlebar-h) + var(--s-2));
    /* Positioned, so visually hidden (absolute) text stays inside the scroller and cannot make the window scroll.
       A size container, so a field can measure the column (100cqw) and reach both its edges. */
    position: relative;
    container-type: inline-size;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--page-top) var(--page-pad) var(--s-7);
    scroll-padding-top: var(--titlebar-h);
  }
  /* Once content runs under the title bar, the bar takes the page's colour and a hard rule. */
  .column:has(> .scroll.scrolled) > :global(.bar) {
    background: var(--bg);
    border-bottom: 2px solid var(--ink);
  }
  /* Over an orange field the window buttons are drawn in the field's ink. */
  :global(.column:not(:has(> .banners)):has(> .scroll:not(.scrolled) .hero) > .bar button:not(:hover)) {
    color: var(--hero-ink);
  }
  /* Notices take their own place under the window buttons, and the page starts under them. */
  .column > :global(.banners) {
    margin-top: var(--titlebar-h);
  }
  :global(.column > .banners + .scroll) {
    --page-top: var(--s-5);
    scroll-padding-top: 0;
  }
  :global(.column:has(> .banners) > .bar) {
    background: var(--bg);
    border-bottom-color: transparent;
  }
  main {
    width: 100%;
    max-width: var(--page-w);
    margin-inline: auto;
    user-select: text;
    -webkit-user-select: text;
    cursor: auto;
  }
  main:focus {
    outline: none;
  }
  .skip {
    position: absolute;
    left: var(--s-3);
    top: -60px;
    z-index: 60;
    padding: 8px 14px;
    background: var(--ink);
    color: var(--bg);
    border-radius: var(--r-control);
    font-weight: 600;
    text-decoration: none;
  }
  .skip:focus {
    top: var(--s-2);
  }
</style>
