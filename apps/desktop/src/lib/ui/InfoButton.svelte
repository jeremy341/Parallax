<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import IconButton from './IconButton.svelte';

  type Props = {
    /** Required. Accessible name of the button and of the popover, e.g. "About Today by hour". */
    label: string;
    /** Paragraphs of explanation. */
    text?: string[];
    /** Richer explanation, after the paragraphs. */
    children?: Snippet;
    size?: 'sm' | 'md';
  };

  let { label, text = [], children, size = 'sm' }: Props = $props();
  const uid = $props.id();

  const WIDTH = 320;
  const GAP = 4;
  const EDGE = 8;

  let button = $state<HTMLButtonElement>();
  let panel = $state<HTMLDivElement>();
  let open = $state(false);
  let top = $state(0);
  let left = $state(0);
  let width = $state(WIDTH);
  let above = $state(false);

  /** Under the button and lined up with its right edge; above it when there is no room below. */
  function place() {
    if (!button) return;
    const at = button.getBoundingClientRect();
    width = Math.min(WIDTH, window.innerWidth - 2 * EDGE);
    left = Math.max(EDGE, Math.min(at.right - width, window.innerWidth - width - EDGE));
    const height = panel?.offsetHeight ?? 0;
    const below = at.bottom + GAP;
    above = height > 0 && below + height > window.innerHeight - EDGE && at.top - GAP - height >= EDGE;
    top = above ? at.top - GAP - height : below;
  }

  async function ontoggle(e: ToggleEvent) {
    open = e.newState === 'open';
    if (!open) return;
    await tick();
    place();
    panel?.focus({ preventScroll: true });
  }

  /** Tabbing away closes it. The button itself closes it through `popovertarget`. */
  function onfocusout(e: FocusEvent) {
    const to = e.relatedTarget as Node | null;
    if (to && to !== button && !panel?.contains(to)) panel?.hidePopover();
  }

  // The popover is fixed to the window, so it follows its button while something scrolls.
  $effect(() => {
    if (!open) return;
    window.addEventListener('scroll', place, true);
    window.addEventListener('resize', place);
    return () => {
      window.removeEventListener('scroll', place, true);
      window.removeEventListener('resize', place);
    };
  });
</script>

<span class="info">
  <IconButton
    bind:element={button}
    icon="info"
    {label}
    {size}
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-controls="{uid}-p"
    popovertarget="{uid}-p"
  />
  <!-- Escape and a click outside close a `popover="auto"` and hand focus back to the button. -->
  <div
    bind:this={panel}
    id="{uid}-p"
    class="pop on-page selectable"
    class:above
    popover="auto"
    role="dialog"
    aria-label={label}
    tabindex="-1"
    style:top="{top}px"
    style:left="{left}px"
    style:width="{width}px"
    onbeforetoggle={(e) => e.newState === 'open' && place()}
    {ontoggle}
    {onfocusout}
  >
    {#each text as line (line)}<p>{line}</p>{/each}
    {@render children?.()}
  </div>
</span>

<style>
  .info {
    display: inline-flex;
    flex: none;
  }
  .pop {
    position: fixed;
    inset: auto;
    margin: 0;
    max-height: calc(100vh - 16px);
    overflow: auto;
    padding: var(--s-3) var(--s-4);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-control);
    background: var(--bg);
    color: var(--ink);
    box-shadow: var(--shadow-pop);
    font-size: var(--text-sm);
    font-weight: 400;
    line-height: 1.5;
    letter-spacing: normal;
    text-align: left;
    white-space: normal;
    transform-origin: top right;
  }
  .pop:popover-open {
    animation: pop-in var(--m-pop) var(--ease);
  }
  /* A webview without popovers (before Safari 17) would leave every explanation lying open on the page. */
  @supports not selector(:popover-open) {
    .pop {
      display: none;
    }
  }
  .pop.above {
    --pop-y: 4px;
    transform-origin: bottom right;
  }
  /* Focus lands on the panel so it is read out; a darker edge says so without a second ring. */
  .pop:focus-visible {
    outline: none;
    border-color: var(--neutral);
  }
  .pop :global(p + p),
  .pop :global(p + ul),
  .pop :global(ul + p) {
    margin-top: var(--s-2);
  }
  .pop :global(ul) {
    margin-bottom: 0;
    padding-left: 18px;
  }
  @media (forced-colors: active) {
    .pop {
      border-color: CanvasText;
    }
  }
</style>
