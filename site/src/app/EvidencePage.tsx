import { projectLabel } from "./ProjectIdentity";
import { useEffect, useState } from "react";
import { Gate, Shell } from "./Shell";
import { useMe } from "./api";
import { jsonRequest, postJSON } from "./http";
import type { Acceptance, EvidencePacket } from "./evidence-types";
import type { Me } from "./types";
import { BucketSummary } from "./BucketSummary";
import { duration } from "./format";
import { Button } from "./ui/Button";
import { Widget } from "./ui/Widget";
import { EmptyState } from "./ui/EmptyState";

const INPUT = "ui-control w-full !rounded-xl !px-3";
const dateTime = (value: number) => new Date(value * 1000).toLocaleString();
const localInput = (d: Date) => new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
const message = (error: unknown) => error instanceof Error ? error.message : "The request failed.";

export default function EvidencePage() {
  const me = useMe();
  return <Shell><Gate load={me}>{(account) => <EvidenceWorkspace me={account} />}</Gate></Shell>;
}

function EvidenceWorkspace({ me }: { me: Me }) {
  const [tab, setTab] = useState<"mine" | "inbox" | "accepted">("mine");
  const [packets, setPackets] = useState<EvidencePacket[]>([]);
  const [selected, setSelected] = useState<EvidencePacket | null>(null);
  const [accepted, setAccepted] = useState<Acceptance | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [revision, setRevision] = useState(0);
  const [truncated, setTruncated] = useState(false);
  const refresh = () => setRevision((n) => n + 1);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError("");
    setSelected(null);
    const request = tab === "accepted"
      ? jsonRequest<Acceptance>("/api/app/acceptance", { signal: controller.signal }).then(setAccepted)
      : jsonRequest<{ packets: EvidencePacket[]; truncated?: boolean }>(`/api/app/evidence${tab === "inbox" ? "?inbox=true" : ""}`, { signal: controller.signal }).then((r) => { setPackets(r.packets); setTruncated(!!r.truncated); });
    request.catch((e) => { if (!controller.signal.aborted) setError(message(e)); }).finally(() => { if (!controller.signal.aborted) setLoading(false); });
    return () => controller.abort();
  }, [tab, revision]);

  const action = async (work: () => Promise<void>) => {
    setBusy(true); setError(""); setNotice("");
    try { await work(); } catch (e) { setError(message(e)); } finally { setBusy(false); }
  };
  const mutate = (suffix: string, values: Record<string, unknown>, success: string) => action(async () => {
    if (!selected) return;
    const result = await postJSON<{ packet: EvidencePacket }>(`/api/app/evidence/${encodeURIComponent(selected.id)}/${suffix}`, me.csrf, values);
    setSelected(result.packet);
    setPackets((all) => all.map((p) => p.id === result.packet.id ? result.packet : p));
    setNotice(success);
  });

  return <div className="grid gap-4">
    <header>
      <h1 className="ui-page-title">Share evidence, on your terms</h1>
      <p className="mt-2 max-w-3xl text-dim">Preview a specific project's recording before sharing it. Reviewers receive the selected snapshot. Routine activity stays private.</p>
    </header>
    <div role="tablist" aria-label="Evidence workspace" className="flex flex-wrap gap-2">
      {([["mine", "My packets"], ["inbox", "Review inbox"], ["accepted", "Accepted records"]] as const).map(([id, label]) =>
        <Button key={id} role="tab" aria-selected={tab === id} variant={tab === id ? "primary" : "quiet"} onClick={() => { setTab(id); setNotice(""); }}>{label}</Button>)}
    </div>
    {error && <p role="alert" className="rounded-xl border border-line p-3 text-sm">{error} <button className="underline" onClick={refresh}>Retry</button></p>}
    {notice && <p role="status" className="rounded-xl border border-line p-3 text-sm">{notice}</p>}
    {tab === "mine" && <PreviewForm busy={busy} onPreview={(values) => action(async () => {
      const result = await postJSON<{ packet: EvidencePacket }>("/api/app/evidence/preview", me.csrf, values);
      setSelected(result.packet); setPackets((all) => [result.packet, ...all.filter((p) => p.id !== result.packet.id)]);
      setNotice("Draft created. Review the exact snapshot below before submitting.");
    })} />}
    {loading ? <p role="status" className="text-dim">Loading your records…</p> : tab === "accepted" ? accepted && <AcceptedRecords data={accepted} /> :
      <div className="grid items-start gap-4 xl:grid-cols-[minmax(230px,1fr)_minmax(0,2fr)]">
        <Widget title={tab === "mine" ? "Your packets" : "Assigned to you"}>
          {truncated && <p className="text-sm text-dim">Showing the newest 100 packets. Your account export includes the complete retained records.</p>}
          {packets.length === 0 ? <EmptyState title={tab === "inbox" ? "No assigned submissions" : "No evidence packets yet"} text="Only explicitly submitted, authorized evidence appears in a review inbox." /> :
            <ul className="grid gap-2">{packets.map((packet) => <li key={packet.id}>
              <button className="w-full rounded-xl border border-line p-3 text-left hover:bg-card-2" aria-pressed={selected?.id === packet.id} onClick={() => action(async () => {
                const result = await jsonRequest<{ packet: EvidencePacket }>(`/api/app/evidence/${encodeURIComponent(packet.id)}`);
                setSelected(result.packet);
              })}>
                <span className="block break-words font-semibold">{projectLabel(packet.project)}</span>
                <span className="text-[12px] text-dim">{packet.status} · {dateTime(packet.created_at)}</span>
              </button>
            </li>)}</ul>}
        </Widget>
        {selected ? <PacketDetail key={selected.id + selected.status} packet={selected} mine={tab === "mine"} busy={busy} csrf={me.csrf}
          onSubmit={() => mutate("submit", { expected_hash: selected.snapshot_hash }, "Submitted. Only the selected recipients can review this snapshot.")}
          onRevoke={() => mutate("revoke", {}, "Access revoked. Previously downloaded copies cannot be recalled.")}
          onDecision={(values) => mutate("decision", values, "Review recorded. This does not confirm acceptance in the Unified Projects DB.")}
          onAcceptance={(values) => action(async () => {
            const result = await postJSON<{ packet: EvidencePacket }>(`/api/app/evidence/${encodeURIComponent(selected.id)}/acceptance`, me.csrf, values);
            setSelected(result.packet);
            setNotice("External record saved. View Accepted records to inspect the confirmed totals.");
          })} /> :
          <Widget title="Review a snapshot"><p className="text-dim">Choose a packet or create a preview. Nothing is shared when you create a draft.</p></Widget>}
      </div>}
  </div>;
}

function PreviewForm({ busy, onPreview }: { busy: boolean; onPreview: (values: Record<string, unknown>) => Promise<void> }) {
  const [project, setProject] = useState(() => new URLSearchParams(window.location.search).get("project") ?? "");
  const [start, setStart] = useState(() => { const d = new Date(); d.setHours(0, 0, 0, 0); return localInput(d); });
  const [end, setEnd] = useState(() => localInput(new Date()));
  const [reviewer, setReviewer] = useState("");
  const [program, setProgram] = useState("");
  const startS = new Date(start).getTime() / 1000;
  const endS = new Date(end).getTime() / 1000;
  const valid = project.trim() && (reviewer.trim() || program.trim()) && Number.isFinite(startS) && Number.isFinite(endS) && startS < endS && endS - startS <= 92 * 86400;
  return <Widget title="Create a private preview" meta="Choose at most 92 days and at least one intended recipient.">
    <form className="grid gap-3" onSubmit={(e) => { e.preventDefault(); if (valid) void onPreview({ project: project.trim(), start: startS, end: endS,
      reviewer_username: reviewer.trim() || undefined, program_slug: program.trim() || undefined }); }}>
      <label className="grid gap-1 text-sm">Project identifier<input className={INPUT} required value={project} onChange={(e) => setProject(e.target.value)} placeholder="owner/project" maxLength={200} /></label>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="grid gap-1 text-sm">From<input className={INPUT} type="datetime-local" required value={start} onChange={(e) => setStart(e.target.value)} /></label>
        <label className="grid gap-1 text-sm">Until<input className={INPUT} type="datetime-local" required value={end} onChange={(e) => setEnd(e.target.value)} /></label>
      </div>
      <p className="ui-caption !text-subtle">These inputs use your browser timezone: {Intl.DateTimeFormat().resolvedOptions().timeZone}. The end is exclusive.</p>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="grid gap-1 text-sm">Reviewer username<input className={INPUT} value={reviewer} onChange={(e) => setReviewer(e.target.value)} placeholder="An existing reviewer" maxLength={64} autoComplete="off" /></label>
        <label className="grid gap-1 text-sm">Program slug<input className={INPUT} value={program} onChange={(e) => setProgram(e.target.value)} placeholder="An existing program" maxLength={40} autoComplete="off" /></label>
      </div>
      <Button type="submit" variant="primary" className="w-fit" disabled={busy || !valid}>{busy ? "Preparing…" : "Preview exact evidence"}</Button>
    </form>
  </Widget>;
}

function PacketDetail({ packet, mine, busy, onSubmit, onRevoke, onDecision, onAcceptance }: {
  packet: EvidencePacket; mine: boolean; busy: boolean; csrf: string;
  onSubmit: () => Promise<void>; onRevoke: () => Promise<void>;
  onDecision: (values: Record<string, unknown>) => Promise<void>;
  onAcceptance: (values: Record<string, unknown>) => Promise<void>;
}) {
  const [consent, setConsent] = useState(false);
  const [revoke, setRevoke] = useState(false);
  const [reason, setReason] = useState("");
  const [decision, setDecision] = useState("needs_changes");
  const [supported, setSupported] = useState("");
  return <Widget title={projectLabel(packet.project)} meta={`${dateTime(packet.start)} — ${dateTime(packet.end)}`}>
    <div className="grid gap-4">
      <dl className="grid gap-2 text-sm">
        <div><dt className="text-dim">Status</dt><dd>{packet.status}</dd></div>
        <div><dt className="text-dim">Recipients</dt><dd>{[packet.reviewer_username && `Reviewer: ${packet.reviewer_username}`, packet.program_slug && `Program: ${packet.program_slug}`].filter(Boolean).join(" · ")}</dd></div>
        {packet.expires_at && <div><dt className="text-dim">Access expires</dt><dd>{dateTime(packet.expires_at)}</dd></div>}
        <div><dt className="text-dim">Snapshot digest</dt><dd className="break-all font-mono text-[11px]">{packet.snapshot_hash}</dd></div>
      </dl>
      <a className="w-fit text-sm underline" href={`/api/app/evidence/${encodeURIComponent(packet.id)}`} download={`parallax-evidence-${packet.id}.json`}>Download this packet as JSON</a>
      {(packet.snapshot?.accounting?.buckets ?? packet.snapshot?.buckets) && <BucketSummary buckets={(packet.snapshot.accounting?.buckets ?? packet.snapshot.buckets)!} />}
      <details className="rounded-xl border border-line p-3" open={packet.status === "draft"}>
        <summary className="cursor-pointer font-semibold">Exact metadata included in this packet</summary>
        <pre className="mt-3 max-h-[340px] overflow-auto whitespace-pre-wrap break-all text-[11px] leading-5">{JSON.stringify(packet.snapshot, null, 2)}</pre>
      </details>
      <p className="ui-caption !text-subtle">This snapshot contains no raw prompt, source or screenshot content. Activity and Git milestones are evidence for review; they do not prove learning.</p>
      {mine && packet.status === "draft" && <div className="grid gap-3 border-t border-line pt-3">
        <label className="flex items-start gap-2 text-sm"><input className="mt-1" type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />I reviewed this snapshot and approve sharing it with the recipients shown above for up to 30 days.</label>
        <Button variant="primary" disabled={busy || !consent} onClick={() => void onSubmit()}>Submit this snapshot</Button>
      </div>}
      {mine && packet.status === "submitted" && <div className="grid gap-2 border-t border-line pt-3">
        <label className="flex items-start gap-2 text-sm"><input className="mt-1" type="checkbox" checked={revoke} onChange={(e) => setRevoke(e.target.checked)} />Revoke future access. I understand recipients may already have downloaded a copy.</label>
        <Button disabled={busy || !revoke} onClick={() => void onRevoke()}>Revoke recipient access</Button>
      </div>}
      {packet.decision && <div className="rounded-xl border border-line p-3 text-sm"><p className="font-semibold">Review: {packet.decision.decision}</p><p className="mt-1 text-dim">{packet.decision.reason}</p>{packet.decision.supported_seconds != null && <p>Supported time: {duration(packet.decision.supported_seconds)}</p>}</div>}
      {!mine && packet.status === "submitted" && <form className="grid gap-3 border-t border-line pt-3" onSubmit={(e) => { e.preventDefault(); if (reason.trim()) void onDecision({ decision, reason: reason.trim(), supported_seconds: supported === "" ? undefined : Number(supported) * 3600 }); }}>
        <h3 className="ui-label">Independent review</h3>
        <select aria-label="Review decision" className={INPUT} value={decision} onChange={(e) => setDecision(e.target.value)}>
          <option value="needs_changes">Needs changes / more evidence</option><option value="accepted">Accept the submitted evidence</option><option value="rejected">Reject the submitted evidence</option>
        </select>
        <label className="grid gap-1 text-sm">Supported hours (optional reduction)<input className={INPUT} type="number" min="0" step="any" max={packet.snapshot?.counted_s === undefined ? undefined : packet.snapshot.counted_s / 3600} value={supported} onChange={(e) => setSupported(e.target.value)} placeholder="Leave blank for an assessment without a time estimate" /></label>
        <label className="grid gap-1 text-sm">Reason<textarea className={INPUT + " !h-24 !py-2"} required value={reason} maxLength={2000} onChange={(e) => setReason(e.target.value)} /></label>
        <Button type="submit" disabled={busy || !reason.trim()}>Record review</Button>
      </form>}
      {!mine && packet.status === "submitted" && packet.program_slug && <AcceptanceForm key={packet.acceptance?.revision ?? 0} existing={packet.acceptance} busy={busy} onSave={onAcceptance} />}
    </div>
  </Widget>;
}

function AcceptanceForm({ busy, existing, onSave }: { busy: boolean; existing?: EvidencePacket["acceptance"]; onSave: (values: Record<string, unknown>) => Promise<void> }) {
  const [id, setId] = useState(existing?.external_record_id ?? "");
  const [weight, setWeight] = useState(String(existing?.weighted_projects ?? 1));
  const [hours, setHours] = useState(String((existing?.accepted_seconds ?? 0) / 3600));
  const [source, setSource] = useState(existing?.confirmation_source ?? "");
  const [revision, setRevision] = useState(String(existing?.revision ?? 0));
  const [status, setStatus] = useState<string>(existing?.status ?? "unverified");
  const [attested, setAttested] = useState(false);
  return <details className="border-t border-line pt-3"><summary className="cursor-pointer font-semibold">Record external database acceptance</summary>
    <form className="mt-3 grid gap-3" onSubmit={(e) => { e.preventDefault(); if (!attested) return; void onSave({
      external_record_id: id.trim(), weighted_projects: Number(weight), accepted_seconds: Number(hours) * 3600,
      status, confirmation_source: source.trim(), expected_revision: Number(revision),
    }); }}>
      <p className="text-sm text-dim">Use a real Unified Projects DB record and confirmation source. A review decision alone does not confirm this record.</p>
      <label className="grid gap-1 text-sm">External record ID<input className={INPUT} required value={id} onChange={(e) => setId(e.target.value)} /></label>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="grid gap-1 text-sm">Weighted projects<input className={INPUT} required type="number" min="0" step="0.01" value={weight} onChange={(e) => setWeight(e.target.value)} /></label>
        <label className="grid gap-1 text-sm">Accepted hours<input className={INPUT} required type="number" min="0" step="any" value={hours} onChange={(e) => setHours(e.target.value)} /></label>
      </div>
      <label className="grid gap-1 text-sm">Confirmation source<input className={INPUT} type="url" pattern="https://.*" required value={source} onChange={(e) => setSource(e.target.value)} placeholder="HTTPS link to the record or written confirmation" /></label>
      <label className="grid gap-1 text-sm">Status<select className={INPUT} value={status} onChange={(e) => setStatus(e.target.value)}><option value="unverified">Unverified — excluded from totals</option><option value="confirmed">Confirmed in the external database</option><option value="rejected">Rejected — excluded from totals</option></select></label>
      <label className="grid gap-1 text-sm">Current revision (0 for a new record)<input className={INPUT} required type="number" min="0" step="1" value={revision} onChange={(e) => setRevision(e.target.value)} /></label>
      <label className="flex items-start gap-2 text-sm"><input className="mt-1" type="checkbox" checked={attested} onChange={(e) => setAttested(e.target.checked)} />I checked the source and this status accurately describes external acceptance.</label>
      <Button type="submit" disabled={busy || !attested}>Save acceptance record</Button>
    </form>
  </details>;
}

function AcceptedRecords({ data }: { data: Acceptance }) {
  return <div className="grid gap-3">
    <Widget title="Confirmed records for this account" meta="These totals only cover records entered in this service. The organizer's counting rule and complete DB totals still need confirmation.">
      <div className="grid gap-4 sm:grid-cols-2">
        <div><p className="text-dim">Weighted projects</p><p className="text-3xl font-semibold">{data.totals.weighted_projects.toLocaleString()} <span className="text-sm text-dim">/ 1,000 target</span></p></div>
        <div><p className="text-dim">Accepted hours</p><p className="text-3xl font-semibold">{data.totals.accepted_hours.toLocaleString(undefined, { maximumFractionDigits: 2 })} <span className="text-sm text-dim">/ 10,000 target</span></p></div>
      </div>
      <p className="ui-caption !text-subtle">{data.totals.confirmed_records} confirmed records. Unverified and rejected records contribute zero. Targets are separate; no conversion is assumed.</p>
    </Widget>
    <Widget title="Reconciliation ledger">
      {data.truncated && <p className="text-sm text-dim">The newest 1,000 records are shown; totals include every confirmed record in this service. Use account export for the full retained ledger.</p>}
      {data.records.length === 0 ? <EmptyState title="No acceptance records have been entered" text="This is not proof that the external database has zero records." /> :
        <div className="overflow-x-auto"><table className="w-full text-left text-sm"><thead><tr>{["Record", "Status", "Weight", "Accepted time", "Revision"].map((h) => <th key={h} className="p-2">{h}</th>)}</tr></thead>
          <tbody>{data.records.map((r) => <tr className="border-t border-line" key={r.external_record_id}><td className="max-w-64 break-all p-2">{r.external_record_id}<p className="text-[11px] text-dim">{r.confirmation_source}</p></td><td className="p-2">{r.status}</td><td className="p-2">{r.weighted_projects}</td><td className="p-2">{duration(r.accepted_seconds)}</td><td className="p-2">{r.revision}</td></tr>)}</tbody>
        </table></div>}
      <details><summary className="cursor-pointer text-sm">Inspect the complete ledger JSON</summary><pre className="mt-2 max-h-72 overflow-auto whitespace-pre-wrap break-all text-[11px]">{JSON.stringify(data, null, 2)}</pre></details>
    </Widget>
  </div>;
}

