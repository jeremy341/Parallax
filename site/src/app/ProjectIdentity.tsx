import { createContext, useContext } from "react";

/** Owner-entered labels never replace opaque IDs in links, filters or evidence. */
export const ProjectLabels = createContext<Record<string, string>>({});

export function projectLabel(id: string, labels: Record<string, string> = {}): string {
  if (!id) return "No project";
  if (labels[id]) return labels[id];
  return /^project:v1:[0-9a-f]{64}$/.test(id) ? `Project ${id.slice(11, 23)}` : id;
}

export function useProjectLabel() {
  const labels = useContext(ProjectLabels);
  return (id: string) => projectLabel(id, labels);
}
