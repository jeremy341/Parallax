"use client";

import { useEffect, useState } from "react";
import { Glyph } from "../ui";

const THEMES = ["system", "light", "dark"] as const;
const LABEL = { system: "System theme", light: "Light theme", dark: "Dark theme" };

// Kept in a cookie so the server draws the page in the right colours.
export function ThemeToggle({ className, labelClass }: { className: string; labelClass: string }) {
  const [theme, setTheme] = useState<(typeof THEMES)[number]>("system");
  useEffect(() => setTheme(THEMES.find((t) => t === document.documentElement.dataset.theme) ?? "system"), []);
  function change() {
    const next = THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length];
    setTheme(next);
    if (next === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = next;
    document.cookie = `theme=${next};path=/review;max-age=31536000;samesite=lax`;
  }
  return (
    <button type="button" className={className} onClick={change} title={LABEL[theme]}>
      <Glyph name={theme === "dark" ? "moon" : theme === "light" ? "sun" : "controls"} />
      <span className={labelClass}>{LABEL[theme]}</span>
    </button>
  );
}
