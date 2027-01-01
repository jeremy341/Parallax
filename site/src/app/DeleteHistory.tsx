// Settings, "Delete history": some days or one project. The server says what would go before anything does.
import { useEffect, useRef, useState } from "react";
import { isDemo } from "./api";
import { previewPath, whatGoes, type Choice, type DeletePreview } from "./delete-history";
import { change, said } from "./own";
import { withRequestTimeout } from "./request-timeout";
import { sampleDeletePreview } from "./sample";
import { Button } from "./ui/Button";
import { SegmentedControl } from "./ui/SegmentedControl";

const localToday = () => new Date().toLocaleDateString("en-CA");

async function preview(choice: Choice): Promise<DeletePreview> {
  if (isDemo()) return sampleDeletePreview(choice);
  return await withRequestTimeout(async (signal) => {
    const response = await fetch(previewPath(choice), { credentials: "same-origin", cache: "no-store", headers: { Accept: "application/json" }, signal });
    const answer = await response.json().catch(() => ({})) as DeletePreview & { error?: string };
    if (!response.ok) throw new Error(answer.error ?? `The server answered ${response.status}.`);
    return answer;
  }, 20_000, "The server took too long to respond.");
}

export function DeleteHistory({ csrf, projects, refresh }: { csrf: string; projects: string[]; refresh: () => void }) {
  const [asked] = useState(() => (typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("delete")));
  const [by, setBy] = useState<"days" | "project">(asked ? "project" : "days");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [project, setProject] = useState(asked && projects.includes(asked) ? asked : "");
  const [found, setFound] = useState<{ choice: Choice; data: DeletePreview } | null>(null);
  const [typed, setTyped] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  // Coming from a project's page: the section is drawn after the settings load, so the address alone cannot reach it.
  useEffect(() => { if (asked) box.current?.closest("section")?.scrollIntoView(); }, [asked]);

  const choice: Choice | null = by === "project" ? (project ? { project } : null) : from && to ? { from, to } : null;
  const fresh = () => { setFound(null); setTyped(""); setNote(""); };

  async function look() {
    if (!choice) return;
    fresh();
    setBusy(true);
    try {
      setFound({ choice, data: await preview(choice) });
    } catch (error) {
      setNote(said(error));
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    if (!found) return;
    setNote("");
    setBusy(true);
    try {
      await change("/api/app/history/delete", { ...found.choice, confirm: typed.trim(), csrf }, 120_000);
      fresh();
      setProject("");
      setNote("Deleted.");
      refresh();
    } catch (error) {
      setNote(said(error));
    } finally {
      setBusy(false);
    }
  }

  const data = found?.data;
  const goes = data ? whatGoes(data) : "";
  return (
    <div ref={box} className="grid min-w-0 justify-items-start gap-3">
      <SegmentedControl label="Delete" value={by} options={[["days", "Some days"], ["project", "One project"]] as const} onChange={(next) => { setBy(next); fresh(); }} />
      <div className="flex flex-wrap items-end gap-2">
        {by === "days" ? ([["From", from, setFrom], ["To", to, setTo]] as const).map(([label, value, set]) => (
          <label key={label} className="grid gap-1 text-sm">{label}
            <input type="date" className="ui-control" value={value} max={localToday()} onChange={(e) => { set(e.target.value); fresh(); }} />
          </label>
        )) : (
          <label className="grid min-w-0 gap-1 text-sm">Project
            <select className="ui-control max-w-full" value={project} onChange={(e) => { setProject(e.target.value); fresh(); }}>
              <option value="">Choose one</option>
              {projects.map((p) => <option key={p} value={p}>{p}</option>)}
            </select>
          </label>
        )}
        <Button disabled={!choice || busy} onClick={() => void look()}>Show what goes</Button>
      </div>

      {data && found && (goes ? (
        <div className="grid min-w-0 justify-items-start gap-2">
          <p className="font-semibold">{goes}</p>
          <p>This can't be undone. Counted time, totals, streaks and the leaderboard go down. It stays deleted when your computers upload again or you import from Hackatime. Programs that already read your record keep their copy, and Hackatime keeps what was already sent to it.</p>
          {"project" in found.choice ? <p>Its goals, badge and share link go too. Working on it again later counts as new time.</p>
            : found.choice.to >= localToday() && <p>Work you do later today still counts.</p>}
          {data.records_kept > 0 && <p>{data.records_kept === 1 ? "One record already given to a program covers this and stays as it is." : `${data.records_kept} records already given to programs cover this and stay as they are.`}</p>}
          <label className="grid gap-1 text-sm">Type {data.confirm} to delete
            <input className="ui-control" value={typed} autoComplete="off" spellCheck={false} onChange={(e) => setTyped(e.target.value)} />
          </label>
          <Button className="settings-delete-button" disabled={busy || typed.trim() !== data.confirm} onClick={() => void remove()}>Delete for good</Button>
        </div>
      ) : <p className="text-dim">Nothing is recorded there.</p>)}
      <p className="ui-caption" role="status">{busy ? "Working…" : note}</p>
    </div>
  );
}
