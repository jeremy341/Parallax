import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const docsDir = fileURLToPath(new URL("../src/content/docs/docs/", import.meta.url));
// Keyed by route: `tools/godot.md` is `tools/godot`, and a folder's `index.md` is the folder.
const pages = new Map(readdirSync(docsDir, { recursive: true })
  .filter((name) => name.endsWith(".md"))
  .map((name) => [name.replaceAll("\\", "/").slice(0, -3).replace(/\/index$/, ""), readFileSync(join(docsDir, name), "utf8")]));

function headingId(heading) {
  return heading
    .replace(/^#{1,6}\s+/, "")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/[`*_~]/g, "")
    .normalize("NFKD")
    .toLowerCase()
    .replace(/[^\p{Letter}\p{Number}\s-]/gu, "")
    .trim()
    .replace(/\s+/g, "-");
}

test("documentation links resolve to pages and headings", () => {
  const broken = [];
  for (const [source, markdown] of pages) {
    for (const [, href] of markdown.matchAll(/\]\((\/docs\/[^\s)]+)(?:\s+[^)]*)?\)/g)) {
      const [route, anchor] = href.split("#");
      const slug = route.replace(/^\/docs\//, "").replace(/\/$/, "");
      if (!slug) continue; // The custom docs home is an Astro page.
      const target = pages.get(slug);
      if (!target) {
        broken.push(`${source}.md -> ${href}: page missing`);
        continue;
      }
      if (anchor) {
        const headings = [...target.matchAll(/^#{1,6}\s+.+$/gm)].map(([heading]) => headingId(heading));
        if (!headings.includes(decodeURIComponent(anchor))) broken.push(`${source}.md -> ${href}: heading missing`);
      }
    }
  }
  assert.deepEqual(broken, []);
});
