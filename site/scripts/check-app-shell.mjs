import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";

const dist = new URL("../dist/", import.meta.url);
function verifySkipTarget(path, html) {
  const link = html.match(/<a\b(?=[^>]*>\s*Skip to content<\/a>)[^>]*href="#([^"]+)"[^>]*>/);
  assert(link, `${path} needs a skip-to-content link`);
  assert(html.includes(`id="${link[1]}"`), `${path} skip link target #${link[1]} is missing`);
}

for (const route of ["", "computers/", "project/", "profile/", "settings/", "review/", "programs/", "admin/", "leaderboard/", "replay/", "week/", "boards/", "recap/"]) {
  const path = `app/${route}index.html`;
  const html = readFileSync(new URL(path, dist), "utf8");
  verifySkipTarget(path, html);
  // A failed or delayed browser script must never hide the entire dashboard.
  assert.match(html, /<nav\b[^>]*aria-label="Dashboard"/, `${path} needs a server-rendered sidebar`);
  const sidebar = html.match(/<nav\b[^>]*aria-label="Dashboard"[^>]*>([\s\S]*?)<\/nav>/)?.[1] ?? "";
  const labels = [...sidebar.matchAll(/<a\b[^>]*>([\s\S]*?)<\/a>/g)]
    .map(([, link]) => link.replace(/<[^>]+>/g, "").trim());
  assert.deepEqual(labels, ["Today", "Week", "Insights", "Projects", "Computers", "Leaderboard", "Settings", "Docs"], `${path} must show exactly the public sidebar entries`);
  assert.match(html, /data-dashboard-startup/, `${path} needs a startup failure notice`);
  assert.doesNotMatch(html, /<astro-island\b[^>]*client="only"/, `${path} can't depend on client-only rendering`);

  // Catch missing entry chunks or CSS before uploading a deployable artifact.
  const assets = new Set(html.match(/\/_astro\/[\w.-]+\.(?:css|js)(?=")/g));
  assert(assets.size > 0, `${path} has no generated assets`);
  for (const asset of assets) {
    assert(statSync(new URL(asset.slice(1), dist)).size > 0, `${path} refers to an empty asset: ${asset}`);
  }
}
console.log("Verified thirteen dashboard shells, skip links, and generated entry assets.");
