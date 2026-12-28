// Adapted from loadout; see NOTICE.md. Runs `read` on a timer while the tab shows; coming back reads at once.
export function pollWhileVisible(
  read: () => void,
  delayMs: number,
  page: Pick<Document, "visibilityState" | "addEventListener" | "removeEventListener">,
): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const schedule = () => {
    clearTimeout(timer);
    if (page.visibilityState === "visible") timer = setTimeout(tick, delayMs);
  };
  const tick = () => {
    read();
    schedule();
  };
  const changed = () => (page.visibilityState === "visible" ? tick() : clearTimeout(timer));
  page.addEventListener("visibilitychange", changed);
  schedule();
  return () => {
    clearTimeout(timer);
    page.removeEventListener("visibilitychange", changed);
  };
}
