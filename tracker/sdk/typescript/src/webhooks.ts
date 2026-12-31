// Webhooks: crates/server/src/webhooks.rs (signature, request_headers, envelope).
import { ParallaxWebhookError } from "./errors.js";
import type { Submission } from "./types.js";

export type WebhookEvent =
  // Program endpoints: submissions/mod.rs (announce), decide.rs
  | { event: "submission.decided"; data: Submission & { kind: "decision" | "appeal" } }
  | { event: "submission.reopened"; data: Submission & { reason: string } }
  | { event: "submission.closed"; data: Submission }
  // A person's own endpoints: api/device.rs, webhooks.rs (summarize)
  | { event: "device.connected"; data: { device: { name: string; os: string } } }
  | { event: "device.retired"; data: { device: { name: string; os: string } } }
  | { event: "day.summary"; data: { date: string; counted_seconds: number; agent_seconds: number } }
  // api/webhooks.rs (test), web/programs.rs
  | { event: "webhook.test"; data: { message: string } };

const KNOWN: ReadonlySet<string> = new Set<WebhookEvent["event"]>([
  "submission.decided", "submission.reopened", "submission.closed",
  "device.connected", "device.retired", "day.summary", "webhook.test",
]);

export type WebhookDelivery = {
  /** `Parallax-Delivery`: the same on a retry, for dropping repeats. The signature covers it. */
  delivery: string;
  created_at: string;
} & (({ known: true } & WebhookEvent) | { known: false; event: string; data: unknown });

export interface VerifyInput {
  /** The endpoint's secret, `whsec_...`. */
  secret: string;
  /** A `Headers`, or an object such as Node's `req.headers`. */
  headers: Headers | Record<string, string | string[] | undefined>;
  /** The body exactly as received. Parsed and re-written JSON does not match the signature. */
  body: Uint8Array | ArrayBuffer | string;
  /** How far the timestamp may be from now, in seconds. Default 300. */
  toleranceSecs?: number;
  /** Unix seconds. For tests. */
  now?: number;
}

function header(headers: VerifyInput["headers"], name: string): string {
  let value: unknown;
  // By shape, not `instanceof`: frameworks bring their own `Headers`.
  if (typeof headers.get === "function") value = headers.get(name);
  else value = Object.entries(headers).find(([key]) => key.toLowerCase() === name)?.[1];
  if (typeof value !== "string" || value === "") throw new ParallaxWebhookError("missing_header");
  return value;
}

/** Every byte is compared, wherever the first difference is. */
function same(a: string, b: string): boolean {
  let difference = a.length ^ b.length;
  for (let i = 0; i < a.length; i++) difference |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return difference === 0;
}

/** Checks the signature over the raw bytes, then the age, and only then reads the body. */
export async function verifyWebhook(input: VerifyInput): Promise<WebhookDelivery> {
  const { secret, headers, body } = input;
  const tolerance = input.toleranceSecs ?? 300;
  // An empty secret would let anyone sign. `NaN` would switch the age check off.
  if (!secret) throw new TypeError("secret is required");
  if (!(tolerance >= 0)) throw new TypeError("toleranceSecs must be zero or more");
  let bytes: Uint8Array;
  if (typeof body === "string") bytes = new TextEncoder().encode(body);
  else if (body instanceof Uint8Array) bytes = body;
  else if (body instanceof ArrayBuffer) bytes = new Uint8Array(body);
  else throw new TypeError("body must be the raw bytes or text, not parsed JSON");

  // Only v2: accepting the older header too would let a replay through by leaving this one out.
  const given = header(headers, "parallax-signature-v2");
  const timestamp = header(headers, "parallax-timestamp");
  const delivery = header(headers, "parallax-delivery");

  const prefix = new TextEncoder().encode(`v2.${delivery}.${timestamp}.`);
  const signed = new Uint8Array(prefix.length + bytes.length);
  signed.set(prefix);
  signed.set(bytes, prefix.length);
  const key = await crypto.subtle.importKey(
    "raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const mac = new Uint8Array(await crypto.subtle.sign("HMAC", key, signed));
  const expected = "v2=" + Array.from(mac, (b) => b.toString(16).padStart(2, "0")).join("");
  if (!same(expected, given)) throw new ParallaxWebhookError("bad_signature");

  const now = input.now ?? Date.now() / 1000;
  if (!/^\d+$/.test(delivery)) throw new ParallaxWebhookError("bad_signature");
  if (!/^\d+$/.test(timestamp) || !(Math.abs(now - Number(timestamp)) <= tolerance)) {
    throw new ParallaxWebhookError("stale");
  }

  let parsed: { event?: unknown; created_at?: unknown; data?: unknown } | null;
  try {
    parsed = JSON.parse(new TextDecoder().decode(bytes));
  } catch {
    throw new ParallaxWebhookError("bad_body");
  }
  if (typeof parsed?.event !== "string" || typeof parsed.created_at !== "string" || !parsed.data) {
    throw new ParallaxWebhookError("bad_body");
  }
  return {
    delivery,
    known: KNOWN.has(parsed.event),
    event: parsed.event,
    created_at: parsed.created_at,
    data: parsed.data,
  } as WebhookDelivery;
}
