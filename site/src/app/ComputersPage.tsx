// Connected computers, with account-authorized rename and revoke controls.
// The dashboard has its own list: what a computer can't report is a plain row here, not a warning notice.
import { Gate, Shell } from "./Shell";
import { isDemo, refreshData, useDashboard, useMe } from "./api";
import { useState } from "react";
import { postForm } from "./http";
import { Button } from "./ui/Button";
import { ago, osName } from "./format";
import { isBlind } from "./pieces";
import type { Device } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

function Computers({ devices, csrf }: { devices: Device[]; csrf?: string }) {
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
          {csrf && !isDemo() && <DeviceControls device={d} csrf={csrf} />}
        </li>
      ))}
    </ul>
  );
}

function DeviceControls({ device, csrf }: { device: Device; csrf: string }) {
  const [name, setName] = useState(device.name);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const save = async (revoke: boolean) => {
    if (revoke && !confirm) return;
    setBusy(true); setError(""); setStatus("");
    try {
      await postForm(revoke ? "/settings/devices/revoke" : "/settings/devices/rename", csrf, { device_id: String(device.id), name: name.trim() });
      setStatus(revoke ? "Computer disconnected." : "Name saved.");
      setConfirm(false); refreshData();
    } catch (e) { setError(e instanceof Error ? e.message : "Could not update this computer."); }
    finally { setBusy(false); }
  };
  return <div className="mt-4 grid gap-3 border-t border-line pt-3">
    <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => { e.preventDefault(); void save(false); }}>
      <label className="grid flex-1 gap-1 text-sm">Computer name<input className="ui-control w-full !rounded-xl !px-3" value={name} maxLength={64} required onChange={(e) => setName(e.target.value)} /></label>
      <Button type="submit" disabled={busy || !name.trim() || name.trim() === device.name}>Rename</Button>
    </form>
    <label className="flex items-start gap-2 text-sm text-dim"><input className="mt-1" type="checkbox" checked={confirm} onChange={(e) => setConfirm(e.target.checked)} />Disconnect this computer and stop its future uploads.</label>
    <Button className="w-fit" disabled={busy || !confirm} onClick={() => void save(true)}>Disconnect</Button>
    {status && <p role="status" className="text-sm">{status}</p>}{error && <p role="alert" className="text-sm">{error}</p>}
  </div>;
}

export default function ComputersPage() {
  const load = useDashboard();
  const me = useMe();
  return (
    <Shell>
      <Gate load={load}>
        {(data) => (
          <div className="grid w-full max-w-[760px] gap-3">
            <h1 className="ui-page-title">Your computers</h1>
            <Widget title="Connected" meta="Disconnecting stops future uploads. Previously recorded activity follows your retention settings.">
              <Computers devices={data.devices} csrf={me.state === "ready" ? me.data.csrf : undefined} />
            </Widget>
          </div>
        )}
      </Gate>
    </Shell>
  );
}
