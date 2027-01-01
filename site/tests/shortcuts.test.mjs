import assert from "node:assert/strict";
import { test } from "node:test";
import { matches, PAGE_KEYS, shortcutFor } from "../src/app/shortcuts.ts";

const idle = { typing: false, waiting: false, letters: true };

test("nothing is a shortcut while typing or composing", () => {
  for (const e of [{ key: "k", ctrlKey: true }, { key: "?", shiftKey: true }, { key: "g" }]) {
    assert.equal(shortcutFor(e, { ...idle, typing: true }), null);
    assert.equal(shortcutFor({ ...e, isComposing: true }, idle), null);
  }
});

test("Ctrl or Cmd+K opens the palette, and the browser keeps its other chords", () => {
  assert.deepEqual(shortcutFor({ key: "k", ctrlKey: true }, idle), { do: "palette" });
  assert.deepEqual(shortcutFor({ key: "K", metaKey: true }, idle), { do: "palette" });
  for (const e of [{ key: "k", ctrlKey: true, shiftKey: true }, { key: "k", ctrlKey: true, altKey: true }, { key: "1", ctrlKey: true }]) assert.equal(shortcutFor(e, idle), null);
});

test("G then a letter goes to a page", () => {
  assert.deepEqual(shortcutFor({ key: "g" }, idle), { do: "wait" });
  assert.deepEqual(shortcutFor({ key: "r" }, { ...idle, waiting: true }), { do: "go", page: "trends" });
  assert.equal(shortcutFor({ key: "z" }, { ...idle, waiting: true }), null);
  assert.equal(shortcutFor({ key: "t" }, idle), null);
  assert.equal(new Set(PAGE_KEYS.map(([letter]) => letter)).size, PAGE_KEYS.length);
});

test("single keys can be switched off, the chord stays", () => {
  const off = { ...idle, letters: false };
  assert.equal(shortcutFor({ key: "g" }, off), null);
  assert.equal(shortcutFor({ key: "?", shiftKey: true }, off), null);
  assert.deepEqual(shortcutFor({ key: "k", ctrlKey: true }, off), { do: "palette" });
});

test("search needs every word", () => {
  assert(matches("lang tool", "Languages & tools"));
  assert(matches("", "anything"));
  assert(!matches("dark week", "Dark appearance"));
});
