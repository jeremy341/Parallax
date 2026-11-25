import { defineConfig } from "astro/config";
import react from "@astrojs/react";
import tailwindcss from "@tailwindcss/vite";

// Static output. The public pages are plain HTML and CSS plus one small script.
// The app pages use React islands and Tailwind; Tailwind's stylesheet is only imported by the app layout,
// so it never touches the public pages.
export default defineConfig({
  output: "static",
  integrations: [react()],
  vite: { plugins: [tailwindcss()] },
});
