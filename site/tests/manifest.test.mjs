import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";

const file = (path) => readFileSync(new URL(`../${path}`, import.meta.url));

test("the manifest opens the dashboard and its icons are the sizes it says", () => {
  const manifest = JSON.parse(file("public/manifest.webmanifest"));
  assert.equal(manifest.start_url, "/app/");
  for (const icon of manifest.icons) {
    const bytes = file(`public${icon.src}`);
    // A PNG's width and height sit at bytes 16 and 20.
    if (icon.type === "image/png") assert.equal(icon.sizes, `${bytes.readUInt32BE(16)}x${bytes.readUInt32BE(20)}`, icon.src);
  }
  assert.match(String(file("src/layouts/Base.astro")), /rel="manifest"/);
});

test("the site's icon is the brand's", () => {
  const text = (path) => String(file(path)).replace(/\r\n/g, "\n").trim();
  assert.equal(text("public/parallax-icon.svg"), text("../brand/parallax-favicon.svg"));
});

test("nothing is kept offline: there is no service worker", () => {
  assert.doesNotMatch(String(file("public/theme.js")) + String(file("src/layouts/Base.astro")), /serviceWorker/);
});
