// Chart motion. The look of each movement is in charts.css; this decides when it happens and how long it is spread.
import { prefersReducedMotion } from 'svelte/motion';
import { fade } from 'svelte/transition';

/** From the first mark starting to grow until the last one starts, however many marks there are. */
const SPREAD_MS = 120;
/** Longer than the spread and one growth together (charts.css), with room for a slow first frame. */
const INTRO_MS = 800;

/** When mark `i` of `n` starts to grow, as a CSS time for `--d`. */
export const stagger = (i: number, n: number) => `${n > 1 ? Math.round((i * SPREAD_MS) / (n - 1)) : 0}ms`;

/**
 * Put on the element that is created together with a chart's marks: `{@attach intro}`. The marks inside it grow once.
 * The attribute is then taken away, so new data, a filter or a redraw never replays the entrance.
 */
export function intro(node: Element) {
	node.setAttribute('data-intro', '');
	const timer = setTimeout(() => node.removeAttribute('data-intro'), INTRO_MS);
	return () => clearTimeout(timer);
}

/** Tooltips and cursors fade in and out (the --m-in token). Instant under reduced motion. */
export const softFade = (node: Element) => fade(node, { duration: prefersReducedMotion.current ? 0 : 150 });
