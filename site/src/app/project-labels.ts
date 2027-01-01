// A project's colour, description and tags. The owner sets them; they label time and never change it.

export const LABEL_COLOURS = ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"] as const;

export interface Labels { color?: string; description?: string; tags?: string[] }

/** The theme colour of a named colour; none for "" or a name this build doesn't know. */
export const labelColour = (color?: string) =>
  (LABEL_COLOURS as readonly string[]).includes(color ?? "") ? `var(--label-${color})` : undefined;

/** What was typed in the tags field. The server cleans it again and has the last word. */
export const parseTags = (text: string) =>
  [...new Set(text.split(",").map((t) => t.trim().toLowerCase()).filter(Boolean))];

/** Every tag on these projects, A to Z. */
export const tagsOf = (rows: readonly Labels[]) => [...new Set(rows.flatMap((r) => r.tags ?? []))].sort((a, b) => a.localeCompare(b));

/** All rows without a tag chosen, and otherwise those that carry it. */
export const withTag = <T extends Labels>(rows: readonly T[], tag: string) => (tag ? rows.filter((r) => r.tags?.includes(tag)) : [...rows]);

/** GET /api/app/projects/tags. A project with two tags counts under both. */
export interface TagTotals {
  total_s: number;
  untagged_s: number;
  tags: { tag: string; counted_s: number; projects: string[] }[];
}
