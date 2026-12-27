// Adapted from loadout; see NOTICE.md.
export type PageItem = number | "gap";

/** First and last page, two around the current one, and "gap" where pages are skipped. */
export function pageWindow(page: number, pages: number, around = 2): PageItem[] {
  if (pages <= 1) return [1];
  const current = Math.min(Math.max(page, 1), pages);
  const keep = new Set([1, pages]);
  for (let p = current - around; p <= current + around; p++) if (p >= 1 && p <= pages) keep.add(p);
  const out: PageItem[] = [];
  let last = 0;
  for (const p of [...keep].sort((a, b) => a - b)) {
    if (p - last === 2) out.push(p - 1);
    else if (p - last > 2) out.push("gap");
    out.push(p);
    last = p;
  }
  return out;
}
