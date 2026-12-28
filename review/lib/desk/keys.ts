// What the desk's keys press, and which clicks would leave a submission.

/** Ctrl+Enter only ever approves, or confirms on a second look. Never a ban, never an overturn. */
export const verdictSelector = (shift: boolean) => (shift ? '[data-verdict="changes"]' : '[data-verdict="approved"], [data-verdict="confirm"]');

/** A plain click that would take this tab to another page. New tabs and downloads leave the page where it is. */
export function leaves(
  click: { button: number; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean },
  link: { getAttribute(name: string): string | null; hasAttribute(name: string): boolean },
) {
  const href = link.getAttribute("href");
  if (!href || href.startsWith("#") || link.getAttribute("target") === "_blank" || link.hasAttribute("download")) return false;
  return click.button === 0 && !click.ctrlKey && !click.metaKey && !click.shiftKey && !click.altKey;
}
