// The leads' page for the program's own server: client id and secret, return addresses, keys and webhooks.
import { useState, type FormEvent, type ReactNode } from "react";
import { Button } from "../ui/Button";
import { PageHead } from "../ui/calm";
import { DataTable } from "../ui/DataTable";
import { programPath, useGet, write } from "./api";
import { addressProblem } from "./logic";
import { CopyButton, Loaded, Once, Problem, Sure } from "./parts";
import { date, dateTime, localZone as zone } from "./time";
import type { Developers as Data, Program } from "./types";
import { useAction } from "./useAction";

interface Props { data: Data; path: string; csrf: string; reload: () => void }

export function Developers({ program, csrf }: { program: Program; csrf: string }) {
  const path = `${programPath(program.slug)}/developers`;
  const [load, reload] = useGet<Data>(path);
  return (
    <Loaded load={load} retry={reload}>{(data) => {
      const props = { data, path, csrf, reload };
      return <>
        <PageHead title="Developers" line={`${data.connected} ${data.connected === 1 ? "participant" : "participants"} connected`}>
          <a className="ui-link" href="/docs/programs/">Developer docs</a>
          {!program.verified && " · Not verified: your keys read connected participants only. Ask Parallax staff to verify the program."}
        </PageHead>
        <Client {...props} />
        <Addresses {...props} />
        <Keys {...props} />
        <Webhooks {...props} />
        <Deliveries {...props} />
      </>;
    }}</Loaded>
  );
}

function Card({ id, title, hint, children }: { id: string; title: string; hint?: string; children: ReactNode }) {
  return (
    <section className="ui-widget" aria-labelledby={`${id}-title`}>
      <div className="ui-widget-head">
        <h2 id={`${id}-title`} className="ui-widget-title">{title}</h2>
        {hint && <p className="ui-widget-hint">{hint}</p>}
      </div>
      {children}
    </section>
  );
}

function Client({ data, path, csrf, reload }: Props) {
  const [secret, setSecret] = useState("");
  const { busy, error, run } = useAction();
  const make = () => void run(async () => {
    setSecret((await write<{ client_secret: string }>(`${path}/secret`, csrf)).client_secret);
    reload();
  });
  const origin = typeof window === "undefined" ? "https://parallax.dino.icu" : window.location.origin;
  const link = `${origin}/oauth/authorize?client_id=${encodeURIComponent(data.client_id)}&redirect_uri=${encodeURIComponent(data.addresses[0] ?? "https://your-program.example/callback")}&response_type=code&scope=profile+read+review&state=RANDOM`;
  return (
    <Card id="client" title="Client">
      <dl className="rf-terms">
        <div><dt>Client id</dt><dd><code>{data.client_id}</code> <CopyButton value={data.client_id} /></dd></div>
        <div><dt>Client secret</dt><dd>
          {data.has_secret
            ? <Sure variant="quiet" label="Make a new secret" ask="The old one stops working at once." yes="Make it" disabled={busy} onYes={make} />
            : <Button size="sm" disabled={busy} onClick={make}>Make a secret</Button>}
        </dd></div>
      </dl>
      {secret && <Once title="Client secret. Keep it on your server." value={secret} onDone={() => setSecret("")} />}
      <Problem>{error}</Problem>
      <div>
        <p className="rf-label">Authorize link</p>
        <code className="rf-code">{link}</code>
        <p className="rf-actions mt-2"><CopyButton value={link} /><span className="ui-caption">Use a new random <code>state</code> every time.</span></p>
      </div>
    </Card>
  );
}

function Addresses({ data, path, csrf, reload }: Props) {
  const [text, setText] = useState(data.addresses.join("\n"));
  const [done, setDone] = useState("");
  /** Addresses about to be removed, while the page asks. */
  const [removing, setRemoving] = useState<string[]>([]);
  const { busy, error, run } = useAction();
  const addresses = text.split("\n").map((a) => a.trim()).filter(Boolean);
  const wrong = addresses.length > 5 ? "At most five addresses." : addresses.map((a) => { const why = addressProblem(a); return why && `${a}: ${why}.`; }).find(Boolean);
  const send = () => {
    setRemoving([]);
    setDone("");
    void run(async () => {
      const { disconnected } = await write<{ disconnected: number }>(`${path}/addresses`, csrf, { addresses });
      setDone(disconnected ? `Saved. ${disconnected} ${disconnected === 1 ? "connection was" : "connections were"} ended.` : "Saved.");
      setText(addresses.join("\n"));
      reload();
    });
  };
  const save = (event: FormEvent) => {
    event.preventDefault();
    if (wrong) return;
    const gone = data.addresses.filter((a) => !addresses.includes(a));
    if (gone.length) setRemoving(gone);
    else send();
  };
  return (
    <Card id="addresses" title="Return addresses" hint="One on each line, up to five">
      <form className="rf-stack" onSubmit={save}>
        <label className="sr-only" htmlFor="addresses">Return addresses</label>
        <textarea id="addresses" name="addresses" className="rf-input ui-mono" rows={3} spellCheck={false} placeholder="https://your-program.example/callback" value={text} onChange={(e) => { setText(e.target.value); setRemoving([]); setDone(""); }} />
        <p className="ui-caption">Matched character for character. Removing one can end connections made with it.</p>
        {wrong && <p className="rf-problem">{wrong}</p>}
        {removing.length > 0 ? (
          <div className="rf-confirm" role="group" aria-label="Confirm removing return addresses">
            <p><strong>Remove {removing.join(" and ")}?</strong> People who connected through {removing.length === 1 ? "it" : "them"} are disconnected.</p>
            <p className="rf-actions">
              <Button variant="primary" autoFocus disabled={busy} onClick={send}>Yes, remove and save</Button>
              <Button variant="ghost" onClick={() => setRemoving([])}>Cancel</Button>
            </p>
          </div>
        ) : <p className="rf-actions"><Button type="submit" disabled={busy || !!wrong}>Save addresses</Button></p>}
        <p role="status" className="ui-caption">{done}</p>
        <Problem>{error}</Problem>
      </form>
    </Card>
  );
}

function Keys({ data, path, csrf, reload }: Props) {
  const [name, setName] = useState("");
  const [key, setKey] = useState("");
  const { busy, error, run } = useAction();
  const make = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      setKey((await write<{ key: string }>(`${path}/keys`, csrf, { name: name.trim() })).key);
      setName("");
      reload();
    });
  };
  const revoke = (prefix: string) => void run(async () => {
    await write(`${path}/keys/revoke`, csrf, { prefix });
    reload();
  });
  return (
    <Card id="keys" title="Keys" hint="For your server: hours and submissions">
      {data.keys.length > 0 && (
        <ul className="rf-plain">
          {data.keys.map((k) => (
            <li key={k.prefix} className="pr-row">
              <span><code>{k.prefix}…</code> {k.name}<span className="ui-caption block">Made {date(k.created_ms, zone)} · {k.last_used_ms === null ? "never used" : `last used ${dateTime(k.last_used_ms, zone)}`}</span></span>
              <Sure label="Revoke" name={`Revoke key ${k.name}`} ask="Revoke this key?" yes="Revoke" disabled={busy} onYes={() => revoke(k.prefix)} />
            </li>
          ))}
        </ul>
      )}
      <form className="rf-add" onSubmit={make}>
        <label className="rf-field">Name of a new key<input className="rf-input" name="key-name" required maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /></label>
        <Button type="submit" disabled={busy || !name.trim()}>Make key</Button>
      </form>
      {key && <Once title="Program key." value={key} onDone={() => setKey("")} />}
      <Problem>{error}</Problem>
    </Card>
  );
}

function Webhooks({ data, path, csrf, reload }: Props) {
  const [url, setUrl] = useState("");
  const [secret, setSecret] = useState("");
  const [sent, setSent] = useState("");
  const { busy, error, run } = useAction();
  const add = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      setSecret((await write<{ secret: string }>(`${path}/webhooks`, csrf, { url: url.trim() })).secret);
      setUrl("");
      reload();
    });
  };
  const act = (action: "delete" | "test", id: number) => void run(async () => {
    setSent("");
    await write(`${path}/webhooks/${action}`, csrf, { id });
    if (action === "test") setSent("Test sent. It shows in the deliveries.");
    reload();
  });
  return (
    <Card id="webhooks" title="Webhooks" hint="Up to three, each gets every event">
      {data.webhooks.length > 0 && (
        <ul className="rf-plain">
          {data.webhooks.map((w) => (
            <li key={w.id} className="pr-row">
              <span>
                <code className="rf-break">{w.url}</code>
                <span className="ui-caption block">{w.last_attempt_ms === null ? "Nothing sent yet" : `Last ${dateTime(w.last_attempt_ms, zone)}: ${w.last_status ?? "no answer"}`}</span>
                {w.off_reason && <span className="rf-problem block">Switched off: {w.off_reason}</span>}
              </span>
              <span className="rf-actions">
                <Button size="sm" disabled={busy || w.off_reason !== null} aria-label={`Test ${w.url}`} onClick={() => act("test", w.id)}>Test</Button>
                <Sure label="Delete" name={`Delete ${w.url}`} ask="Delete this webhook?" yes="Delete" disabled={busy} onYes={() => act("delete", w.id)} />
              </span>
            </li>
          ))}
        </ul>
      )}
      <p role="status" className="ui-caption">{sent}</p>
      {data.webhooks.length < 3 && (
        <form className="rf-add" onSubmit={add}>
          <label className="rf-field">New webhook address<input className="rf-input" name="webhook-url" type="url" required maxLength={500} placeholder="https://your-program.example/parallax" value={url} onChange={(e) => setUrl(e.target.value)} /></label>
          <Button type="submit" disabled={busy || !url.trim()}>Add webhook</Button>
        </form>
      )}
      {secret && <Once title="Signing secret for this webhook." value={secret} onDone={() => setSecret("")} />}
      <Problem>{error}</Problem>
    </Card>
  );
}

function Deliveries({ data, path, csrf, reload }: Props) {
  const { busy, error, run } = useAction();
  const resend = (id: number) => void run(async () => {
    await write(`${path}/deliveries/resend`, csrf, { id });
    reload();
  });
  return (
    <Card id="deliveries" title="Recent deliveries" hint="Kept for seven days">
      {data.deliveries.length ? (
        <div className="rf-rows"><DataTable caption="Webhook deliveries" dense>
          <thead><tr><th scope="col">Event</th><th scope="col">When</th><th scope="col">Result</th><th scope="col"><span className="sr-only">Send again</span></th></tr></thead>
          <tbody>{data.deliveries.map((d) => (
            <tr key={d.id}>
              <th scope="row"><code>{d.event}</code>{d.submission_id !== null && <span className="ui-caption"> · submission {d.submission_id}</span>}</th>
              <td className="whitespace-nowrap">{dateTime(d.created_ms, zone)}</td>
              <td data-warn={d.state === "failed" || d.state === "dropped" || undefined}>
                {d.state}{d.last_status !== null && ` · ${d.last_status}`}{d.attempts > 1 && ` · ${d.attempts} attempts`}
                {d.last_error && <span className="ui-caption block">{d.last_error}</span>}
              </td>
              <td className="num rf-end"><Button size="sm" variant="ghost" disabled={busy} onClick={() => resend(d.id)}>Send again</Button></td>
            </tr>
          ))}</tbody>
        </DataTable></div>
      ) : <p className="text-dim">Nothing sent yet.</p>}
      <Problem>{error}</Problem>
    </Card>
  );
}
