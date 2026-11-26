// The colours people already know for languages, editors and systems. Languages mostly follow GitHub's language
// colours, editors and systems their logos. Colours too dark to see on our cards are lightened.
// A name that isn't listed gets a colour from CATEGORY in analytics.ts.

export type BrandKind = "language" | "editor" | "os";

/** "VS Code", "vscode" and "vs-code" are one name. "+" and "#" stay, so C, C++ and C# differ. */
const key = (name: string) => name.toLowerCase().replace(/[^a-z0-9+#]/g, "");

const BRAND: Record<BrandKind, Record<string, string>> = {
  language: {
    rust: "#dea584",
    typescript: "#3178c6",
    javascript: "#f1e05a",
    python: "#ffd43b", // the logo's yellow: its blue would be too close to TypeScript's
    css: "#8a63d2", // lightened
    html: "#e34c26",
    "c++": "#f34b7d",
    c: "#8f96a3", // lightened
    "c#": "#3fa34d", // lightened
    go: "#00add8",
    java: "#b07219",
    kotlin: "#a97bff",
    swift: "#f05138",
    ruby: "#d1344b", // lightened
    php: "#7a86b8", // lightened
    shell: "#89e051",
    lua: "#6b72e0", // lightened
    dart: "#00b4ab",
    zig: "#ec915c",
    svelte: "#ff3e00",
    vue: "#41b883",
    astro: "#ff5d01",
    toml: "#b5562f", // lightened
    markdown: "#4c8dd9", // lightened
    gdscript: "#5b8fc4", // lightened
  },
  editor: {
    vscode: "#007acc",
    cursor: "#d4d4d8", // its logo is black and white
    neovim: "#57a143",
    vim: "#019733",
    zed: "#4a7dff",
    intellijidea: "#fe315d",
    pycharm: "#21d789",
    webstorm: "#07c3f2",
    sublimetext: "#ff9800",
    emacs: "#8f6cc9",
    xcode: "#1575f9",
    androidstudio: "#3ddc84",
  },
  os: {
    windows: "#0078d4",
    linux: "#fcc624", // Tux
    macos: "#a2aaad", // Apple's grey
    darwin: "#a2aaad",
  },
};

export const brandColour = (kind: BrandKind, name: string): string | undefined => {
  const k = key(name);
  return Object.hasOwn(BRAND[kind], k) ? BRAND[kind][k] : undefined;
};
