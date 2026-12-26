<script lang="ts">
  import type { Snippet } from 'svelte';

  type Props = {
    open: boolean;
    title: string;
    description?: string;
    tone?: 'default' | 'danger';
    /** Called after the dialog closed by Esc, backdrop or the close button. `open` is already false. */
    onclose?: () => void;
    children?: Snippet;
    /** Buttons, right aligned. Close the dialog by setting `open = false` in their handlers. */
    actions?: Snippet;
  };

  let { open = $bindable(), title, description, tone = 'default', onclose, children, actions }: Props = $props();

  const id = $props.id();
  let el: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!el) return;
    if (open && !el.open) el.showModal();
    else if (!open && el.open) el.close();
  });

  function handleClose() {
    if (open) {
      open = false;
      onclose?.();
    }
  }

  function onbackdrop(e: MouseEvent) {
    // A click whose target is the <dialog> itself landed on the backdrop, not on the panel.
    if (e.target === el) el?.close();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={el} class={tone} aria-labelledby="{id}-t" aria-describedby={description ? `${id}-d` : undefined} onclose={handleClose} onclick={onbackdrop}>
  <div class="panel">
    <h2 id="{id}-t">{title}</h2>
    {#if description}<p id="{id}-d" class="desc">{description}</p>{/if}
    {#if children}<div class="content">{@render children()}</div>{/if}
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</dialog>

<style>
  dialog {
    padding: 0;
    border: 2px solid var(--ink);
    border-radius: 0;
    background: var(--bg);
    color: var(--ink);
    width: min(440px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    box-shadow: 9px 9px 0 var(--accent);
    z-index: var(--z-dialog);
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  dialog[open] {
    --pop-y: 4px;
    animation: pop-in var(--m-pop) var(--ease);
  }
  dialog[open]::backdrop {
    animation: fade-in var(--m-pop) var(--ease);
  }
  .panel {
    padding: var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  h2 {
    font-size: var(--text-2xl);
    font-weight: 800;
    letter-spacing: -0.04em;
    line-height: 1.1;
  }
  .danger h2 {
    color: var(--off);
  }
  .desc {
    color: var(--muted);
    font-size: var(--text-md);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--s-2);
    margin-top: var(--s-3);
  }
  @media (forced-colors: active) {
    dialog {
      border-color: CanvasText;
    }
  }
</style>
