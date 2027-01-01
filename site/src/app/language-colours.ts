// The colours people already know for languages: GitHub's (linguist), as in apps/desktop/src/lib/data/brand.ts.
// A few are too close to a bar's track to see, so each is shaded towards black or white until it shows.

const LINGUIST: Record<string, string> = {
  typescript: "#3178c6", javascript: "#f1e05a", python: "#3572a5", rust: "#dea584", markdown: "#083fa1",
  css: "#663399", scss: "#c6538c", html: "#e34c26", astro: "#ff5a03", svelte: "#ff3e00", vue: "#41b883",
  json: "#8a8f98", yaml: "#cb171e", toml: "#9c4221", c: "#555555", "c++": "#f34b7d", "c#": "#7355dd",
  go: "#00add8", java: "#b07219", kotlin: "#a97bff", swift: "#f05138", ruby: "#701516", php: "#4f5d95",
  lua: "#4f5bd5", dart: "#00b4ab", zig: "#ec915c", gdscript: "#355570", shell: "#89e051", bash: "#89e051",
  powershell: "#2f6fc7", sql: "#e38c00", nix: "#7e7eff", dockerfile: "#384d54",
};

/** The bar tracks the colours sit on (--track in app-ui.css). */
export const TRACK = { light: "#f0eeeb", dark: "#121214" };
export const LEAST = { light: 2, dark: 3 };

const channels = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

function luminance(hex: string): number {
  const [r, g, b] = channels(hex).map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

function shade(hex: string, theme: "light" | "dark"): string {
  const toward = theme === "light" ? 0 : 255;
  let out = hex;
  for (let mix = 0.05; contrast(out, TRACK[theme]) < LEAST[theme] && mix <= 1; mix += 0.05) {
    out = `#${channels(hex).map((c) => Math.round(c + (toward - c) * mix).toString(16).padStart(2, "0")).join("")}`;
  }
  return out;
}

/** "VS Code" style spellings are one name; "+" and "#" stay, so C, C++ and C# differ. */
export function languageColour(name: string): { light: string; dark: string } | undefined {
  const key = name.toLowerCase().replace(/[^a-z0-9+#]/g, "");
  return Object.hasOwn(LINGUIST, key) ? { light: shade(LINGUIST[key], "light"), dark: shade(LINGUIST[key], "dark") } : undefined;
}

export const LANGUAGE_NAMES = Object.keys(LINGUIST);
