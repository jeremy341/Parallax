// Puts the chosen appearance on <html> before the page is drawn. "System" is the absence of a choice.
// A file and not an inline script, so the pages' Content-Security-Policy allows it. The switch is in app/appearance.ts.
(() => {
  const root = document.documentElement;
  const apply = () => {
    let choice = null;
    try { choice = localStorage.getItem("parallax.theme"); } catch {}
    if (choice === "light" || choice === "dark") root.dataset.appearance = choice;
    else delete root.dataset.appearance;
    // The browser's own bar around the page.
    for (const meta of document.querySelectorAll('meta[name="theme-color"]')) {
      meta.dataset.system ??= meta.content;
      const chosen = root.dataset.appearance && document.querySelector(`meta[name="theme-color"][media*="${root.dataset.appearance}"]`);
      meta.content = chosen ? chosen.dataset.system ?? chosen.content : meta.dataset.system;
    }
  };
  // Without light-dark() the page is always light (styles/tokens.css), so there is nothing to choose.
  if (typeof CSS !== "undefined" && !CSS.supports("color", "light-dark(red, red)")) {
    for (const meta of document.querySelectorAll('meta[name="theme-color"][media*="dark"]')) meta.media = "not all";
    for (const meta of document.querySelectorAll('meta[name="theme-color"][media*="light"]')) meta.media = "all";
    return;
  }
  apply();
  // Another tab chose, or the switch on this page did.
  addEventListener("storage", apply);
  addEventListener("parallax:appearance", apply);
})();
