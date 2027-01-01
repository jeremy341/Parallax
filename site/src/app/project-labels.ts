// A project's tags. The owner sets them to group projects; they never change counted time.

export interface Labels { tags?: string[] }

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
