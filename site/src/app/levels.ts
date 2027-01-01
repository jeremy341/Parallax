// Levels and milestones (GET /api/app/levels) and focus stretches (GET /api/app/focus): their shapes and wording.
export interface Level { level: number; counted_s: number; level_from_s: number; next_level_s: number; reached_on: string | null }
export interface Milestone { id: string; kind: "hours" | "streak" | "commit" | "projects" | "languages"; target: number; value: number; reached_on: string | null }
export interface Levels { overall: Level; languages: (Level & { language: string })[]; milestones: Milestone[] }
export interface Focus {
  longest: { date: string; seconds: number; project: string }[];
  over_25_min: number;
  average_over_25_min_s: number | null;
}

/** 0 to 1 of the way from the level's start to the next one. */
export const levelProgress = (l: Level) => Math.max(0, Math.min(1, (l.counted_s - l.level_from_s) / (l.next_level_s - l.level_from_s)));

export function milestoneName({ kind, target }: Pick<Milestone, "kind" | "target">): string {
  if (kind === "hours") return target === 1 ? "First counted hour" : `${target.toLocaleString("en-US")} counted hours`;
  if (kind === "streak") return `${target} days in a row`;
  if (kind === "commit") return "First commit";
  if (kind === "projects") return `${target} projects with an hour or more`;
  return `${target} languages with an hour or more`;
}

/** How far an unreached milestone is. */
export function milestoneSoFar({ kind, target, value }: Pick<Milestone, "kind" | "target" | "value">): string {
  if (kind === "commit") return "Not yet";
  // Rounded down, so that it never reads as reached.
  return `${Math.min(Math.floor(value), target - 1)} of ${target}`;
}
