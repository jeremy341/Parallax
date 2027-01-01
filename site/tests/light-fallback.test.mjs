import assert from "node:assert/strict";
import { test } from "node:test";
import { lightOnly } from "../src/build/light-fallback.mjs";

test("the light colour of each pair is kept", () => {
  assert.equal(lightOnly("light-dark(#fff, #000)"), "#fff");
  assert.equal(lightOnly("light-dark(#fff,#000)"), "#fff");
  assert.equal(lightOnly("light-dark(rgb(1 2 3 / .5), rgb(4, 5, 6))"), "rgb(1 2 3 / .5)");
  assert.equal(lightOnly("light-dark(var(--a), var(--b))"), "var(--a)");
  assert.equal(lightOnly("0 0 0 1px light-dark(#111, #222), 0 0 light-dark(#333, #444)"), "0 0 0 1px #111, 0 0 #333");
  assert.equal(lightOnly("#123456"), "#123456");
});
