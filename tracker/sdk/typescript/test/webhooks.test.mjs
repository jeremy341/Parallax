// Signing as in crates/server/src/webhooks.rs: its test `v2_also_covers_the_delivery_id` gives the secret, delivery,
// time and body below, and `request_headers` the header names. node:crypto signs here, independently of the SDK.
import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import test from "node:test";
import { ParallaxWebhookError, verifyWebhook } from "../dist/index.js";

const secret = "whsec_test";
const now = 1_800_000_000;
const body = '{"event":"device.connected","data":{}}';
const sign = (raw, at = now, key = secret, id = 17) =>
  "v2=" + createHmac("sha256", key).update(`v2.${id}.${at}.`).update(raw).digest("hex");
const headers = (raw, at = now) => ({
  "parallax-signature-v2": sign(raw, at), "parallax-timestamp": String(at), "parallax-delivery": "17",
  "parallax-event": "device.connected",
});
// webhooks.rs (envelope)
const envelope = (event, data) => JSON.stringify({ event, created_at: "2027-01-01T00:00:00Z", data });
const refused = (input, reason) => assert.rejects(verifyWebhook({ secret, now, ...input }),
  (e) => e instanceof ParallaxWebhookError && e.reason === reason && !e.message.includes(secret));

test("a fixed signature, computed outside the SDK, so the format cannot drift with the helper", async () => {
  const raw = envelope("device.connected", { device: { name: "ada-laptop", os: "linux" } });
  const got = await verifyWebhook({ secret, now, body: raw, headers: {
    "parallax-signature-v2": "v2=0651a2718701aeea36e33a53827b94c1277375de41ceedfa312ba20965607978",
    "parallax-timestamp": String(now), "parallax-delivery": "17",
  } });
  assert.deepEqual([got.known, got.event, got.delivery, got.data.device.name], [true, "device.connected", "17", "ada-laptop"]);
});

test("string, bytes, ArrayBuffer, Headers and capitalised header names", async () => {
  const raw = envelope("day.summary", { date: "2027-01-01", counted_seconds: 3600, agent_seconds: 0 });
  const bytes = new TextEncoder().encode(raw);
  for (const form of [raw, bytes, bytes.buffer, Buffer.from(raw)]) {
    assert.equal((await verifyWebhook({ secret, now, body: form, headers: headers(raw) })).event, "day.summary");
  }
  await verifyWebhook({ secret, now, body: raw, headers: new Headers(headers(raw)) });
  const upper = Object.fromEntries(Object.entries(headers(raw)).map(([k, v]) => [k.toUpperCase(), v]));
  await verifyWebhook({ secret, now, body: raw, headers: upper });
});

test("another time, body or secret does not match", async () => {
  const raw = envelope("webhook.test", { message: "This is a test event from Parallax." });
  await refused({ body: raw, headers: { ...headers(raw), "parallax-timestamp": String(now + 1) } }, "bad_signature");
  await refused({ body: raw + " ", headers: headers(raw) }, "bad_signature");
  await refused({ body: raw, headers: { ...headers(raw), "parallax-signature-v2": sign(raw, now, "whsec_other") } }, "bad_signature");
  await refused({ body: raw, headers: { ...headers(raw), "parallax-signature-v2": sign(raw).slice(0, -1) } }, "bad_signature");
  await refused({ body: raw, headers: { ...headers(raw), "parallax-signature-v2": undefined } }, "missing_header");
  await refused({ body: raw, headers: { ...headers(raw), "parallax-delivery": undefined } }, "missing_header");
  // A captured request replayed under a new id, and one that only carries the older signature.
  await refused({ body: raw, headers: { ...headers(raw), "parallax-delivery": "18" } }, "bad_signature");
  const v1 = "v1=" + createHmac("sha256", secret).update(`${now}.`).update(raw).digest("hex");
  await refused({ body: raw, headers: { ...headers(raw), "parallax-signature-v2": undefined, "parallax-signature": v1 } },
    "missing_header");
});

test("the timestamp is checked both ways", async () => {
  const raw = envelope("webhook.test", { message: "x" });
  for (const at of [now - 300, now + 300]) await verifyWebhook({ secret, now, body: raw, headers: headers(raw, at) });
  for (const at of [now - 301, now + 301]) await refused({ body: raw, headers: headers(raw, at) }, "stale");
  await verifyWebhook({ secret, now, body: raw, headers: headers(raw, now - 900), toleranceSecs: 1000 });
});

test("settings that would switch a check off are refused", async () => {
  const raw = envelope("webhook.test", { message: "x" });
  await assert.rejects(verifyWebhook({ secret: "", now, body: raw, headers: headers(raw) }), TypeError);
  await assert.rejects(verifyWebhook({ secret, now, body: raw, headers: headers(raw), toleranceSecs: NaN }), TypeError);
  await assert.rejects(verifyWebhook({ secret, now, body: JSON.parse(raw), headers: headers(raw) }), TypeError);
});

test("a signed body that is not an event, and an event this version does not know", async () => {
  for (const raw of ["not json", "null", '{"event":"x"}', body.replace('"data":{}', '"data":null')]) {
    await refused({ body: raw, headers: headers(raw) }, "bad_body");
  }
  const raw = envelope("something.new", { a: 1 });
  const got = await verifyWebhook({ secret, now, body: raw, headers: headers(raw) });
  assert.deepEqual([got.known, got.event, got.data], [false, "something.new", { a: 1 }]);
});
