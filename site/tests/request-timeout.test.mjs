import assert from "node:assert/strict";
import test from "node:test";

const timeoutModule = await import("../src/app/request-timeout.ts").catch((error) => {
  if (error.code === "ERR_MODULE_NOT_FOUND") return {};
  throw error;
});

test("a stalled request is aborted and returns the timeout message", async () => {
  assert.equal(typeof timeoutModule.withRequestTimeout, "function");
  let requestSignal;
  const request = timeoutModule.withRequestTimeout((signal) => {
    requestSignal = signal;
    return new Promise((resolve, reject) => {
      signal.addEventListener("abort", () => reject(new Error("aborted")), { once: true });
    });
  }, 10, "The request timed out.");

  await assert.rejects(request, /The request timed out\./);
  assert.equal(requestSignal.aborted, true);
});

test("request cancellation remains available to callers", async () => {
  assert.equal(typeof timeoutModule.withRequestTimeout, "function");
  const parent = new AbortController();
  let requestSignal;
  const request = timeoutModule.withRequestTimeout((signal) => {
    requestSignal = signal;
    return new Promise((resolve, reject) => {
      signal.addEventListener("abort", () => reject(new Error("cancelled")), { once: true });
    });
  }, 1_000, "The request timed out.", parent.signal);

  parent.abort();
  await assert.rejects(request, /cancelled/);
  assert.equal(requestSignal.aborted, true);
});
