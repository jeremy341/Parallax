// The computers that report to this account. Read-only: renaming and removing them are not built yet.
// The dashboard has its own list: what a computer can't report is a plain row here, not a warning notice.
import { Gate, Shell } from "./Shell";
import { useDashboard } from "./api";
import { ago, osName } from "./format";
import { isBlind } from "./pieces";
import type { Device } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

function Computers({ devices }: { devices: Device[] }) {
  if (!devices.length) return <EmptyState title="No computers are connected yet" />;
  return (
    <ul className="grid gap-3">
      {devices.map((d) => (
        <li key={d.id} className="min-w-0 rounded-(--r-card) bg-(--f-control) p-4">
          <p className="ui-label break-words">{d.name}</p>
          <dl className="mt-2 grid grid-cols-[minmax(0,auto)_minmax(0,1fr)] gap-x-4 gap-y-1">
            <dt className="text-dim">System</dt>
            <dd>
              {osName(d.os)}
              {d.version && `, version ${d.version}`}
            </dd>
            <dt className="text-dim">Status</dt>
            <dd>{d.online ? "Online" : d.last_seen_s_ago === null ? "Never seen" : `Last seen ${ago(d.last_seen_s_ago)}`}</dd>
            <dt className="text-dim">Events</dt>
            <dd className="tabular-nums">{d.events.toLocaleString("en-US")}</dd>
            <dt className="text-dim">Windows and input</dt>
            <dd>{isBlind(d) ? "Not both reported, so some time may be missing" : "Both reported"}</dd>
          </dl>
        </li>
      ))}
    </ul>
  );
}

export default function ComputersPage() {
  const load = useDashboard();
  return (
    <Shell>
      <Gate load={load}>
        {(data) => (
          <div className="grid w-full max-w-[760px] gap-3">
            <h1 className="ui-page-title">Your computers</h1>
            <Widget title="Connected" meta="Renaming and removing a computer are not built yet.">
              <Computers devices={data.devices} />
            </Widget>
          </div>
        )}
      </Gate>
    </Shell>
  );
}
