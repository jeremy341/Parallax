import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const script = readFileSync(new URL("../public/theme.js", import.meta.url), "utf8");

/** Runs theme.js against a made-up page with this stored choice. */
function page(stored) {
  const meta = (content, media) => ({ content, media, dataset: {} });
  const metas = [meta("#light", "light"), meta("#dark", "dark")];
  const root = { dataset: {} };
  const listeners = {};
  const state = { stored };
  vm.runInNewContext(script, {
    document: {
      documentElement: root,
      querySelectorAll: () => metas,
      querySelector: (selector) => metas.find((m) => selector.includes(`"${m.media}"`)),
    },
    localStorage: { getItem: () => state.stored },
    addEventListener: (name, run) => (listeners[name] = run),
  });
  return { root, metas, state, listeners };
}

test("no stored choice leaves the system in charge", () => {
  for (const stored of [null, "system", "purple"]) {
    const { root, metas } = page(stored);
    assert.equal(root.dataset.appearance, undefined);
    assert.deepEqual(metas.map((m) => m.content), ["#light", "#dark"]);
  }
});

test("a choice is put on the page and taken off again", () => {
  const { root, metas, state, listeners } = page("dark");
  assert.equal(root.dataset.appearance, "dark");
  assert.deepEqual(metas.map((m) => m.content), ["#dark", "#dark"]);
  state.stored = "light";
  listeners["parallax:appearance"]();
  assert.deepEqual(metas.map((m) => m.content), ["#light", "#light"]);
  state.stored = null;
  listeners.storage();
  assert.equal(root.dataset.appearance, undefined);
  assert.deepEqual(metas.map((m) => m.content), ["#light", "#dark"]);
});
