<script lang="ts">
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  type Props = {
    title?: string;
    /** What happened and what is affected, in plain words. */
    message: string;
    /** Technical detail, shown small and selectable. */
    detail?: string;
    onretry?: () => void;
    retryLabel?: string;
    /** Compact variant for inside a Card. */
    compact?: boolean;
  };

  let { title = 'This could not be loaded', message, detail, onretry, retryLabel = 'Try again', compact = false }: Props = $props();
</script>

<div class="err" class:compact role="alert">
  <span class="ico"><Icon name="error" size={20} /></span>
  <div class="txt">
    <h3>{title}</h3>
    <p>{message}</p>
    {#if detail}<p class="detail mono selectable">{detail}</p>{/if}
  </div>
  {#if onretry}
    <div class="act"><Button size="sm" icon="refresh" onclick={onretry}>{retryLabel}</Button></div>
  {/if}
</div>

<style>
  .err {
    display: flex;
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-5);
    background: var(--surface);
    border: 2px solid var(--ink);
    box-shadow: 6px 6px 0 var(--off);
    flex-wrap: wrap;
    /* The block's side needs its own room. */
    margin: 0 6px 6px 0;
  }
  .compact {
    padding: var(--s-3) var(--s-4);
    box-shadow: 4px 4px 0 var(--off);
  }
  .ico {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    background: color-mix(in oklab, var(--off) 12%, transparent);
    color: var(--off);
  }
  .compact .ico {
    width: 24px;
    height: 24px;
  }
  .txt {
    flex: 1 1 14rem;
    min-width: 0;
  }
  h3 {
    font-size: var(--text-lg);
    font-weight: 800;
    letter-spacing: -0.02em;
  }
  p {
    margin-top: 2px;
    font-size: var(--text-md);
    color: var(--muted);
    max-width: 62ch;
  }
  .detail {
    margin-top: var(--s-2);
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
  }
  /* The panel is itself a well, so its button takes the step beyond it. */
  .act {
    --control-bg: var(--raised);
    --control-hover: color-mix(in oklab, var(--raised), var(--ink) 6%);
    flex: none;
    align-self: center;
  }
  @media (forced-colors: active) {
    .err {
      border: 1px solid CanvasText;
    }
  }
</style>
