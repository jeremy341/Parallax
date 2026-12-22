/**
 * Adapted from Datadog Trajectory's capture-queue.ts at 54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4
 * Apache-2.0, copyright 2026 Datadog, Inc. See LICENSE-APACHE-2.0 and UPSTREAM.md.
 * Only the bounded, pure snapshot function is included. No capture runtime,
 * server, account, binary, egress, or upstream SDK is required by this helper.
 */
import { types } from "node:util";

const MAX_CAPTURE_EVENT_BYTES = 256 * 1024;
const MAX_PAYLOAD_NODES = 4096;
const MAX_PAYLOAD_DEPTH = 24;

export function snapshotParallaxPayload(value: unknown): unknown {
    let nodes = 0;
    let bytes = 0;
    const ancestors = new Set<object>();
    const charge = (size: number) => {
        bytes += size;
        if (bytes > MAX_CAPTURE_EVENT_BYTES) throw new Error("capture payload too large");
    };
    const copy = (item: unknown, depth: number): unknown => {
        if (++nodes > MAX_PAYLOAD_NODES || depth > MAX_PAYLOAD_DEPTH) throw new Error("capture payload too complex");
        charge(8);
        if (typeof item === "string") {
            if (item.length > MAX_CAPTURE_EVENT_BYTES) throw new Error("capture string too large");
            charge(Buffer.byteLength(item, "utf8"));
            // Detach sliced/rope strings from arbitrarily large client-owned
            // backing storage. UTF-16 preserves lone surrogates exactly.
            return Buffer.from(item, "utf16le").toString("utf16le");
        }
        if (item === null || typeof item === "boolean") return item;
        if (typeof item === "number") {
            if (!Number.isFinite(item)) throw new Error("capture payload is not JSON");
            return item;
        }
        if (typeof item !== "object") throw new Error("capture payload is not JSON");
        if (types.isProxy(item)) throw new Error("capture payload is a proxy");
        const prototype = Object.getPrototypeOf(item);
        if (prototype !== (Array.isArray(item) ? Array.prototype : Object.prototype) && prototype !== null) throw new Error("capture payload is not plain JSON");
        if (Array.isArray(item) && item.length > MAX_PAYLOAD_NODES) throw new Error("capture array too large");
        if (ancestors.has(item)) throw new Error("cyclic capture payload");
        ancestors.add(item);
        const result: Record<string, unknown> | unknown[] = Array.isArray(item) ? [] : Object.create(null);
        // Enumerate only own keys. for-in also scans shared prototypes even
        // when inherited values are skipped or traversal stops at the first one.
        const keys = Object.keys(item);
        if (keys.length > MAX_PAYLOAD_NODES - nodes) throw new Error("capture payload too complex");
        for (const key of keys) {
            const descriptor = Object.getOwnPropertyDescriptor(item, key);
            if (!descriptor) continue;
            if (!("value" in descriptor)) throw new Error("capture payload has an accessor");
            if (key.length > MAX_CAPTURE_EVENT_BYTES) throw new Error("capture key too large");
            charge(Buffer.byteLength(key, "utf8") + 4);
            const ownedKey = Buffer.from(key, "utf16le").toString("utf16le");
            Object.defineProperty(result, ownedKey, { value: copy(descriptor.value, depth + 1), enumerable: true, configurable: true, writable: true });
        }
        if (Array.isArray(item)) (result as unknown[]).length = item.length;
        ancestors.delete(item);
        return result;
    };
    return copy(value, 0);
}


