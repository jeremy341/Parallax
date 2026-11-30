import { useRef, useState } from "react";
import { Gate, Shell } from "./Shell";
import { isDemo, useDashboard, useLocation, useMe } from "./api";
import { ago, osName } from "./format";
import { isBlind } from "./pieces";
import type { Device } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";
import { buttonClass } from "./ui/Button";

function Computers({ devices, csrf, demo }: { devices: Device[]; csrf: string; demo: boolean }) {
  const [unlinked, setUnlinked] = useState<Set<number>>(() => new Set());
  const [pending, setPending] = useState<Set<number>>(() => new Set());
  const [errors, setErrors] = useState<Record<number, string>>({});
  const inFlight = useRef(new Set<number>());
  const visibleDevices = devices.filter((device) => !unlinked.has(device.id));

  async function unlink(device: Device) {
    if (inFlight.current.has(device.id) || unlinked.has(device.id)) return;
    const confirmed = window.confirm(`Unlink “${device.name}”? This computer will stop sending future activity. Past activity will be kept.`);
    if (!confirmed) return;

    inFlight.current.add(device.id);
    setPending((current) => new Set(current).add(device.id));
    setErrors((current) => {
      const next = { ...current };
      delete next[device.id];
      return next;
    });
    try {
      const body = new URLSearchParams({ csrf, device_id: String(device.id) });
      const response = await fetch("/api/app/devices/unlink", {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded" },
        credentials: "same-origin",
        redirect: "error",
        body,
      });
      if (response.status === 204) {
        setUnlinked((current) => new Set(current).add(device.id));
      } else if (response.status === 401) {
        throw new Error("Your session has expired. Sign in again, then retry.");
      } else if (response.status === 403) {
        throw new Error("The request could not be verified. Refresh the page, then retry.");
      } else if (response.status === 404) {
        throw new Error("This computer is no longer linked to your account. Refresh the page.");
      } else {
        throw new Error(`Could not unlink this computer (server response ${response.status}).`);
      }
    } catch (error) {
      setErrors((current) => ({
        ...current,
        [device.id]: error instanceof Error && !(error instanceof TypeError) ? error.message : "Could not reach the server. Check your connection and retry.",
      }));
    } finally {
      inFlight.current.delete(device.id);
      setPending((current) => {
        const next = new Set(current);
        next.delete(device.id);
        return next;
      });
    }
  }

  if (!visibleDevices.length) return <EmptyState title="No computers are connected yet" />;
  return (
    <ul className="grid gap-3">
      {visibleDevices.map((d) => (
        <li key={d.id} className="min-w-0 rounded-(--r-card) bg-(--f-control) p-4">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <p className="ui-label break-words">{d.name}</p>
            <button
              type="button"
              className={buttonClass("quiet", "sm")}
              aria-label={`${pending.has(d.id) ? "Unlinking" : "Unlink"} ${d.name}`}
              disabled={demo || pending.has(d.id)}
              title={demo ? "Not available with sample data" : undefined}
              onClick={() => void unlink(d)}
            >
              {pending.has(d.id) ? "Unlinking…" : "Unlink"}
            </button>
          </div>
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
          {errors[d.id] && <p role="alert" className="mt-3 text-sm text-red-300">{errors[d.id]}</p>}
        </li>
      ))}
    </ul>
  );
}

export default function ComputersPage() {
  const load = useDashboard();
  const account = useMe();
  const demo = isDemo(useLocation());
  return (
    <Shell account={account}>
      <Gate load={load}>
        {(data) => (
          <Gate load={account}>
            {({ csrf }) => (
              <div className="grid w-full max-w-[760px] gap-3">
                <h1 className="ui-page-title">Your computers</h1>
                <Widget title="Connected" meta="Unlink a computer to stop future activity from being sent. Past activity is kept.">
                  <Computers devices={data.devices} csrf={csrf} demo={demo} />
                </Widget>
              </div>
            )}
          </Gate>
        )}
      </Gate>
    </Shell>
  );
}
