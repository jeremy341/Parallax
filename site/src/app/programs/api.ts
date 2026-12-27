// Reads and writes for Parallax Review. With ?demo=1 the answers come from ./sample, which is only downloaded then,
// and nothing leaves the page.
import { useCallback, useEffect, useState } from "react";
import { isDemo, type Load } from "../api";

export class Refused extends Error {
  status: number;
  /** Who has the claim, on a 409. */
  by: string | null;
  constructor(status: number, message: string, by: string | null = null) {
    super(message);
    this.status = status;
    this.by = by;
  }
}

const TIMEOUT_MS = 20_000;

async function send<T>(method: "GET" | "POST", path: string, body?: object, signal?: AbortSignal): Promise<T> {
  if (isDemo()) {
    const { demoRequest } = await import("./sample");
    return demoRequest(method, path, body) as T;
  }
  let res: Response;
  try {
    const timeout = AbortSignal.timeout(TIMEOUT_MS);
    res = await fetch(path, {
      method,
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
      headers: { accept: "application/json", ...(body ? { "content-type": "application/json" } : {}) },
      body: body ? JSON.stringify(body) : undefined,
    });
  } catch {
    throw new Refused(0, "The server did not answer. Check the connection and try again.");
  }
  const data = res.headers.get("content-type")?.includes("json") ? await res.json().catch(() => null) : null;
  if (!res.ok) {
    const by = data?.by;
    throw new Refused(res.status, data?.error ?? (res.status === 429 ? "Too many requests. Wait a moment and try again." : `The server answered ${res.status}.`),
      typeof by === "string" ? by : by?.username ?? null);
  }
  return data as T;
}

export const read = <T>(path: string, signal?: AbortSignal) => send<T>("GET", path, undefined, signal);
export const write = <T>(path: string, csrf: string, body: object = {}) => send<T>("POST", path, { csrf, ...body });

export const problem = (error: unknown) => (error instanceof Error ? error.message : "Something went wrong. Try again.");

export const programPath = (slug: string) => `/api/programs/${encodeURIComponent(slug)}`;

/** Like `useLoad`, but it can be asked again, and keeps showing the last answer while it does. */
export function useGet<T>(path: string | null): [Load<T>, () => void] {
  const [state, setState] = useState<{ path: string; load: Load<T> }>();
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    if (path === null) return;
    const controller = new AbortController();
    read<T>(path, controller.signal).then(
      (data) => { if (!controller.signal.aborted) setState({ path, load: { state: "ready", data } }); },
      (error) => {
        if (controller.signal.aborted) return;
        const status = error instanceof Refused ? error.status : 0;
        setState({ path, load: status === 401 ? { state: "signed-out" } : status === 404 ? { state: "missing" } : { state: "error", message: problem(error) } });
      },
    );
    return () => controller.abort();
  }, [path, revision]);
  const reload = useCallback(() => setRevision((n) => n + 1), []);
  return [state && state.path === path ? state.load : { state: "loading" }, reload];
}

/** A proof picture's address. In the sample it is a drawing, not anyone's screen. */
export function pictureSrc(program: string, submission: number, request: number, at: number): string {
  if (!isDemo()) return `${programPath(program)}/submissions/${submission}/pictures/${request}/${at}`;
  const n = Math.abs(Math.floor(at / 60_000)) % 7;
  const lines = Array.from({ length: 9 }, (_, i) => {
    const x = 190 + ((i * 3 + n) % 4) * 18;
    return `<rect x="${x}" y="${76 + i * 22}" width="${90 + ((i * 47 + n * 61) % 230)}" height="9" rx="4" fill="${(i + n) % 4 ? "#4a4a52" : "#e8813f"}"/>`;
  }).join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#17171a"/>`
    + `<rect x="24" y="24" width="592" height="312" rx="12" fill="#222227"/><rect x="24" y="24" width="592" height="34" rx="12" fill="#2d2d33"/>`
    + `<rect x="40" y="76" width="120" height="240" rx="6" fill="#1c1c20"/>${lines}`
    + `<text x="320" y="47" fill="#c9c7c2" font-family="monospace" font-size="14" text-anchor="middle">Sample drawing ${n + 1} · not a real screen</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
