import { defineConfig } from "astro/config";
import react from "@astrojs/react";
import starlight from "@astrojs/starlight";
import tailwindcss from "@tailwindcss/vite";

// Static output. The landing page (src/pages/index.astro) is React with Tailwind.
// The docs under /docs/ are Starlight, themed in src/styles/docs.css.
export default defineConfig({
  output: "static",
  integrations: [
    starlight({
      title: "Parallax Docs",
      description: "What the Parallax tracker records, how it turns that into time, and how to build it.",
      favicon: "/favicon.svg",
      customCss: ["./src/styles/docs.css"],
      credits: false,
      lastUpdated: false,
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
          items: ["docs/commands", "docs/install", "docs/exclude-and-pause", "docs/agents", "docs/wakatime"],
        },
        { label: "Project", items: ["docs/repository", "docs/site", "docs/credits"] },
      ],
    }),
    react(),
  ],
  vite: { plugins: [tailwindcss()] },
});
