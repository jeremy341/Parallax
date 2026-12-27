// The only thing that talks to the Rust server. `send` is the one place where demo mode swaps the server for made-up data.
import type * as T from "./types";

export class ApiError extends Error {
  constructor(public status: number, message: string, public code: string | null = null) {
    super(message);
    this.name = "ApiError";
  }
}

/** What is taken from the visitor's request: the session cookie, and on writes the Origin the server checks. */
export interface Caller { cookie: string | null; origin: string | null }
export type Send = (method: "GET" | "POST", path: string, body: unknown, caller: Caller) => Promise<unknown>;

const SESSION = ["__Host-parallax_session", "parallax_session"];
const TIMEOUT_MS = 10_000;

export function sessionCookie(get: (name: string) => string | undefined): string | null {
  for (const name of SESSION) {
    const value = get(name);
    if (value && /^[\w.~+/=-]{1,200}$/.test(value)) return `${name}=${value}`;
  }
  return null;
}

export const httpSend: Send = async (method, path, body, caller) => {
  const base = (process.env.PARALLAX_SERVER_URL || "http://127.0.0.1:8787").replace(/\/+$/, "");
  const headers: Record<string, string> = { accept: "application/json" };
  if (caller.cookie) headers.cookie = caller.cookie;
  if (method === "POST") {
    headers["content-type"] = "application/json";
    if (caller.origin) headers.origin = caller.origin;
  }
  let response: Response;
  try {
    response = await fetch(base + path, {
      method,
      headers,
      body: method === "POST" ? JSON.stringify(body ?? {}) : undefined,
      cache: "no-store",
      redirect: "manual",
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch {
    throw new ApiError(503, "The server is not answering. Try again in a moment.");
  }
  const data = (await response.json().catch(() => null)) as { error?: unknown; code?: unknown } | null;
  if (response.ok && data !== null) return data;
  const message = typeof data?.error === "string" ? data.error : fallback(response.status);
  const status = response.ok || response.status < 400 ? 502 : response.status;
  throw new ApiError(status, message, typeof data?.code === "string" ? data.code : null);
};

function fallback(status: number): string {
  if (status === 401) return "Sign in first.";
  if (status === 404) return "Not found.";
  if (status === 429) return "Too many requests. Wait a moment and try again.";
  return "The server did not answer properly. Try again in a moment.";
}

export async function chosenSend(): Promise<Send> {
  return process.env.REVIEW_DEMO === "1" ? (await import("./demo")).demoSend : httpSend;
}

const enc = encodeURIComponent;

export function queryString(query: object): string {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== null && value !== "") params.set(key, String(value));
  }
  return params.size ? `?${params}` : "";
}

// Newer row fields may be missing from an older server.
const row = (r: T.QueueRow): T.QueueRow => ({
  ...r, held: r.held ?? false, fraud: r.fraud ?? null, banned: r.banned ?? false, first_by: r.first_by ?? null,
  decided: r.decided ?? null, ban: r.ban ?? null, fraud_score: r.fraud_score ?? null, fraud_note: r.fraud_note ?? null, appealed_ms: r.appealed_ms ?? null,
});

type Saved = { saved: boolean; status?: T.Status };
type Secret = { csrf: string };

export function createApi(send: Send, caller: Caller) {
  const get = <R>(path: string) => send("GET", path, undefined, caller) as Promise<R>;
  const post = <R = Saved>(path: string, body: object) => send("POST", path, body, caller) as Promise<R>;
  const at = (p: string, rest = "") => `/api/programs/${enc(p)}${rest}`;
  const sub = (p: string, id: number, rest = "") => at(p, `/submissions/${enc(id)}${rest}`);

  return {
    home: () => get<T.Home>("/api/programs"),
    createProgram: (body: Secret & { slug: string; name: string }) => post<{ slug: string }>("/api/programs", body),
    invitation: (code: string) => get<T.Invitation>(`/api/programs/invites/${enc(code)}`),
    join: (code: string, body: Secret) => post<{ slug: string }>(`/api/programs/invites/${enc(code)}`, body),

    desk: (p: string) => get<T.Desk>(at(p)),
    async queue(p: string, query: T.QueueQuery = {}): Promise<T.Queue> {
      const q = await get<T.Queue>(at(p, `/queue${queryString(query)}`));
      const rows = q.rows.map(row);
      return { ...q, rows, total: q.total ?? rows.length, page: q.page ?? 1, size: q.size ?? Math.max(rows.length, 1) };
    },
    next: (p: string, body: Secret & { show?: T.Show }) => post<{ id: number | null }>(at(p, "/next"), body),

    submission: (p: string, id: number, show?: T.Show) => get<T.Workspace>(sub(p, id, queryString({ show }))),
    claim: (p: string, id: number, body: Secret & { take_over?: boolean }) => post<{ claim: T.Claim }>(sub(p, id, "/claim"), body),
    release: (p: string, id: number, body: Secret) => post(sub(p, id, "/release"), body),
    decide: (p: string, id: number, body: Secret & T.DecisionForm) => post(sub(p, id, "/decision"), body),
    second: (p: string, id: number, body: Secret & { agree: boolean; note: string; version: number }) => post(sub(p, id, "/second"), body),
    note: (p: string, id: number, body: Secret & { body: string }) => post(sub(p, id, "/notes"), body),
    recheck: (p: string, id: number, body: Secret) => post(sub(p, id, "/recheck"), body),
    reopen: (p: string, id: number, body: Secret & { reason: string }) => post(sub(p, id, "/reopen"), body),
    proof: (p: string, id: number, request: number, body: Secret & { decision: "ok" | "not_ok"; note: string }) => post(sub(p, id, `/proof/${enc(request)}`), body),
    ban: (p: string, id: number, body: Secret & { confirm: boolean; note: string; version: number }) => post(sub(p, id, "/ban"), body),
    hold: (p: string, id: number, body: Secret & { reason: string }) => post(sub(p, id, "/hold"), body),
    unhold: (p: string, id: number, body: Secret) => post(sub(p, id, "/unhold"), body),
    fraud: (p: string, id: number, body: Secret & ({ ask: true; note: string } | { score: number; note: string })) => post(sub(p, id, "/fraud"), body),

    log: (p: string, query: { reviewer?: string; outcome?: string; q?: string; page?: number; size?: number } = {}) => get<T.Log>(at(p, `/log${queryString(query)}`)),
    stats: (p: string, query: { days?: 7 | 30 | 0; reviewer?: string } = {}) => get<T.Stats>(at(p, `/stats${queryString(query)}`)),
    audit: (p: string, query: { page?: number; size?: number } = {}) => get<T.Paged<T.AuditRow>>(at(p, `/audit${queryString(query)}`)),
    bans: (p: string) => get<{ rows: T.Ban[] }>(at(p, "/bans")),
    liftBan: (p: string, body: Secret & { id: number; reason: string }) => post(at(p, "/bans/lift"), body),

    guidelines: (p: string) => get<T.Guidelines>(at(p, "/guidelines")),
    saveGuidelines: (p: string, body: Secret & { text: string; read_again: boolean }) => post(at(p, "/guidelines"), body),
    readGuidelines: (p: string, body: Secret & { version: number }) => post(at(p, "/guidelines/read"), body),
    saveFields: (p: string, body: Secret & { fields: T.Field[] }) => post(at(p, "/fields"), body),
    replies: (p: string) => get<{ team: T.Reply[]; mine: T.Reply[] }>(at(p, "/replies")),
    saveMyReplies: (p: string, body: Secret & { replies: T.Reply[] }) => post(at(p, "/replies/mine"), body),
    settings: (p: string) => get<T.Settings>(at(p, "/settings")),
    saveSettings: (p: string, body: Secret & T.SettingsForm) => post(at(p, "/settings"), body),

    async team(p: string): Promise<T.Team> {
      const t = await get<T.Team>(at(p, "/team"));
      const members = t.members.map((m) => {
        const past = t.reviewed?.find((r) => r.username === m.username);
        return { ...m, markers: m.markers ?? [], decided: m.decided ?? past?.decided ?? 0, last_ms: m.last_ms ?? past?.last_ms ?? null };
      });
      return { members, invites: t.invites ?? [], reviewed: t.reviewed ?? [] };
    },
    invite: (p: string, body: Secret & { role: T.Role }) => post<{ url: string }>(at(p, "/team/invite"), body),
    uninvite: (p: string, body: Secret & { id: number }) => post(at(p, "/team/uninvite"), body),
    setRole: (p: string, body: Secret & { username: string; role: T.Role }) => post(at(p, "/team/role"), body),
    setMarkers: (p: string, body: Secret & { username: string; markers: T.Marker[] }) => post(at(p, "/team/markers"), body),
    removeMember: (p: string, body: Secret & { username: string }) => post(at(p, "/team/remove"), body),

    developers: (p: string) => get<T.Developers>(at(p, "/developers")),
    saveAddresses: (p: string, body: Secret & { addresses: string[] }) => post<{ disconnected: number }>(at(p, "/developers/addresses"), body),
    newSecret: (p: string, body: Secret) => post<{ client_secret: string }>(at(p, "/developers/secret"), body),
    newKey: (p: string, body: Secret & { name: string }) => post<{ key: string; prefix: string }>(at(p, "/developers/keys"), body),
    revokeKey: (p: string, body: Secret & { prefix: string }) => post(at(p, "/developers/keys/revoke"), body),
    newWebhook: (p: string, body: Secret & { url: string }) => post<{ id: number; secret: string }>(at(p, "/developers/webhooks"), body),
    deleteWebhook: (p: string, body: Secret & { id: number }) => post(at(p, "/developers/webhooks/delete"), body),
    testWebhook: (p: string, body: Secret & { id: number }) => post(at(p, "/developers/webhooks/test"), body),
    resendDelivery: (p: string, body: Secret & { id: number }) => post(at(p, "/developers/deliveries/resend"), body),
  };
}

export type Api = ReturnType<typeof createApi>;
