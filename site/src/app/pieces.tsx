// The list of computers: used by the dashboard, the computers page and the landing page's sample screen.
import { ago, osName } from "./format";
import type { Device } from "./types";

/** True when a computer cannot report which window is in front, or any input. */
export const isBlind = (d: Device) => !d.focus_backend || d.focus_backend === "none" || !d.idle_backend || d.idle_backend === "none";

export function DeviceList({ devices }: { devices: Device[] }) {
  if (!devices.length) {
    return <p className="text-[14px] text-dim">No computers are connected yet.</p>;
  }
  return (
    <ul className="grid gap-3">
      {devices.map((d) => {
        const blind = isBlind(d);
        return (
          <li key={d.id} className="rounded-[10px] bg-card-2 p-4">
            <p className="font-semibold break-words">{d.name}</p>
            <p className="mt-1 text-[13px] text-dim">
              {osName(d.os)}
              {d.version && `, version ${d.version}`}
            </p>
            <p className="mt-1 text-[13px] text-dim">
              {d.online ? "Online" : d.last_seen_s_ago === null ? "Never seen" : `last seen ${ago(d.last_seen_s_ago)}`}
              {" · "}
              {d.events.toLocaleString("en-US")} events
            </p>
            {blind && (
              <p className="mt-3 text-[13px] text-ink">
                Warning: this computer cannot report windows or input, so some time may be missing.
              </p>
            )}
          </li>
        );
      })}
    </ul>
  );
}
