import { useEffect, useState } from "react";
import { Gate } from "./Shell";
import { isDemo, refreshData, useMe } from "./api";
import { jsonRequest, postJSON } from "./http";
import { Button } from "./ui/Button";
import { Widget } from "./ui/Widget";

export interface ProjectSettingsData {
  project: string;
  display_name: string | null;
  repo_url: string | null;
  hidden: boolean;
}

export function ProjectSettings({ project, onSaved }: { project: string; onSaved: (data: ProjectSettingsData) => void }) {
  const me = useMe();
  const [settings, setSettings] = useState<ProjectSettingsData | null>(null);
  const [label, setLabel] = useState("");
  const [repo, setRepo] = useState("");
  const [hidden, setHidden] = useState(true);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    if (isDemo()) return;
    const abort = new AbortController();
    setSettings(null); setError(""); setSaved(false); setConfirmed(false);
    jsonRequest<ProjectSettingsData>(`/api/app/project-settings?project=${encodeURIComponent(project)}`, { signal: abort.signal })
      .then((data) => { setSettings(data); setLabel(data.display_name ?? ""); setRepo(data.repo_url ?? ""); setHidden(data.hidden); })
      .catch((e) => { if (!abort.signal.aborted) setError(e instanceof Error ? e.message : "Could not load project settings."); });
    return () => abort.abort();
  }, [project]);
  if (isDemo()) return <Widget title="Project identity & sharing"><p className="text-sm text-dim">Changes are unavailable in the sample dashboard.</p></Widget>;
  const changed = () => { setConfirmed(false); setSaved(false); };
  const save = async (csrf: string) => {
    if (!confirmed || !settings) return;
    setBusy(true); setError(""); setSaved(false);
    try {
      const data = await postJSON<ProjectSettingsData>("/api/app/project-settings", csrf, {
        project, display_name: label.trim() || null, repo_url: repo.trim() || null, hidden,
      });
      setSettings(data); setConfirmed(false); setSaved(true); onSaved(data); refreshData();
    } catch (e) { setError(e instanceof Error ? e.message : "Could not save project settings."); }
    finally { setBusy(false); }
  };
  return <Widget title="Project identity & sharing" meta="Readable labels and repository addresses are uploaded only when you explicitly save them here.">
    <p className="text-sm text-dim">New clients send opaque project identifiers. Run <code>parallax projects</code> on your computer to match an identifier to its local name. Projects recorded on another computer have different identifiers; merge them in <a className="underline" href="/settings">account settings</a> when appropriate.</p>
    <details className="text-sm"><summary className="cursor-pointer">Full project identifier</summary><code className="mt-2 block break-all">{project}</code></details>
    {error && <p role="alert" className="text-sm">{error}</p>}
    {saved && <p role="status" className="text-sm">Project identity and sharing preferences saved.</p>}
    {!settings ? <p className="text-sm text-dim">{error ? "Reload the page to try again." : "Loading project preferences…"}</p> : <Gate load={me}>{(account) => <form className="grid gap-3" onSubmit={(e) => { e.preventDefault(); void save(account.csrf); }}>
      <label className="grid gap-1 text-sm">Readable project label (optional)
        <input className="ui-control w-full !rounded-xl !px-3" maxLength={80} value={label} onChange={(e) => { setLabel(e.target.value); changed(); }} />
      </label>
      <label className="grid gap-1 text-sm">GitHub repository URL (optional)
        <input className="ui-control w-full !rounded-xl !px-3" type="url" placeholder="https://github.com/owner/repository" value={repo} onChange={(e) => { setRepo(e.target.value); changed(); }} />
      </label>
      <label className="flex items-start gap-2 text-sm"><input className="mt-1" type="checkbox" checked={!hidden} onChange={(e) => { setHidden(!e.target.checked); changed(); }} />Show this project's label and aggregate total on my public profile. Routine activity and evidence remain private.</label>
      <label className="flex items-start gap-2 text-sm"><input className="mt-1" type="checkbox" checked={confirmed} onChange={(e) => setConfirmed(e.target.checked)} />Save these identifiers to my account and apply this sharing choice. A public profile is also required for public visibility.</label>
      <Button type="submit" className="w-fit" variant="primary" disabled={busy || !confirmed}>{busy ? "Saving…" : "Save project preferences"}</Button>
    </form>}</Gate>}
  </Widget>;
}
