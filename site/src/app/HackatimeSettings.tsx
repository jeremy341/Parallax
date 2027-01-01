// A person's own Hackatime account: import what it has, and send counted time to it if they turn that on.
import { useState, type ChangeEvent, type FormEvent } from "react";
import { change, said, useOwn } from "./own";
import { sampleHackatime } from "./settings-sample";
import { Button } from "./ui/Button";

interface Status {
  connected: boolean; send: boolean; stopped_reason?: string | null; last_sent_at?: string | null; last_error?: string | null;
  last_import_at?: string | null;
  imported: null | { from: string; to: string; seconds: number; parallax_seconds: number; projects: { name: string; seconds: number }[] };
}

const hours = (seconds: number) => `${(seconds / 3600).toLocaleString("en-GB", { maximumFractionDigits: 1 })} h`;

/** Only the times and project names leave the computer; file names in the export stay on it. */
async function read(file: File) {
  const parsed = JSON.parse(await file.text()) as { heartbeats?: { time?: unknown; project?: unknown }[] };
  if (!Array.isArray(parsed.heartbeats)) throw new Error("That isn't a Hackatime export. Unzip the download and pick the .json file in it.");
  return { heartbeats: parsed.heartbeats.map(({ time, project }) => ({ time, project })) };
}

export function HackatimeSettings({ csrf }: { csrf: string }) {
  const { data, failed, reload } = useOwn<Status>("/api/app/hackatime", sampleHackatime);
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);

  async function send(path: string, body: () => Promise<object> | object) {
    setProblem("");
    setBusy(true);
    try {
      // A year of Hackatime days can take the server half a minute.
      await change(path, { ...await body(), csrf }, 45_000);
      reload();
    } catch (error) {
      setProblem(error instanceof SyntaxError ? "That file isn't JSON. Unzip the download and pick the .json file in it." : said(error));
    } finally {
      setBusy(false);
    }
  }

  function saveKey(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const api_key = new FormData(form).get("api_key");
    void send("/api/app/hackatime/key", () => ({ api_key })).then(() => form.reset());
  }

  function pick(event: ChangeEvent<HTMLInputElement>) {
    const input = event.currentTarget;
    const file = input.files?.[0];
    if (file) void send("/api/app/hackatime/file", async () => ({ export: await read(file) })).then(() => { input.value = ""; });
  }

  if (failed) return <p className="ui-caption" role="alert">Couldn't load your Hackatime settings.</p>;
  if (!data) return <p className="ui-caption">Loading…</p>;
  const imported = data.imported;
  return <div className="grid gap-4">
    <form className="flex flex-wrap items-end gap-2" onSubmit={saveKey}>
      <label className="grid gap-1"><span className="ui-caption">{data.connected ? "Replace the API key" : "Hackatime API key"}</span>
        <input name="api_key" type="password" className="ui-control" autoComplete="off" required minLength={8} maxLength={200} />
      </label>
      <Button type="submit" disabled={busy}>Save key</Button>
      {data.connected && <Button variant="ghost" disabled={busy} onClick={() => void send("/api/app/hackatime/remove", () => ({}))}>Forget key and imports</Button>}
    </form>
    <p className="ui-caption">The key is checked with Hackatime, kept on the server and never shown again.</p>

    <div className="grid justify-items-start gap-2">
      <h3 className="ui-label">From Hackatime</h3>
      <p className="ui-caption">Shown only to you, beside your Parallax time. It is never counted, submitted or public.</p>
      <div className="flex flex-wrap items-center gap-2">
        {data.connected && <Button size="sm" disabled={busy} onClick={() => void send("/api/app/hackatime/import", () => ({}))}>Import the last year</Button>}
        <label className="grid gap-1"><span className="ui-caption">Or a Hackatime export (.json, unzipped)</span>
          <input type="file" accept=".json,application/json" className="ui-control" disabled={busy} onChange={pick} />
        </label>
      </div>
      {imported && <>
        <p>{hours(imported.seconds)} from Hackatime between {imported.from} and {imported.to}. Parallax counted {hours(imported.parallax_seconds)} on those days.</p>
        {data.send && <p className="ui-caption">Hackatime's figure includes what Parallax sent it.</p>}
        <ul className="grid w-full gap-1">
          {imported.projects.slice(0, 10).map(p => <li key={p.name} className="flex justify-between gap-3"><span className="min-w-0 break-words">{p.name}</span><span className="ui-mono">{hours(p.seconds)}</span></li>)}
        </ul>
        {imported.projects.length > 10 && <p className="ui-caption">And {imported.projects.length - 10} more, all in your data export.</p>}
      </>}
    </div>

    {data.connected && <div className="grid justify-items-start gap-2">
      <h3 className="ui-label">Send to Hackatime</h3>
      <p>Sends your counted time to your Hackatime account as heartbeats marked as coming from Parallax: the project's name, the times, and the language where an editor plugin reported one. No prompts, notes, file names or file contents. Hidden projects are left out.</p>
      <p><strong>If another Hackatime plugin also reports from your editor, the same work is counted twice there.</strong> That includes heartbeats the Parallax tracker on your computer already passes on to Hackatime.</p>
      <p className="ui-caption">Starts from the moment you turn it on and runs about 15 minutes behind. After a break, a stretch under two minutes is left out.</p>
      <Button size="sm" variant={data.send ? "quiet" : "primary"} disabled={busy} onClick={() => void send("/api/app/hackatime/send", () => ({ on: !data.send }))}>
        {data.send ? "Stop sending" : "Start sending"}
      </Button>
      {data.stopped_reason && <p className="ui-caption" role="alert">{data.stopped_reason}</p>}
      {data.send && <p className="ui-caption">{data.last_sent_at ? `Last sent ${new Date(data.last_sent_at).toLocaleString("en-GB")}.` : "Nothing sent yet."}{data.last_error && " The last try failed; it will be tried again."}</p>}
    </div>}
    {problem && <p className="ui-caption" role="alert">{problem}</p>}
  </div>;
}
