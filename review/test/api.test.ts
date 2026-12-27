import { afterEach, describe, expect, test } from "bun:test";
import { ApiError, createApi, httpSend, sessionCookie } from "@/lib/api";

const real = globalThis.fetch;
afterEach(() => void (globalThis.fetch = real));

function answer(status: number, body: string) {
  const calls: { url: string; init: RequestInit }[] = [];
  globalThis.fetch = (async (url: string, init: RequestInit) => {
    calls.push({ url, init });
    return new Response(body, { status });
  }) as typeof fetch;
  return calls;
}
const api = createApi(httpSend, { cookie: "parallax_session=abc", origin: "https://parallax.example" });
const failure = (promise: Promise<unknown>) => promise.then(() => null, (e: ApiError) => [e.status, e.message, e.code]);

describe("talking to the server", () => {
  test("keeps the server's sentence and code", async () => {
    answer(409, '{"error":"This submission is on hold.","code":"held"}');
    expect(await failure(api.desk("jam"))).toEqual([409, "This submission is on hold.", "held"]);
  });

  test("has its own words when the server sends none", async () => {
    answer(429, "slow down");
    expect(await failure(api.home())).toEqual([429, "Too many requests. Wait a moment and try again.", null]);
    answer(200, "<html>");
    expect((await failure(api.home()))![0]).toBe(502);
    answer(302, "");
    expect((await failure(api.home()))![0]).toBe(502);
    globalThis.fetch = (async () => { throw new TypeError("refused"); }) as unknown as typeof fetch;
    expect((await failure(api.home()))![0]).toBe(503);
  });

  test("sends the cookie, and the Origin only on writes, never from a cache", async () => {
    const calls = answer(200, '{"rows":[]}');
    await api.bans("a/b");
    await api.note("jam", 3, { csrf: "c", body: "hi" });
    expect(calls[0].url).toBe("http://127.0.0.1:8787/api/programs/a%2Fb/bans");
    expect(calls[0].init.cache).toBe("no-store");
    expect(calls[0].init.headers).toEqual({ accept: "application/json", cookie: "parallax_session=abc" });
    expect(calls[1].init.headers).toMatchObject({ origin: "https://parallax.example", "content-type": "application/json" });
    expect(calls[1].init.body).toBe('{"csrf":"c","body":"hi"}');
  });

  test("an older server's rows get the newer fields", async () => {
    answer(200, '{"counts":{},"oldest_ms":null,"rows":[{"id":1}]}');
    expect(await api.queue("jam")).toMatchObject({ total: 1, page: 1, rows: [{ id: 1, held: false, fraud: null, banned: false, first_by: null }] });
  });

  test("only the session cookie is passed on", () => {
    const jar: Record<string, string> = { theme: "dark", parallax_session: "abc" };
    expect(sessionCookie((name) => jar[name])).toBe("parallax_session=abc");
    expect(sessionCookie(() => "a; b")).toBeNull();
  });
});
