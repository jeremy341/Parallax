import test from "node:test";
import assert from "node:assert/strict";
import { ApiError, jsonRequest, postJSON } from "../src/app/http";

test("API preserves authorization errors and never substitutes sample data", async () => {
  const original = globalThis.fetch;
  try {
    globalThis.fetch = async () => new Response(JSON.stringify({error:"not authorized"}), {status:401,headers:{"content-type":"application/json"}});
    await assert.rejects(jsonRequest("/api/app/me"), (e: unknown) => e instanceof ApiError && e.status === 401 && e.message === "not authorized");
    globalThis.fetch = async () => new Response("<html>proxy offline</html>", {headers:{"content-type":"text/html"}});
    await assert.rejects(jsonRequest("/api/app/dashboard"), (e: unknown) => e instanceof ApiError && e.status === 502);
  } finally { globalThis.fetch = original; }
});

test("mutations bind the current CSRF token and same-origin credentials", async () => {
  const original = globalThis.fetch;
  try {
    let request: RequestInit | undefined;
    globalThis.fetch = async (_url, init) => { request=init; return new Response("{}", {headers:{"content-type":"application/json"}}); };
    await postJSON("/api/app/evidence/packet/submit", "current-token", {expected_hash:"digest",csrf:"wrong-token"});
    assert.equal(request?.method, "POST");
    assert.equal(request?.credentials, "same-origin");
    assert.deepEqual(JSON.parse(String(request?.body)), {expected_hash:"digest",csrf:"current-token"});
    await assert.rejects(jsonRequest("//example.com/steal"));
    await assert.rejects(jsonRequest("https://example.com/steal"));
  } finally { globalThis.fetch = original; }
});

