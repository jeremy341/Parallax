import type { Action } from 'svelte/action';

const CHOSEN = ':scope > [aria-selected="true"], :scope > [aria-checked="true"], :scope > [aria-pressed="true"]';

/**
 * Slides a selection indicator between the buttons of a tab list or segmented control. The chosen button is the
 * child with `aria-selected`, `aria-checked` or `aria-pressed` true. Its box is written to `--ind-x`, `--ind-y`,
 * `--ind-w` and `--ind-h` on the container, and CSS draws the indicator from them as `::before` (app.css). The
 * container needs `position: relative`. `data-ind` is `set` on first placement, which does not slide, then `live`.
 * Without it (nothing chosen, or the control is hidden) the component's own selected style shows instead.
 */
export const slideSelected: Action<HTMLElement> = (node) => {
  let frame = 0;

  function place() {
    const chosen = node.querySelector<HTMLElement>(CHOSEN);
    if (!chosen || chosen.offsetWidth === 0) {
      delete node.dataset.ind;
      return;
    }
    node.style.setProperty('--ind-x', `${chosen.offsetLeft}px`);
    node.style.setProperty('--ind-y', `${chosen.offsetTop}px`);
    node.style.setProperty('--ind-w', `${chosen.offsetWidth}px`);
    node.style.setProperty('--ind-h', `${chosen.offsetHeight}px`);
    if (node.dataset.ind) return;
    node.dataset.ind = 'set';
    cancelAnimationFrame(frame);
    // Two frames: the first one paints the indicator where it starts.
    frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        if (node.dataset.ind) node.dataset.ind = 'live';
      });
    });
  }

  // Widths change with fonts loading, counts arriving and the window narrowing.
  const sizes = new ResizeObserver(place);
  function watch() {
    sizes.disconnect();
    sizes.observe(node);
    for (const child of node.children) sizes.observe(child);
  }

  const changes = new MutationObserver((records) => {
    if (records.some((r) => r.type === 'childList' && r.target === node)) watch();
    place();
  });
  changes.observe(node, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ['aria-selected', 'aria-checked', 'aria-pressed']
  });
  watch();
  place();

  return {
    destroy() {
      cancelAnimationFrame(frame);
      sizes.disconnect();
      changes.disconnect();
    }
  };
};
