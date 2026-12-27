// Settings → Connected apps: who can read your hours now, when each last did, and a Remove button that stops it at once.
import { useEffect, useRef, useState } from "react";
import { ago } from "./format";
import { withRequestTimeout } from "./request-timeout";
import { Button } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Skeleton } from "./ui/Skeleton";

interface ConnectedApp {
  id: number; app: string; host: string; connected_at: string; expires_at: string; last_read_at: string | null;
}

const words: Intl.DateTimeFormatOptions = { day: "numeric", month: "long", year: "numeric" };
const moment = (iso: string, timeZone: string) => new Date(iso).toLocaleDateString("en-GB", { ...words, timeZone });

const lastRead = (app: ConnectedApp) =>
  app.last_read_at ? `Last read ${ago((Date.now() - Date.parse(app.last_read_at)) / 1000)}` : "Has not read anything yet";

const LOAD_FAILED = "Couldn't load your connected apps.";

export function ConnectedApps({ csrf, timezone }: { csrf: string; timezone: string }) {
  const [apps, setApps] = useState<ConnectedApp[] | null>(null);
  const [loadError, setLoadError] = useState("");
  const [notice, setNotice] = useState<{ text: string; error?: boolean }>();
  const [pending, setPending] = useState<number | null>(null);
  const [revision, setRevision] = useState(0);
  const status = useRef<HTMLParagraphElement>(null);

  useEffect(() => {
    const controller = new AbortController();
    let active = true;
    void withRequestTimeout(async signal => {
      const response = await fetch("/api/app/apps", { credentials: "same-origin", cache: "no-store", headers: { Accept: "application/json" }, signal });
      if (!response.ok) throw new Error();
      return await response.json() as ConnectedApp[];
    }, 12_000, LOAD_FAILED, controller.signal).then(
      list => { if (active) { setApps(list); setLoadError(""); } },
      () => { if (active) setLoadError(LOAD_FAILED); },
    );
    return () => { active = false; controller.abort(); };
  }, [revision]);

  async function remove(app: ConnectedApp) {
    if (pending !== null) return;
    setPending(app.id);
    setNotice(undefined);
    try {
      await withRequestTimeout(async signal => {
        const response = await fetch("/api/app/apps/disconnect", {
          method: "POST", credentials: "same-origin", cache: "no-store", signal,
          headers: { Accept: "application/json", "Content-Type": "application/json" },
          body: JSON.stringify({ id: app.id, csrf }),
        });
        // Already gone counts as done: it can't read anything either way.
        if (!response.ok && response.status !== 404) throw new Error();
      }, 20_000, "timeout");
      setApps(list => list?.filter(other => other.id !== app.id) ?? null);
      setNotice({ text: `${app.app} is removed. It can't read anything now.` });
      // The button that had focus is gone, so focus moves to what happened.
      window.requestAnimationFrame(() => status.current?.focus());
    } catch {
      setNotice({ text: `Couldn't remove ${app.app}. Check your connection and try again.`, error: true });
    } finally {
      setPending(null);
      setRevision(n => n + 1);
    }
  }

  return <div className="grid gap-3">
    {notice && <p ref={status} tabIndex={-1} className="ui-label" role={notice.error ? "alert" : "status"}>{notice.text}</p>}
    {loadError ? <div className="grid justify-items-start gap-2" role="alert">
      <p className="ui-caption">{loadError}</p><Button onClick={() => setRevision(n => n + 1)}>Try again</Button>
    </div> : apps === null ? <div aria-busy="true"><p className="sr-only" role="status">Loading connected apps</p><Skeleton className="h-20" /></div> :
      apps.length === 0 ? <EmptyState title="No apps connected" text="Apps you authorize to read your hours show up here." /> :
        <ul className="settings-list">
          {apps.map(app => <li key={app.id} className="py-4 first:pt-0 last:pb-0">
            <div className="settings-item">
              <div className="min-w-0">
                <p className="ui-label break-words">{app.app}</p>
                <p className="ui-mono break-all text-dim">{app.host}</p>
                <p className="ui-caption mt-2">{lastRead(app)} · connected {moment(app.connected_at, timezone)} · ends {moment(app.expires_at, timezone)} if not used</p>
              </div>
              <div className="settings-device-actions">
                <Button size="sm" disabled={pending !== null} aria-label={`Remove ${app.app}`} onClick={() => void remove(app)}>
                  {pending === app.id ? "Removing…" : "Remove"}
                </Button>
              </div>
            </div>
          </li>)}
        </ul>}
  </div>;
}
