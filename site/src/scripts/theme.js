// Theme toggle. The first paint is handled by the inline script in the layouts (no flash).
const KEY = "parallax-theme";
const root = document.documentElement;

function current() {
  return root.dataset.theme || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
}

function paint() {
  const t = current();
  document.querySelectorAll("[data-theme-toggle]").forEach((b) => {
    b.setAttribute("aria-pressed", String(t === "dark"));
    b.textContent = t === "dark" ? "light" : "dark";
    b.setAttribute("aria-label", t === "dark" ? "Switch to light theme" : "Switch to dark theme");
  });
}

document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-theme-toggle]");
  if (!b) return;
  const next = current() === "dark" ? "light" : "dark";
  root.dataset.theme = next;
  try { localStorage.setItem(KEY, next); } catch {}
  paint();
  window.dispatchEvent(new Event("themechange"));
});

paint();
