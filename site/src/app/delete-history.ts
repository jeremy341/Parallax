// What "Delete history" asks the server, and how its preview reads. Deleting is for good.
import { duration } from "./format.ts";

export interface DeletePreview {
  from?: string; to?: string; project?: string;
  counted_s: number; agent_s: number; days: number; events: number; commits: number; heartbeats: number;
  records_kept: number;
  /** What the person has to type: "delete" for days, the project's name for a project. */
  confirm: string;
}

export type Choice = { from: string; to: string } | { project: string };

export const previewPath = (choice: Choice) => `/api/app/history/preview?${new URLSearchParams({ ...choice })}`;

const many = (n: number, one: string) => `${n.toLocaleString("en-US")} ${one}${n === 1 ? "" : "s"}`;

/** What goes, in one line; empty when there is nothing there. */
export function whatGoes(p: DeletePreview): string {
  const parts = [
    p.counted_s > 0 && `${duration(p.counted_s)} counted on ${many(p.days, "day")}`,
    p.agent_s > 0 && `${duration(p.agent_s)} of agent runtime`,
    p.commits > 0 && many(p.commits, "commit"),
  ].filter(Boolean);
  if (parts.length) return parts.join(", ");
  return p.events + p.heartbeats > 0 ? "Recorded activity with no counted time" : "";
}
