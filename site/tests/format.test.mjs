import assert from "node:assert/strict";
import test from "node:test";
import { osName } from "../src/app/format.ts";

test("unknown OS names that match object properties stay plain text", () => {
  assert.equal(osName("windows"), "Windows");
  assert.equal(osName("constructor"), "constructor");
  assert.equal(osName("__proto__"), "__proto__");
});
