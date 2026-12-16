/**
 * Keyboard shortcuts for the app window. Written once here so the rule is not repeated in components.
 *
 * "Primary" means Ctrl on Windows and Linux, Cmd on macOS. Shift or Alt on top of it is a different shortcut,
 * so those never match. IME composition (typing a character with an input method) never matches.
 */

export function isPrimaryChord(e: KeyboardEvent, key: string): boolean {
  if (e.isComposing) return false;
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return false;
  return e.key.toLowerCase() === key;
}

/** Ctrl/Cmd+K opens the command palette (CommandPalette.svelte). */
export function isPaletteShortcut(e: KeyboardEvent): boolean {
  return isPrimaryChord(e, 'k');
}

/** Ctrl/Cmd+1..9 opens the page at that place in the sidebar. Returns its index, or null. */
export function pageShortcut(e: KeyboardEvent): number | null {
  if (e.isComposing || !(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return null;
  return /^[1-9]$/.test(e.key) ? Number(e.key) - 1 : null;
}
