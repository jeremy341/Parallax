// What the window in front was for (GET /api/app/windows): finer labels for counted time. It changes no total, and
// nothing is shown where nothing is known.
import { isDemo, useLoad } from "./api";
import { duration } from "./format";
import { sampleWindows } from "./sample";
import type { WindowDays, WindowKindId } from "./types";
import { SeriesList } from "./ui/calm";

const NAMES: Record<WindowKindId, string> = {
  video: "Video",
  social: "Social",
  game: "Game",
  chat: "Chat",
  debugging: "Debugging",
  code_review: "Code review",
  deploying: "Deploying",
  planning: "Planning",
  design: "Design",
  meeting: "Meetings",
  mail: "Mail",
};
const nameOf = (id: string) => (Object.hasOwn(NAMES, id) ? NAMES[id as WindowKindId] : "Other");

/** `from` and `to` are days, both included. Nothing is returned while loading, or from a server without the route. */
export function useWindowDays(from: string, to: string, project?: string): WindowDays | undefined {
  const query = `from=${from}&to=${to}${project ? `&project=${encodeURIComponent(project)}` : ""}`;
  const load = useLoad<WindowDays>(`/api/app/windows?${query}`, () => sampleWindows(isDemo() ? new URLSearchParams(window.location.search).get("demo") : null), from !== "");
  // An empty `from` asks for nothing, also after it asked before.
  return from !== "" && load.state === "ready" ? load.data : undefined;
}

/** The finer kinds of work, under a list of the usual ones. */
export function WindowLabels({ days, title = "Within that, by the window in front" }: { days: WindowDays | undefined; title?: string }) {
  if (!days?.labels.length) return null;
  const rows = [...days.labels].sort((a, b) => b.seconds - a.seconds).map((l) => ({ key: l.id, label: nameOf(l.id), value: l.seconds }));
  return (
    <div className="window-part">
      <p className="ui-caption">{title}</p>
      <SeriesList rows={rows} empty="" />
    </div>
  );
}
