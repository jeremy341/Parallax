import { defineConfig } from "astro/config";
import react from "@astrojs/react";
import starlight from "@astrojs/starlight";
import tailwindcss from "@tailwindcss/vite";
import docsCsp from "./src/build/docs-csp.mjs";
import lightFallback from "./src/build/light-fallback.mjs";

// Static output. The landing page (src/pages/index.astro) is React with Tailwind.
// The docs under /docs/ are Starlight, themed in src/styles/docs.css.
export default defineConfig({
  output: "static",
  // Nest serves this static build beside the Axum server. Use hashes for
  // Astro's generated hydration scripts, while backend pages keep the
  // separate request-scoped nonce policy.
  security: {
    csp: {
      directives: [
        "default-src 'self'",
        "connect-src 'self'",
        "img-src 'self' data: https://avatars.githubusercontent.com",
        "font-src 'self' data:",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'self'",
      ],
      styleDirective: {
        resources: ["'self'", { resource: "'unsafe-inline'", kind: "attribute" }],
      },
    },
  },
  integrations: [
    starlight({
      title: "Parallax Docs",
      description: "What the Parallax tracker records, how it turns that into time, and how to build it.",
      favicon: "/parallax-icon.svg",
      customCss: ["./src/styles/docs.css"],
      credits: false,
      lastUpdated: false,
      // Code blocks follow the system, or the choice public/theme.js puts on the page.
      head: [{ tag: "script", attrs: { src: "/theme.js" } }],
      expressiveCode: { themes: ["github-light", "github-dark"], useStarlightDarkModeSwitch: false, useStarlightUiThemeColors: false, useDarkModeMediaQuery: true, themeCssSelector: (theme) => `[data-appearance="${theme.type}"]` },
      components: {
        Header: "./src/components/docs/Header.astro",
        Sidebar: "./src/components/docs/Sidebar.astro",
        SiteTitle: "./src/components/docs/SiteTitle.astro",
        PageTitle: "./src/components/docs/PageTitle.astro",
        ThemeProvider: "./src/components/docs/ThemeProvider.astro",
        ThemeSelect: "./src/components/docs/ThemeSelect.astro",
      },
      social: [{ icon: "github", label: "GitHub", href: "https://github.com/jeremy341/Parallax" }],
      sidebar: [
        {
          label: "Get started",
          items: [
            { label: "Overview", link: "/docs/" },
            "docs/what-is-parallax",
            "docs/build-from-source",
            "docs/first-look",
            "docs/limitations",
            "docs/faq",
          ],
        },
        {
          label: "How it counts",
          items: ["docs/counting-rule", "docs/two-views", "docs/event-log", "docs/privacy"],
        },
        {
          label: "The tracker",
          items: ["docs/commands", "docs/install", "docs/exclude-and-pause", "docs/goals-badges-replay", "docs/agents", "docs/wakatime"],
        },
        {
          label: "Other tools",
          collapsed: true,
          items: ["docs/tools", "godot", "blender", "unity", "roblox-studio", "figma", "kicad", "arduino", "aseprite", "jetbrains", "neovim", "zed", "xcode"]
            .map((page) => (page.startsWith("docs/") ? page : `docs/tools/${page}`)),
        },
        { label: "Programs", items: ["docs/submissions", "docs/programs"] },
        { label: "Project", items: ["docs/repository", "docs/site", "docs/credits"] },
      ],
    }),
    react(),
    docsCsp(),
  ],
  // In development the Rust server runs on 8787. The browser only ever sees this origin, so the server's
  // PUBLIC_URL must be this dev server's address.
  vite: {
    plugins: [tailwindcss()],
    css: { postcss: { plugins: [lightFallback()] } },
    server: { proxy: Object.fromEntries(["/api", "/auth", "/mock-auth", "/device", "/admin", "/review", "/settings", "/oauth", "/static", "/me/live", "/card"].map((path) => [path, "http://127.0.0.1:8787"])) },
  },
});
