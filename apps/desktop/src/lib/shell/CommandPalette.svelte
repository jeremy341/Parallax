<script lang="ts">
  import { goto } from '$app/navigation';
  import { tick } from 'svelte';
  import { Icon, toast } from '$lib/ui';
  import type { IconName } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import type { PauseDuration } from '$lib/ipc';
  import { NAV } from './nav';
  import { isPaletteShortcut } from './shortcuts';

  /**
   * Ctrl/Cmd+K: jump to a page or run a tracker action. Mounted once in the (app) layout.
   * Keyboard model: focus stays in the combobox input; the highlighted row is announced with aria-activedescendant.
   */

  type Item = {
    id: string;
    kind: 'Page' | 'Action';
    label: string;
    /** Short extra text, e.g. "TBA" or why an action is unavailable. */
    note?: string;
    icon: IconName;
    /** Extra words the filter also matches. */
    keywords: string;
    disabled: boolean;
    run: () => void;
  };

  const base = 'command-palette';

  let open = $state(false);
  let query = $state('');
  let active = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();
  /** Where focus was before the palette opened. Restored on close. Not reactive on purpose. */
  let returnTo: HTMLElement | null = null;

  const reachable = $derived(daemon.status?.reachable === true);
  const paused = $derived(daemon.status?.paused_until != null);
  const unavailable = $derived(daemon.status?.problem ? 'Cannot read the tracker' : 'Tracker not running');

  async function pauseFor(d: PauseDuration, confirm: string) {
    if (await daemon.pause(d)) toast.ok(confirm);
  }

  async function resumeTracking() {
    if (await daemon.resume()) toast.ok('Tracking resumed');
  }

  const items = $derived.by<Item[]>(() => {
    const pages: Item[] = NAV.map((n) => ({
      id: `page-${n.id}`,
      kind: 'Page',
      label: n.label,
      note: n.note,
      icon: n.icon,
      keywords: n.id,
      disabled: false,
      run: () => {
        void goto(n.href);
      }
    }));

    const actions: Item[] = [
      {
        id: 'pause-30',
        kind: 'Action',
        label: 'Pause for 30 minutes',
        note: reachable ? undefined : unavailable,
        icon: 'pause',
        keywords: 'pause stop half hour 30 min',
        disabled: !reachable || daemon.busy,
        run: () => void pauseFor('half_hour', 'Tracking paused for 30 minutes')
      },
      {
        id: 'pause-60',
        kind: 'Action',
        label: 'Pause for 1 hour',
        note: reachable ? undefined : unavailable,
        icon: 'pause',
        keywords: 'pause stop hour 60 min',
        disabled: !reachable || daemon.busy,
        run: () => void pauseFor('hour', 'Tracking paused for 1 hour')
      },
      {
        id: 'pause-tomorrow',
        kind: 'Action',
        label: 'Pause until tomorrow',
        note: reachable ? undefined : unavailable,
        icon: 'pause',
        keywords: 'pause stop until tomorrow day',
        disabled: !reachable || daemon.busy,
        run: () => void pauseFor('tomorrow', 'Tracking paused until tomorrow')
      },
      {
        id: 'resume',
        kind: 'Action',
        label: 'Resume tracking',
        note: !reachable ? unavailable : paused ? undefined : 'Not paused',
        icon: 'play',
        keywords: 'resume unpause start continue',
        disabled: !reachable || !paused || daemon.busy,
        run: () => void resumeTracking()
      },
      {
        id: 'open-settings',
        kind: 'Action',
        label: 'Open settings',
        icon: 'settings',
        keywords: 'settings preferences options',
        disabled: false,
        run: () => {
          void goto('/settings');
        }
      }
    ];

    return [...pages, ...actions];
  });

  /**
   * Subsequence match: every character of the query appears in order. Runs of consecutive characters and matches
   * at the start of a word score higher. Returns null when the query does not match.
   */
  function fuzzyScore(q: string, text: string): number | null {
    if (!q) return 0;
    const t = text.toLowerCase();
    let score = 0;
    let from = 0;
    let prev = -2;
    for (const ch of q) {
      const at = t.indexOf(ch, from);
      if (at === -1) return null;
      const wordStart = at === 0 || /[\s&/\-(]/.test(t[at - 1]);
      score += 1;
      if (at === prev + 1) score += 4;
      if (wordStart) score += 3;
      score -= Math.min(at - from, 4) * 0.2;
      prev = at;
      from = at + 1;
    }
    if (t.startsWith(q)) score += 10;
    return score;
  }

  const results = $derived.by<Item[]>(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    const scored: { item: Item; score: number }[] = [];
    for (const item of items) {
      const s = fuzzyScore(q, `${item.label} ${item.keywords}`);
      if (s !== null) scored.push({ item, score: s });
    }
    scored.sort((a, b) => b.score - a.score);
    return scored.map((s) => s.item);
  });

  const activeIndex = $derived(results.length ? Math.min(active, results.length - 1) : -1);
  const optionId = (i: number) => `${base}-opt-${i}`;
  const activeId = $derived(activeIndex >= 0 ? optionId(activeIndex) : undefined);
  const countText = $derived(
    results.length === 0 ? 'No matches' : `${results.length} ${results.length === 1 ? 'result' : 'results'}`
  );

  // Keep the highlighted row on screen while moving with the arrow keys.
  $effect(() => {
    if (!open || activeIndex < 0) return;
    document.getElementById(optionId(activeIndex))?.scrollIntoView({ block: 'nearest' });
  });

  async function openPalette() {
    if (open) {
      close();
      return;
    }
    const current = document.activeElement;
    returnTo = current instanceof HTMLElement && current !== document.body ? current : null;
    query = '';
    active = 0;
    open = true;
    await tick();
    inputEl?.focus();
  }

  function close() {
    if (!open) return;
    open = false;
    const el = returnTo;
    returnTo = null;
    if (el && el.isConnected) el.focus({ preventScroll: true });
  }

  function run(item: Item) {
    if (item.disabled) return;
    close();
    item.run();
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (!isPaletteShortcut(e)) return;
    e.preventDefault();
    void openPalette();
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    switch (e.key) {
      case 'Escape':
        e.preventDefault();
        close();
        break;
      case 'Tab':
        // Focus trap: the input is the only tab stop inside the palette, so Tab stays on it.
        e.preventDefault();
        inputEl?.focus();
        break;
      case 'ArrowDown':
        if (results.length === 0) return;
        e.preventDefault();
        active = (activeIndex + 1) % results.length;
        break;
      case 'ArrowUp':
        if (results.length === 0) return;
        e.preventDefault();
        active = (activeIndex - 1 + results.length) % results.length;
        break;
      case 'Enter': {
        const item = results[activeIndex];
        if (!item) return;
        e.preventDefault();
        run(item);
        break;
      }
    }
  }

  function onScrim(e: MouseEvent) {
    if (e.target === e.currentTarget) close();
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={onScrim}>
    <div class="palette" role="dialog" tabindex="-1" aria-modal="true" aria-labelledby="{base}-title" onkeydown={onKeydown}>
      <h2 id="{base}-title" class="sr-only">Jump to a page or run an action</h2>

      <div class="field">
        <input
          bind:this={inputEl}
          bind:value={query}
          oninput={() => (active = 0)}
          type="text"
          role="combobox"
          aria-expanded="true"
          aria-controls="{base}-list"
          aria-autocomplete="list"
          aria-activedescendant={activeId}
          aria-label="Search pages and actions"
          placeholder="Go to a page or run an action"
          autocomplete="off"
          spellcheck="false"
        />
      </div>

      <ul id="{base}-list" class="list" role="listbox" aria-label="Pages and actions">
        {#each results as item, i (item.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li
            id={optionId(i)}
            role="option"
            tabindex="-1"
            aria-selected={i === activeIndex}
            aria-disabled={item.disabled ? 'true' : undefined}
            onpointermove={() => (active = i)}
            onmousedown={(e) => e.preventDefault()}
            onclick={() => run(item)}
          >
            <Icon name={item.icon} size={16} />
            <span class="name">{item.label}</span>
            <span class="side">
              {#if item.note}<span class="note">{item.note}</span>{/if}
              <span class="kind">{item.kind}</span>
            </span>
          </li>
        {/each}
      </ul>

      {#if results.length === 0}
        <p class="empty">No page or action matches “{query.trim()}”.</p>
      {/if}

      <p class="sr-only" role="status">{countText}</p>

      <p class="foot">
        <span><kbd>↑</kbd> <kbd>↓</kbd> move</span>
        <span><kbd>Enter</kbd> choose</span>
        <span><kbd>Esc</kbd> close</span>
      </p>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: var(--z-dialog);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 12vh 16px 16px;
    background: var(--scrim);
    animation: fade-in var(--m-pop) var(--ease);
  }
  .palette {
    width: min(560px, 100%);
    max-height: 70vh;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    color: var(--ink);
    border: 2px solid var(--ink);
    box-shadow: 9px 9px 0 var(--accent);
    overflow: hidden;
    animation: pop-in var(--m-pop) var(--ease);
    transform-origin: top center;
  }
  .field {
    padding: var(--s-3) var(--s-4);
    border-bottom: 1px solid var(--line);
  }
  input {
    width: 100%;
    height: 36px;
    padding: 0;
    background: transparent;
    border: 0;
    color: var(--ink);
    font: inherit;
    font-size: 16px;
  }
  /* The input always has focus while the palette is open, so the rule under it says so instead of a ring. */
  input:focus-visible {
    outline: none;
  }
  .field:focus-within {
    border-bottom: 2px solid var(--accent);
  }
  input::placeholder {
    color: var(--muted);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: var(--s-2);
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .list li {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--s-3);
    height: 38px;
    padding: 0 var(--s-3);
    border-radius: var(--r-control);
    color: var(--muted);
    font-size: var(--text-md);
    cursor: pointer;
  }
  .list li[aria-selected='true'] {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 700;
  }
  .list li[aria-selected='true'] :is(.note, .kind, .side) {
    color: var(--accent-ink);
  }
  .list li[aria-disabled='true'] {
    opacity: 0.55;
    cursor: default;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .side {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    white-space: nowrap;
  }
  .note,
  .kind {
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .empty {
    padding: var(--s-4);
    color: var(--muted);
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-4);
    margin: 0;
    padding: var(--s-2) var(--s-4);
    border-top: 1px solid var(--line);
    font-size: var(--text-xs);
    color: var(--muted);
  }
  kbd {
    font-family: var(--mono);
    font-size: var(--text-xs);
    padding: 1px 5px;
    background: var(--raised);
    color: var(--ink);
  }
  @media (forced-colors: active) {
    .palette {
      border-color: CanvasText;
    }
    .field:focus-within {
      border-bottom-color: Highlight;
    }
    .list li[aria-selected='true'] {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
    .list li[aria-disabled='true'] {
      color: GrayText;
    }
  }
</style>
