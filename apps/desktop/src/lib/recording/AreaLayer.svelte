<script lang="ts">
  import type { Area, Mask } from './types';
  import { areaBetween, nudge } from './words';

  /** Lies exactly on the picture: shows the covered areas, and while `area` is set, lets the user draw one. */
  let { size, masks, area = $bindable(), onconfirm }: { size: { width: number; height: number }; masks: Mask[]; area: Area | null; onconfirm: () => void } = $props();

  let layer: HTMLElement | undefined = $state();
  let handle: HTMLElement | undefined = $state();
  let from: { x: number; y: number } | null = null;

  const place = (a: Area) =>
    `left: ${(a.x / size.width) * 100}%; top: ${(a.y / size.height) * 100}%; width: ${(a.width / size.width) * 100}%; height: ${(a.height / size.height) * 100}%`;

  function point(e: PointerEvent) {
    const box = layer!.getBoundingClientRect();
    return { x: ((e.clientX - box.left) / box.width) * size.width, y: ((e.clientY - box.top) / box.height) * size.height };
  }

  function down(e: PointerEvent) {
    if (!area || e.button !== 0) return;
    from = point(e);
    layer!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }

  function move(e: PointerEvent) {
    if (!from) return;
    const drawn = areaBetween(from, point(e), size);
    // A click is not a drawing.
    if (drawn.width > 4 && drawn.height > 4) area = drawn;
  }

  function up() {
    if (from) handle?.focus();
    from = null;
  }

  function key(e: KeyboardEvent) {
    if (!area || !e.key.startsWith('Arrow')) return;
    e.preventDefault();
    area = nudge(area, e.key, e.shiftKey, size);
  }

  $effect(() => handle?.focus({ preventScroll: true }));
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="layer" class:drawing={area} bind:this={layer} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
  {#each masks as m, i (i)}<span class="mask" style={place(m)}></span>{/each}
  {#if area}
    <button
      type="button"
      bind:this={handle}
      style={place(area)}
      aria-label="Area to cover, {area.width} by {area.height} pixels at {area.x}, {area.y}. Arrow keys move it, Shift and an arrow key change its size, Enter covers it."
      onkeydown={key}
      onclick={(e) => {
        // From the keyboard only: the end of a drag is a click too.
        if (e.detail === 0) onconfirm();
      }}
    ></button>
  {/if}
</div>

<style>
  .layer {
    position: absolute;
    inset: 0;
  }
  .drawing {
    cursor: crosshair;
    touch-action: none;
  }
  .mask,
  button {
    position: absolute;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: rgb(17 17 17 / 0.62);
    outline: 1px solid #fff;
  }
  button {
    cursor: inherit;
    outline: 2px solid var(--accent);
    outline-offset: 0;
  }
  button:focus-visible {
    outline-width: 3px;
  }
</style>
