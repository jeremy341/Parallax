import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { contrast, LANGUAGE_NAMES, languageColour, LEAST, TRACK } from "../src/app/language-colours.ts";

test("every language colour shows on its track in both themes", () => {
  for (const name of LANGUAGE_NAMES) {
    const colour = languageColour(name);
    for (const theme of ["light", "dark"]) assert(contrast(colour[theme], TRACK[theme]) >= LEAST[theme], `${name} ${theme} ${colour[theme]}`);
  }
});

test("names are matched loosely and unknown ones get no colour", () => {
  assert.deepEqual(languageColour("TypeScript"), languageColour("typescript"));
  assert.notDeepEqual(languageColour("C"), languageColour("C++"));
  assert.equal(languageColour(""), undefined);
  assert.equal(languageColour("Brainfuck"), undefined);
});

test("the colours are the desktop app's", () => {
  const desktop = readFileSync(new URL("../../apps/desktop/src/lib/data/brand.ts", import.meta.url), "utf8");
  const site = readFileSync(new URL("../src/app/language-colours.ts", import.meta.url), "utf8");
  const pairs = (text) => new Map([...text.split(/editor:|\/\*\* The bar/)[0].matchAll(/["']?([\w+#]+)["']?:\s*["'](#[0-9a-f]{6})["']/g)].map((m) => [m[1], m[2]]));
  assert.deepEqual(pairs(site), pairs(desktop));
});
