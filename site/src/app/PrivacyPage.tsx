import { useEffect, useState } from "react";
import { Gate, Shell } from "./Shell";
import { refreshData, useMe } from "./api";
import { jsonRequest, postJSON } from "./http";
import type { Privacy } from "./evidence-types";
import type { Me } from "./types";
import { Button, buttonClass } from "./ui/Button";
import { Widget } from "./ui/Widget";

export default function PrivacyPage() {
  const me = useMe();
  return <Shell><Gate load={me}>{(account) => <PrivacyControls me={account} />}</Gate></Shell>;
}

function PrivacyControls({ me }: { me: Me }) {
  const [policy, setPolicy] = useState<Privacy | null>(null);
  const [days, setDays] = useState(365);
  const [acknowledged, setAcknowledged] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    jsonRequest<Privacy>("/api/app/privacy", { signal: controller.signal }).then((p) => { setPolicy(p); setDays(p.retention_days); })
      .catch((e) => { if (!controller.signal.aborted) setError(e instanceof Error ? e.message : "Could not load retention settings."); });
    return () => controller.abort();
  }, []);
  const save = async () => {
    if (!policy || (days < policy.retention_days && !acknowledged)) return;
    setBusy(true); setError(""); setSaved(false);
    try {
      const next = await postJSON<Privacy>("/api/app/privacy", me.csrf, { retention_days: days });
      setPolicy(next); setAcknowledged(false); setSaved(true); refreshData();
    } catch (e) { setError(e instanceof Error ? e.message : "Could not save retention settings."); }
    finally { setBusy(false); }
  };
  return <div className="grid max-w-4xl gap-4">
    <header><h1 className="ui-page-title">Privacy &amp; your account</h1><p className="mt-2 text-dim">Choose what you keep, what appears on your profile, and what you submit for review.</p></header>
    {error && <p role="alert" className="rounded-xl border border-line p-3">{error}</p>}
    {saved && <p role="status" className="rounded-xl border border-line p-3">Retention preference saved. Deleted history cannot be recovered through the app.</p>}
    <Widget title="What is recorded">
      <dl className="grid gap-3 text-sm">
        <div><dt className="font-semibold">Event metadata</dt><dd className="mt-1 text-dim">Times, opaque project and file identifiers, tools, input-presence masks, bounded counts and supported Git metadata. New clients keep the readable project mapping on your computer. A project label or repository address is uploaded only when you explicitly save one.</dd></div>
        <div><dt className="font-semibold">Content stays out</dt><dd className="mt-1 text-dim">Prompt/reply text, source contents, screenshots, key contents, window titles and full browsing URLs are not routine uploads. Agent logs may be read locally to derive metadata.</dd></div>
        <div><dt className="font-semibold">Separate sharing choices</dt><dd className="mt-1 text-dim">Your chosen public aggregates are separate from private activity. Evidence is shared only after preview and submission, with recipient access that can expire or be revoked.</dd></div>
      </dl>
      <a className="w-fit text-sm underline" href="/docs/privacy/">Read the full collection and deletion policy</a>
    </Widget>
    <Widget title="History retention" meta="This applies to routine history stored on the server. Local log files and downloaded copies are separate.">
      {!policy ? <p className="text-dim">Loading your retention policy…</p> : <form className="grid gap-3" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <p className="text-sm text-dim">{policy.description}</p>
        {policy.retained_from !== null && policy.retained_from > 0 && <p className="text-sm">Retained history starts at {new Date(policy.retained_from * 1000).toLocaleString()}.</p>}
        <label className="grid max-w-xs gap-1 text-sm">Keep routine history
          <select aria-label="Keep routine history" className="ui-control w-full !rounded-xl !px-3" value={days} onChange={(e) => { setDays(Number(e.target.value)); setAcknowledged(false); setSaved(false); }}>
            {policy.choices.map((n) => <option key={n} value={n}>{n} days</option>)}
          </select>
        </label>
        {days < policy.retention_days && <label className="flex items-start gap-2 text-sm"><input className="mt-1" type="checkbox" checked={acknowledged} onChange={(e) => setAcknowledged(e.target.checked)} />Delete routine history older than {days} days. I understand this changes available history and cannot be undone in the app.</label>}
        <Button className="w-fit" type="submit" variant="primary" disabled={busy || days === policy.retention_days || (days < policy.retention_days && !acknowledged)}>{busy ? "Saving…" : "Save retention preference"}</Button>
      </form>}
    </Widget>
    <div className="grid gap-4 sm:grid-cols-2">
      <Widget title="Your public profile">
        <p className="text-sm text-dim">Your profile is currently {me.user.is_public ? "public" : "private"}. Select which projects and aggregates to show in account settings.</p>
        <div className="flex flex-wrap gap-2"><a className={buttonClass()} href="/settings">Manage profile</a><a className={buttonClass("ghost")} href={`/@${encodeURIComponent(me.user.username)}`}>View profile</a></div>
      </Widget>
      <Widget title="Pause or exclude a project">
        <p className="text-sm text-dim">Use the desktop tray or <code>parallax pause</code>. Use <code>parallax exclude &lt;folder&gt;</code> to keep a project out. Existing records remain until deleted or expired.</p>
        <a className="text-sm underline" href="/docs/exclude-and-pause/">Pause and exclusion instructions</a>
      </Widget>
      <Widget title="Export your data">
        <p className="text-sm text-dim">Download your account's data before reducing retention or deleting it. Treat exports as private files.</p>
        <a className={buttonClass()} href="/settings/export">Download account export</a>
      </Widget>
      <Widget title="Devices &amp; deletion">
        <p className="text-sm text-dim">Disconnect a computer to stop its uploads. Account deletion is a separate action with confirmation in settings. Local logs and already downloaded copies remain under their holders' control.</p>
        <div className="flex flex-wrap gap-2"><a className={buttonClass()} href="/app/computers/">Manage computers</a><a className={buttonClass("ghost")} href="/settings">Account deletion</a></div>
      </Widget>
    </div>
  </div>;
}

