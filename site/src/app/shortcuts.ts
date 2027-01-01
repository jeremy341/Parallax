// Which key does what on the dashboard. Pure, so the rules can be tested without a browser.
// Ctrl/Cmd+1..9 belong to the browser's tabs, so pages are "G, then a letter".

export const PAGE_KEYS = [
  ["t", "today", "Today"],
  ["w", "week", "Week"],
  ["r", "trends", "Trends"],
  ["h", "habits", "Habits"],
  ["l", "tools", "Languages & tools"],
  ["m", "prompts", "Prompts"],
  ["a", "ai", "AI usage"],
  ["p", "projects", "Projects"],
  ["c", "computers", "Computers"],
  ["b", "leaderboard", "Leaderboard"],
  ["s", "settings", "Settings"],
] as const;
export type PageKeyTarget = (typeof PAGE_KEYS)[number][1];

export interface Pressed {
  key: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
  repeat?: boolean;
  isComposing?: boolean;
}

export type Shortcut = { do: "palette" } | { do: "help" } | { do: "wait" } | { do: "go"; page: PageKeyTarget };

export const WAIT_MS = 1500;

/**
 * What a key press means. `typing`: focus is in a field or a dialog, where nothing is a shortcut. `waiting`: G was
 * just pressed. `letters`: the single-key shortcuts are on; Ctrl/Cmd+K is not one of them.
 */
export function shortcutFor(e: Pressed, { typing, waiting, letters }: { typing: boolean; waiting: boolean; letters: boolean }): Shortcut | null {
  if (typing || e.isComposing || e.repeat || e.altKey) return null;
  const key = e.key.toLowerCase();
  if (e.ctrlKey || e.metaKey) return key === "k" && !e.shiftKey ? { do: "palette" } : null;
  if (!letters) return null;
  if (e.key === "?") return { do: "help" };
  if (e.shiftKey) return null;
  if (waiting) {
    const found = PAGE_KEYS.find(([letter]) => letter === key);
    return found ? { do: "go", page: found[1] } : null;
  }
  return key === "g" ? { do: "wait" } : null;
}

/** Every typed word appears somewhere in the text. */
export const matches = (query: string, text: string) => {
  const within = text.toLowerCase();
  return query.toLowerCase().split(/\s+/).every((word) => within.includes(word));
};
