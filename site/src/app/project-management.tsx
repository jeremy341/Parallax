import { useEffect, useState } from "react";
import { isDemo, type Load } from "./api";
import type { Labels } from "./project-labels";
import { Button } from "./ui/Button";

export interface ProjectCatalogRow {
  name: string;
  repo_url: string | null;
  repo_suggested?: boolean;
  archived: boolean;
  counted_s: number;
  agent_s: number;
  color?: string;
  description?: string;
  tags?: string[];
}

export function useProjectCatalog(enabled = true) {
  const [load, setLoad] = useState<Load<ProjectCatalogRow[]>>({ state: "loading" });
  const [version, setVersion] = useState(0);
  useEffect(() => {
    if (!enabled) return;
    const controller = new AbortController();
    let alive = true;
    setLoad({ state: "loading" });
    const timer = window.setTimeout(() => controller.abort(), 12_000);
    async function fetchList() {
      try {
        const res = await fetch("/api/app/projects", { credentials: "same-origin", headers: { Accept: "application/json" }, cache: "no-store", redirect: "error", signal: controller.signal });
        if (res.status === 401) {
          if (alive) setLoad({ state: "signed-out" });
          return;
        }
        if (!res.ok || !res.headers.get("content-type")?.includes("application/json")) throw new Error();
        const data = await res.json() as ProjectCatalogRow[];
        if (alive) setLoad({ state: "ready", data });
      } catch {
        if (alive) setLoad({ state: "error", message: "Couldn't load the project list. Try again." });
      } finally {
        window.clearTimeout(timer);
      }
    }
    void fetchList();
    return () => {
      alive = false;
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [enabled, version]);
  const setArchived = (name: string, archive: boolean) => setLoad(current => current.state === "ready" ? {
    state: "ready",
    data: current.data.map(row => row.name === name ? { ...row, archived: archive } : row),
  } : current);
  const setLabels = (name: string, labels: Labels) => setLoad(current => current.state === "ready" ? {
    state: "ready",
    data: current.data.map(row => row.name === name ? { ...row, ...labels } : row),
  } : current);
  return { setLabels, load, retry: () => setVersion(n => n + 1), setArchived };
}

function httpsUrl(value?: string | null) {
  if (!value) return null;
  try {
    const u = new URL(value);
    return u.protocol === "https:" && !u.username && !u.password && !u.search && !u.hash ? u.href : null;
  } catch {
    return null;
  }
}

export function RepositoryLink({ href, name, suggested = true }: { href?: string | null; name: string; suggested?: boolean }) {
  const url = httpsUrl(href);
  if (!url) return null;
  return <a
    href={url}
    className="ui-caption underline underline-offset-4 hover:text-ink"
    rel="noopener noreferrer"
    target="_blank"
    aria-label={`Open ${suggested ? "suggested " : ""}Git repository for ${name} (opens in a new tab)`}
  >{suggested ? "Suggested Git repository" : "Git repository"}</a>;
}

export const safeProjectLink = httpsUrl;

export function ArchiveAction({ name, archived, csrf, onChanged }: {
  name: string; archived: boolean; csrf: string; onChanged: (name: string, archived: boolean) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  if (isDemo()) return null;

  async function save() {
    if (busy) return;
    setBusy(true);
    setError("");
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 12_000);
    try {
      const res = await fetch("/api/app/projects/archive", {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        credentials: "same-origin",
        redirect: "error",
        signal: controller.signal,
        body: JSON.stringify({ name, archived: !archived, csrf }),
      });
      if (res.status === 401 || res.status === 403) {
        setError("Couldn't save. Refresh the page and sign in again if needed.");
        return;
      }
      if (res.status === 404) {
        setError("This project could not be found. Refresh the list to see whether it was renamed.");
        return;
      }
      if (!res.ok || !res.headers.get("content-type")?.includes("application/json")) throw new Error();
      const result = await res.json() as { name: string; archived: boolean };
      onChanged(result.name, result.archived);
    } catch {
      setError("Couldn't confirm the change. Refresh the page to check the project's status before retrying.");
    } finally {
      window.clearTimeout(timeout);
      setBusy(false);
    }
  }
  const label = archived ? "Restore" : "Archive";
  return <div className="flex flex-wrap items-center gap-1.5">
    <Button size="sm" disabled={busy} aria-label={`${label} ${name}`} onClick={() => void save()}>{busy ? "Saving…" : label}</Button>
    {error && <p className="ui-caption whitespace-normal" role="alert">{error}</p>}
  </div>;
}

export function RepositoryEditor({ name, value, suggested, csrf, onChanged }: {
  name: string; value?: string | null; suggested: boolean; csrf: string;
  onChanged: (url: string | null, suggested: boolean) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function save(url: string) {
    if (busy) return;
    setError("");
    if (url && !httpsUrl(url)) {
      setError("Enter an HTTPS repository URL without credentials, a query, or a fragment.");
      return;
    }
    setBusy(true);
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 12_000);
    try {
      const response = await fetch("/api/app/projects/repository", {
        method: "POST",
        credentials: "same-origin",
        redirect: "error",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        signal: controller.signal,
        body: JSON.stringify({ name, url, csrf }),
      });
      if (!response.ok || !response.headers.get("content-type")?.includes("application/json")) throw new Error();
      const data = await response.json() as { repo_url: string | null; repo_suggested: boolean };
      onChanged(data.repo_url, data.repo_suggested);
      setEditing(false);
    } catch {
      setError("Couldn't save the link. Check the address or refresh the page before trying again.");
    } finally {
      window.clearTimeout(timeout);
      setBusy(false);
    }
  }
  if (!editing) return <Button size="sm" variant="ghost" onClick={() => {
    setInput(value && !suggested ? value : ""); setError(""); setEditing(true);
  }}>{value && !suggested ? "Edit repository link" : "Set repository link"}</Button>;
  return <form className="grid w-full max-w-[560px] gap-2 rounded-(--r-card) bg-card p-3" onSubmit={event => {
    event.preventDefault(); void save(input.trim());
  }}>
    <label className="ui-label grid gap-1.5">
      Repository URL
      <input type="url" inputMode="url" name="repo_url" className="min-h-10 rounded-[10px] border border-line bg-card-2 px-3 text-ink"
        placeholder="https://git.example.org/team/project" value={input} onChange={e => setInput(e.target.value)} maxLength={2048} required />
    </label>
    <p className="ui-caption">This link appears only in your dashboard. Parallax doesn’t contact the repository.</p>
    <div className="flex flex-wrap gap-2">
      <Button size="sm" variant="primary" type="submit" disabled={busy}>{busy ? "Saving…" : "Save link"}</Button>
      <Button size="sm" disabled={busy} onClick={() => { setEditing(false); setError(""); }}>Cancel</Button>
      {value && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void save("")}>Remove link</Button>}
    </div>
    {error && <p className="ui-caption" role="alert">{error}</p>}
  </form>;
}
