import { useRef, useState } from "react";
import { Gate, Shell } from "./Shell";
import { Icon } from "./ui/icons";
import { isDemo, useDashboard, useLocation, useMe } from "./api";
import { withRequestTimeout } from "./request-timeout";
import { ago, osName } from "./format";
import type { Device } from "./types";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";
import { buttonClass } from "./ui/Button";

/** True when a computer cannot report which window is in front, or any input. */
const isBlind = (d: Device) => !d.focus_backend || d.focus_backend === "none" || !d.idle_backend || d.idle_backend === "none";

function OperatingSystemIcon({ os }: { os: string }) {
  if (os === "windows") return (
    <svg aria-hidden="true" className="size-7 text-dim" viewBox="0 0 24 24" fill="currentColor">
      <path d="M2.5 5.2 10.4 4v7.1H2.5V5.2Zm9.2-1.4L21.5 2v9.1h-9.8V3.8ZM2.5 12.7h7.9v7.2l-7.9-1.2v-6Zm9.2 0h9.8v9.1l-9.8-1.8v-7.3Z" />
    </svg>
  );
  if (os === "macos") return (
    <svg aria-hidden="true" className="size-7 text-dim" viewBox="0 0 24 24" fill="currentColor">
      <path d="M18.2 12.5c0-2.1 1.7-3.1 1.8-3.2-1-1.5-2.6-1.7-3.2-1.8-1.3-.1-2.5.8-3.2.8-.7 0-1.7-.8-2.8-.8-1.4 0-2.8.8-3.5 2.1-1.5 2.6-.4 6.6 1.1 8.8.7 1 1.5 2.1 2.6 2.1 1 0 1.4-.7 2.6-.7s1.6.7 2.6.7c1.1 0 1.8-.8 2.5-1.9 1.1-1.7 1.6-3.3 1.6-3.4-.1 0-2.1-.8-2.1-2.7ZM15.5 5.8c.6-.7.9-1.7.8-2.7-.9 0-2 .5-2.6 1.3-.6.7-.9 1.7-.8 2.6 1 .1 2.1-.5 2.6-1.2Z" />
    </svg>
  );
  if (os === "linux") return (
    <svg aria-hidden="true" className="size-7 text-dim" viewBox="0 0 24 24" fill="currentColor">
      <path d="M12 2.5c-3 0-4.3 2.1-4.3 4.8 0 1.4.3 2.5.9 3.5-1.7 1.1-3 2.9-3 5.3 0 2.2 1.3 3.5 3 3.5.8 0 1.4-.3 2-.8.4.6.8 1.1 1.4 1.1s1-.5 1.4-1.1c.6.5 1.2.8 2 .8 1.7 0 3-1.3 3-3.5 0-2.4-1.3-4.2-3-5.3.6-1 .9-2.1.9-3.5 0-2.7-1.3-4.8-4.3-4.8Zm-2 6.2a.9.9 0 1 1 0-1.8.9.9 0 0 1 0 1.8Zm4 0a.9.9 0 1 1 0-1.8.9.9 0 0 1 0 1.8Zm-2 2.5 1.7 1.3h-3.4l1.7-1.3Zm-5.6 5.2c0-1.1.4-2.1 1.2-2.8.4 1.3 1.2 2.2 2.1 2.8-.6.8-1.2 1.2-1.9 1.2-.8 0-1.4-.4-1.4-1.2Zm11.2 0c0 .8-.6 1.2-1.4 1.2-.7 0-1.3-.4-1.9-1.2.9-.6 1.7-1.5 2.1-2.8.8.7 1.2 1.7 1.2 2.8Z" />
    </svg>
  );
  return (
    <svg aria-hidden="true" className="size-7 text-dim" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <rect x="3" y="4" width="18" height="13" rx="2" /><path d="M8 21h8M12 17v4" />
    </svg>
  );
}

function ComputerCard({ device, name, csrf, demo, pending, error, onRename, onUnlink }: {
  device: Device;
  name: string;
  csrf: string;
  demo: boolean;
  pending: boolean;
  error?: string;
  onRename: (name: string) => void;
  onUnlink: (device: Device, name: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(name);
  const [saving, setSaving] = useState(false);
  const [renameError, setRenameError] = useState("");
  const [notice, setNotice] = useState("");
  const inFlight = useRef(false);
  const blind = isBlind(device);

  async function saveName() {
    const next = draft.trim();
    if (!next) {
      setRenameError("Give this computer a name.");
      return;
    }
    if (next === name) {
      setEditing(false);
      setRenameError("");
      return;
    }
    if (inFlight.current) return;

    inFlight.current = true;
    setSaving(true);
    setRenameError("");
    setNotice("");
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 12_000);
    try {
      const body = new URLSearchParams({ csrf, device_id: String(device.id), name: next });
      const response = await fetch("/settings/devices/rename", {
        method: "POST",
        headers: { Accept: "application/json" },
        credentials: "same-origin",
        cache: "no-store",
        redirect: "error",
        signal: controller.signal,
        body,
      });
      const isJson = response.headers.get("content-type")?.includes("application/json");
      const result = isJson ? await response.json() as { message?: string; error?: string } : undefined;
      if (!response.ok || !result) {
        const fallback = response.status === 401 ? "Your session expired. Sign in again and retry." :
          response.status === 403 ? "Couldn't verify this request. Refresh the page and try again." :
          response.status === 404 ? "This computer is no longer linked. Refresh the page." :
          "Couldn't rename this computer. Refresh the page and try again.";
        throw new Error(response.status < 500 && result?.error ? result.error : fallback);
      }
      onRename(next);
      setDraft(next);
      setEditing(false);
      setNotice(result.message || "Computer name updated.");
    } catch (reason) {
      setRenameError(reason instanceof Error && !(reason instanceof TypeError) ? reason.message : "Couldn't reach the server. Check your connection and retry.");
    } finally {
      window.clearTimeout(timer);
      inFlight.current = false;
      setSaving(false);
    }
  }

  return (
    <li className="grid min-w-0 gap-4 rounded-[var(--radius-card)] border border-line bg-card p-4 sm:p-5">
      <div className="flex min-w-0 flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 items-start gap-3">
          <span className="grid size-12 flex-none place-items-center rounded-[var(--radius-control)] border border-line bg-card-2">
            <OperatingSystemIcon os={device.os} />
          </span>
          <div className="min-w-0">
            {editing ? (
              <form className="flex min-w-0 flex-wrap items-center gap-2" onSubmit={(event) => { event.preventDefault(); void saveName(); }}>
                <label className="sr-only" htmlFor={`computer-name-${device.id}`}>Name for {name}</label>
                <input id={`computer-name-${device.id}`} className="ui-control min-h-11 min-w-[180px] flex-1" name="name" value={draft} maxLength={64} required autoFocus onChange={(event) => setDraft(event.target.value)} />
                <button className={buttonClass("primary", "sm") + " min-h-11"} type="submit" disabled={saving}>{saving ? "Saving…" : "Save name"}</button>
                <button className={buttonClass("quiet", "sm") + " min-h-11"} type="button" disabled={saving} onClick={() => { setEditing(false); setDraft(name); setRenameError(""); }}>Cancel</button>
              </form>
            ) : (
              <p className="break-words text-base font-semibold tracking-[-.015em]">{name}</p>
            )}
            <p className="mt-1 text-sm text-dim">{osName(device.os)}{device.version && ` · version ${device.version}`} · {device.events.toLocaleString("en-US")} events</p>
            <p className="mt-2 flex min-h-6 items-center gap-2 text-sm" role="status">
              <span aria-hidden="true" className={`size-2.5 flex-none rounded-full ${device.online ? "bg-ok" : "bg-subtle"}`} />
              <span>{device.online ? "Online" : device.last_seen_s_ago === null ? "Never seen" : `Last seen ${ago(device.last_seen_s_ago)}`}</span>
            </p>
          </div>
        </div>
        {!editing && <div className="flex flex-none items-center gap-2">
          <button type="button" className={buttonClass("quiet", "sm") + " min-h-11"} disabled={demo || pending} title={demo ? "Not available with sample data" : undefined} aria-label={`Rename ${name}`} onClick={() => { setDraft(name); setEditing(true); setRenameError(""); setNotice(""); }}>Rename</button>
          <button
            type="button"
            className={buttonClass("quiet", "sm") + " min-h-11"}
            aria-label={`${pending ? "Unlinking" : "Unlink"} ${name}`}
            disabled={demo || pending}
            title={demo ? "Not available with sample data" : undefined}
            onClick={() => onUnlink(device, name)}
          >
            {pending ? "Unlinking…" : "Unlink"}
          </button>
        </div>}
      </div>

      <dl className="grid gap-3 border-t border-line pt-3 text-sm sm:grid-cols-3">
        <div className="min-w-0"><dt className="ui-caption">Operating system</dt><dd className="mt-1 break-words">{osName(device.os)}{device.version && ` · ${device.version}`}</dd></div>
        <div><dt className="ui-caption">Events received</dt><dd className="mt-1 tabular-nums">{device.events.toLocaleString("en-US")}</dd></div>
        <div><dt className="ui-caption">Windows and input</dt><dd className="mt-1">{blind ? "Some activity may be missing" : "Windows and input available"}</dd></div>
      </dl>

      <details className="group rounded-[var(--radius-control)] border border-line bg-card px-3">
        <summary className="flex min-h-11 cursor-pointer items-center justify-between gap-3 text-sm font-medium text-dim hover:text-ink">
          About window and input status
          <Icon name="down" className="group-open:rotate-180" />
        </summary>
        <p className="pb-3 text-sm leading-relaxed text-dim">
          {blind
            ? "This computer does not report both the active window and input signals, so Parallax may miss some activity."
            : "Parallax can observe both the active window and input signals on this computer to distinguish activity from idle time."}
        </p>
      </details>

      {(renameError || error) && <p role="alert" className="text-sm text-off">{renameError || error}</p>}
      {notice && <p role="status" className="text-sm text-dim" aria-live="polite">{notice}</p>}
    </li>
  );
}

function Computers({ devices, csrf, demo }: { devices: Device[]; csrf: string; demo: boolean }) {
  const [unlinked, setUnlinked] = useState<Set<number>>(() => new Set());
  const [pending, setPending] = useState<Set<number>>(() => new Set());
  const [renamed, setRenamed] = useState<Record<number, string>>({});
  const [errors, setErrors] = useState<Record<number, string>>({});
  const inFlight = useRef(new Set<number>());
  const visibleDevices = devices.filter((device) => !unlinked.has(device.id));

  async function unlink(device: Device, name: string) {
    if (inFlight.current.has(device.id) || unlinked.has(device.id)) return;
    const confirmed = window.confirm(`Unlink “${name}”? This computer will stop sending future activity. Past activity will be kept.`);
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
      await withRequestTimeout(async (signal) => {
        const response = await fetch("/api/app/devices/unlink", {
          method: "POST",
          headers: { "Content-Type": "application/x-www-form-urlencoded" },
          credentials: "same-origin",
          redirect: "error",
          signal,
          body,
        });
        if (response.status === 204) return;
        if (response.status === 401) throw new Error("Your session has expired. Sign in again, then retry.");
        if (response.status === 403) throw new Error("The request could not be verified. Refresh the page, then retry.");
        if (response.status === 404) throw new Error("This computer is no longer linked to your account. Refresh the page.");
        throw new Error(`Could not unlink this computer (server response ${response.status}).`);
      }, 12_000, "The unlink request timed out. Refresh the page to check whether it succeeded.");
      setUnlinked((current) => new Set(current).add(device.id));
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

  if (!visibleDevices.length) return (
    <div className="grid gap-4">
      <EmptyState title="Connect your first computer" text="Install Parallax on the computer you build on to start tracking activity." />
      <div className="grid gap-3 rounded-[var(--radius-card)] border border-line bg-card p-4 sm:p-5">
        <p className="ui-label">Install from a terminal</p>
        <pre className="overflow-x-auto rounded-[var(--radius-control)] border border-line bg-canvas p-3 text-[12px] leading-relaxed text-ink"><code>curl -fsSL https://parallax.dino.icu/install.sh | sh</code></pre>
        <a className="min-h-11 inline-flex w-fit items-center rounded-[var(--radius-control)] px-2 text-sm font-semibold text-accent-text underline underline-offset-4 hover:text-ink" href="/docs/install/">Read the install guide</a>
      </div>
    </div>
  );

  return (
    <ul className="grid min-w-0 gap-3">
      {visibleDevices.map((device) => (
        <ComputerCard
          key={device.id}
          device={device}
          name={renamed[device.id] ?? device.name}
          csrf={csrf}
          demo={demo}
          pending={pending.has(device.id)}
          error={errors[device.id]}
          onRename={(name) => setRenamed((current) => ({ ...current, [device.id]: name }))}
          onUnlink={unlink}
        />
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
              <div className="grid w-full max-w-[900px] gap-5">
                <header className="grid gap-2">
                  <h1 className="ui-page-title !text-[28px] !leading-tight !tracking-[-.04em] sm:!text-[34px]">Your computers</h1>
                  <p className="max-w-[640px] text-sm text-dim">See what each computer can report. Rename a device or unlink it when it should stop sending future activity.</p>
                </header>
                <Widget title="Connected computers" meta="Unlinking stops future activity from being sent. Past activity is kept.">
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
