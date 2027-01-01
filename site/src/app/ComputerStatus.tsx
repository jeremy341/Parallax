// "Is my time being counted?": what the server found wrong, with what to do, and when each tool was last heard from.
import { useLoad } from "./api";
import { ago } from "./format";
import { sampleStatus } from "./sample";
import { Widget } from "./ui/Widget";

export interface Heard { name: string; last_heard: number | null }
export interface Status {
  now: number;
  computers: { id: number; name: string; agents: Heard[]; editors: Heard[] }[];
  editor_plugins: Heard[];
  findings: { kind: string; computer_id: number | null; what: string; fix: string }[];
}

export const useStatus = () => useLoad<Status>("/api/app/computers/status", sampleStatus);

export function ComputerStatus() {
  const load = useStatus();
  if (load.state === "error") return <Widget title="Is my time being counted?"><p className="ui-caption" role="alert">Couldn't check. Try reloading the page.</p></Widget>;
  if (load.state !== "ready") return null;
  const { now, computers, editor_plugins, findings } = load.data;
  const heard = (list: Heard[]) => list.map((h) => `${h.name} ${ago(h.last_heard === null ? null : now - h.last_heard)}`).join(", ");
  const rows = [
    ...computers.map((c) => ({ key: String(c.id), name: c.name, list: [...c.agents, ...c.editors] })),
    { key: "plugins", name: "Editor plugins", list: editor_plugins },
  ].filter((r) => r.list.length > 0);
  return (
    <Widget title="Is my time being counted?">
      <div className="grid min-w-0 gap-3">
        {findings.length === 0 ? <p>Nothing looks wrong.</p> : (
          <ul className="grid gap-3">
            {findings.map((f) => (
              <li key={`${f.kind}-${f.computer_id}-${f.what}`}>
                <p className="font-semibold">{f.what}</p>
                <p className="text-dim">{f.fix}</p>
              </li>
            ))}
          </ul>
        )}
        {rows.length > 0 && (
          <div className="grid gap-1 text-sm">
            <p className="ui-label">Last heard from</p>
            {rows.map((r) => <p key={r.key} className="break-words"><span className="font-semibold">{r.name}:</span> {heard(r.list)}</p>)}
          </div>
        )}
        <p className="ui-caption">Still missing time? Run <code>parallax doctor</code> on that computer.</p>
      </div>
    </Widget>
  );
}
