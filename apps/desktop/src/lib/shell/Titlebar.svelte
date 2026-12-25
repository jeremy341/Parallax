<script lang="ts">
  import Icon from '$lib/ui/Icon.svelte';
  import { windowCloseToTray, windowMinimize, windowToggleMaximize } from '$lib/ipc';
  import { toast } from '$lib/ui';
  import Logo from './Logo.svelte';

  /** Off in the app window, where the sidebar carries the brand. */
  let { brand = true }: { brand?: boolean } = $props();

  async function run(fn: () => Promise<void>) {
    try {
      await fn();
    } catch (e) {
      toast.error('The window could not do that', e instanceof Error ? e.message : undefined);
    }
  }
</script>

<header class="bar" data-tauri-drag-region>
  {#if brand}
    <div class="brand" data-tauri-drag-region>
      <Logo size={16} />
      <span data-tauri-drag-region>Parallax</span>
    </div>
  {/if}
  <div class="fill" data-tauri-drag-region></div>
  <div class="win">
    <button type="button" aria-label="Minimize" title="Minimize" onclick={() => run(windowMinimize)}>
      <Icon name="minimize" size={14} />
    </button>
    <button type="button" aria-label="Maximize or restore" title="Maximize or restore" onclick={() => run(windowToggleMaximize)}>
      <Icon name="maximize" size={12} />
    </button>
    <button
      type="button"
      class="close"
      aria-label="Close to tray (tracking keeps running)"
      title="Close to tray (tracking keeps running)"
      onclick={() => run(windowCloseToTray)}
    >
      <Icon name="close" size={14} />
    </button>
  </div>
</header>

<style>
  .bar {
    position: relative;
    z-index: 20;
    display: flex;
    align-items: stretch;
    height: var(--titlebar-h);
    flex: none;
    background: transparent;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: var(--s-4);
    font-size: 13px;
    font-weight: 600;
    color: var(--ink);
  }
  .fill {
    flex: 1;
    min-width: 0;
  }
  .win {
    display: flex;
  }
  .win button {
    width: 46px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    transition:
      background-color var(--m-out) var(--ease),
      color var(--m-out) var(--ease);
  }
  .win button:hover {
    background: var(--surface);
    color: var(--ink);
  }
  .win .close:hover {
    background: var(--off);
    color: #fff;
  }
  .win button:focus-visible {
    outline-offset: -3px;
  }
  @media (forced-colors: active) {
    .win button {
      color: ButtonText;
    }
  }
</style>
