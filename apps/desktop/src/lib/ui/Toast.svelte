<script lang="ts">
  import { toast } from './toasts.svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  const iconFor: Record<string, IconName> = { info: 'info', ok: 'check-circle', warn: 'alert-triangle', danger: 'error' };
</script>

<!-- Mount once, in the root layout. Push with `toast.show / toast.ok / toast.error` from './toasts.svelte'. -->
<!-- The host is the live region: it exists before a toast does, so screen readers announce what is added. -->
<div class="host" role="region" aria-label="Notifications" aria-live="polite">
  {#each toast.items as t (t.id)}
    <div class="toast {t.tone}" role={t.tone === 'danger' ? 'alert' : undefined}>
      <span class="ico"><Icon name={iconFor[t.tone]} size={18} /></span>
      <div class="msg">
        <div class="title">{t.title}</div>
        {#if t.message}<div class="text">{t.message}</div>{/if}
        {#if t.action}
          <button
            type="button"
            class="act"
            onclick={() => {
              t.action?.onclick();
              toast.dismiss(t.id);
            }}>{t.action.label}</button
          >
        {/if}
      </div>
      <button type="button" class="x" aria-label="Dismiss" title="Dismiss" onclick={() => toast.dismiss(t.id)}><Icon name="x" size={16} /></button>
    </div>
  {/each}
</div>

<style>
  .host {
    position: fixed;
    right: var(--s-4);
    bottom: var(--s-4);
    z-index: var(--z-toast);
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    width: min(360px, calc(100vw - 32px));
    pointer-events: none;
  }
  /* A small raised card, like chart tooltips. */
  .toast {
    --c: var(--ink);
    pointer-events: auto;
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: var(--s-3);
    align-items: start;
    padding: var(--s-3) var(--s-3) var(--s-3) var(--s-4);
    border-radius: var(--r-card);
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-pop);
    --pop-y: 6px;
    animation: pop-in var(--m-pop) var(--ease);
    transform-origin: bottom right;
  }
  .ok {
    --c: var(--ok);
  }
  .warn {
    --c: var(--warn);
  }
  .danger {
    --c: var(--off);
  }
  .ico {
    color: var(--c);
    padding-top: 1px;
  }
  .title {
    font-weight: 600;
    font-size: var(--text-md);
  }
  .text {
    font-size: var(--text-sm);
    color: var(--muted);
    margin-top: 2px;
    user-select: text;
  }
  .act {
    margin-top: var(--s-2);
    padding: 0;
    background: none;
    border: 0;
    color: var(--ink);
    font-weight: 600;
    font-size: var(--text-sm);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .x {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
  }
  @media (hover: hover) and (pointer: fine) {
    .x:hover {
      color: var(--ink);
      background: var(--hover);
    }
  }
  .toast :global(:focus-visible),
  .x:focus-visible,
  .act:focus-visible {
    outline-color: var(--ink);
  }
  @media (prefers-reduced-motion: no-preference) {
    .act,
    .x {
      transition: scale var(--m-out) var(--ease);
    }
    .act:active,
    .x:active {
      scale: 0.94;
      transition-duration: var(--m-press);
    }
  }
  @media (forced-colors: active) {
    .toast {
      border: 1px solid CanvasText;
    }
  }
</style>
