// Settings → Webhooks, API tokens and Account log. The server's routes are in api/webhooks.rs, api_tokens.rs and
// activity.rs. A new secret or token is shown once, here, and can't be asked for again.
import { useEffect, useState, type FormEvent } from "react";
import { endpointState, EVENT_WORDS, eventName, logTime, type Endpoint } from "./account-access";
import { isDemo } from "./api";
import { change, said, useOwn } from "./own";
import { withRequestTimeout } from "./request-timeout";
import { sampleActivity, sampleTokens, sampleWebhooks } from "./settings-sample";
import { Button } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";

const caption = "ui-caption leading-relaxed";

const moment = (iso: string, timeZone: string) => logTime(Date.parse(iso) / 1000, "", timeZone);
const day = (iso: string, timeZone: string) => logTime(Date.parse(iso) / 1000, "review.view", timeZone);

function Loading({ failed, what }: { failed: boolean; what: string }) {
  return failed ? <p className="ui-caption" role="alert">Couldn't load {what}. Reload the page to try again.</p> : <p className="ui-caption">Loading…</p>;
}

/** Something shown this once, with a button to copy it. */
function Once({ title, text, value, done }: { title: string; text: string; value: string; done: () => void }) {
  const [status, setStatus] = useState("");
  // A page kept for the back button must not still hold it.
  useEffect(() => {
    const restored = (event: PageTransitionEvent) => { if (event.persisted) done(); };
    window.addEventListener("pageshow", restored);
    return () => window.removeEventListener("pageshow", restored);
  }, [done]);
  return (
    <div className="grid gap-2" role="region" aria-label={title}>
      <h3 className="ui-label">{title}</h3>
      <p className={caption}>{text}</p>
      <pre className="settings-code ui-scroll">{value}</pre>
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="primary" onClick={async () => {
          try { await navigator.clipboard.writeText(value); setStatus("Copied."); }
          catch { setStatus("Couldn't reach the clipboard. Select the text and copy it."); }
        }}>Copy</Button>
        <Button onClick={done}>Done</Button>
      </div>
      {status && <p className={caption} role="status">{status}</p>}
    </div>
  );
}

/** One change at a time, with the server's own sentence where it refuses. */
function useSend() {
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ text: string; error?: boolean }>();
  async function send<T>(path: string, body: object, done?: string): Promise<T | undefined> {
    setBusy(true);
    setNotice(undefined);
    try {
      const answer = await change<T>(path, body);
      if (done) setNotice({ text: done });
      return answer;
    } catch (error) {
      setNotice({ text: said(error), error: true });
    } finally {
      setBusy(false);
    }
  }
  const line = notice && <p className="ui-caption" role={notice.error ? "alert" : "status"}>{notice.text}</p>;
  return { busy, send, line };
}

export function WebhookSettings({ csrf, timezone }: { csrf: string; timezone: string }) {
  const { data, failed, reload } = useOwn("/api/app/webhooks", sampleWebhooks);
  const { busy, send, line } = useSend();
  const [secret, setSecret] = useState("");

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const values = new FormData(form);
    const made = await send<{ secret: string }>("/api/app/webhooks", { url: values.get("url"), events: values.getAll("events"), csrf });
    if (!made) return;
    setSecret(made.secret);
    form.reset();
    reload();
  }
  async function remove(e: Endpoint) {
    if (!window.confirm(`Delete the webhook to ${e.host}? Nothing more is sent to it.`)) return;
    if (await send("/api/app/webhooks/delete", { id: e.id, csrf }, `Deleted the webhook to ${e.host}.`)) reload();
  }

  if (!data) return <Loading failed={failed} what="your webhooks" />;
  return (
    <div className="grid gap-4">
      {data.endpoints.length === 0 ? <EmptyState title="No webhooks" text="Add an address to be told about your account there." /> : (
        <ul className="settings-list">
          {data.endpoints.map(e => (
            <li key={e.id} className="py-4 first:pt-0 last:pb-0">
              <div className="settings-item">
                <div className="min-w-0">
                  <p className="ui-mono break-all">{e.url}</p>
                  <p className={caption}>{e.events.map(eventName).join(", ")} · added {day(e.created_at, timezone)}</p>
                  <p className={caption}>{endpointState(e, iso => moment(iso, timezone))}</p>
                </div>
                <div className="settings-device-actions">
                  <Button size="sm" disabled={busy || e.disabled} aria-label={`Send a test to ${e.host}`} onClick={() => void send("/api/app/webhooks/test", { id: e.id, csrf }, `Test queued for ${e.host}. It is sent within a minute; press Check again to see the answer.`)}>Send test</Button>
                  <Button size="sm" disabled={busy} aria-label={`Delete the webhook to ${e.host}`} onClick={() => void remove(e)}>Delete</Button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}
      {data.endpoints.length > 0 && <div><Button size="sm" variant="ghost" onClick={reload}>Check again</Button></div>}
      {line}
      {secret ? <Once title="Your new signing secret" value={secret} done={() => setSecret("")}
        text="Copy it now and keep it where your receiver can read it. Parallax won't show it again. Each request is signed with it, so your receiver can check it came from here." />
        : data.endpoints.length < data.limit ? (
          <form className="settings-form-stack settings-divider settings-subsection" onSubmit={add}>
            <label className="grid gap-1"><span className="ui-label">Address</span>
              <input name="url" type="url" className="ui-control w-full" placeholder="https://" required maxLength={2000} />
            </label>
            <fieldset className="grid gap-2 border-0 p-0">
              <legend className="ui-label mb-1">Send</legend>
              {data.events.map(id => (
                <label key={id} className="flex items-start gap-2">
                  <input type="checkbox" name="events" value={id} defaultChecked={id === "day.summary"} />
                  <span>{eventName(id)}<span className="ui-caption block">{EVENT_WORDS[id]?.[1]}</span></span>
                </label>
              ))}
            </fieldset>
            <div><Button type="submit" variant="primary" disabled={busy}>Add webhook</Button></div>
          </form>
        ) : <p className={caption}>You have {data.limit} webhooks, the most there can be. Delete one to add another.</p>}
    </div>
  );
}

interface Token { id: number; name: string; prefix: string; created_at: string; expires_at: string | null; expired: boolean; last_used_at: string | null }

export function ApiTokenSettings({ csrf, timezone }: { csrf: string; timezone: string }) {
  const { data, failed, reload } = useOwn<Token[]>("/api/app/tokens", sampleTokens);
  const { busy, send, line } = useSend();
  const [token, setToken] = useState("");

  async function create(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const values = new FormData(form);
    const days = Number(values.get("days"));
    const made = await send<{ token: string }>("/api/app/tokens", { name: values.get("name"), expires_in_days: days || null, csrf });
    if (!made) return;
    setToken(made.token);
    form.reset();
    reload();
  }
  async function revoke(t: Token) {
    if (!window.confirm(`Revoke "${t.name}"? Whatever uses it stops working at once.`)) return;
    if (await send("/api/app/tokens/revoke", { id: t.id, csrf }, `Revoked ${t.name}.`)) reload();
  }

  if (!data) return <Loading failed={failed} what="your API tokens" />;
  return (
    <div className="grid gap-4">
      <p className={caption}>A token lets your own script read your data and change nothing. Send it as <code>Authorization: Bearer pat_…</code> to <code>/api/v1/users/my/stats</code> and the other read routes. Anyone who has it can read what you can.</p>
      {data.length === 0 ? <EmptyState title="No API tokens" /> : (
        <ul className="settings-list">
          {data.map(t => (
            <li key={t.id} className="py-4 first:pt-0 last:pb-0">
              <div className="settings-item">
                <div className="min-w-0">
                  <p className="ui-label break-words">{t.name}</p>
                  <p className={caption}>
                    <code>{t.prefix}…</code> · created {day(t.created_at, timezone)} · {t.expires_at ? `${t.expired ? "expired" : "expires"} ${day(t.expires_at, timezone)}` : "never expires"} · {t.last_used_at ? `last used ${moment(t.last_used_at, timezone)}` : "not used yet"}
                  </p>
                </div>
                <div className="settings-device-actions">
                  <Button size="sm" disabled={busy} aria-label={`Revoke ${t.name}`} onClick={() => void revoke(t)}>Revoke</Button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}
      {line}
      {token ? <Once title="Your new API token" value={token} done={() => setToken("")} text="Copy it now. Parallax only keeps a hash and won't show it again." /> : (
        <div className="settings-divider settings-subsection"><form className="flex flex-wrap items-end gap-2" onSubmit={create}>
          <label className="grid min-w-0 flex-1 gap-1"><span className="ui-caption">Name</span>
            <input name="name" className="ui-control w-full" required maxLength={64} placeholder="What it is for" />
          </label>
          <label className="grid gap-1"><span className="ui-caption">Expires</span>
            <select name="days" className="ui-control" defaultValue="90">
              <option value="30">In 30 days</option><option value="90">In 90 days</option><option value="365">In a year</option><option value="0">Never</option>
            </select>
          </label>
          <Button type="submit" variant="primary" disabled={busy}>Create token</Button>
        </form></div>
      )}
    </div>
  );
}

interface Logged { id: number; at: number; action: string; summary: string }
interface LogPage { items: Logged[]; next_before: number | null }

export function ActivityLog({ timezone }: { timezone: string }) {
  const { data, failed } = useOwn<LogPage>("/api/app/activity", sampleActivity);
  const [older, setOlder] = useState<LogPage>();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");

  if (!data) return <Loading failed={failed} what="your account log" />;
  const items = [...data.items, ...(older?.items ?? [])];
  const before = older ? older.next_before : data.next_before;

  async function more() {
    setProblem("");
    if (isDemo()) return setProblem("Sample data. There is nothing older.");
    setBusy(true);
    try {
      const page = await withRequestTimeout(async signal => {
        const response = await fetch(`/api/app/activity?before=${before}`, { credentials: "same-origin", cache: "no-store", headers: { Accept: "application/json" }, signal });
        if (!response.ok) throw new Error();
        return await response.json() as LogPage;
      }, 12_000, "timeout");
      setOlder(had => ({ items: [...(had?.items ?? []), ...page.items], next_before: page.next_before }));
    } catch {
      setProblem("Couldn't load older entries. Try again.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="grid gap-3">
      {items.length === 0 && before === null ? <EmptyState title="Nothing logged yet" /> : (
        <ul className="settings-list">
          {items.map(item => (
            <li key={item.id} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-2.5 first:pt-0 last:pb-0">
              <span className="min-w-0 break-words">{item.summary}</span>
              <time className="ui-mono text-dim" dateTime={new Date(item.at * 1000).toISOString().slice(0, item.action === "review.view" ? 10 : 19)}>{logTime(item.at, item.action, timezone)}</time>
            </li>
          ))}
        </ul>
      )}
      {before !== null && <div><Button size="sm" disabled={busy} onClick={() => void more()}>{busy ? "Loading…" : "Show older"}</Button></div>}
      {problem && <p className="ui-caption" role="status">{problem}</p>}
    </div>
  );
}
