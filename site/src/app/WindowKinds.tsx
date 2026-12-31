// What the window in front was for (GET /api/app/windows): finer labels for counted time, and a hint about time that had
// a video, social, game or chat window in front. It changes no total, and nothing is shown where nothing is known.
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

/** A hint for the person, never a judgement. `whose` names the time: "today's" or "this day's". */
export function FocusHint({ days, whose }: { days: WindowDays | undefined; whose: string }) {
  if (!days?.ever || days.counted_s <= 0) return null;
  if (days.known_s <= 0) {
    return <p className="window-part ui-caption">Window kinds aren’t known for {whose} counted time: the setting was off, or nothing on its lists was in front.</p>;
  }
  const total = days.hint.reduce((sum, h) => sum + h.seconds, 0);
  if (total < 60) return null;
  return (
    <div className="window-part">
      <p>{duration(total)} of {whose} counted time had a video, social, game or chat window in front. A video can be a tutorial, and a chat can be about the work.</p>
      <p className="ui-caption">{days.hint.map((h) => `${nameOf(h.id)} ${duration(h.seconds)}`).join(" · ")}. Only windows of a known kind are included.</p>
    </div>
  );
}
