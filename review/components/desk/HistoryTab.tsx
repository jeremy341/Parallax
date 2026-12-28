// What happened to this submission, newest first.
import { stamp } from "@/lib/desk/time";
import { who } from "@/lib/format";
import type { Workspace } from "@/lib/types";
import { Words } from "./parts";

export function HistoryTab({ w, names }: { w: Workspace; names?: Record<string, string> }) {
  return (
    <ul className="dk-rows">
      {[...w.history].reverse().map((h, i) => (
        <li key={i} className="py-2">
          <p><strong>{h.text}</strong> <span className="hc-muted">{who(h.by, names)} · {stamp(h.at_ms)} UTC</span></p>
          {h.detail && <Words>{h.detail}</Words>}
        </li>
      ))}
    </ul>
  );
}
