import { createHash } from "node:crypto";
import { readdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

export default function docsCsp() {
  return {
    name: "parallax:docs-csp",
    hooks: {
      "astro:build:done": async ({ dir }) => {
        await coverDocs(join(fileURLToPath(dir), "docs"));
      },
    },
  };
}

async function coverDocs(directory) {
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      await coverDocs(path);
    } else if (entry.isFile() && entry.name.endsWith(".html")) {
      const html = await readFile(path, "utf8");
      const hashes = new Set();
      // Starlight emits a few trusted inline controls outside Astro's
      // hydration pipeline; add hashes for exactly the built source.
      for (const [, attrs, body] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) {
        if (/\s+src\s*=/i.test(attrs) || !body.trim()) continue;
        const type = attrs.match(/\s+type\s*=\s*["']([^"']+)["']/i)?.[1]?.toLowerCase();
        if (type && !["module", "text/javascript", "application/javascript"].includes(type)) continue;
        const hash = createHash("sha256").update(body.replace(/\r\n?/g, "\n")).digest("base64");
        hashes.add("'sha256-" + hash + "'");
      }
      let found = false;
      const output = html.replace(
        /(<meta\s+http-equiv="content-security-policy"\s+content=")([^"]+)(")/i,
        (_match, prefix, policy, suffix) => {
          const directives = policy.split(";");
          const index = directives.findIndex((value) => /^script-src\s/.test(value.trim()));
          if (index < 0) throw new Error("No script-src in Parallax docs CSP: " + path);
          const sources = new Set(directives[index].trim().split(/\s+/));
          for (const hash of hashes) sources.add(hash);
          // Pagefind compiles WebAssembly; this does not permit JavaScript eval.
          sources.add("'wasm-unsafe-eval'");
          directives[index] = [...sources].join(" ");
          found = true;
          return prefix + directives.join(";") + suffix;
        },
      );
      if (!found) throw new Error("No generated Parallax docs CSP: " + path);
      if (output !== html) await writeFile(path, output, "utf8");
    }
  }
}
