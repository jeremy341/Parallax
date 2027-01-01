// Settings → Connected apps: what each program may read, when it last did, and a Remove button that stops it at once.
import { useEffect, useRef, useState } from "react";
import { ago } from "./format";
import { withRequestTimeout } from "./request-timeout";
import { isDemo } from "./api";
import { sampleApps } from "./settings-sample";
import { Button } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Skeleton } from "./ui/Skeleton";

interface ConnectedApp {
  id: number; app: string; host: string; connected_at: string; expires_at: string; last_read_at: string | null;
  scopes: string[]; verified: boolean; record_open: boolean;
}

const MAY_READ = {
  profile: "Your profile: account number, username, name, email, Slack ID and trust level.",
  read: "Your hours: every stretch of counted time with its start and end, when your editor plugins reported work and in which editor, your projects with their repository and languages, kinds of work, agent runtime, your streak and your trust level, also if your profile is private. Hidden projects are not named.",
  review: "Your whole record, for review: all your projects except hidden ones, for any dates, past ones and later ones while it stays connected. Your counted time, your timeline, what the checks found, totals of time with a video, social, game or chat window in front, and pictures you have sent or send later. It can keep copies. Also your username, name, time zone, join date, number of computers, and whether one was a virtual machine or used remotely.",
};

// Approved before "review" covered the whole record, so the server opens none of it.
const REVIEW_CLOSED = "Review of your work: you approved it before this covered your whole record, so it can read none of it until you approve it again from the program's site.";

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
  const [asking, setAsking] = useState<number | null>(null);
  const [revision, setRevision] = useState(0);
  const status = useRef<HTMLParagraphElement>(null);

  useEffect(() => {
    if (isDemo()) {
      setApps(sampleApps());
      return;
    }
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
    if (isDemo()) return setNotice({ text: "Sample data. Nothing is saved." });
    setPending(app.id);
    setAsking(null);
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
      apps.length === 0 ? <EmptyState title="No apps connected" text="Programs you authorize show up here." /> :
        <ul className="settings-list">
          {apps.map(app => <li key={app.id} className="py-4 first:pt-0 last:pb-0">
            <div className="settings-item">
              <div className="min-w-0">
                <p className="ui-label break-words">{app.app}{!app.verified && <span className="ui-caption"> · Not verified</span>}</p>
                <p className="ui-mono break-all text-dim">{app.host}</p>
                <ul className="mt-2 grid gap-1" aria-label={`${app.app} may read`}>
                  {Object.entries(MAY_READ).map(([scope, text]) => app.scopes.includes(scope) &&
                    <li key={scope}>{scope === "review" && !app.record_open ? REVIEW_CLOSED : text}</li>)}
                </ul>
                <p className="ui-caption mt-2">{lastRead(app)} · connected {moment(app.connected_at, timezone)} · ends {moment(app.expires_at, timezone)} if not used</p>
              </div>
              <div className="settings-device-actions">
                <Button size="sm" disabled={pending !== null} aria-label={`Remove ${app.app}`} aria-expanded={asking === app.id} onClick={() => setAsking(asking === app.id ? null : app.id)}>
                  {pending === app.id ? "Removing…" : "Remove"}
                </Button>
              </div>
            </div>
            {asking === app.id && <div className="mt-3 flex flex-wrap items-center gap-2" role="group" aria-label={`Remove ${app.app}?`}>
              <p>Remove {app.app}? It can't read anything after this. Copies it already fetched stay with it.</p>
              <Button size="sm" variant="primary" autoFocus onClick={() => void remove(app)}>Yes, remove</Button>
              <Button size="sm" variant="ghost" onClick={() => setAsking(null)}>Keep it</Button>
            </div>}
          </li>)}
        </ul>}
  </div>;
}
