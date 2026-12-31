import type { ClassId } from "./types";

/** 0 → "0m", 59 → "<1m", 3700 → "1h 1m". */
export function duration(seconds: number): string {
  if (seconds <= 0) return "0m";
  if (seconds < 60) return "<1m";
  const minutes = Math.floor(seconds / 60);
  const h = Math.floor(minutes / 60);
  return h ? `${h}h ${minutes % 60}m` : `${minutes}m`;
}

const OS: Record<string, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };
export const osName = (os: string) => Object.hasOwn(OS, os) ? OS[os] : os;

export function ago(secondsAgo: number | null): string {
  if (secondsAgo === null) return "not yet";
  if (secondsAgo < 90) return "just now";
  if (secondsAgo < 3600) return `${Math.floor(secondsAgo / 60)} min ago`;
  if (secondsAgo < 86400) return `${Math.floor(secondsAgo / 3600)} h ago`;
  return `${Math.floor(secondsAgo / 86400)} d ago`;
}

/** "2026-11-26" → "Nov 26". Parsed as a calendar date, so the viewer's timezone cannot shift it. */
export function shortDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString("en-US", { month: "short", day: "numeric" });
}

export const unixDate = (ts: number) => new Date(ts * 1000).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" });

/** One colour per meaning, used everywhere under /app. */
export const COLOURS = { you: "var(--you)", agent: "var(--agent)", counted: "var(--counted)" } as const;

/** The kinds of counted time. They share the counted colour. `note` says what the kind means, not why one
    particular stretch was counted: the server sends no per-stretch evidence. */
const kind = (label: string, note: string) => ({ label, note, color: COLOURS.counted });
export const CLASSES: Record<ClassId, { label: string; color: string; note: string }> = {
  interaction: kind("Observed interaction", "Observed keyboard or pointer input in an agent window or another foreground surface linked to the project."),
  docs: kind("Documentation", "Observed interaction in a recognized documentation window."),
  typing: kind("Writing prompts", "Estimated from the prompt's word count at an assumed 35 words a minute."),
  reading: kind("Reading replies", "Estimated for what the agent showed you, at an assumed 230 words a minute, while you were there or before you answered."),
  editing: kind("Editing", "There was evidence that you edited files yourself."),
  testing: kind("Testing", "Time in a testing window."),
  terminal: kind("Terminal", "Time in a terminal window."),
  bridge: kind("Short gaps", "Counted under older rules: a gap joined between two moments in one project."),
  trip: kind("Short trips", "A short visit to another window between two counted moments in one project."),
  other: kind("Other", "Counted by the rule."),
};

/** API responses can contain kinds added by a newer server than the client. */
export function countedClassDisplay(id: string) {
  return Object.hasOwn(CLASSES, id) ? CLASSES[id as ClassId] : CLASSES.other;
}

/** Keep counted spans from newer servers visible in the generic counted lane. */
export function countedClassId(id: string): ClassId {
  return Object.hasOwn(CLASSES, id) ? id as ClassId : "other";
}
