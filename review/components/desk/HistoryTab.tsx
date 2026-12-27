// What happened to this submission, newest first.
import { stamp } from "@/lib/desk/time";
import type { Workspace } from "@/lib/types";
import { Words } from "./parts";

export function HistoryTab({ w }: { w: Workspace }) {
  return (
    <ul className="dk-rows">
      {[...w.history].reverse().map((h, i) => (
        <li key={i} className="py-2">
          <p><strong>{h.text}</strong> <span className="hc-muted">{h.by} · {stamp(h.at_ms)} UTC</span></p>
          {h.detail && <Words>{h.detail}</Words>}
        </li>
      ))}
    </ul>
  );
}
