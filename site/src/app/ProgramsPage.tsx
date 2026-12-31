// /app/programs/: what a program's lead manages. Keys, return addresses, the client secret and the submit link.
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { Gate, Shell } from "./Shell";
import { useMe, type Load } from "./api";
import { ago } from "./format";
import { withRequestTimeout } from "./request-timeout";
import { Button } from "./ui/Button";
import { PageHead } from "./ui/calm";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

interface Home { csrf: string; can_create: boolean; programs: { slug: string; name: string; verified: boolean }[] }
interface Key { prefix: string; name: string; created_ms: number; last_used_ms: number | null }
interface Developers {
  client_id: string; has_secret: boolean; addresses: string[]; connected: number; keys: Key[];
  form_url: string; submit_url: string;
}

const control = "ui-control w-full max-w-full";

async function call<T>(path: string, body?: object): Promise<T> {
  return withRequestTimeout(async signal => {
    const response = await fetch(path, {
      method: body ? "POST" : "GET", credentials: "same-origin", cache: "no-store", signal,
      headers: body ? { Accept: "application/json", "Content-Type": "application/json" } : { Accept: "application/json" },
      body: body ? JSON.stringify(body) : undefined,
    });
    const result = await response.json().catch(() => null) as (T & { error?: string }) | null;
    if (!response.ok || !result) throw new Error(result?.error ?? "Couldn't do that. Refresh the page and try again.");
    return result;
  }, 20_000, "The server took too long to respond.");
}

/** One thing at a time: runs it, and keeps what went wrong. */
function useAction() {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  async function run(action: () => Promise<void>) {
    if (pending) return;
    setPending(true);
    setError("");
    try {
      await action();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Couldn't do that.");
    } finally {
      setPending(false);
    }
  }
  return { pending, error, run };
}

const submitted = (event: FormEvent<HTMLFormElement>) => {
  event.preventDefault();
  return new FormData(event.currentTarget);
};

function Program({ slug, name, verified, csrf }: { slug: string; name: string; verified: boolean; csrf: string }) {
  const base = `/api/programs/${slug}/developers`;
  const [data, setData] = useState<Developers>();
  const [shown, setShown] = useState<{ label: string; value: string }>();
  const [saved, setSaved] = useState("");
  const { pending, error, run } = useAction();
  const load = useCallback(async () => setData(await call<Developers>(base)), [base]);
  useEffect(() => { void run(load); }, [load]);

  const save = (path: string, body: object, done: string) => run(async () => {
    setSaved("");
    await call(`${base}/${path}`, { ...body, csrf });
    await load();
    setSaved(done);
  });

  return <Widget title={name} meta={`Client ID ${slug}${verified ? "" : " · Not verified"}${data ? ` · ${data.connected} connected` : ""}`}>
    {error && <p className="ui-label" role="alert">{error}</p>}
    {saved && <p className="ui-caption" role="status">{saved}</p>}
    {!data ? <p className="ui-caption">Loading</p> : <div className="grid gap-5">
      {shown && <p className="grid gap-1" role="status">
        <span className="ui-label">{shown.label}. It is shown only this once.</span>
        <code className="ui-mono break-all">{shown.value}</code>
      </p>}

      <section className="grid gap-2">
        <h3 className="ui-label">API keys</h3>
        {data.keys.length === 0 ? <p className="ui-caption">No keys.</p> : <ul className="grid gap-2">
          {data.keys.map(key => <li key={key.prefix} className="flex flex-wrap items-center justify-between gap-2">
            <span className="min-w-0 break-words">{key.name || "Unnamed"} <span className="ui-mono text-dim">{key.prefix}…</span>{" "}
              <span className="ui-caption">{key.last_used_ms ? `used ${ago((Date.now() - key.last_used_ms) / 1000)}` : "never used"}</span></span>
            <Button size="sm" disabled={pending} aria-label={`Revoke ${key.prefix}`}
              onClick={() => { if (window.confirm(`Revoke ${key.prefix}? Anything using it stops working.`)) void save("keys/revoke", { prefix: key.prefix }, "Key revoked."); }}>Revoke</Button>
          </li>)}
        </ul>}
        <form className="flex flex-wrap items-center gap-2" onSubmit={event => {
          const form = submitted(event);
          void run(async () => {
            const made = await call<{ key: string }>(`${base}/keys`, { name: form.get("name"), csrf });
            setShown({ label: "New API key", value: made.key });
            await load();
          });
        }}>
          <input className="ui-control" name="name" maxLength={64} placeholder="Name, for example site" aria-label="Name of the new key" />
          <Button size="sm" type="submit" disabled={pending}>Make a key</Button>
        </form>
      </section>

      <form className="grid justify-items-start gap-2" onSubmit={event => {
        const form = submitted(event);
        void save("addresses", { addresses: String(form.get("addresses")).split("\n") }, "Return addresses saved.");
      }}>
        <label className="ui-label" htmlFor={`${slug}-addresses`}>Return addresses, one per line</label>
        <textarea id={`${slug}-addresses`} className={control} name="addresses" rows={3} key={data.addresses.join("\n")} defaultValue={data.addresses.join("\n")} />
        <p className="ui-caption">Changing them can disconnect people who connected through a removed one.</p>
        <Button size="sm" type="submit" disabled={pending}>Save addresses</Button>
      </form>

      <section className="grid justify-items-start gap-2">
        <h3 className="ui-label">Client secret</h3>
        <p className="ui-caption">{data.has_secret ? "A secret is set. Making a new one stops the old one." : "No secret. A browser or desktop app does not need one."}</p>
        <Button size="sm" disabled={pending} onClick={() => {
          if (data.has_secret && !window.confirm("Replace the secret? The old one stops working at once.")) return;
          void run(async () => {
            const made = await call<{ client_secret: string }>(`${base}/secret`, { csrf });
            setShown({ label: "New client secret", value: made.client_secret });
            await load();
          });
        }}>Make a secret</Button>
      </section>

      <form className="grid justify-items-start gap-2" onSubmit={event => {
        const form = submitted(event);
        void save("form", { url: form.get("url") }, "Submit link saved.");
      }}>
        <label className="ui-label" htmlFor={`${slug}-form`}>Your form, for the submit link</label>
        <input id={`${slug}-form`} className={control} name="url" type="text" key={data.form_url} defaultValue={data.form_url} placeholder="https://forms.example.com/f?hours={hours}&claim={claim_id}" />
        <p className="ui-caption">Parallax fills {"{hours}, {claim_id}, {user_id}, {username}, {project}, {from} and {to}"}. A person can edit a filled form, so fetch the claim by its ID. Leave empty to turn the link off.</p>
        {data.form_url && <p className="ui-caption">Send people to <code className="ui-mono break-all">{data.submit_url}</code></p>}
        <Button size="sm" type="submit" disabled={pending}>Save form</Button>
      </form>
    </div>}
  </Widget>;
}

function Programs() {
  const [load, setLoad] = useState<Load<Home>>({ state: "loading" });
  const { pending, error, run } = useAction();
  const refresh = useCallback(async () => setLoad({ state: "ready", data: await call<Home>("/api/programs") }), []);
  useEffect(() => { void refresh().catch(e => setLoad({ state: "error", message: (e as Error).message })); }, [refresh]);

  return <Gate load={load}>{data => <div className="grid gap-4">
    {data.programs.length === 0 && <EmptyState title="You run no program" text="Make one to get API keys and a submit link." />}
    {data.programs.map(p => <Program key={p.slug} {...p} csrf={data.csrf} />)}
    {data.can_create && <Widget title="Make a program">
      <form className="flex flex-wrap items-center gap-2" onSubmit={event => {
        const form = submitted(event);
        void run(async () => {
          await call("/api/programs", { slug: form.get("slug"), name: form.get("name"), csrf: data.csrf });
          await refresh();
        });
      }}>
        <input className="ui-control" name="name" required maxLength={64} placeholder="Name" aria-label="Program name" />
        <input className="ui-control" name="slug" required maxLength={32} placeholder="short-id" aria-label="Short ID, used as the client ID" />
        <Button size="sm" type="submit" disabled={pending}>Make program</Button>
      </form>
      {error && <p className="ui-label mt-2" role="alert">{error}</p>}
    </Widget>}
  </div>}</Gate>;
}

export default function ProgramsPage() {
  const account = useMe();
  return <Shell programsPage account={account}>
    <PageHead title="Programs">How your program reads Parallax. <a className="underline" href="/docs/programs/">API docs</a></PageHead>
    {account.state === "ready" ? <Programs /> : <Gate load={account}>{() => null}</Gate>}
  </Shell>;
}
