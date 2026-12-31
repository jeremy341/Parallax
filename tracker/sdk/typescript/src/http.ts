import { ParallaxApiError, ParallaxError, ParallaxNetworkError, ParallaxRateLimitError, ParallaxTimeoutError } from "./errors.js";

export interface ClientOptions {
  /** Where Parallax runs, such as `https://parallax.example`. `http` is accepted for this computer only. */
  baseUrl: string;
  /** Milliseconds for one request, answer included. Default 30000. */
  timeoutMs?: number;
  /** Replaces the global `fetch`. */
  fetch?: (url: string, init: RequestInit) => Promise<Response>;
}

export interface RequestOptions {
  signal?: AbortSignal;
  timeoutMs?: number;
}

export type Query = Record<string, string | number | boolean | undefined>;

export interface Call {
  method: "GET" | "POST";
  /** The route template, for error messages. The real path can hold an email address. */
  route: string;
  path: string;
  query?: Query | undefined;
  authorization?: string | undefined;
  body?: { type: string; text: string };
  /** Strings that must not show up in an error, should a server or proxy repeat them. */
  secrets?: readonly string[];
  /** The answer is a file: `data` is its bytes and content type. */
  binary?: boolean;
}

const LOOPBACK = new Set(["localhost", "127.0.0.1", "[::1]"]);

export function checkBaseUrl(raw: string): string {
  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    throw new ParallaxError("baseUrl is not a URL");
  }
  if (url.protocol !== "https:" && !(url.protocol === "http:" && LOOPBACK.has(url.hostname))) {
    throw new ParallaxError("baseUrl must be https (http only for localhost, 127.0.0.1 or [::1])");
  }
  if (url.username || url.password || url.search || url.hash) {
    throw new ParallaxError("baseUrl must not hold credentials, a query or a fragment");
  }
  return url.origin + url.pathname.replace(/\/+$/, "");
}

/** A header value that cannot make `fetch` fail with a message that repeats it. */
export function checkCredential(value: unknown, prefix: string, what: string): string {
  if (typeof value !== "string" || !value.startsWith(prefix) || !/^[\x21-\x7e]{1,256}$/.test(value)) {
    throw new ParallaxError(`${what} must start with ${prefix} and hold no spaces or control characters`);
  }
  return value;
}

/** One path segment. `.` and `..` are refused: URL parsing would drop them and reach another route. */
export function segment(value: string | number, what: string): string {
  const s = String(value);
  if (s === "" || s === "." || s === "..") throw new ParallaxError(`${what} is not usable in a path`);
  return encodeURIComponent(s);
}

export class Transport {
  readonly baseUrl: string;
  readonly #timeoutMs: number;
  readonly #fetch: (url: string, init: RequestInit) => Promise<Response>;

  constructor(options: ClientOptions) {
    this.baseUrl = checkBaseUrl(options.baseUrl);
    this.#timeoutMs = options.timeoutMs ?? 30_000;
    // Called through a wrapper: a browser's fetch refuses to run detached from `window`.
    this.#fetch = options.fetch ?? ((url, init) => globalThis.fetch(url, init));
  }

  /** One request, never repeated. */
  async send(call: Call, options: RequestOptions = {}): Promise<{ status: number; data: unknown }> {
    const url = new URL(this.baseUrl + call.path);
    for (const [name, value] of Object.entries(call.query ?? {})) {
      if (value !== undefined) url.searchParams.set(name, String(value));
    }
    const headers: Record<string, string> = { accept: "application/json" };
    if (call.authorization) headers["authorization"] = call.authorization;
    if (call.body) headers["content-type"] = call.body.type;

    const label = `${call.method} ${call.route}`;
    const timeoutMs = options.timeoutMs ?? this.#timeoutMs;
    const outer = options.signal;
    outer?.throwIfAborted();
    const abort = new AbortController();
    let timedOut = false;
    const stop = () => abort.abort(outer?.reason);
    outer?.addEventListener("abort", stop, { once: true });
    const timer = setTimeout(() => {
      timedOut = true;
      abort.abort();
    }, timeoutMs);

    let res: Response;
    let text = "";
    let bytes: Uint8Array | undefined;
    try {
      res = await this.#fetch(url.href, {
        method: call.method,
        headers,
        ...(call.body && { body: call.body.text }),
        // A redirect could carry the credential elsewhere.
        redirect: "manual",
        signal: abort.signal,
      });
      if (call.binary && res.ok) bytes = new Uint8Array(await res.arrayBuffer());
      else text = await res.text();
    } catch (e) {
      if (outer?.aborted) throw outer.reason;
      if (timedOut) throw new ParallaxTimeoutError(`${label} got no answer within ${timeoutMs} ms`);
      // The thrown value is not passed on: it can hold the URL or a header.
      const code = (e as { cause?: { code?: unknown } } | null)?.cause?.code;
      throw new ParallaxNetworkError(`${label} failed${typeof code === "string" ? ` (${code})` : ""}`);
    } finally {
      clearTimeout(timer);
      outer?.removeEventListener("abort", stop);
    }

    if (res.type === "opaqueredirect" || (res.status >= 300 && res.status < 400)) {
      throw new ParallaxNetworkError(`${label} was redirected, which is not followed`);
    }
    if (bytes) return { status: res.status, data: { content_type: res.headers.get("content-type") ?? "", bytes } };
    let data: unknown;
    try {
      data = JSON.parse(text);
    } catch {
      data = undefined;
    }
    if (!res.ok) throw apiError(label, res, data, call.secrets ?? []);
    if (data === null || typeof data !== "object") throw new ParallaxNetworkError(`${label} answered without JSON`);
    return { status: res.status, data };
  }
}

function apiError(route: string, res: Response, data: unknown, secrets: readonly string[]): ParallaxApiError {
  const body = (data ?? {}) as { error?: unknown; code?: unknown; available_secs?: unknown };
  const clean = (v: unknown) =>
    typeof v === "string" ? secrets.reduce((s, secret) => s.split(secret).join("[redacted]"), v).slice(0, 500) : undefined;
  const wait = res.headers.get("retry-after");
  const Kind = res.status === 429 ? ParallaxRateLimitError : ParallaxApiError;
  return new Kind({
    status: res.status,
    route,
    error: clean(body.error),
    code: clean(body.code),
    retryAfter: wait !== null && /^\d+$/.test(wait) ? Number(wait) : undefined,
    availableSecs: typeof body.available_secs === "number" ? body.available_secs : undefined,
  });
}
